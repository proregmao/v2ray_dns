//! 端口管理器
//!
//! 负责智能端口检测和选择

use anyhow::Result;
use std::net::{SocketAddr, UdpSocket};
use tracing::{info, warn, debug, error};

/// 端口管理器
///
/// 负责查找可用的DNS端口，优先使用53端口，
/// 如果被占用则按优先级选择备用端口
pub struct PortManager {
    /// 首选端口列表（按优先级排序）
    preferred_ports: Vec<u16>,
    /// 当前选择的端口
    selected_port: Option<u16>,
    /// 是否需要iptables重定向
    needs_redirect: bool,
}

impl PortManager {
    /// 创建新的端口管理器
    pub fn new() -> Self {
        Self {
            preferred_ports: vec![53, 5353, 8053, 9053, 1053, 2053, 10053, 11053],
            selected_port: None,
            needs_redirect: false,
        }
    }

    /// 使用自定义端口列表创建端口管理器
    pub fn with_ports(ports: Vec<u16>) -> Self {
        Self {
            preferred_ports: ports,
            selected_port: None,
            needs_redirect: false,
        }
    }

    /// 查找可用端口，优先使用53
    pub async fn find_available_port(&mut self) -> Result<u16> {
        info!("🔍 开始查找可用DNS端口...");
        info!("📋 预设端口列表: {:?}", self.preferred_ports);

        for &port in &self.preferred_ports {
            info!("🔍 检查端口 {} 是否可用", port);

            match self.is_port_available(port) {
                Ok(true) => {
                    self.selected_port = Some(port);
                    self.needs_redirect = port != 53;

                    if port == 53 {
                        info!("✅ 使用标准DNS端口: {}", port);
                    } else {
                        info!("✅ 53端口被占用，使用备用端口: {}", port);
                        warn!("⚠️  将需要设置iptables重定向: 53 -> {}", port);
                    }

                    return Ok(port);
                }
                Ok(false) => {
                    info!("❌ 端口 {} 不可用", port);
                }
                Err(e) => {
                    error!("❌ 检查端口 {} 时发生错误: {}", port, e);
                    return Err(e);
                }
            }
        }

        Err(anyhow::anyhow!("❌ 所有预设端口都被占用，无法启动DNS服务"))
    }

    /// 检查指定端口是否可用
    fn is_port_available(&self, port: u16) -> Result<bool> {
        // 使用0.0.0.0来检测端口，与实际绑定地址一致
        let addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;

        match UdpSocket::bind(addr) {
            Ok(_) => {
                debug!("端口 {} 可用", port);
                Ok(true)
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::AddrInUse {
                    debug!("端口 {} 被占用", port);
                    Ok(false)
                } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                    if port < 1024 {
                        warn!("端口 {} 需要root权限，跳过", port);
                        Ok(false)
                    } else {
                        Err(anyhow::anyhow!("检查端口 {} 权限被拒绝: {}", port, e))
                    }
                } else {
                    Err(anyhow::anyhow!("检查端口 {} 失败: {}", port, e))
                }
            }
        }
    }

    /// 获取当前选择的端口
    pub fn get_selected_port(&self) -> Option<u16> {
        self.selected_port
    }

    /// 是否需要iptables重定向
    pub fn needs_iptables_redirect(&self) -> bool {
        self.needs_redirect
    }

    /// 获取首选端口列表
    pub fn get_preferred_ports(&self) -> &[u16] {
        &self.preferred_ports
    }

    /// 重置端口选择状态
    pub fn reset(&mut self) {
        self.selected_port = None;
        self.needs_redirect = false;
    }

    /// 检查特定端口是否在首选列表中
    pub fn is_preferred_port(&self, port: u16) -> bool {
        self.preferred_ports.contains(&port)
    }

    /// 获取端口状态信息
    pub fn get_port_status(&self) -> PortStatus {
        PortStatus {
            selected_port: self.selected_port,
            needs_redirect: self.needs_redirect,
            preferred_ports: self.preferred_ports.clone(),
        }
    }
}

/// 端口状态信息
#[derive(Debug, Clone)]
pub struct PortStatus {
    /// 当前选择的端口
    pub selected_port: Option<u16>,
    /// 是否需要重定向
    pub needs_redirect: bool,
    /// 首选端口列表
    pub preferred_ports: Vec<u16>,
}

impl Default for PortManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_manager_creation() {
        let manager = PortManager::new();
        assert_eq!(manager.get_selected_port(), None);
        assert!(!manager.needs_iptables_redirect());
        assert!(manager.get_preferred_ports().contains(&53));
    }

    #[test]
    fn test_custom_ports() {
        let custom_ports = vec![8053, 9053];
        let manager = PortManager::with_ports(custom_ports.clone());
        assert_eq!(manager.get_preferred_ports(), &custom_ports);
    }

    #[test]
    fn test_port_preference_check() {
        let manager = PortManager::new();
        assert!(manager.is_preferred_port(53));
        assert!(manager.is_preferred_port(5353));
        assert!(!manager.is_preferred_port(12345));
    }

    #[tokio::test]
    async fn test_port_availability_check() {
        let manager = PortManager::new();

        // 测试一个通常不会被占用的高端口
        let result = manager.is_port_available(54321);
        assert!(result.is_ok());
    }
}
