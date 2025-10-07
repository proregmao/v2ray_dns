//! 智能DNS服务器
//!
//! DNS服务器的核心实现，集成所有组件提供完整的DNS分流服务

use std::net::SocketAddr;
use tokio::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, Context};
use tracing::{info, warn, error, debug};
use trust_dns_proto::op::ResponseCode;

// 添加hickory-proto用于标准DNS处理
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode as HickoryResponseCode};
use hickory_proto::rr::{Name, RecordType, RData, Record};
use hickory_proto::serialize::binary::{BinEncodable, BinDecodable};
use hickory_client::client::{AsyncClient, ClientHandle};
use hickory_client::udp::UdpClientConnection;
use std::str::FromStr;

use crate::cache::{DnsCache, DomainClassificationCache};
use crate::classifier::{DomainClassifier, DomainCategory};
use crate::dns::handler::{DnsRequestHandler, RoutingStats};
use crate::upstream::UpstreamDnsManager;
use crate::validator::ExpectedIpValidator;
use crate::stats::StatsManager;
use crate::config::SmartDnsConfig;

/// 智能DNS服务器配置
#[derive(Debug, Clone)]
pub struct SmartDnsServerConfig {
    /// 监听端口
    pub port: u16,
    /// 监听地址
    pub bind_address: String,
    /// 工作线程数
    pub worker_threads: usize,
    /// 请求超时时间
    pub request_timeout: Duration,
}

impl Default for SmartDnsServerConfig {
    fn default() -> Self {
        Self {
            port: 53,
            bind_address: "0.0.0.0".to_string(),
            worker_threads: 4,
            request_timeout: Duration::from_secs(5),
        }
    }
}

/// 智能DNS服务器
pub struct SmartDnsServer {
    /// 服务器配置
    config: SmartDnsServerConfig,
    /// 完整配置
    full_config: SmartDnsConfig,
    /// DNS请求处理器
    request_handler: Arc<DnsRequestHandler>,
    /// 统计管理器
    stats_manager: Arc<tokio::sync::RwLock<StatsManager>>,
}

impl SmartDnsServer {
    /// 获取服务器端口
    pub fn get_port(&self) -> u16 {
        self.config.port
    }

    /// 创建新的智能DNS服务器
    pub async fn new(port: u16) -> Result<Self> {
        info!("创建智能DNS服务器，端口: {}", port);

        let config = SmartDnsServerConfig {
            port,
            ..Default::default()
        };

        // 使用默认配置
        let full_config = SmartDnsConfig::default();

        // 创建各个组件
        let domain_classifier = Arc::new(tokio::sync::Mutex::new(
            DomainClassifier::new().context("创建域名分类器失败")?
        ));

        let classification_cache = Arc::new(DomainClassificationCache::new(5000));
        let dns_cache = Arc::new(DnsCache::new());
        let upstream_manager = Arc::new(UpstreamDnsManager::new());
        let ip_validator = Arc::new(tokio::sync::Mutex::new(
            ExpectedIpValidator::new().context("创建IP验证器失败")?
        ));
        let stats = Arc::new(tokio::sync::Mutex::new(RoutingStats::new()));

        // 创建统计管理器
        let stats_manager = Arc::new(tokio::sync::RwLock::new(StatsManager::new()));

        // 创建请求处理器
        let request_handler = Arc::new(DnsRequestHandler::new(
            domain_classifier,
            classification_cache,
            dns_cache,
            upstream_manager,
            ip_validator,
            stats,
        ));

        Ok(Self {
            config,
            full_config,
            request_handler,
            stats_manager,
        })
    }

