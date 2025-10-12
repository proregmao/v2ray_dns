//! 智能DNS服务器
//! 
//! 集成所有组件，实现完整的DNS服务器功能

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};

use crate::config::SmartDnsConfig;
use crate::dns::handler::DnsRequestHandler;
use crate::system::{PortManager, IptablesManager, LinuxDnsManager, SignalHandler};
use crate::utils::network::{resolve_bind_addresses, get_valid_network_interfaces};

/// 智能DNS服务器
#[derive(Debug)]
pub struct SmartDnsServer {
    /// 配置
    config: SmartDnsConfig,
    /// 监听端口
    port: u16,
    /// 绑定地址
    bind_address: String,
    /// DNS请求处理器
    handler: Arc<DnsRequestHandler>,
    /// 端口管理器
    port_manager: Arc<RwLock<PortManager>>,
    /// iptables管理器
    iptables_manager: Arc<RwLock<IptablesManager>>,
    /// DNS管理器
    dns_manager: Arc<RwLock<LinuxDnsManager>>,
    /// 信号处理器
    signal_handler: Arc<SignalHandler>,
    /// 是否正在运行
    running: Arc<RwLock<bool>>,
}

/// DNS服务器配置
#[derive(Debug, Clone)]
pub struct SmartDnsServerConfig {
    /// 监听端口
    pub port: u16,
    /// 绑定地址
    pub bind_address: String,
    /// 工作线程数
    pub worker_threads: usize,
    /// 请求超时时间
    pub request_timeout: Duration,
    /// 是否启用iptables重定向
    pub enable_iptables: bool,
    /// 是否启用DNS接管
    pub enable_dns_takeover: bool,
}

impl Default for SmartDnsServerConfig {
    fn default() -> Self {
        Self {
            port: 9053,
            bind_address: "0.0.0.0".to_string(),
            worker_threads: 4,
            request_timeout: Duration::from_secs(5),
            enable_iptables: true,
            enable_dns_takeover: false,
        }
    }
}

impl SmartDnsServer {
    /// 创建新的智能DNS服务器
    pub async fn new(port: u16) -> Result<Self> {
        let config = SmartDnsConfig::default();
        Self::with_config(port, config).await
    }

