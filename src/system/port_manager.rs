//! 端口管理器
//! 
//! 负责智能端口检测和选择功能，优先使用53端口，被占用时自动选择备用端口

use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::time::Duration;
use tokio::time::timeout;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};

/// 端口管理器
#[derive(Debug)]
pub struct PortManager {
    /// 首选端口列表
    preferred_ports: Vec<u16>,
    /// 当前选择的端口
    selected_port: Option<u16>,
    /// 是否需要重定向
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

    /// 查找可用端口
    pub async fn find_available_port(&mut self) -> Result<u16> {
        info!("🔍 开始查找可用端口...");
        
        for &port in &self.preferred_ports {
            debug!("检查端口 {} 是否可用", port);
            
            match self.check_port_availability(port).await {
                Ok(true) => {
                    info!("✅ 端口 {} 可用", port);
                    self.selected_port = Some(port);
                    self.needs_redirect = port != 53;
                    return Ok(port);
                }
                Ok(false) => {
                    debug!("❌ 端口 {} 被占用", port);
                    continue;
                }
                Err(e) => {
                    if port == 53 {
                        warn!("⚠️ 端口 53 需要root权限: {}", e);
                    } else {
                        warn!("⚠️ 检查端口 {} 时出错: {}", port, e);
                    }
                    continue;
                }
            }
        }

        Err(anyhow::anyhow!("没有找到可用端口"))
    }

    /// 检查端口可用性
    async fn check_port_availability(&self, port: u16) -> Result<bool> {
        // 检查UDP端口
        let udp_addr = SocketAddr::from(([0, 0, 0, 0], port));
        match UdpSocket::bind(udp_addr) {
            Ok(_) => {
                debug!("UDP端口 {} 可用", port);
            }
            Err(e) => {
                debug!("UDP端口 {} 不可用: {}", port, e);
                return Ok(false);
            }
        }

        // 检查TCP端口（可选）
        let tcp_addr = SocketAddr::from(([0, 0, 0, 0], port));
        match TcpListener::bind(tcp_addr) {
            Ok(_) => {
                debug!("TCP端口 {} 可用", port);
                Ok(true)
            }
            Err(e) => {
                debug!("TCP端口 {} 不可用: {}", port, e);
                Ok(false)
            }
        }
    }

    /// 获取当前选择的端口
    pub fn get_selected_port(&self) -> Option<u16> {
        self.selected_port
    }

    /// 是否需要端口重定向
    pub fn needs_redirect(&self) -> bool {
        self.needs_redirect
    }

    /// 获取首选端口列表
    pub fn get_preferred_ports(&self) -> &[u16] {
        &self.preferred_ports
    }

    /// 设置首选端口列表
    pub fn set_preferred_ports(&mut self, ports: Vec<u16>) {
        self.preferred_ports = ports;
        self.selected_port = None;
        self.needs_redirect = false;
    }

    /// 重置端口选择
    pub fn reset(&mut self) {
        self.selected_port = None;
        self.needs_redirect = false;
    }

    /// 验证端口是否仍然可用
    pub async fn validate_port(&self, port: u16) -> Result<bool> {
        self.check_port_availability(port).await
    }
}

impl Default for PortManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_test;

    #[tokio::test]
    async fn test_port_manager_creation() {
        let manager = PortManager::new();
        assert_eq!(manager.get_selected_port(), None);
        assert!(!manager.needs_redirect());
        assert_eq!(manager.get_preferred_ports(), &[53, 5353, 8053, 9053, 1053, 2053, 10053, 11053]);
    }

    #[tokio::test]
    async fn test_custom_ports() {
        let custom_ports = vec![8053, 9053, 10053];
        let manager = PortManager::with_ports(custom_ports.clone());
        assert_eq!(manager.get_preferred_ports(), &custom_ports);
    }

    #[tokio::test]
    async fn test_find_available_port() {
        let mut manager = PortManager::with_ports(vec![8053, 9053, 10053]);
        let result = manager.find_available_port().await;
        assert!(result.is_ok());
        
        let port = result.unwrap();
        assert!(manager.get_preferred_ports().contains(&port));
        assert_eq!(manager.get_selected_port(), Some(port));
    }

    #[tokio::test]
    async fn test_port_validation() {
        let manager = PortManager::new();
        
        // 测试一个通常可用的高端口
        let result = manager.validate_port(9999).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_reset() {
        let mut manager = PortManager::new();
        
        // 先找到一个端口
        let _ = manager.find_available_port().await;
        assert!(manager.get_selected_port().is_some());
        
        // 重置
        manager.reset();
        assert_eq!(manager.get_selected_port(), None);
        assert!(!manager.needs_redirect());
    }
}