    /// 创建新的智能DNS服务器（使用外部统计管理器和配置）
    pub async fn new_with_stats_and_config(
        port: u16,
        stats_manager: Arc<tokio::sync::RwLock<StatsManager>>,
        full_config: SmartDnsConfig,
        upstream_manager: Arc<UpstreamDnsManager>,
    ) -> Result<Self> {
        info!("创建智能DNS服务器，端口: {}，使用外部统计管理器和配置", port);

        let config = SmartDnsServerConfig {
            port,
            ..Default::default()
        };

        // 创建各个组件
        let domain_classifier = Arc::new(tokio::sync::Mutex::new(
            DomainClassifier::new().context("创建域名分类器失败")?
        ));

        let classification_cache = Arc::new(DomainClassificationCache::new(5000));
        let dns_cache = Arc::new(DnsCache::new());
        let ip_validator = Arc::new(tokio::sync::Mutex::new(
            ExpectedIpValidator::new().context("创建IP验证器失败")?
        ));
        let stats = Arc::new(tokio::sync::Mutex::new(RoutingStats::new()));

        // 创建请求处理器
        let request_handler = Arc::new(DnsRequestHandler::new(
            domain_classifier,
            classification_cache,
            dns_cache,
            upstream_manager,
            ip_validator,
            stats,
        ));

        Ok(Self {
            config,
            full_config,
            request_handler,
            stats_manager,
        })
    }

    /// 创建新的智能DNS服务器（使用外部统计管理器）- 保持向后兼容
    pub async fn new_with_stats(port: u16, stats_manager: Arc<tokio::sync::RwLock<StatsManager>>) -> Result<Self> {
        info!("创建智能DNS服务器，端口: {}，使用外部统计管理器", port);

        let config = SmartDnsServerConfig {
            port,
            ..Default::default()
        };

        // 使用默认配置
        let full_config = SmartDnsConfig::default();

        // 创建各个组件
        let domain_classifier = Arc::new(tokio::sync::Mutex::new(
            DomainClassifier::new().context("创建域名分类器失败")?
        ));

        let classification_cache = Arc::new(DomainClassificationCache::new(5000));
        let dns_cache = Arc::new(DnsCache::new());
        let upstream_manager = Arc::new(UpstreamDnsManager::new());

        // 从配置加载DNS服务器
        upstream_manager.load_servers_from_config(&full_config).await
            .context("从配置加载DNS服务器失败")?;

        let ip_validator = Arc::new(tokio::sync::Mutex::new(
            ExpectedIpValidator::new().context("创建IP验证器失败")?
        ));
        let stats = Arc::new(tokio::sync::Mutex::new(RoutingStats::new()));

        // 创建请求处理器
        let request_handler = Arc::new(DnsRequestHandler::new(
            domain_classifier,
            classification_cache,
            dns_cache,
            upstream_manager,
            ip_validator,
            stats,
        ));

        Ok(Self {
            config,
            full_config,
            request_handler,
            stats_manager,
        })
    }

    /// 启动DNS服务器
    pub async fn run(&mut self) -> Result<()> {
        info!("启动智能DNS服务器...");

        // 创建UDP套接字
        let socket_addr = format!("{}:{}", self.config.bind_address, self.config.port);
        let socket = UdpSocket::bind(&socket_addr).await
            .with_context(|| format!("绑定UDP套接字失败: {}", socket_addr))?;

        info!("✅ 智能DNS服务器启动成功！");
        info!("   监听地址: {}", socket_addr);
        info!("   工作线程: {}", self.config.worker_threads);
        info!("   请求超时: {:?}", self.config.request_timeout);

        // 创建请求处理器实例
        let handler = SmartDnsRequestHandler::new(self.request_handler.clone(), self.stats_manager.clone());

        // 简化的UDP服务器循环
        let mut buffer = [0u8; 512];
        loop {
            match socket.recv_from(&mut buffer).await {
                Ok((size, addr)) => {
                    debug!("收到来自 {} 的DNS请求，大小: {}", addr, size);

                    // 处理请求
                    match handler.handle_dns_request(&buffer[..size]).await {
                        Ok(response) => {
                            if let Err(e) = socket.send_to(&response, addr).await {
                                error!("发送DNS响应失败: {}", e);
                            } else {
                                debug!("DNS响应已发送到 {}", addr);
                            }
                        }
                        Err(e) => {
                            error!("处理DNS请求失败: {}", e);
                        }
                    }
                }
                Err(e) => {
                    error!("接收UDP数据失败: {}", e);
                }
            }
        }
    }

    /// 获取服务器配置
    pub fn config(&self) -> &SmartDnsServerConfig {
        &self.config
    }

