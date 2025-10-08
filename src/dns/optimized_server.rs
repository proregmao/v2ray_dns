//! 优化的DNS服务器实现
//! 
//! 支持并发处理、连接池、批量查询等性能优化

use std::net::{SocketAddr, IpAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::{Semaphore, RwLock};
use tokio::time::timeout;
use trust_dns_proto::op::{Message, ResponseCode};
use trust_dns_proto::rr::RecordType;
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use tracing::{info, warn, error, debug, instrument};
use anyhow::{Result, Context};

use crate::classifier::domain_classifier::{DomainClassifier, DomainCategory};
use crate::cache::safe_cache::SafeDnsCache;
use crate::upstream::pool::UpstreamPool;
use crate::stats::metrics::StatsManager;

/// 优化的DNS服务器配置
#[derive(Debug, Clone)]
pub struct OptimizedServerConfig {
    /// 监听地址
    pub listen_addr: String,
    /// 工作线程数
    pub worker_threads: usize,
    /// 最大并发查询数
    pub max_concurrent_queries: usize,
    /// 查询超时时间
    pub query_timeout: Duration,
    /// 缓存配置
    pub cache_size: usize,
    pub cache_ttl: Duration,
    /// 上游DNS超时
    pub upstream_timeout: Duration,
    /// 重试次数
    pub retry_count: usize,
}

impl Default for OptimizedServerConfig {
    fn default() -> Self {
        Self {
            listen_addr: "127.0.0.1:9053".to_string(),
            worker_threads: num_cpus::get(),
            max_concurrent_queries: 1000,
            query_timeout: Duration::from_secs(10),
            cache_size: 10000,
            cache_ttl: Duration::from_secs(300),
            upstream_timeout: Duration::from_secs(5),
            retry_count: 2,
        }
    }
}

/// 优化的DNS服务器
pub struct OptimizedDnsServer {
    /// 配置
    config: OptimizedServerConfig,
    /// 域名分类器
    classifier: Arc<DomainClassifier>,
    /// DNS缓存
    cache: Arc<SafeDnsCache>,
    /// 上游DNS连接池
    upstream_pool: Arc<UpstreamPool>,
    /// 统计管理器
    stats: Arc<RwLock<StatsManager>>,
    /// 并发控制信号量
    semaphore: Arc<Semaphore>,
    /// UDP套接字
    socket: Option<Arc<UdpSocket>>,
}

impl OptimizedDnsServer {
    /// 创建新的优化DNS服务器
    pub async fn new(config: OptimizedServerConfig) -> Result<Self> {
        info!("🚀 初始化优化DNS服务器...");
        info!("📊 配置: 工作线程={}, 最大并发={}, 缓存大小={}", 
              config.worker_threads, config.max_concurrent_queries, config.cache_size);

        // 初始化域名分类器
        let mut classifier = DomainClassifier::new()?;
        classifier.load_default_rules()?;
        let classifier = Arc::new(classifier);

        // 初始化缓存
        let cache = Arc::new(SafeDnsCache::new(config.cache_size, config.cache_ttl));

        // 初始化上游DNS连接池
        let upstream_pool = Arc::new(UpstreamPool::new(
            config.upstream_timeout,
            config.retry_count,
        ).await?);

        // 初始化统计管理器
        let stats = Arc::new(RwLock::new(StatsManager::new()));

        // 创建并发控制信号量
        let semaphore = Arc::new(Semaphore::new(config.max_concurrent_queries));

        Ok(Self {
            config,
            classifier,
            cache,
            upstream_pool,
            stats,
            semaphore,
            socket: None,
        })
    }

    /// 启动DNS服务器
    pub async fn start(&mut self) -> Result<()> {
        info!("🎯 启动优化DNS服务器在: {}", self.config.listen_addr);

        // 绑定UDP套接字
        let socket = UdpSocket::bind(&self.config.listen_addr).await
            .context(format!("绑定地址失败: {}", self.config.listen_addr))?;
        
        let socket = Arc::new(socket);
        self.socket = Some(socket.clone());

        info!("✅ DNS服务器启动成功");
        info!("📋 测试命令:");
        info!("   dig @{} baidu.com", self.config.listen_addr.replace(":9053", " -p 9053"));
        info!("   dig @{} google.com", self.config.listen_addr.replace(":9053", " -p 9053"));

        // 启动请求处理循环
        self.handle_requests_concurrent(socket).await
    }

    /// 并发处理DNS请求
    #[instrument(skip(self, socket))]
    async fn handle_requests_concurrent(&self, socket: Arc<UdpSocket>) -> Result<()> {
        let mut buf = [0; 512];

        loop {
            match socket.recv_from(&mut buf).await {
                Ok((len, src)) => {
                    // 获取并发许可
                    let permit = self.semaphore.clone().acquire_owned().await?;
                    
                    // 克隆必要的引用
                    let socket = socket.clone();
                    let classifier = self.classifier.clone();
                    let cache = self.cache.clone();
                    let upstream_pool = self.upstream_pool.clone();
                    let stats = self.stats.clone();
                    let config = self.config.clone();
                    
                    // 复制请求数据
                    let request_data = buf[..len].to_vec();

                    // 在新任务中处理请求
                    tokio::spawn(async move {
                        let _permit = permit; // 确保许可在任务结束时释放
                        
                        let start_time = Instant::now();
                        let result = Self::handle_single_request(
                            socket,
                            src,
                            request_data,
                            classifier,
                            cache,
                            upstream_pool,
                            config,
                        ).await;

                        // 更新统计信息
                        let response_time = start_time.elapsed();
                        let mut stats_guard = stats.write().await;
                        match result {
                            Ok(_) => stats_guard.record_successful_query(response_time),
                            Err(e) => {
                                error!("❌ 处理请求失败: {}", e);
                                stats_guard.record_failed_query(response_time);
                            }
                        }
                    });
                }
                Err(e) => {
                    error!("❌ 接收数据失败: {}", e);
                }
            }
        }
    }

    /// 处理单个DNS请求
    #[instrument(skip(socket, request_data, classifier, cache, upstream_pool))]
    async fn handle_single_request(
        socket: Arc<UdpSocket>,
        src: SocketAddr,
        request_data: Vec<u8>,
        classifier: Arc<DomainClassifier>,
        cache: Arc<SafeDnsCache>,
        upstream_pool: Arc<UpstreamPool>,
        config: OptimizedServerConfig,
    ) -> Result<()> {
        debug!("📨 处理来自 {} 的DNS查询 ({} bytes)", src, request_data.len());

        // 解析DNS查询
        let query = Message::from_bytes(&request_data)
            .context("解析DNS查询失败")?;

        for query_item in query.queries() {
            let domain = query_item.name().to_string();
            let query_type = query_item.query_type();
            
            debug!("🔍 查询域名: {}, 类型: {:?}", domain, query_type);

            // 首先检查缓存
            if let Some(cached_record) = cache.get(&domain) {
                debug!("✅ 缓存命中: {}", domain);
                let response = Self::create_dns_response(&query, cached_record.ips)?;
                let response_bytes = response.to_bytes()?;
                socket.send_to(&response_bytes, src).await?;
                return Ok(());
            }

            // 缓存未命中，查询上游DNS
            debug!("❌ 缓存未命中，查询上游DNS: {}", domain);
            
            // 域名分类
            let category = classifier.classify_domain(&domain)?;
            
            // 使用连接池查询上游DNS
            let query_future = upstream_pool.query_domain(&domain, query_type, category);
            
            match timeout(config.query_timeout, query_future).await {
                Ok(Ok(ips)) => {
                    debug!("✅ 上游DNS查询成功: {} -> {:?}", domain, ips);
                    
                    // 缓存结果
                    cache.insert(domain.clone(), ips.clone(), Some(config.cache_ttl))?;
                    
                    // 创建并发送响应
                    let response = Self::create_dns_response(&query, ips)?;
                    let response_bytes = response.to_bytes()?;
                    socket.send_to(&response_bytes, src).await?;
                }
                Ok(Err(e)) => {
                    warn!("❌ 上游DNS查询失败: {}", e);
                    let error_response = Self::create_error_response(&query, ResponseCode::ServFail);
                    let response_bytes = error_response.to_bytes()?;
                    socket.send_to(&response_bytes, src).await?;
                }
                Err(_) => {
                    warn!("⏰ 上游DNS查询超时: {}", domain);
                    let error_response = Self::create_error_response(&query, ResponseCode::ServFail);
                    let response_bytes = error_response.to_bytes()?;
                    socket.send_to(&response_bytes, src).await?;
                }
            }
        }

        Ok(())
    }

    /// 创建DNS响应
    fn create_dns_response(query: &Message, ips: Vec<IpAddr>) -> Result<Message> {
        // 实现DNS响应创建逻辑
        // 这里简化实现，实际需要完整的DNS响应构建
        let mut response = query.clone();
        response.set_message_type(trust_dns_proto::op::MessageType::Response);
        response.set_response_code(ResponseCode::NoError);
        
        // 添加答案记录
        // 注意：这里需要完整实现DNS记录添加逻辑
        
        Ok(response)
    }

    /// 创建错误响应
    fn create_error_response(query: &Message, error_code: ResponseCode) -> Message {
        let mut response = query.clone();
        response.set_message_type(trust_dns_proto::op::MessageType::Response);
        response.set_response_code(error_code);
        response
    }

    /// 获取服务器统计信息
    pub async fn get_stats(&self) -> Result<String> {
        let stats = self.stats.read().await;
        let cache_stats = self.cache.get_stats();
        
        Ok(format!(
            "📊 DNS服务器统计:\n\
             总查询数: {}\n\
             成功查询: {}\n\
             失败查询: {}\n\
             缓存命中率: {:.2}%\n\
             当前缓存大小: {}\n\
             平均响应时间: {:.2}ms",
            stats.get_total_queries(),
            stats.get_successful_queries(),
            stats.get_failed_queries(),
            cache_stats.hits as f64 / (cache_stats.hits + cache_stats.misses) as f64 * 100.0,
            cache_stats.current_size,
            stats.get_avg_response_time_ms()
        ))
    }
}
