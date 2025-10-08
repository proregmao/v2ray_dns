//! 上游DNS连接池
//! 
//! 提供高效的上游DNS查询连接池管理

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use std::collections::HashMap;
use tokio::net::UdpSocket;
use tokio::sync::{RwLock, Semaphore};
use tokio::time::{timeout, sleep};
use trust_dns_proto::op::{Message, ResponseCode};
use trust_dns_proto::rr::RecordType;
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use tracing::{info, warn, error, debug, instrument};
use anyhow::{Result, Context, anyhow};
use rand::seq::SliceRandom;

use crate::classifier::domain_classifier::DomainCategory;

/// 上游DNS服务器信息
#[derive(Debug, Clone)]
pub struct UpstreamServer {
    /// 服务器地址
    pub address: SocketAddr,
    /// 服务器描述
    pub description: String,
    /// 是否健康
    pub is_healthy: bool,
    /// 平均响应时间
    pub avg_response_time: Duration,
    /// 失败次数
    pub failure_count: u32,
    /// 最后检查时间
    pub last_check: std::time::Instant,
}

impl UpstreamServer {
    pub fn new(address: SocketAddr, description: String) -> Self {
        Self {
            address,
            description,
            is_healthy: true,
            avg_response_time: Duration::from_millis(50),
            failure_count: 0,
            last_check: std::time::Instant::now(),
        }
    }
}

/// 连接池配置
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// 每个服务器的最大连接数
    pub max_connections_per_server: usize,
    /// 查询超时时间
    pub query_timeout: Duration,
    /// 重试次数
    pub retry_count: usize,
    /// 健康检查间隔
    pub health_check_interval: Duration,
    /// 失败阈值（超过此次数标记为不健康）
    pub failure_threshold: u32,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_connections_per_server: 10,
            query_timeout: Duration::from_secs(5),
            retry_count: 2,
            health_check_interval: Duration::from_secs(30),
            failure_threshold: 3,
        }
    }
}

/// 上游DNS连接池
pub struct UpstreamPool {
    /// 直连DNS服务器（国内）
    direct_servers: Arc<RwLock<Vec<UpstreamServer>>>,
    /// 远程DNS服务器（国外）
    remote_servers: Arc<RwLock<Vec<UpstreamServer>>>,
    /// 连接池配置
    config: PoolConfig,
    /// 连接信号量（控制并发连接数）
    connection_semaphore: Arc<Semaphore>,
    /// UDP套接字池
    socket_pool: Arc<RwLock<HashMap<SocketAddr, Arc<UdpSocket>>>>,
}

impl UpstreamPool {
    /// 创建新的上游DNS连接池
    pub async fn new(query_timeout: Duration, retry_count: usize) -> Result<Self> {
        info!("🏊 初始化上游DNS连接池...");

        let config = PoolConfig {
            query_timeout,
            retry_count,
            ..Default::default()
        };

        // 初始化直连DNS服务器（国内）
        let direct_servers = vec![
            UpstreamServer::new(
                "223.5.5.5:53".parse()?,
                "阿里DNS".to_string()
            ),
            UpstreamServer::new(
                "223.6.6.6:53".parse()?,
                "阿里DNS备用".to_string()
            ),
            UpstreamServer::new(
                "119.29.29.29:53".parse()?,
                "腾讯DNS".to_string()
            ),
        ];

        // 初始化远程DNS服务器（国外）
        let remote_servers = vec![
            UpstreamServer::new(
                "1.1.1.1:53".parse()?,
                "Cloudflare DNS".to_string()
            ),
            UpstreamServer::new(
                "8.8.8.8:53".parse()?,
                "Google DNS".to_string()
            ),
            UpstreamServer::new(
                "208.67.222.222:53".parse()?,
                "OpenDNS".to_string()
            ),
        ];

        let pool = Self {
            direct_servers: Arc::new(RwLock::new(direct_servers)),
            remote_servers: Arc::new(RwLock::new(remote_servers)),
            config,
            connection_semaphore: Arc::new(Semaphore::new(100)), // 总连接数限制
            socket_pool: Arc::new(RwLock::new(HashMap::new())),
        };

        // 启动健康检查任务
        pool.start_health_check().await;

        info!("✅ 上游DNS连接池初始化完成");
        Ok(pool)
    }

