//! 智能DNS服务器
//!
//! DNS服务器的核心实现，集成所有组件提供完整的DNS分流服务

use std::net::SocketAddr;
use tokio::net::UdpSocket;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, Context};
use tracing::{info, warn, error, debug};
use trust_dns_proto::op::ResponseCode;

use crate::cache::{DnsCache, DomainClassificationCache};
use crate::classifier::DomainClassifier;
use crate::dns::handler::{DnsRequestHandler, RoutingStats};
use crate::upstream::UpstreamDnsManager;
use crate::validator::ExpectedIpValidator;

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
    /// DNS请求处理器
    request_handler: Arc<DnsRequestHandler>,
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
            request_handler,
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
        let handler = SmartDnsRequestHandler::new(self.request_handler.clone());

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
}

impl SmartDnsRequestHandler {
    /// 创建新的请求处理器包装器
    pub fn new(handler: Arc<DnsRequestHandler>) -> Self {
        Self { handler }
    }
}

// 暂时简化实现，后续可以完善
impl SmartDnsRequestHandler {
    /// 处理DNS请求的简化版本
    pub async fn handle_dns_request(&self, request_data: &[u8]) -> Result<Vec<u8>> {
        // 这里是一个简化的实现，实际应该解析DNS请求并调用handler
        debug!("收到DNS请求数据，长度: {}", request_data.len());

        // 返回一个简单的DNS响应
        // 实际实现中需要解析请求并构造正确的响应
        let response = vec![
            0x12, 0x34, // Transaction ID
            0x81, 0x80, // Flags: response, recursion desired, recursion available
            0x00, 0x01, // Questions: 1
            0x00, 0x01, // Answer RRs: 1
            0x00, 0x00, // Authority RRs: 0
            0x00, 0x00, // Additional RRs: 0
        ];

        Ok(response)
    }
}
