//! 上游DNS管理器
//! 
//! 负责管理和查询上游DNS服务器

use std::net::SocketAddr;
use std::time::Duration;
use std::sync::Mutex;
use tokio::net::UdpSocket;
use tokio::time::timeout;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};
use trust_dns_proto::op::Message;
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use trust_dns_proto::rr::RecordType;
use tokio::sync::Mutex as AsyncMutex;
use std::collections::VecDeque;
use std::sync::Arc;

use crate::config::UpstreamConfig;
use crate::upstream::encrypted_dns::{EncryptedDnsClient, EncryptedDnsFactory};

/// DNS服务器类型
#[derive(Debug, Clone)]
pub enum DnsServerType {
    /// 普通UDP DNS服务器
    Plain(SocketAddr),
    /// DoH服务器
    DoH(String),
    /// DoT服务器
    DoT(String),
}

/// UDP套接字池
struct SocketPool {
    sockets: Arc<AsyncMutex<VecDeque<UdpSocket>>>,
    max_size: usize,
}

impl std::fmt::Debug for SocketPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SocketPool")
            .field("max_size", &self.max_size)
            .finish()
    }
}

impl SocketPool {
    fn new(max_size: usize) -> Self {
        Self {
            sockets: Arc::new(AsyncMutex::new(VecDeque::new())),
            max_size,
        }
    }

    async fn get_socket(&self) -> Result<UdpSocket> {
        let mut sockets = self.sockets.lock().await;

        if let Some(socket) = sockets.pop_front() {
            return Ok(socket);
        }

        // 如果池中没有套接字，创建新的
        drop(sockets); // 释放锁
        self.create_socket().await
    }

    async fn return_socket(&self, socket: UdpSocket) {
        let mut sockets = self.sockets.lock().await;
        if sockets.len() < self.max_size {
            sockets.push_back(socket);
        }
        // 如果池已满，让套接字自动销毁
    }

    async fn create_socket(&self) -> Result<UdpSocket> {
        match UdpSocket::bind("0.0.0.0:0").await {
            Ok(socket) => Ok(socket),
            Err(e) => {
                warn!("创建UDP套接字失败: {}, 尝试使用系统分配的端口", e);
                match UdpSocket::bind("[::]:0").await {
                    Ok(socket) => Ok(socket),
                    Err(_) => UdpSocket::bind("127.0.0.1:0").await
                        .context("创建UDP套接字失败")
                }
            }
        }
    }
}

/// 上游DNS管理器
#[derive(Debug)]
pub struct UpstreamDnsManager {
    /// 配置
    config: UpstreamConfig,
    /// 直连DNS服务器
    direct_servers: Vec<DnsServerType>,
    /// 远程DNS服务器
    remote_servers: Vec<DnsServerType>,
    /// 加密DNS客户端缓存
    encrypted_clients: Mutex<std::collections::HashMap<String, EncryptedDnsClient>>,
    /// UDP套接字池
    socket_pool: SocketPool,
}

impl UpstreamDnsManager {
    /// 创建新的上游DNS管理器
    pub fn new(config: UpstreamConfig) -> Result<Self> {
        info!("🌐 创建上游DNS管理器");

        // 解析直连DNS服务器
        let direct_servers = Self::parse_servers(&config.direct_dns)?;
        info!("✅ 直连DNS服务器: {:?}", direct_servers);

        // 解析远程DNS服务器
        let remote_servers = Self::parse_servers(&config.remote_dns)?;
        info!("✅ 远程DNS服务器: {:?}", remote_servers);

        Ok(Self {
            config,
            direct_servers,
            remote_servers,
            encrypted_clients: Mutex::new(std::collections::HashMap::new()),
            socket_pool: SocketPool::new(10), // 最多保持10个套接字
        })
    }

    /// 解析服务器配置
    fn parse_servers(servers: &[String]) -> Result<Vec<DnsServerType>> {
        let mut parsed_servers = Vec::new();

        for server in servers {
            let server_type = if server.starts_with("https://") {
                // DoH服务器
                info!("🔒 检测到DoH服务器: {}", server);
                DnsServerType::DoH(server.clone())
            } else if server.starts_with("tls://") {
                // DoT服务器
                info!("🔒 检测到DoT服务器: {}", server);
                DnsServerType::DoT(server.clone())
            } else {
                // 普通DNS服务器
                let addr = server.parse::<SocketAddr>()
                    .context(format!("解析DNS服务器地址失败: {}", server))?;
                DnsServerType::Plain(addr)
            };
            parsed_servers.push(server_type);
        }

        Ok(parsed_servers)
    }

