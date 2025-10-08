//! 上游DNS管理器
//! 
//! 负责管理和查询上游DNS服务器

use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::timeout;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};
use trust_dns_proto::op::Message;
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};

use crate::config::UpstreamConfig;

/// 上游DNS管理器
#[derive(Debug)]
pub struct UpstreamDnsManager {
    /// 配置
    config: UpstreamConfig,
    /// 直连DNS服务器地址
    direct_servers: Vec<SocketAddr>,
    /// 远程DNS服务器地址
    remote_servers: Vec<SocketAddr>,
}

impl UpstreamDnsManager {
    /// 创建新的上游DNS管理器
    pub fn new(config: UpstreamConfig) -> Result<Self> {
        info!("🌐 创建上游DNS管理器");

        // 解析直连DNS服务器地址
        let direct_servers = Self::parse_server_addresses(&config.direct_dns)?;
        info!("✅ 直连DNS服务器: {:?}", direct_servers);

        // 解析远程DNS服务器地址
        let remote_servers = Self::parse_server_addresses(&config.remote_dns)?;
        info!("✅ 远程DNS服务器: {:?}", remote_servers);

        Ok(Self {
            config,
            direct_servers,
            remote_servers,
        })
    }

    /// 解析服务器地址
    fn parse_server_addresses(servers: &[String]) -> Result<Vec<SocketAddr>> {
        let mut addresses = Vec::new();
        
        for server in servers {
            let addr = server.parse::<SocketAddr>()
                .context(format!("解析DNS服务器地址失败: {}", server))?;
            addresses.push(addr);
        }
        
        Ok(addresses)
    }

    /// 查询DNS
    pub async fn query(&self, request: &Message, servers: &[String]) -> Result<Message> {
        debug!("🔍 查询DNS，服务器: {:?}", servers);

        // 确定使用哪组服务器
        let server_addresses = if servers == self.config.direct_dns {
            &self.direct_servers
        } else if servers == self.config.remote_dns {
            &self.remote_servers
        } else {
            // 解析自定义服务器地址
            let custom_addresses = Self::parse_server_addresses(servers)?;
            return self.query_servers(request, &custom_addresses).await;
        };

        self.query_servers(request, server_addresses).await
    }

    /// 查询指定服务器
    async fn query_servers(&self, request: &Message, servers: &[SocketAddr]) -> Result<Message> {
        let mut last_error = None;

        // 序列化请求
        let request_data = request.to_bytes()
            .context("序列化DNS请求失败")?;

        // 尝试每个服务器
        for &server_addr in servers {
            debug!("📡 查询DNS服务器: {}", server_addr);

            match self.query_single_server(&request_data, server_addr).await {
                Ok(response) => {
                    debug!("✅ DNS查询成功: {}", server_addr);
                    return Ok(response);
                }
                Err(e) => {
                    warn!("❌ DNS查询失败 {}: {}", server_addr, e);
                    last_error = Some(e);
                }
            }
        }

        // 所有服务器都失败了
        Err(last_error.unwrap_or_else(|| anyhow::anyhow!("没有可用的DNS服务器")))
    }

    /// 查询单个服务器
    async fn query_single_server(&self, request_data: &[u8], server_addr: SocketAddr) -> Result<Message> {
        // 创建UDP套接字
        let socket = UdpSocket::bind("0.0.0.0:0").await
            .context("创建UDP套接字失败")?;

        // 发送请求
        socket.send_to(request_data, server_addr).await
            .context("发送DNS请求失败")?;

        // 接收响应
        let mut buffer = [0u8; 512];
        let (len, _) = timeout(self.config.timeout, socket.recv_from(&mut buffer)).await
            .context("DNS查询超时")?
            .context("接收DNS响应失败")?;

        // 解析响应
        let response = Message::from_bytes(&buffer[..len])
            .context("解析DNS响应失败")?;

        Ok(response)
    }

    /// 并发查询多个服务器
    pub async fn query_concurrent(&self, request: &Message, servers: &[String]) -> Result<Vec<Message>> {
        debug!("🚀 并发查询DNS，服务器: {:?}", servers);

        // 确定使用哪组服务器
        let server_addresses = if servers == self.config.direct_dns {
            &self.direct_servers
        } else if servers == self.config.remote_dns {
            &self.remote_servers
        } else {
            // 解析自定义服务器地址
            let custom_addresses = Self::parse_server_addresses(servers)?;
            return self.query_servers_concurrent(request, &custom_addresses).await;
        };

        self.query_servers_concurrent(request, server_addresses).await
    }

    /// 并发查询指定服务器
    async fn query_servers_concurrent(&self, request: &Message, servers: &[SocketAddr]) -> Result<Vec<Message>> {
        // 序列化请求
        let request_data = request.to_bytes()
            .context("序列化DNS请求失败")?;

        // 创建并发任务
        let mut tasks = Vec::new();
        for &server_addr in servers {
            let request_data = request_data.clone();
            let timeout_duration = self.config.timeout;
            
            let task = tokio::spawn(async move {
                Self::query_single_server_static(&request_data, server_addr, timeout_duration).await
            });
            
            tasks.push(task);
        }

        // 等待所有任务完成
        let mut responses = Vec::new();
        for task in tasks {
            match task.await {
                Ok(Ok(response)) => responses.push(response),
                Ok(Err(e)) => debug!("DNS查询任务失败: {}", e),
                Err(e) => debug!("DNS查询任务被取消: {}", e),
            }
        }

        if responses.is_empty() {
            return Err(anyhow::anyhow!("所有DNS查询都失败了"));
        }

        Ok(responses)
    }

