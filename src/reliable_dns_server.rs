//! 可靠的DNS服务器实现
//! 完全基于examples/real_dns_server.rs的工作代码

use std::net::{SocketAddr, IpAddr};
use tokio::net::UdpSocket;
use trust_dns_proto::op::{Message, OpCode, ResponseCode, MessageType};
use trust_dns_proto::rr::{RecordType, RData, Record};
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use rand::Rng;
use tracing::{info, warn, error, debug};
use anyhow::{Result, Context};
use std::time::{Duration, Instant};
use tokio::time::timeout;

use smart_dns_server::classifier::domain_classifier::{DomainClassifier, DomainCategory};
use smart_dns_server::system::port_manager::PortManager;
use smart_dns_server::config::SmartDnsConfig;

/// 可靠的DNS服务器
pub struct ReliableDnsServer {
    classifier: DomainClassifier,
    config: SmartDnsConfig,
    port: u16,
    socket: Option<UdpSocket>,
}

impl ReliableDnsServer {
    /// 创建新的可靠DNS服务器
    pub async fn new(config: SmartDnsConfig) -> Result<Self> {
        info!("🚀 启动可靠DNS分流服务器...");

        // 初始化域名分类器
        info!("📚 初始化域名分类器...");
        let mut classifier = DomainClassifier::new()?;
        classifier.load_default_rules()?;
        info!("✅ 域名分类器初始化完成，加载了 {} 条规则", classifier.get_rules_count());

        // 使用端口管理器自动选择可用端口
        let mut port_manager = PortManager::new();
        let selected_port = port_manager.find_available_port().await?;

        Ok(Self {
            classifier,
            config,
            port: selected_port,
            socket: None,
        })
    }

    /// 测试IP地址的延迟
    async fn test_ip_latency(&self, ip: IpAddr) -> Option<Duration> {
        let addr = match ip {
            IpAddr::V4(ipv4) => SocketAddr::new(IpAddr::V4(ipv4), 80),
            IpAddr::V6(ipv6) => SocketAddr::new(IpAddr::V6(ipv6), 80),
        };

        let start = Instant::now();

        // 尝试TCP连接测试延迟
        match timeout(Duration::from_millis(1000), tokio::net::TcpStream::connect(addr)).await {
            Ok(Ok(_)) => {
                let latency = start.elapsed();
                debug!("🏃 IP {} 延迟: {:?}", ip, latency);
                Some(latency)
            }
            _ => {
                debug!("❌ IP {} 连接超时", ip);
                None
            }
        }
    }

    /// 对IP地址按延迟排序
    async fn sort_ips_by_latency(&self, ips: Vec<IpAddr>) -> Vec<IpAddr> {
        if ips.len() <= 1 {
            return ips;
        }

        let mut ip_latencies = Vec::new();

        // 并发测试所有IP的延迟
        let mut tasks = Vec::new();
        for ip in ips.iter() {
            let ip_copy = *ip;
            let task = self.test_ip_latency(ip_copy);
            tasks.push((ip_copy, task));
        }

        // 收集延迟结果
        for (ip, task) in tasks {
            if let Some(latency) = task.await {
                ip_latencies.push((ip, latency));
            } else {
                // 无法连接的IP放到最后，给一个很大的延迟值
                ip_latencies.push((ip, Duration::from_secs(999)));
            }
        }

        // 按延迟排序
        ip_latencies.sort_by_key(|(_, latency)| *latency);

        let sorted_ips: Vec<IpAddr> = ip_latencies.into_iter().map(|(ip, latency)| {
            info!("🚀 IP排序: {} (延迟: {:?})", ip, latency);
            ip
        }).collect();

        sorted_ips
    }

    /// 启动DNS服务器
    pub async fn start(&mut self) -> Result<()> {
        // 严格按照配置文件绑定，不做智能修改
        let addr = format!("{}:{}", self.config.server.listen, self.port);
        let socket = UdpSocket::bind(&addr).await
            .context(format!("绑定地址失败: {}", addr))?;

        // 获取实际绑定的地址
        let local_addr = socket.local_addr()?;
        info!("✅ DNS服务器监听在: {} (实际地址: {})", addr, local_addr);

        // 如果绑定到0.0.0.0，提供额外的连接性信息
        if self.config.server.listen == "0.0.0.0" {
            info!("🌐 服务器绑定到0.0.0.0，支持所有网络接口访问");
            info!("📍 本地访问: 127.0.0.1:{}", self.port);
            info!("📍 外部访问: <本机IP>:{}", self.port);
        }

        info!("📋 测试命令:");
        info!("   dig @127.0.0.1 -p {} baidu.com", self.port);
        info!("   dig @{} -p {} baidu.com", self.config.server.listen, self.port);
        info!("");

        self.socket = Some(socket);
        self.handle_requests().await
    }