    /// 查询DNS
    pub async fn query(&self, request: &Message, servers: &[String]) -> Result<Message> {
        debug!("🔍 查询DNS，服务器: {:?}", servers);

        // 确定使用哪组服务器
        let server_types = if servers == self.config.direct_dns {
            info!("🇨🇳 使用直连DNS服务器（中国域名）: {:?}", servers);
            &self.direct_servers
        } else if servers == self.config.remote_dns {
            info!("🌍 使用远程DNS服务器（外国域名）: {:?}", servers);
            &self.remote_servers
        } else {
            info!("🔧 使用自定义DNS服务器: {:?}", servers);
            // 解析自定义服务器
            let custom_servers = Self::parse_servers(servers)?;
            return self.query_server_types(request, &custom_servers).await;
        };

        self.query_server_types(request, server_types).await
    }

    /// 查询指定类型的服务器
    async fn query_server_types(&self, request: &Message, servers: &[DnsServerType]) -> Result<Message> {
        let mut last_error = None;

        // 尝试每个服务器
        for server in servers {
            info!("📡 正在查询DNS服务器: {:?}", server);

            match self.query_single_server_type(request, server).await {
                Ok(response) => {
                    info!("✅ DNS查询成功，使用服务器: {:?}", server);
                    return Ok(response);
                }
                Err(e) => {
                    warn!("❌ DNS查询失败: {:?}, 错误: {}", server, e);
                    last_error = Some(e);
                }
            }
        }

        Err(last_error.unwrap_or_else(|| anyhow::anyhow!("没有可用的DNS服务器")))
    }

    /// 查询单个类型的服务器
    async fn query_single_server_type(&self, request: &Message, server: &DnsServerType) -> Result<Message> {
        match server {
            DnsServerType::Plain(addr) => {
                self.query_plain_dns(request, *addr).await
            }
            DnsServerType::DoH(url) => {
                self.query_doh(request, url).await
            }
            DnsServerType::DoT(url) => {
                self.query_dot(request, url).await
            }
        }
    }

    /// 查询普通DNS服务器
    async fn query_plain_dns(&self, request: &Message, server_addr: SocketAddr) -> Result<Message> {
        // 序列化请求
        let request_data = request.to_bytes()
            .context("序列化DNS请求失败")?;

        self.query_single_server(&request_data, server_addr).await
    }

    /// 查询DoH服务器
    async fn query_doh(&self, request: &Message, url: &str) -> Result<Message> {
        // 获取或创建加密DNS客户端
        let client = {
            let mut clients = self.encrypted_clients.lock().unwrap();
            if !clients.contains_key(url) {
                let client = EncryptedDnsFactory::from_url(url, self.config.timeout)?;
                clients.insert(url.to_string(), client);
            }
            clients.get(url).unwrap().clone()
        };

        // 提取查询信息
        let queries = request.queries();
        if queries.is_empty() {
            return Err(anyhow::anyhow!("DNS请求中没有查询"));
        }

        let query = &queries[0];
        let domain = query.name().to_string();
        let record_type = query.query_type();

        // 使用DoH查询
        let ips = client.query(&domain, record_type).await
            .context("DoH查询失败")?;

        // 构建响应
        self.build_response_from_ips(request, &ips, record_type)
    }

    /// 查询DoT服务器
    async fn query_dot(&self, request: &Message, url: &str) -> Result<Message> {
        // 获取或创建加密DNS客户端
        let client = {
            let mut clients = self.encrypted_clients.lock().unwrap();
            if !clients.contains_key(url) {
                let client = EncryptedDnsFactory::from_url(url, self.config.timeout)?;
                clients.insert(url.to_string(), client);
            }
            clients.get(url).unwrap().clone()
        };

        // 提取查询信息
        let queries = request.queries();
        if queries.is_empty() {
            return Err(anyhow::anyhow!("DNS请求中没有查询"));
        }

        let query = &queries[0];
        let domain = query.name().to_string();
        let record_type = query.query_type();

        // 使用DoT查询
        let ips = client.query(&domain, record_type).await
            .context("DoT查询失败")?;

        // 构建响应
        self.build_response_from_ips(request, &ips, record_type)
    }