    /// 查询域名
    #[instrument(skip(self))]
    pub async fn query_domain(
        &self,
        domain: &str,
        query_type: RecordType,
        category: DomainCategory,
    ) -> Result<Vec<IpAddr>> {
        debug!("🔍 查询域名: {}, 类型: {:?}, 分类: {:?}", domain, query_type, category);

        // 选择合适的上游服务器
        let servers = match category {
            DomainCategory::Direct => self.direct_servers.read().await.clone(),
            DomainCategory::Proxy => self.remote_servers.read().await.clone(),
        };

        // 过滤健康的服务器
        let healthy_servers: Vec<_> = servers.into_iter()
            .filter(|s| s.is_healthy)
            .collect();

        if healthy_servers.is_empty() {
            return Err(anyhow!("没有可用的健康上游DNS服务器"));
        }

        // 随机选择服务器（负载均衡）
        // 使用简单的随机选择，避免Send trait问题
        let server_count = healthy_servers.len();
        let selected_servers = {
            let mut servers = healthy_servers;
            // 简单的随机选择，使用系统时间作为种子避免Send trait问题
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            std::time::SystemTime::now().hash(&mut hasher);
            let seed = hasher.finish() as usize;

            if server_count > 1 {
                let start_index = seed % server_count;
                // 重新排列服务器顺序
                let mut reordered = Vec::new();
                for i in 0..server_count {
                    let index = (start_index + i) % server_count;
                    reordered.push(servers[index].clone());
                }
                reordered
            } else {
                servers
            }
        };

        // 尝试查询，带重试机制
        for attempt in 0..=self.config.retry_count {
            for server in &selected_servers {
                debug!("🎯 尝试查询服务器: {} (尝试 {}/{})", 
                       server.description, attempt + 1, self.config.retry_count + 1);

                match self.query_single_server(server, domain, query_type).await {
                    Ok(ips) => {
                        debug!("✅ 查询成功: {} -> {:?}", domain, ips);
                        return Ok(ips);
                    }
                    Err(e) => {
                        warn!("❌ 查询失败 {}: {}", server.description, e);
                        // 更新服务器失败计数
                        self.update_server_failure(server.address, category).await;
                    }
                }
            }

            // 如果不是最后一次尝试，等待一段时间再重试
            if attempt < self.config.retry_count {
                let delay = Duration::from_millis(100 * (attempt + 1) as u64);
                debug!("⏳ 等待 {:?} 后重试", delay);
                sleep(delay).await;
            }
        }

        Err(anyhow!("所有上游DNS服务器查询失败"))
    }

    /// 查询单个服务器
    #[instrument(skip(self))]
    async fn query_single_server(
        &self,
        server: &UpstreamServer,
        domain: &str,
        query_type: RecordType,
    ) -> Result<Vec<IpAddr>> {
        // 获取连接许可
        let _permit = self.connection_semaphore.acquire().await?;

        // 获取或创建UDP套接字
        let socket = self.get_or_create_socket(server.address).await?;

        // 创建DNS查询
        let query = self.create_dns_query(domain, query_type)?;
        let query_bytes = query.to_bytes()?;

        // 发送查询并等待响应
        let query_future = async {
            socket.send_to(&query_bytes, server.address).await?;
            
            let mut buf = [0; 512];
            let (len, _) = socket.recv_from(&mut buf).await?;
            
            let response = Message::from_bytes(&buf[..len])?;
            self.extract_ips_from_response(&response)
        };

        timeout(self.config.query_timeout, query_future).await
            .context("查询超时")?
    }

    /// 获取或创建UDP套接字
    async fn get_or_create_socket(&self, server_addr: SocketAddr) -> Result<Arc<UdpSocket>> {
        let mut pool = self.socket_pool.write().await;
        
        if let Some(socket) = pool.get(&server_addr) {
            return Ok(socket.clone());
        }

        // 创建新的套接字
        let socket = UdpSocket::bind("0.0.0.0:0").await
            .context("创建UDP套接字失败")?;
        
        let socket = Arc::new(socket);
        pool.insert(server_addr, socket.clone());
        
        debug!("🔌 为服务器 {} 创建新的UDP套接字", server_addr);
        Ok(socket)
    }