    /// 获取服务器统计信息
    pub async fn get_stats(&self) -> Result<String> {
        // 这里可以返回服务器的统计信息
        Ok("DNS服务器运行正常".to_string())
    }
}

/// DNS请求处理器包装器
#[derive(Clone)]
pub struct SmartDnsRequestHandler {
    /// 内部请求处理器
    handler: Arc<DnsRequestHandler>,
    /// 统计管理器
    stats_manager: Arc<tokio::sync::RwLock<StatsManager>>,
}

impl SmartDnsRequestHandler {
    /// 创建新的请求处理器包装器
    pub fn new(handler: Arc<DnsRequestHandler>, stats_manager: Arc<tokio::sync::RwLock<StatsManager>>) -> Self {
        Self { handler, stats_manager }
    }
}

impl SmartDnsRequestHandler {
    /// 处理DNS请求
    pub async fn handle_dns_request(&self, request_data: &[u8]) -> Result<Vec<u8>> {
        let start_time = std::time::Instant::now();
        debug!("收到DNS请求数据，长度: {}", request_data.len());

        // 使用hickory-proto解析DNS请求
        let request_message = match Message::from_vec(request_data) {
            Ok(msg) => msg,
            Err(e) => {
                warn!("DNS请求解析失败: {}", e);
                // 创建格式错误响应
                let response = self.create_error_response_hickory(None, HickoryResponseCode::FormErr).await;
                self.record_query_stats(false, start_time.elapsed(), "PARSE_ERROR").await;
                return response;
            }
        };

        debug!("DNS请求 - ID: {}, OpCode: {:?}, Questions: {}",
               request_message.id(), request_message.op_code(), request_message.queries().len());

        // 检查是否是标准查询
        if request_message.op_code() != OpCode::Query {
            warn!("收到非标准查询请求，OpCode: {:?}", request_message.op_code());
            let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::NotImp).await;
            self.record_query_stats(false, start_time.elapsed(), "NON_QUERY").await;
            return response;
        }

