//! 简单DNS服务器实现
//! 参考examples/real_dns_server.rs的简单有效方法

use std::net::{SocketAddr, IpAddr};
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use trust_dns_proto::op::{Message, OpCode, ResponseCode, MessageType};
use trust_dns_proto::rr::{RecordType, RData, Record, Name};
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use rand::Rng;
use tracing::{info, warn, error, debug};
use anyhow::{Result, Context};

use crate::config::SmartDnsConfig;
use crate::classifier::domain_classifier::{DomainClassifier, DomainCategory};
use crate::system::port_manager::PortManager;
use crate::system::iptables::IptablesManager;

/// 简单DNS服务器
pub struct SimpleDnsServer {
    config: SmartDnsConfig,
    classifier: Arc<RwLock<DomainClassifier>>,
    port: u16,
    socket: Option<UdpSocket>,
    iptables_manager: IptablesManager,
}

impl SimpleDnsServer {
    /// 创建新的简单DNS服务器
    pub async fn new(config: SmartDnsConfig) -> Result<Self> {
        info!("🚀 创建简单DNS服务器");

        // 初始化域名分类器
        let mut classifier = DomainClassifier::new()?;
        classifier.load_default_rules()?;
        info!("✅ 域名分类器初始化完成，加载了 {} 条规则", classifier.get_rules_count());

        // 选择可用端口
        let mut port_manager = PortManager::new();
        let port = port_manager.find_available_port().await?;
        info!("✅ 选择端口: {}", port);

        Ok(Self {
            config,
            classifier: Arc::new(RwLock::new(classifier)),
            port,
            socket: None,
            iptables_manager: IptablesManager::new(),
        })
    }

    /// 启动DNS服务器
    pub async fn start(&mut self) -> Result<()> {
        info!("🎯 启动简单DNS服务器，端口: {}", self.port);

        // 绑定UDP套接字
        let addr = format!("{}:{}", self.config.server.listen, self.port);
        let socket = UdpSocket::bind(&addr).await
            .context(format!("绑定地址失败: {}", addr))?;
        
        info!("✅ DNS服务器监听在: {}", addr);
        info!("📋 测试命令:");
        info!("   dig @127.0.0.1 -p {} baidu.com", self.port);
        info!("   dig @127.0.0.1 -p {} google.com", self.port);

        self.socket = Some(socket);

        // 设置iptables重定向（如果需要）
        if self.config.server.enable_iptables_redirect && self.port != 53 {
            if let Err(e) = self.iptables_manager.add_port_redirect(53, self.port).await {
                warn!("⚠️ 设置iptables重定向失败: {}", e);
            } else {
                info!("✅ 设置iptables重定向: 53 -> {}", self.port);
            }
        }

        // 开始处理DNS请求
        self.handle_requests().await
    }

    /// 处理DNS请求的主循环
    async fn handle_requests(&self) -> Result<()> {
        let socket = self.socket.as_ref().unwrap();
        let mut buf = [0; 512];

        info!("🔄 开始DNS服务器主循环");

        loop {
            match socket.recv_from(&mut buf).await {
                Ok((len, src)) => {
                    debug!("📨 收到来自 {} 的DNS查询 ({} bytes)", src, len);

                    // 直接处理请求，避免生命周期问题
                    if let Err(e) = self.process_single_request(socket, src, &buf[..len]).await {
                        error!("处理DNS请求失败: {}", e);
                    }
                }
                Err(e) => {
                    error!("❌ 接收数据失败: {}", e);
                    // 继续运行，不要因为单个错误而停止服务器
                }
            }
        }
    }