    /// 从IP地址构建DNS响应
    fn build_response_from_ips(&self, request: &Message, ips: &[std::net::IpAddr], record_type: RecordType) -> Result<Message> {
        use trust_dns_proto::op::{Header, OpCode, ResponseCode};
        use trust_dns_proto::rr::{Record, RData};

        let mut response = Message::new();
        let mut header = Header::new();

        header.set_id(request.id());
        header.set_message_type(trust_dns_proto::op::MessageType::Response);
        header.set_op_code(OpCode::Query);
        header.set_response_code(ResponseCode::NoError);
        header.set_authoritative(false);
        header.set_recursion_desired(request.recursion_desired());
        header.set_recursion_available(true);

        response.set_header(header);

        // 添加查询部分
        for query in request.queries() {
            response.add_query(query.clone());
        }

        // 添加答案记录
        if let Some(query) = request.queries().first() {
            for ip in ips {
                let rdata = match (ip, record_type) {
                    (std::net::IpAddr::V4(ipv4), RecordType::A) => {
                        RData::A(trust_dns_proto::rr::rdata::A(*ipv4))
                    }
                    (std::net::IpAddr::V6(ipv6), RecordType::AAAA) => {
                        RData::AAAA(trust_dns_proto::rr::rdata::AAAA(*ipv6))
                    }
                    _ => continue, // 跳过不匹配的记录类型
                };

                let record = Record::from_rdata(
                    query.name().clone(),
                    300, // TTL
                    rdata,
                );
                response.add_answer(record);
            }
        }

        Ok(response)
    }

    /// 查询指定服务器（保留原有方法用于普通DNS）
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
        // 从套接字池获取套接字
        let socket = self.socket_pool.get_socket().await?;

        // 设置套接字选项
        socket.set_ttl(64).ok(); // 忽略错误，不是关键功能

        // 发送请求
        let send_result = socket.send_to(request_data, server_addr).await;
        if let Err(e) = send_result {
            // 发送失败，不返回套接字到池中
            return Err(e).context("发送DNS请求失败");
        }

        // 接收响应
        let mut buffer = [0u8; 512];
        let recv_result = timeout(self.config.timeout, socket.recv_from(&mut buffer)).await;

        match recv_result {
            Ok(Ok((len, _))) => {
                // 成功接收，返回套接字到池中
                self.socket_pool.return_socket(socket).await;

                // 解析响应
                let response = Message::from_bytes(&buffer[..len])
                    .context("解析DNS响应失败")?;
                Ok(response)
            }
            Ok(Err(e)) => {
                // 接收失败，不返回套接字到池中
                Err(e).context("接收DNS响应失败")
            }
            Err(_) => {
                // 超时，不返回套接字到池中
                Err(anyhow::anyhow!("DNS查询超时"))
            }
        }
    }

    /// 并发查询多个服务器（暂时禁用，使用单一查询）
    pub async fn query_concurrent(&self, request: &Message, servers: &[String]) -> Result<Vec<Message>> {
        debug!("🚀 并发查询DNS，服务器: {:?}", servers);

        // 暂时使用单一查询，返回单个结果的向量
        let result = self.query(request, servers).await?;
        Ok(vec![result])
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
        // 创建临时套接字（静态方法无法使用池）
        let socket = match UdpSocket::bind("0.0.0.0:0").await {
            Ok(socket) => socket,
            Err(e) => {
                warn!("创建UDP套接字失败: {}, 尝试使用系统分配的端口", e);
                // 尝试让系统自动分配端口
                match UdpSocket::bind("[::]:0").await {
                    Ok(socket) => socket,
                    Err(_) => UdpSocket::bind("127.0.0.1:0").await
                        .context("创建UDP套接字失败")?
                }
            }
        };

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
            retry_count: self.config.retry_count as u32,
        }
    }

    /// 获取直连服务器列表
    pub fn get_direct_servers(&self) -> &[DnsServerType] {
        &self.direct_servers
    }

    /// 获取远程服务器列表
    pub fn get_remote_servers(&self) -> &[DnsServerType] {
        &self.remote_servers
    }

    /// 更新配置
    pub fn update_config(&mut self, config: UpstreamConfig) -> Result<()> {
        info!("🔄 更新上游DNS配置");

        // 重新解析服务器
        let direct_servers = Self::parse_servers(&config.direct_dns)?;
        let remote_servers = Self::parse_servers(&config.remote_dns)?;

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
            health_check_interval: Duration::from_secs(30),
            pool_size: Some(10),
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
        let result = UpstreamDnsManager::parse_servers(&servers);
        assert!(result.is_ok());

        let addresses = result.unwrap();
        assert_eq!(addresses.len(), 2);
    }

    #[test]
    fn test_invalid_server_address() {
        let servers = vec!["invalid-address".to_string()];
        let result = UpstreamDnsManager::parse_servers(&servers);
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
            health_check_interval: Duration::from_secs(30),
            pool_size: Some(10),
        };

        let result = manager.update_config(new_config);
        assert!(result.is_ok());
        
        assert_eq!(manager.get_direct_servers().len(), 1);
        assert_eq!(manager.get_remote_servers().len(), 1);
    }
}