        // 检查是否有查询问题
        if request_message.queries().is_empty() {
            warn!("DNS请求没有问题部分");
            let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::FormErr).await;
            self.record_query_stats(false, start_time.elapsed(), "NO_QUESTIONS").await;
            return response;
        }

        // 处理第一个查询
        let query = &request_message.queries()[0];
        let domain_name = query.name().to_string();
        let query_type = query.query_type();

        debug!("解析到域名: {}, 查询类型: {:?}", domain_name, query_type);

        // 处理不同类型的查询
        match query_type {
            RecordType::A => {
                // 执行A记录查询并创建响应
                match self.create_standard_response(&request_message, &domain_name).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "A").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建DNS响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "A").await;
                        response
                    }
                }
            }
            RecordType::AAAA => {
                // 对于IPv6查询，返回空响应（表示没有IPv6记录）
                debug!("处理IPv6查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "AAAA").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "AAAA").await;
                        response
                    }
                }
            }
            RecordType::HTTPS => {
                // 对HTTPS查询返回空响应（符合RFC 9460）
                debug!("处理HTTPS查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "HTTPS").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "HTTPS").await;
                        response
                    }
                }
            }
            RecordType::SVCB => {
                // 对SVCB查询返回空响应
                debug!("处理SVCB查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "SVCB").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "SVCB").await;
                        response
                    }
                }
            }
            RecordType::CAA => {
                // 对CAA查询返回空响应
                debug!("处理CAA查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "CAA").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "CAA").await;
                        response
                    }
                }
            }
            RecordType::TXT => {
                // 对TXT查询返回空响应
                debug!("处理TXT查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "TXT").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "TXT").await;
                        response
                    }
                }
            }
            RecordType::MX => {
                // 对MX查询返回空响应
                debug!("处理MX查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "MX").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "MX").await;
                        response
                    }
                }
            }
            RecordType::NS => {
                // 对NS查询返回空响应
                debug!("处理NS查询: {}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), "NS").await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), "NS").await;
                        response
                    }
                }
            }
            _ => {
                // 对其他查询类型返回空响应而不是错误
                debug!("处理其他查询类型: {:?}", domain_name);
                match self.create_empty_response(&request_message).await {
                    Ok(response) => {
                        self.record_query_stats(true, start_time.elapsed(), &format!("{:?}", query_type)).await;
                        Ok(response)
                    }
                    Err(e) => {
                        warn!("创建空响应失败: {}", e);
                        let response = self.create_error_response_hickory(Some(&request_message), HickoryResponseCode::ServFail).await;
                        self.record_query_stats(false, start_time.elapsed(), &format!("{:?}", query_type)).await;
                        response
                    }
                }
            }
        }
    }

    /// 记录查询统计数据
    async fn record_query_stats(&self, success: bool, response_time: Duration, query_type: &str) {
        let mut stats = self.stats_manager.write().await;
        stats.record_dns_query(success, response_time, query_type);
        debug!("记录DNS查询统计: success={}, response_time={:?}, query_type={}",
               success, response_time, query_type);
    }

    /// 使用hickory-proto创建标准DNS响应
    async fn create_standard_response(&self, request: &Message, domain: &str) -> Result<Vec<u8>> {
        debug!("为域名 {} 创建标准DNS响应", domain);

        // 执行实际的DNS查询
        let ips = self.resolve_domain(domain).await?;

        if ips.is_empty() {
            return Err(anyhow::anyhow!("域名 {} 解析失败，没有找到IP地址", domain));
        }

        // 创建响应消息
        let mut response = Message::new();
        response.set_id(request.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(request.op_code());
        response.set_authoritative(false);
        response.set_truncated(false);
        response.set_recursion_desired(request.recursion_desired());
        response.set_recursion_available(true);
        response.set_response_code(HickoryResponseCode::NoError);

        // 复制查询部分
        for query in request.queries() {
            response.add_query(query.clone());
        }

        // 添加答案记录
        let name = Name::from_str(domain).context("解析域名失败")?;
        for ip in ips {
            if let std::net::IpAddr::V4(ipv4) = ip {
                let rdata = RData::A(ipv4.into());
                let record = Record::from_rdata(name.clone(), 300, rdata); // TTL = 300秒
                response.add_answer(record);
            }
        }

        debug!("DNS响应创建完成，包含 {} 个答案记录", response.answers().len());

        // 序列化响应
        let response_bytes = response.to_vec().context("序列化DNS响应失败")?;
        debug!("DNS响应序列化完成，长度: {}", response_bytes.len());

        Ok(response_bytes)
    }

    /// 创建空响应（用于AAAA查询等）
    async fn create_empty_response(&self, request: &Message) -> Result<Vec<u8>> {
        debug!("创建空DNS响应");

        // 创建响应消息
        let mut response = Message::new();
        response.set_id(request.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(request.op_code());
        response.set_authoritative(false);
        response.set_recursion_desired(request.recursion_desired());
        response.set_recursion_available(true);
        response.set_response_code(HickoryResponseCode::NoError);

        // 复制查询部分
        for query in request.queries() {
            response.add_query(query.clone());
        }

        // 不添加任何答案记录，表示没有找到记录

        // 序列化响应
        let response_bytes = response.to_vec().context("序列化空响应失败")?;
        debug!("空响应序列化完成，长度: {}", response_bytes.len());
        Ok(response_bytes)
    }

    /// 使用hickory-proto创建错误响应
    async fn create_error_response_hickory(&self, request: Option<&Message>, error_code: HickoryResponseCode) -> Result<Vec<u8>> {
        let mut response = Message::new();

        if let Some(req) = request {
            response.set_id(req.id());
            response.set_recursion_desired(req.recursion_desired());
            // 复制查询部分
            for query in req.queries() {
                response.add_query(query.clone());
            }
        } else {
            response.set_id(0);
        }

        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(false);
        response.set_truncated(false);
        response.set_recursion_available(true);
        response.set_response_code(error_code);

        debug!("创建错误响应，错误代码: {:?}", error_code);

        let response_bytes = response.to_vec().context("序列化错误响应失败")?;
        Ok(response_bytes)
    }

    /// 解析域名获取IP地址（智能分流）
    async fn resolve_domain(&self, domain: &str) -> Result<Vec<std::net::IpAddr>> {
        debug!("开始智能分流解析域名: {}", domain);

        // 1. 对域名进行分类
        let classification = self.classify_domain(domain).await?;
        debug!("域名 {} 分类结果: {:?}", domain, classification);

        // 2. 根据分类选择合适的上游DNS服务器
        let upstream_servers = self.select_upstream_servers(&classification);
        debug!("为域名 {} 选择的上游DNS服务器: {:?}", domain, upstream_servers);

        // 3. 向选定的DNS服务器查询
        for server in upstream_servers {
            match self.query_upstream_dns(domain, &server).await {
                Ok(ips) if !ips.is_empty() => {
                    debug!("域名 {} 通过 {} 解析完成，找到 {} 个IP地址", domain, server, ips.len());
                    return Ok(ips);
                }
                Ok(_) => {
                    debug!("上游DNS服务器 {} 返回空结果", server);
                    continue;
                }
                Err(e) => {
                    debug!("上游DNS服务器 {} 查询失败: {}", server, e);
                    continue;
                }
            }
        }

        Err(anyhow::anyhow!("所有选定的上游DNS服务器都无法解析域名 {}", domain))
    }

    /// 对域名进行分类
    async fn classify_domain(&self, domain: &str) -> Result<DomainCategory> {
        use crate::classifier::DomainCategory;

        // 简单的域名分类逻辑
        let domain_lower = domain.to_lowercase();

        // 国内域名列表
        let china_domains = vec![
            "baidu.com", "qq.com", "taobao.com", "tmall.com", "jd.com",
            "weibo.com", "sina.com", "163.com", "126.com", "sohu.com",
            "youku.com", "iqiyi.com", "bilibili.com", "zhihu.com",
            "douban.com", "csdn.net", "cnblogs.com", "oschina.net"
        ];

        // 国内域名后缀
        let china_suffixes = vec![".cn", ".com.cn", ".net.cn", ".org.cn"];

        // 检查是否为国内域名
        for china_domain in &china_domains {
            if domain_lower.contains(china_domain) {
                debug!("域名 {} 匹配国内域名: {}", domain, china_domain);
                return Ok(DomainCategory::Direct);
            }
        }

        for suffix in &china_suffixes {
            if domain_lower.ends_with(suffix) {
                debug!("域名 {} 匹配国内后缀: {}", domain, suffix);
                return Ok(DomainCategory::Direct);
            }
        }

        // 默认为国外域名
        debug!("域名 {} 分类为国外域名", domain);
        Ok(DomainCategory::Proxy)
    }

    /// 根据域名分类选择上游DNS服务器
    fn select_upstream_servers(&self, category: &DomainCategory) -> Vec<String> {
        use crate::classifier::DomainCategory;

        match category {
            DomainCategory::Direct => {
                // 国内域名使用直连DNS服务器
                self.full_config.upstream.direct_dns.clone()
            }
            DomainCategory::Proxy => {
                // 国外域名使用远程DNS服务器
                self.full_config.upstream.remote_dns.clone()
            }
            DomainCategory::Block => {
                // 被阻止的域名不解析
                vec![]
            }
            DomainCategory::Default => {
                // 默认使用远程DNS服务器
                self.full_config.upstream.remote_dns.clone()
            }
        }
    }

    /// 向指定的上游DNS服务器查询域名
    async fn query_upstream_dns(&self, domain: &str, server: &str) -> Result<Vec<std::net::IpAddr>> {
        use std::net::UdpSocket;
        use std::time::Duration;

        debug!("向上游DNS服务器 {} 查询域名 {}", server, domain);

        // 创建DNS查询包
        let query_packet = self.create_dns_query_packet(domain)?;

        // 创建UDP socket
        let socket = UdpSocket::bind("0.0.0.0:0").context("创建UDP socket失败")?;
        socket.set_read_timeout(Some(Duration::from_secs(3))).context("设置读取超时失败")?;
        socket.set_write_timeout(Some(Duration::from_secs(3))).context("设置写入超时失败")?;

        // 发送查询
        socket.send_to(&query_packet, server).context("发送DNS查询失败")?;

        // 接收响应
        let mut buffer = [0u8; 512];
        let (size, _) = socket.recv_from(&mut buffer).context("接收DNS响应失败")?;

        // 解析响应
        self.parse_dns_response(&buffer[..size])
    }

    /// 创建DNS查询包
    fn create_dns_query_packet(&self, domain: &str) -> Result<Vec<u8>> {
        let mut packet = Vec::new();

        // 生成随机Transaction ID
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        domain.hash(&mut hasher);
        let tx_id = (hasher.finish() as u16).to_be_bytes();

        // DNS头部 (12字节)
        packet.extend_from_slice(&[
            tx_id[0], tx_id[1], // Transaction ID (随机)
            0x01, 0x00, // Flags: standard query
            0x00, 0x01, // Questions: 1
            0x00, 0x00, // Answer RRs: 0
            0x00, 0x00, // Authority RRs: 0
            0x00, 0x00, // Additional RRs: 0
        ]);

        // 清理域名（去除尾随点）
        let clean_domain = domain.trim_end_matches('.');

        // 编码域名
        for part in clean_domain.split('.') {
            if !part.is_empty() {
                packet.push(part.len() as u8);
                packet.extend_from_slice(part.as_bytes());
            }
        }
        packet.push(0); // 域名结束标记

        // 查询类型和类别
        packet.extend_from_slice(&[
            0x00, 0x01, // Type: A record
            0x00, 0x01, // Class: IN
        ]);

        Ok(packet)
    }

    /// 解析DNS响应包
    fn parse_dns_response(&self, data: &[u8]) -> Result<Vec<std::net::IpAddr>> {
        if data.len() < 12 {
            return Err(anyhow::anyhow!("DNS响应包太短"));
        }

        // 检查响应码
        let flags = u16::from_be_bytes([data[2], data[3]]);
        let rcode = flags & 0x0F;
        if rcode != 0 {
            return Err(anyhow::anyhow!("DNS查询失败，响应码: {}", rcode));
        }

        let answer_count = u16::from_be_bytes([data[6], data[7]]);
        if answer_count == 0 {
            return Ok(Vec::new());
        }

        let mut ips = Vec::new();
        let mut offset = 12;

        // 跳过问题部分
        while offset < data.len() && data[offset] != 0 {
            let len = data[offset] as usize;
            offset += len + 1;
        }
        offset += 5; // 跳过结束标记和类型/类别

        // 解析答案部分
        for _ in 0..answer_count {
            if offset + 12 > data.len() {
                break;
            }

            // 跳过名称字段
            if data[offset] & 0xC0 == 0xC0 {
                offset += 2; // 压缩指针
            } else {
                while offset < data.len() && data[offset] != 0 {
                    let len = data[offset] as usize;
                    offset += len + 1;
                }
                offset += 1;
            }

            if offset + 10 > data.len() {
                break;
            }

            let record_type = u16::from_be_bytes([data[offset], data[offset + 1]]);
            let data_len = u16::from_be_bytes([data[offset + 8], data[offset + 9]]);
            offset += 10;

            if record_type == 1 && data_len == 4 && offset + 4 <= data.len() {
                // A记录
                let ip = std::net::Ipv4Addr::new(
                    data[offset],
                    data[offset + 1],
                    data[offset + 2],
                    data[offset + 3]
                );
                ips.push(std::net::IpAddr::V4(ip));
            }

            offset += data_len as usize;
        }

        Ok(ips)
    }

    /// 解析域名（简化版本）
    fn parse_domain_name(&self, data: &[u8], mut offset: usize) -> Result<(String, usize)> {
        let mut domain = String::new();
        let start_offset = offset;

        loop {
            if offset >= data.len() {
                return Err(anyhow::anyhow!("域名解析超出数据边界"));
            }

            let len = data[offset] as usize;
            offset += 1;

            if len == 0 {
                break; // 域名结束
            }

            if len > 63 {
                return Err(anyhow::anyhow!("域名标签长度无效: {}", len));
            }

            if offset + len > data.len() {
                return Err(anyhow::anyhow!("域名标签超出数据边界"));
            }

            if !domain.is_empty() {
                domain.push('.');
            }

            let label = String::from_utf8_lossy(&data[offset..offset + len]);
            domain.push_str(&label);
            offset += len;
        }

        Ok((domain, offset - start_offset))
    }

    /// 创建真实的DNS响应
    async fn create_simple_response(&self, transaction_id: u16, domain: &str) -> Result<Vec<u8>> {
        debug!("为域名 {} 创建DNS响应", domain);

        // 执行真实的DNS查询
        match self.perform_real_dns_query(domain).await {
            Ok(real_ips) if !real_ips.is_empty() => {
                debug!("域名 {} 解析到IP: {:?}", domain, real_ips);
                self.create_dns_response_with_ips(transaction_id, domain, &real_ips)
            }
            Ok(_) => {
                warn!("域名 {} 解析失败，返回空结果", domain);
                self.create_error_response_simple(transaction_id, 3) // NXDOMAIN
            }
            Err(e) => {
                warn!("域名 {} DNS查询出错: {}, 使用备用DNS", domain, e);
                // 如果主DNS失败，尝试备用DNS
                match self.perform_fallback_dns_query(domain).await {
                    Ok(ips) if !ips.is_empty() => {
                        debug!("域名 {} 通过备用DNS解析到IP: {:?}", domain, ips);
                        self.create_dns_response_with_ips(transaction_id, domain, &ips)
                    }
                    _ => {
                        error!("域名 {} 所有DNS查询都失败", domain);
                        self.create_error_response_simple(transaction_id, 2) // SERVFAIL
                    }
                }
            }
        }
    }

    /// 执行真实的DNS查询
    async fn perform_real_dns_query(&self, domain: &str) -> Result<Vec<std::net::IpAddr>> {
        use hickory_client::client::{AsyncClient, ClientHandle};
        use hickory_client::udp::UdpClientStream;
        use hickory_proto::rr::{Name, RecordType};
        use std::str::FromStr;

        debug!("开始真实DNS查询: {}", domain);

        // 使用配置中的第一个远程DNS服务器
        let dns_server = self.full_config.upstream.remote_dns.first()
            .unwrap_or(&"1.1.1.1:53".to_string())
            .clone();

        let address = dns_server.parse()?;
        let conn = UdpClientStream::<tokio::net::UdpSocket>::new(address);
        let client = AsyncClient::connect(conn);
        let (mut client, bg) = client.await?;

        // 启动后台任务
        tokio::spawn(bg);

        // 创建查询
        let name = Name::from_str(domain)?;
        let query = client.query(name.clone(), hickory_proto::rr::DNSClass::IN, RecordType::A);

        // 执行查询，设置超时
        let response = tokio::time::timeout(std::time::Duration::from_secs(5), query).await??;

        // 解析响应
        let mut ips = Vec::new();
        for record in response.answers() {
            if let Some(rdata) = record.data() {
                if let hickory_proto::rr::RData::A(ipv4) = rdata {
                    ips.push(std::net::IpAddr::V4(ipv4.0));
                }
            }
        }

        debug!("DNS查询完成，域名 {} 解析到 {} 个IP", domain, ips.len());
        Ok(ips)
    }

    /// 备用DNS查询
    async fn perform_fallback_dns_query(&self, domain: &str) -> Result<Vec<std::net::IpAddr>> {
        use hickory_client::client::{AsyncClient, ClientHandle};
        use hickory_client::udp::UdpClientStream;
        use hickory_proto::rr::{Name, RecordType};
        use std::str::FromStr;

        debug!("开始备用DNS查询: {}", domain);

        // 使用配置中的第一个直连DNS服务器作为备用
        let dns_server = self.full_config.upstream.direct_dns.first()
            .unwrap_or(&"223.5.5.5:53".to_string())
            .clone();

        let address = dns_server.parse()?;
        let conn = UdpClientStream::<tokio::net::UdpSocket>::new(address);
        let client = AsyncClient::connect(conn);
        let (mut client, bg) = client.await?;

        // 启动后台任务
        tokio::spawn(bg);

        // 创建查询
        let name = Name::from_str(domain)?;
        let query = client.query(name.clone(), hickory_proto::rr::DNSClass::IN, RecordType::A);

        // 执行查询，设置超时
        let response = tokio::time::timeout(std::time::Duration::from_secs(3), query).await??;

        // 解析响应
        let mut ips = Vec::new();
        for record in response.answers() {
            if let Some(rdata) = record.data() {
                if let hickory_proto::rr::RData::A(ipv4) = rdata {
                    ips.push(std::net::IpAddr::V4(ipv4.0));
                }
            }
        }

        debug!("备用DNS查询完成，域名 {} 解析到 {} 个IP", domain, ips.len());
        Ok(ips)
    }

    /// 创建包含真实IP的DNS响应
    fn create_dns_response_with_ips(&self, transaction_id: u16, domain: &str, ips: &[std::net::IpAddr]) -> Result<Vec<u8>> {
        let mut response = Vec::new();

        // DNS头部
        response.extend_from_slice(&transaction_id.to_be_bytes()); // Transaction ID
        response.extend_from_slice(&[0x81, 0x80]); // Flags: response, recursion desired/available
        response.extend_from_slice(&[0x00, 0x01]); // Questions: 1
        response.extend_from_slice(&(ips.len() as u16).to_be_bytes()); // Answer RRs
        response.extend_from_slice(&[0x00, 0x00]); // Authority RRs: 0
        response.extend_from_slice(&[0x00, 0x00]); // Additional RRs: 0

        // 问题部分（回显原始问题）
        self.encode_domain_name(&mut response, domain);
        response.extend_from_slice(&[0x00, 0x01]); // Type: A
        response.extend_from_slice(&[0x00, 0x01]); // Class: IN

        // 答案部分 - 为每个IP创建一个A记录
        for ip in ips {
            if let std::net::IpAddr::V4(ipv4) = ip {
                self.encode_domain_name(&mut response, domain);
                response.extend_from_slice(&[0x00, 0x01]); // Type: A
                response.extend_from_slice(&[0x00, 0x01]); // Class: IN
                response.extend_from_slice(&[0x00, 0x00, 0x01, 0x2c]); // TTL: 300 seconds
                response.extend_from_slice(&[0x00, 0x04]); // Data length: 4
                response.extend_from_slice(&ipv4.octets()); // IP地址
            }
        }

        debug!("DNS响应创建完成，长度: {}, 包含 {} 个IP", response.len(), ips.len());
        Ok(response)
    }

    /// 创建简单的错误响应
    fn create_error_response_simple(&self, transaction_id: u16, rcode: u8) -> Result<Vec<u8>> {
        let mut response = Vec::new();

        // DNS头部
        response.extend_from_slice(&transaction_id.to_be_bytes()); // Transaction ID
        response.extend_from_slice(&[0x81, 0x80 | rcode]); // Flags with error code
        response.extend_from_slice(&[0x00, 0x00]); // Questions: 0
        response.extend_from_slice(&[0x00, 0x00]); // Answer RRs: 0
        response.extend_from_slice(&[0x00, 0x00]); // Authority RRs: 0
        response.extend_from_slice(&[0x00, 0x00]); // Additional RRs: 0

        Ok(response)
    }

    /// 编码域名
    fn encode_domain_name(&self, buffer: &mut Vec<u8>, domain: &str) {
        for part in domain.split('.') {
            if part.is_empty() {
                continue;
            }
            buffer.push(part.len() as u8);
            buffer.extend_from_slice(part.as_bytes());
        }
        buffer.push(0); // 域名结束标记
    }

    /// 创建错误响应
    fn create_error_response(&self, request_data: &[u8], rcode: u8) -> Result<Vec<u8>> {
        if request_data.len() < 12 {
            // 如果请求太短，创建最小错误响应
            let response = vec![
                0x00, 0x00, // Transaction ID: 0
                0x81, 0x80 | rcode, // Flags with error code
                0x00, 0x00, // Questions: 0
                0x00, 0x00, // Answer RRs: 0
                0x00, 0x00, // Authority RRs: 0
                0x00, 0x00, // Additional RRs: 0
            ];
            return Ok(response);
        }

        let mut response = Vec::new();

        // 复制Transaction ID
        response.extend_from_slice(&request_data[0..2]);

        // 设置响应标志和错误码
        response.extend_from_slice(&[0x81, 0x80 | rcode]);

        // 复制问题计数
        response.extend_from_slice(&request_data[4..6]);

        // 清零答案、权威和附加记录计数
        response.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

        Ok(response)
    }
}