    /// 静态方法查询单个服务器（用于并发）
    async fn query_single_server_static(
        request_data: &[u8], 
        server_addr: SocketAddr, 
        timeout_duration: Duration
    ) -> Result<Message> {
        // 创建UDP套接字
        let socket = UdpSocket::bind("0.0.0.0:0").await
            .context("创建UDP套接字失败")?;

        // 发送请求
        socket.send_to(request_data, server_addr).await
            .context("发送DNS请求失败")?;

        // 接收响应
        let mut buffer = [0u8; 512];
        let (len, _) = timeout(timeout_duration, socket.recv_from(&mut buffer)).await
            .context("DNS查询超时")?
            .context("接收DNS响应失败")?;

        // 解析响应
        let response = Message::from_bytes(&buffer[..len])
            .context("解析DNS响应失败")?;

        Ok(response)
    }

    /// 测试服务器连通性
    pub async fn test_server_connectivity(&self, server: &str) -> Result<Duration> {
        let start_time = std::time::Instant::now();
        
        // 解析服务器地址
        let server_addr = server.parse::<SocketAddr>()
            .context(format!("解析服务器地址失败: {}", server))?;

        // 创建简单的DNS查询
        let mut request = Message::new();
        request.set_id(rand::random());
        request.set_recursion_desired(true);
        
        let name = trust_dns_proto::rr::Name::from_ascii("google.com")
            .context("创建测试域名失败")?;
        let query = trust_dns_proto::op::Query::query(name, trust_dns_proto::rr::RecordType::A);
        request.add_query(query);

        // 查询服务器
        let request_data = request.to_bytes()
            .context("序列化测试请求失败")?;

        self.query_single_server(&request_data, server_addr).await?;

        let duration = start_time.elapsed();
        info!("✅ 服务器 {} 连通性测试成功，耗时: {:?}", server, duration);
        
        Ok(duration)
    }

    /// 获取服务器统计信息
    pub fn get_server_stats(&self) -> ServerStats {
        ServerStats {
            direct_servers: self.direct_servers.len(),
            remote_servers: self.remote_servers.len(),
            total_servers: self.direct_servers.len() + self.remote_servers.len(),
            timeout: self.config.timeout,
            retry_count: self.config.retry_count,
        }
    }

    /// 获取直连服务器列表
    pub fn get_direct_servers(&self) -> &[SocketAddr] {
        &self.direct_servers
    }

    /// 获取远程服务器列表
    pub fn get_remote_servers(&self) -> &[SocketAddr] {
        &self.remote_servers
    }

    /// 更新配置
    pub fn update_config(&mut self, config: UpstreamConfig) -> Result<()> {
        info!("🔄 更新上游DNS配置");

        // 重新解析服务器地址
        let direct_servers = Self::parse_server_addresses(&config.direct_dns)?;
        let remote_servers = Self::parse_server_addresses(&config.remote_dns)?;

        self.config = config;
        self.direct_servers = direct_servers;
        self.remote_servers = remote_servers;

        info!("✅ 上游DNS配置更新完成");
        Ok(())
    }
}

/// 服务器统计信息
#[derive(Debug, Clone)]
pub struct ServerStats {
    pub direct_servers: usize,
    pub remote_servers: usize,
    pub total_servers: usize,
    pub timeout: Duration,
    pub retry_count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn create_test_config() -> UpstreamConfig {
        UpstreamConfig {
            direct_dns: vec!["223.5.5.5:53".to_string(), "223.6.6.6:53".to_string()],
            remote_dns: vec!["1.1.1.1:53".to_string(), "8.8.8.8:53".to_string()],
            timeout: Duration::from_secs(5),
            retry_count: 2,
        }
    }

    #[tokio::test]
    async fn test_upstream_manager_creation() {
        let config = create_test_config();
        let result = UpstreamDnsManager::new(config);
        assert!(result.is_ok());

        let manager = result.unwrap();
        assert_eq!(manager.get_direct_servers().len(), 2);
        assert_eq!(manager.get_remote_servers().len(), 2);
    }

    #[test]
    fn test_server_address_parsing() {
        let servers = vec!["8.8.8.8:53".to_string(), "1.1.1.1:53".to_string()];
        let result = UpstreamDnsManager::parse_server_addresses(&servers);
        assert!(result.is_ok());

        let addresses = result.unwrap();
        assert_eq!(addresses.len(), 2);
    }

    #[test]
    fn test_invalid_server_address() {
        let servers = vec!["invalid-address".to_string()];
        let result = UpstreamDnsManager::parse_server_addresses(&servers);
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_server_stats() {
        let config = create_test_config();
        let manager = UpstreamDnsManager::new(config).unwrap();
        
        let stats = manager.get_server_stats();
        assert_eq!(stats.direct_servers, 2);
        assert_eq!(stats.remote_servers, 2);
        assert_eq!(stats.total_servers, 4);
        assert_eq!(stats.timeout, Duration::from_secs(5));
        assert_eq!(stats.retry_count, 2);
    }

    #[tokio::test]
    async fn test_config_update() {
        let config = create_test_config();
        let mut manager = UpstreamDnsManager::new(config).unwrap();
        
        let new_config = UpstreamConfig {
            direct_dns: vec!["114.114.114.114:53".to_string()],
            remote_dns: vec!["8.8.4.4:53".to_string()],
            timeout: Duration::from_secs(3),
            retry_count: 1,
        };

        let result = manager.update_config(new_config);
        assert!(result.is_ok());
        
        assert_eq!(manager.get_direct_servers().len(), 1);
        assert_eq!(manager.get_remote_servers().len(), 1);
    }
}