    /// 使用配置创建智能DNS服务器
    pub async fn with_config(port: u16, config: SmartDnsConfig) -> Result<Self> {
        info!("🚀 创建智能DNS服务器，端口: {}", port);

        // 创建组件
        let handler = Arc::new(DnsRequestHandler::new(config.clone()).await?);
        let port_manager = Arc::new(RwLock::new(PortManager::new()));
        let iptables_manager = Arc::new(RwLock::new(IptablesManager::new()));
        let dns_manager = Arc::new(RwLock::new(LinuxDnsManager::new()));
        let signal_handler = Arc::new(SignalHandler::new());

        Ok(Self {
            config: config.clone(),
            port,
            bind_address: config.server.listen.clone(),
            handler,
            port_manager,
            iptables_manager,
            dns_manager,
            signal_handler,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// 启动DNS服务器
    pub async fn run(&mut self) -> Result<()> {
        info!("🎯 启动智能DNS服务器");

        // 显示网络接口信息
        self.display_network_info().await?;

        // 检查是否已在运行
        {
            let mut running = self.running.write().await;
            if *running {
                warn!("DNS服务器已在运行");
                return Ok(());
            }
            *running = true;
        }

        // 启动信号处理
        self.signal_handler.start().await?;

        // 设置端口
        let actual_port = self.setup_port().await?;
        
        // 设置iptables重定向（如果需要）
        if self.config.server.enable_iptables_redirect && actual_port != 53 {
            self.setup_iptables(actual_port).await?;
        }

        // 接管系统DNS（如果启用）
        if self.config.server.enable_dns_takeover {
            self.setup_dns_takeover().await?;
        }

        // 智能绑定地址处理 - 修复127.0.0.1响应问题
        if self.bind_address == "0.0.0.0" {
            // 如果配置为0.0.0.0，我们需要绑定到所有具体的接口地址
            // 而不是绑定到0.0.0.0，这样可以确保响应时使用正确的源地址
            info!("🔧 检测到0.0.0.0配置，将绑定到所有具体接口地址");

            let bind_addresses = resolve_bind_addresses(&self.bind_address, actual_port)
                .context("解析绑定地址失败")?;

            // 为每个地址创建一个socket
            let mut sockets = Vec::new();
            for addr in &bind_addresses {
                match UdpSocket::bind(addr).await {
                    Ok(socket) => {
                        info!("✅ 成功绑定到: {}", addr);
                        sockets.push(socket);
                    }
                    Err(e) => {
                        warn!("⚠️ 绑定到 {} 失败: {}", addr, e);
                    }
                }
            }

            if sockets.is_empty() {
                return Err(anyhow::anyhow!("无法绑定到任何地址"));
            }

            info!("✅ DNS服务器启动成功，绑定到 {} 个地址", sockets.len());

            // 为每个socket启动一个处理任务
            let mut tasks = Vec::new();
            for socket in sockets {
                let handler = self.handler.clone();
                let signal_handler = self.signal_handler.clone();

                let task = tokio::spawn(async move {
                    Self::run_single_socket_loop(socket, handler, signal_handler).await
                });
                tasks.push(task);
            }

            // 等待所有任务完成
            for task in tasks {
                if let Err(e) = task.await {
                    error!("Socket处理任务失败: {}", e);
                }
            }

            return Ok(());
        } else {
            // 如果配置为具体IP，绑定到该IP
            let bind_addr = format!("{}:{}", self.bind_address, actual_port);
            let socket = UdpSocket::bind(&bind_addr).await
                .context(format!("绑定UDP套接字失败: {}", bind_addr))?;

            info!("✅ DNS服务器启动成功，监听地址: {}", bind_addr);

            // 运行单个socket的服务器主循环
            return Self::run_single_socket_loop(socket, self.handler.clone(), self.signal_handler.clone()).await;
        }



        // 清理资源
        self.cleanup().await?;

        Ok(())
    }

    /// 设置端口
    async fn setup_port(&self) -> Result<u16> {
        let mut port_manager = self.port_manager.write().await;
        
        // 如果指定了端口，先尝试使用指定端口
        if port_manager.validate_port(self.port).await? {
            info!("✅ 使用指定端口: {}", self.port);
            return Ok(self.port);
        }

        // 否则查找可用端口
        let available_port = port_manager.find_available_port().await?;
        info!("✅ 使用可用端口: {}", available_port);
        
        Ok(available_port)
    }

    /// 设置iptables重定向
    async fn setup_iptables(&self, actual_port: u16) -> Result<()> {
        info!("🔧 设置iptables重定向: 53 -> {}", actual_port);
        
        let mut iptables_manager = self.iptables_manager.write().await;
        
        // 检查权限
        if !iptables_manager.check_permissions().await? {
            warn!("⚠️ 没有iptables权限，跳过端口重定向");
            return Ok(());
        }

        iptables_manager.add_port_redirect(53, actual_port).await?;
        info!("✅ iptables重定向设置成功");
        
        Ok(())
    }

    /// 设置DNS接管
    async fn setup_dns_takeover(&self) -> Result<()> {
        info!("🔧 设置DNS接管");
        
        let mut dns_manager = self.dns_manager.write().await;
        
        // 检查权限
        if !dns_manager.check_permissions().await? {
            warn!("⚠️ 没有DNS管理权限，跳过DNS接管");
            return Ok(());
        }

        let dns_server = format!("{}:{}", self.bind_address, self.port);
        dns_manager.takeover_dns(&dns_server).await?;
        info!("✅ DNS接管设置成功");
        
        Ok(())
    }

    /// 运行单个socket的服务器主循环
    async fn run_single_socket_loop(
        socket: UdpSocket,
        handler: Arc<DnsRequestHandler>,
        signal_handler: Arc<SignalHandler>
    ) -> Result<()> {
        info!("🔄 开始DNS服务器主循环");

        let socket = Arc::new(socket);
        let mut shutdown_rx = signal_handler.subscribe();
        let mut buffer = [0u8; 512];

        loop {
            tokio::select! {
                // 处理DNS请求
                result = socket.recv_from(&mut buffer) => {
                    match result {
                        Ok((len, src)) => {
                            debug!("📨 收到DNS请求，来源: {}, 长度: {}", src, len);
                            
                            let handler_clone = handler.clone();
                            let socket_clone = socket.clone();
                            let data = buffer[..len].to_vec();
                            
                            // 在新任务中处理请求
                            tokio::spawn(async move {
                                if let Err(e) = Self::handle_dns_request(handler_clone, socket_clone, src, data).await {
                                    error!("处理DNS请求失败: {}", e);
                                }
                            });
                        }
                        Err(e) => {
                            error!("接收DNS请求失败: {}", e);
                        }
                    }
                }
                
                // 处理关闭信号
                _ = shutdown_rx.recv() => {
                    info!("🛑 收到关闭信号，停止服务器");
                    break;
                }
            }
        }

        Ok(())
    }

    /// 处理单个DNS请求
    async fn handle_dns_request(
        handler: Arc<DnsRequestHandler>,
        socket: Arc<UdpSocket>,
        src: SocketAddr,
        data: Vec<u8>,
    ) -> Result<()> {
        // 添加调试信息
        debug!("🔍 处理DNS请求详情:");
        debug!("  来源地址: {}", src);
        debug!("  数据长度: {} 字节", data.len());
        debug!("  数据内容: {:02x?}", &data[..std::cmp::min(data.len(), 50)]);

        // 处理DNS请求
        let response = handler.handle_request(&data).await?;

        // 发送响应
        socket.send_to(&response, src).await
            .context("发送DNS响应失败")?;

        debug!("✅ DNS响应已发送到: {}", src);
        Ok(())
    }

    /// 清理资源
    async fn cleanup(&self) -> Result<()> {
        info!("🧹 开始清理资源");

        // 恢复DNS设置
        if self.config.server.enable_dns_takeover {
            let mut dns_manager = self.dns_manager.write().await;
            if let Err(e) = dns_manager.restore_dns().await {
                error!("恢复DNS设置失败: {}", e);
            }
        }

        // 移除iptables规则
        if self.config.server.enable_iptables_redirect {
            let mut iptables_manager = self.iptables_manager.write().await;
            if let Err(e) = iptables_manager.remove_all_rules().await {
                error!("移除iptables规则失败: {}", e);
            }
        }

        // 标记为未运行
        {
            let mut running = self.running.write().await;
            *running = false;
        }

        info!("✅ 资源清理完成");
        Ok(())
    }

    /// 停止服务器
    pub async fn stop(&self) -> Result<()> {
        info!("🛑 停止DNS服务器");
        self.signal_handler.trigger_shutdown().await?;
        Ok(())
    }

    /// 显示网络接口信息
    /// 参考AdGuardHome的网络接口显示逻辑
    async fn display_network_info(&self) -> Result<()> {
        info!("🌐 网络接口信息:");

        match get_valid_network_interfaces() {
            Ok(interfaces) => {
                if interfaces.is_empty() {
                    warn!("⚠️ 未找到有效的网络接口");
                } else {
                    for iface in &interfaces {
                        let status = if iface.is_up { "UP" } else { "DOWN" };
                        info!("  📡 接口: {} ({})", iface.name, status);

                        for addr in &iface.addresses {
                            let addr_type = match addr {
                                std::net::IpAddr::V4(ipv4) => {
                                    if ipv4.is_loopback() {
                                        "本地回环"
                                    } else if ipv4.is_private() {
                                        "私有地址"
                                    } else {
                                        "公网地址"
                                    }
                                },
                                std::net::IpAddr::V6(_) => "IPv6地址",
                            };
                            info!("    🔗 地址: {} ({})", addr, addr_type);
                        }
                    }

                    // 显示绑定地址解析结果
                    info!("🎯 DNS绑定配置:");
                    info!("  配置地址: {}", self.bind_address);

                    if let Ok(resolved_addrs) = resolve_bind_addresses(&self.bind_address, self.port) {
                        info!("  解析结果: {} 个地址", resolved_addrs.len());
                        for addr in &resolved_addrs {
                            info!("    📍 {}", addr);
                        }
                    }
                }
            },
            Err(e) => {
                warn!("⚠️ 获取网络接口信息失败: {}", e);
            }
        }

        Ok(())
    }

    /// 获取配置
    pub fn config(&self) -> SmartDnsServerConfig {
        SmartDnsServerConfig {
            port: self.port,
            bind_address: self.bind_address.clone(),
            worker_threads: self.config.server.worker_threads.unwrap_or(4),
            request_timeout: self.config.server.request_timeout,
            enable_iptables: self.config.server.enable_iptables_redirect,
            enable_dns_takeover: self.config.server.enable_dns_takeover,
        }
    }

    /// 是否正在运行
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_server_creation() {
        let result = SmartDnsServer::new(9053).await;
        assert!(result.is_ok());
        
        let server = result.unwrap();
        assert_eq!(server.port, 9053);
        assert!(!server.is_running().await);
    }

    #[tokio::test]
    async fn test_server_config() {
        let server = SmartDnsServer::new(9053).await.unwrap();
        let config = server.config();
        
        assert_eq!(config.port, 9053);
        assert_eq!(config.bind_address, "0.0.0.0");
        assert_eq!(config.worker_threads, 4);
    }
}