    /// 处理单个DNS请求（同步版本）
    async fn process_single_request(&self, socket: &UdpSocket, src: SocketAddr, buf: &[u8]) -> Result<()> {
        // 解析DNS查询
        let query = Message::from_bytes(buf)
            .context("解析DNS查询失败")?;

        debug!("🔍 查询详情:");
        for query_item in query.queries() {
            let domain = query_item.name().to_string();
            let query_type = query_item.query_type();
            debug!("   域名: {}", domain);
            debug!("   类型: {:?}", query_type);

            // 域名分类
            let upstream_dns = {
                let mut classifier_guard = self.classifier.write().await;
                Self::classify_domain(&domain, &mut classifier_guard, &self.config)
            };

            debug!("   分流决策: {}", upstream_dns.description);

            // 查询上游DNS
            match Self::query_upstream_dns(&domain, query_type, &upstream_dns.server).await {
                Ok(ips) => {
                    // 创建响应
                    let response = Self::create_dns_response(&query, ips);

                    // 发送响应
                    match response.to_bytes() {
                        Ok(response_bytes) => {
                            if let Err(e) = socket.send_to(&response_bytes, src).await {
                                error!("❌ 发送响应失败: {}", e);
                            } else {
                                debug!("✅ 响应已发送");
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

        Ok(())
    }



    /// 域名分类
    fn classify_domain(domain: &str, classifier: &mut DomainClassifier, config: &SmartDnsConfig) -> UpstreamDns {
        match classifier.classify_domain(domain) {
            Ok(category) => {
                match category {
                    DomainCategory::Direct => {
                        let server = config.upstream.direct_dns.first()
                            .cloned()
                            .unwrap_or_else(|| {
                                warn!("⚠️ 未配置直连DNS服务器，使用默认阿里DNS");
                                "223.5.5.5:53".to_string()
                            });
                        UpstreamDns {
                            server,
                            description: "🇨🇳 中国域名 - 使用国内DNS".to_string(),
                        }
                    }
                    DomainCategory::Proxy => {
                        let server = config.upstream.remote_dns.first()
                            .cloned()
                            .unwrap_or_else(|| {
                                warn!("⚠️ 未配置远程DNS服务器，使用默认Cloudflare DNS");
                                "1.1.1.1:53".to_string()
                            });
                        UpstreamDns {
                            server,
                            description: "🌍 国外域名 - 使用国外DNS".to_string(),
                        }
                    }
                }
            }
            Err(e) => {
                warn!("⚠️ 域名分类失败: {} - {}", domain, e);
                let server = config.upstream.remote_dns.first()
                    .cloned()
                    .unwrap_or_else(|| {
                        warn!("⚠️ 未配置远程DNS服务器，使用默认Cloudflare DNS");
                        "1.1.1.1:53".to_string()
                    });
                UpstreamDns {
                    server,
                    description: "⚠️ 分类失败 - 使用国外DNS".to_string(),
                }
            }
        }
    }

    /// 查询上游DNS
    async fn query_upstream_dns(domain: &str, query_type: RecordType, upstream: &str) -> Result<Vec<IpAddr>> {
        use std::str::FromStr;
        use trust_dns_proto::rr::Name;
        use trust_dns_proto::op::Query;

        let upstream_addr: SocketAddr = upstream.parse()
            .context(format!("解析上游DNS地址失败: {}", upstream))?;

        // 创建UDP套接字连接到上游DNS
        let socket = UdpSocket::bind("0.0.0.0:0").await
            .context("创建UDP套接字失败")?;
        socket.connect(upstream_addr).await
            .context(format!("连接上游DNS失败: {}", upstream_addr))?;

        // 构造DNS查询
        let name = Name::from_str(domain)
            .context(format!("解析域名失败: {}", domain))?;
        let query = Query::query(name, query_type);

        let mut message = Message::new();
        message.set_id(rand::thread_rng().gen::<u16>());
        message.set_message_type(MessageType::Query);
        message.set_op_code(OpCode::Query);
        message.set_recursion_desired(true);
        message.add_query(query);

        // 序列化查询
        let query_bytes = message.to_bytes()
            .context("序列化DNS查询失败")?;

        // 发送查询
        socket.send(&query_bytes).await
            .context("发送DNS查询失败")?;

        // 接收响应
        let mut buf = [0; 512];
        let len = socket.recv(&mut buf).await
            .context("接收DNS响应失败")?;

        // 解析响应
        let response = Message::from_bytes(&buf[..len])
            .context("解析DNS响应失败")?;

        let mut ips = Vec::new();

        // 提取IP地址
        for record in response.answers() {
            match record.data() {
                Some(RData::A(ipv4)) => {
                    ips.push(IpAddr::V4(ipv4.0));
                    debug!("📤 从上游DNS获取A记录: {} -> {}", domain, ipv4.0);
                }
                Some(RData::AAAA(ipv6)) => {
                    ips.push(IpAddr::V6(ipv6.0));
                    debug!("📤 从上游DNS获取AAAA记录: {} -> {}", domain, ipv6.0);
                }
                _ => {}
            }
        }

        if ips.is_empty() {
            return Err(anyhow::anyhow!("未获取到IP地址"));
        }

        Ok(ips)
    }

    /// 创建DNS响应
    fn create_dns_response(query: &Message, ips: Vec<IpAddr>) -> Message {
        let mut response = Message::new();
        response.set_id(query.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(false);
        response.set_recursion_desired(query.recursion_desired());
        response.set_recursion_available(true);
        response.set_response_code(ResponseCode::NoError);

        // 复制查询部分
        for query_item in query.queries() {
            response.add_query(query_item.clone());
        }

        // 添加答案记录
        for query_item in query.queries() {
            for ip in &ips {
                let mut record = Record::new();
                record.set_name(query_item.name().clone());
                record.set_ttl(300); // 5分钟TTL
                
                match ip {
                    IpAddr::V4(ipv4) => {
                        if query_item.query_type() == RecordType::A {
                            record.set_record_type(RecordType::A);
                            record.set_data(Some(RData::A((*ipv4).into())));
                            response.add_answer(record);
                        }
                    }
                    IpAddr::V6(ipv6) => {
                        if query_item.query_type() == RecordType::AAAA {
                            record.set_record_type(RecordType::AAAA);
                            record.set_data(Some(RData::AAAA((*ipv6).into())));
                            response.add_answer(record);
                        }
                    }
                }
            }
        }

        response
    }

    /// 创建错误响应
    fn create_error_response(query: &Message, error_code: ResponseCode) -> Message {
        let mut response = Message::new();
        response.set_id(query.id());
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_response_code(error_code);

        // 复制查询部分
        for query_item in query.queries() {
            response.add_query(query_item.clone());
        }

        response
    }

    /// 停止服务器并清理资源
    pub async fn stop(&mut self) -> Result<()> {
        info!("🛑 停止简单DNS服务器");

        // 清理iptables规则
        if let Err(e) = self.iptables_manager.remove_all_rules().await {
            warn!("⚠️ 清理iptables规则失败: {}", e);
        }

        info!("✅ 简单DNS服务器已停止");
        Ok(())
    }
}

/// 上游DNS信息
struct UpstreamDns {
    server: String,
    description: String,
}