    /// 创建DNS查询
    fn create_dns_query(&self, domain: &str, query_type: RecordType) -> Result<Message> {
        let mut query = Message::new();
        query.set_id(rand::random());
        query.set_recursion_desired(true);
        
        let name = trust_dns_proto::rr::Name::from_ascii(domain)?;
        let query_item = trust_dns_proto::op::Query::query(name, query_type);
        query.add_query(query_item);
        
        Ok(query)
    }

    /// 从DNS响应中提取IP地址
    fn extract_ips_from_response(&self, response: &Message) -> Result<Vec<IpAddr>> {
        if response.response_code() != ResponseCode::NoError {
            return Err(anyhow!("DNS查询返回错误: {:?}", response.response_code()));
        }

        let mut ips = Vec::new();
        
        for answer in response.answers() {
            match answer.data() {
                Some(trust_dns_proto::rr::RData::A(ipv4)) => {
                    ips.push(IpAddr::V4(**ipv4));
                }
                Some(trust_dns_proto::rr::RData::AAAA(ipv6)) => {
                    ips.push(IpAddr::V6(**ipv6));
                }
                _ => {}
            }
        }

        if ips.is_empty() {
            return Err(anyhow!("未获取到有效IP地址"));
        }

        Ok(ips)
    }

    /// 更新服务器失败计数
    async fn update_server_failure(&self, server_addr: SocketAddr, category: DomainCategory) {
        let servers = match category {
            DomainCategory::Direct => &self.direct_servers,
            DomainCategory::Proxy => &self.remote_servers,
        };

        let mut servers_guard = servers.write().await;
        if let Some(server) = servers_guard.iter_mut().find(|s| s.address == server_addr) {
            server.failure_count += 1;
            if server.failure_count >= self.config.failure_threshold {
                server.is_healthy = false;
                warn!("🚨 服务器 {} 标记为不健康", server.description);
            }
        }
    }

    /// 启动健康检查任务
    async fn start_health_check(&self) {
        let direct_servers = self.direct_servers.clone();
        let remote_servers = self.remote_servers.clone();
        let config = self.config.clone();

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(config.health_check_interval);
            
            loop {
                interval.tick().await;
                
                // 检查直连服务器
                Self::health_check_servers(&direct_servers, &config).await;
                
                // 检查远程服务器
                Self::health_check_servers(&remote_servers, &config).await;
            }
        });
    }

    /// 健康检查服务器
    async fn health_check_servers(
        servers: &Arc<RwLock<Vec<UpstreamServer>>>,
        config: &PoolConfig,
    ) {
        let mut servers_guard = servers.write().await;
        
        for server in servers_guard.iter_mut() {
            // 简单的健康检查：查询一个已知域名
            let is_healthy = Self::check_server_health(server.address, config.query_timeout).await;
            
            if is_healthy && !server.is_healthy {
                info!("✅ 服务器 {} 恢复健康", server.description);
                server.is_healthy = true;
                server.failure_count = 0;
            } else if !is_healthy && server.is_healthy {
                server.failure_count += 1;
                if server.failure_count >= config.failure_threshold {
                    warn!("❌ 服务器 {} 健康检查失败", server.description);
                    server.is_healthy = false;
                }
            }
            
            server.last_check = std::time::Instant::now();
        }
    }

    /// 检查单个服务器健康状态
    async fn check_server_health(server_addr: SocketAddr, timeout_duration: Duration) -> bool {
        let health_check = async {
            let socket = UdpSocket::bind("0.0.0.0:0").await?;
            
            // 查询一个简单的域名进行健康检查
            let mut query = Message::new();
            query.set_id(rand::random());
            query.set_recursion_desired(true);
            
            let name = trust_dns_proto::rr::Name::from_ascii("example.com")?;
            let query_item = trust_dns_proto::op::Query::query(name, RecordType::A);
            query.add_query(query_item);
            
            let query_bytes = query.to_bytes()?;
            socket.send_to(&query_bytes, server_addr).await?;
            
            let mut buf = [0; 512];
            let (_, _) = socket.recv_from(&mut buf).await?;
            
            Ok::<(), anyhow::Error>(())
        };

        timeout(timeout_duration, health_check).await.is_ok()
    }
}