    /// 处理DNS请求的主循环
    async fn handle_requests(&mut self) -> Result<()> {
        let socket = self.socket.as_ref().unwrap();
        let mut buf = [0; 512];

        info!("🎯 开始监听DNS请求...");

        loop {
            match socket.recv_from(&mut buf).await {
                Ok((len, src)) => {
                    info!("📨 收到来自 {} 的DNS查询 ({} bytes)", src, len);

                    // 特别标记来自127.0.0.1的请求
                    if src.ip().to_string() == "127.0.0.1" {
                        info!("🏠 本地回环请求检测到！");
                    }

                    // 解析DNS查询
                    match Message::from_bytes(&buf[..len]) {
                        Ok(query) => {
                            info!("🔍 查询详情:");
                            for query_item in query.queries() {
                                let domain = query_item.name().to_string();
                                let query_type = query_item.query_type();
                                info!("   域名: {}", domain);
                                info!("   类型: {:?}", query_type);

                                // 智能分流决策
                                let upstream_dns = self.classify_domain_with_geosite(&domain);
                                info!("   分流决策: {}", upstream_dns.description);

                                // 查询上游DNS
                                match self.query_upstream_dns(&domain, query_type, &upstream_dns.server).await {
                                    Ok(ips) => {
                                        // 创建响应
                                        let dns_response = Self::create_dns_response(&query, ips);

                                        // 发送响应
                                        match dns_response.to_bytes() {
                                            Ok(response_bytes) => {
                                                if let Err(e) = socket.send_to(&response_bytes, src).await {
                                                    error!("❌ 发送响应失败: {}", e);
                                                } else {
                                                    info!("✅ 响应已发送");
                                                }
                                            }
                                            Err(e) => {
                                                error!("❌ 序列化响应失败: {}", e);
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        error!("❌ 上游DNS查询失败: {}", e);
                                        // 发送错误响应
                                        let error_response = Self::create_error_response(&query, ResponseCode::ServFail);
                                        if let Ok(response_bytes) = error_response.to_bytes() {
                                            let _ = socket.send_to(&response_bytes, src).await;
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            error!("❌ 解析DNS查询失败: {}", e);
                        }
                    }
                    info!("---");
                }
                Err(e) => {
                    error!("❌ 接收数据失败: {}", e);
                }
            }
        }
    }

    /// 域名分类（基于examples的实现）
    fn classify_domain_with_geosite(&self, domain: &str) -> UpstreamDns {
        match self.classifier.classify_domain(domain) {
            Ok(category) => {
                match category {
                    DomainCategory::Direct => {
                        let server = self.config.upstream.direct_dns.first()
                            .cloned()
                            .unwrap_or_else(|| {
                                warn!("⚠️ 未配置直连DNS服务器，使用默认阿里DNS (仅作fallback)");
                                "223.5.5.5:53".to_string()  // 仅作最后fallback
                            });
                        UpstreamDns {
                            server: server.clone(),
                            description: format!("🇨🇳 中国域名 - 使用国内DNS ({})", server),
                        }
                    }
                    DomainCategory::Proxy => {
                        let server = self.config.upstream.remote_dns.first()
                            .cloned()
                            .unwrap_or_else(|| {
                                warn!("⚠️ 未配置远程DNS服务器，使用默认Cloudflare DNS (仅作fallback)");
                                "1.1.1.1:53".to_string()  // 仅作最后fallback
                            });
                        UpstreamDns {
                            server: server.clone(),
                            description: format!("🌍 国外域名 - 使用国外DNS ({})", server),
                        }
                    }
                }
            }
            Err(e) => {
                warn!("⚠️ 域名分类失败: {} - {}", domain, e);
                // 分类失败时，默认使用国外DNS
                let server = self.config.upstream.remote_dns.first()
                    .cloned()
                    .unwrap_or_else(|| {
                        warn!("⚠️ 分类失败时未配置远程DNS服务器，使用默认Cloudflare DNS (仅作fallback)");
                        "1.1.1.1:53".to_string()  // 仅作最后fallback
                    });
                UpstreamDns {
                    server: server.clone(),
                    description: format!("⚠️ 分类失败 - 使用国外DNS ({})", server),
                }
            }
        }
    }

    /// 查询上游DNS（完全基于examples的实现）
    async fn query_upstream_dns(&self, domain: &str, query_type: RecordType, upstream: &str) -> Result<Vec<IpAddr>> {
        use std::str::FromStr;
        use trust_dns_proto::rr::Name;
        use trust_dns_proto::op::Query;

        let upstream_addr: SocketAddr = upstream.parse()?;

        // 创建UDP套接字连接到上游DNS
        let socket = UdpSocket::bind("0.0.0.0:0").await?;
        socket.connect(upstream_addr).await?;

        // 构造DNS查询
        let name = Name::from_str(domain)?;
        let query = Query::query(name, query_type);

        let mut message = Message::new();
        message.set_id(rand::thread_rng().gen::<u16>());
        message.set_message_type(MessageType::Query);
        message.set_op_code(OpCode::Query);
        message.set_recursion_desired(true);
        message.add_query(query);

        // 序列化查询
        let query_bytes = message.to_bytes()?;

        // 发送查询
        socket.send(&query_bytes).await?;

        // 接收响应
        let mut buf = [0; 512];
        let len = socket.recv(&mut buf).await?;

        // 解析响应
        let response = Message::from_bytes(&buf[..len])?;

        let mut ips = Vec::new();

        // 提取IP地址
        for record in response.answers() {
            match record.data() {
                Some(RData::A(ipv4)) => {
                    ips.push(IpAddr::V4(ipv4.0));
                    info!("📤 从上游DNS获取A记录: {} -> {}", domain, ipv4.0);
                }
                Some(RData::AAAA(ipv6)) => {
                    ips.push(IpAddr::V6(ipv6.0));
                    info!("📤 从上游DNS获取AAAA记录: {} -> {}", domain, ipv6.0);
                }
                _ => {}
            }
        }

        if ips.is_empty() {
            return Err(anyhow::anyhow!("未获取到有效IP地址"));
        }

        // 对IP地址按延迟排序，返回最快的IP
        info!("🔄 正在测试 {} 个IP地址的延迟...", ips.len());
        let sorted_ips = self.sort_ips_by_latency(ips).await;
        info!("✅ IP延迟排序完成，最快IP: {}", sorted_ips.first().unwrap());

        Ok(sorted_ips)
    }

    /// 创建DNS响应（完全基于examples的实现）
    fn create_dns_response(query: &Message, ips: Vec<IpAddr>) -> Message {
        let mut response = Message::new();
        
        // 设置响应头
        response.set_id(query.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(false);
        response.set_recursion_desired(query.recursion_desired());
        response.set_recursion_available(true);
        response.set_response_code(ResponseCode::NoError);
        
        // 复制查询部分
        for q in query.queries() {
            response.add_query(q.clone());
        }
        
        // 添加答案记录
        for q in query.queries() {
            let name = q.name().clone();
            for ip in &ips {
                let record = match ip {
                    IpAddr::V4(ipv4) => {
                        Record::from_rdata(name.clone(), 300, RData::A((*ipv4).into()))
                    }
                    IpAddr::V6(ipv6) => {
                        Record::from_rdata(name.clone(), 300, RData::AAAA((*ipv6).into()))
                    }
                };
                response.add_answer(record);
            }
        }
        
        response
    }

    /// 创建错误响应（完全基于examples的实现）
    fn create_error_response(query: &Message, error_code: ResponseCode) -> Message {
        let mut response = Message::new();
        
        // 设置响应头
        response.set_id(query.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(false);
        response.set_recursion_desired(query.recursion_desired());
        response.set_recursion_available(true);
        response.set_response_code(error_code);
        
        // 复制查询部分
        for q in query.queries() {
            response.add_query(q.clone());
        }
        
        response
    }

    /// 获取监听端口
    pub fn port(&self) -> u16 {
        self.port
    }
}

/// 上游DNS信息
struct UpstreamDns {
    server: String,
    description: String,
}
