//! 网络工具函数
//!
//! 网络相关的实用工具

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use anyhow::{Result, Context};
use tracing::{debug, warn, info};
use std::collections::HashMap;

/// 解析套接字地址
pub fn parse_socket_addr(addr_str: &str) -> Result<SocketAddr> {
    addr_str.parse::<SocketAddr>()
        .context(format!("解析套接字地址失败: {}", addr_str))
}

/// 检查IP地址是否为私有地址
pub fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => is_private_ipv4(ipv4),
        IpAddr::V6(ipv6) => is_private_ipv6(ipv6),
    }
}

/// 检查IPv4地址是否为私有地址
pub fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local()
}

/// 检查IPv6地址是否为私有地址
pub fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
}

/// 检查IP地址是否为本地地址
pub fn is_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => ipv4.is_loopback(),
        IpAddr::V6(ipv6) => ipv6.is_loopback(),
    }
}

/// 格式化IP地址
pub fn format_ip_addr(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(ipv4) => ipv4.to_string(),
        IpAddr::V6(ipv6) => format!("[{}]", ipv6),
    }
}

/// 获取默认绑定地址
pub fn get_default_bind_addr(port: u16) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), port)
}

/// 检查端口是否在有效范围内
pub fn is_valid_port(port: u16) -> bool {
    port > 0
}

/// 检查是否为特权端口
pub fn is_privileged_port(port: u16) -> bool {
    port < 1024
}

/// 网络接口信息
#[derive(Debug, Clone)]
pub struct NetworkInterface {
    /// 接口名称
    pub name: String,
    /// IP地址列表
    pub addresses: Vec<IpAddr>,
    /// 是否启用
    pub is_up: bool,
}

/// 获取所有有效的网络接口
/// 参考AdGuardHome的GetValidNetInterfacesForWeb实现
pub fn get_valid_network_interfaces() -> Result<Vec<NetworkInterface>> {
    use std::process::Command;

    debug!("🔍 获取网络接口信息...");

    let mut interfaces = Vec::new();

    // 使用ip命令获取接口信息
    let output = Command::new("ip")
        .args(&["addr", "show"])
        .output()
        .context("执行ip命令失败")?;

    if !output.status.success() {
        return Err(anyhow::anyhow!("ip命令执行失败: {}",
            String::from_utf8_lossy(&output.stderr)));
    }

    let output_str = String::from_utf8_lossy(&output.stdout);
    let mut current_interface: Option<NetworkInterface> = None;

    for line in output_str.lines() {
        let line = line.trim();

        // 解析接口行 (例如: "2: eth0: <BROADCAST,MULTICAST,UP,LOWER_UP>")
        if line.contains(": <") && !line.starts_with(" ") {
            // 找到第一个冒号后的接口名
            if let Some(first_colon) = line.find(':') {
                if let Some(second_colon) = line[first_colon + 1..].find(':') {
                    let interface_name = line[first_colon + 1..first_colon + 1 + second_colon].trim();
                    let flags_part = &line[first_colon + 1 + second_colon + 1..];

                    // 保存之前的接口
                    if let Some(iface) = current_interface.take() {
                        if !iface.addresses.is_empty() {
                            interfaces.push(iface);
                        }
                    }

                    // 创建新接口 - 修复状态检测逻辑
                    // UP状态：包含"UP"且不是纯LOOPBACK（LOOPBACK接口如果有UP也算UP）
                    let is_up = flags_part.contains("UP");

                    current_interface = Some(NetworkInterface {
                        name: interface_name.to_string(),
                        addresses: Vec::new(),
                        is_up,
                    });

                    debug!("🔍 解析接口: {} (UP: {}, flags: {})", interface_name, is_up, flags_part.trim());
                }
            }
        }

        // 解析IP地址行 (例如: "inet 192.168.1.100/24")
        if line.starts_with("inet ") || line.starts_with("inet6 ") {
            if let Some(ref mut iface) = current_interface {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let addr_with_prefix = parts[1];
                    if let Some(slash_pos) = addr_with_prefix.find('/') {
                        let addr_str = &addr_with_prefix[..slash_pos];
                        if let Ok(ip) = addr_str.parse::<IpAddr>() {
                            // 过滤掉link-local地址，参考AdGuardHome的做法
                            if !is_link_local_addr(ip) {
                                iface.addresses.push(ip);
                            }
                        }
                    }
                }
            }
        }
    }

    // 保存最后一个接口
    if let Some(iface) = current_interface {
        if !iface.addresses.is_empty() {
            interfaces.push(iface);
        }
    }

    debug!("✅ 找到 {} 个有效网络接口", interfaces.len());
    for iface in &interfaces {
        debug!("  接口: {} (UP: {}, 地址: {:?})", iface.name, iface.is_up, iface.addresses);
    }

    Ok(interfaces)
}

/// 检查IP地址是否为link-local地址
/// 参考AdGuardHome的isLinkLocalV4实现
fn is_link_local_addr(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            // IPv4 link-local: 169.254.0.0/16
            ipv4.octets()[0] == 169 && ipv4.octets()[1] == 254
        },
        IpAddr::V6(ipv6) => {
            // IPv6 link-local: fe80::/10
            ipv6.segments()[0] & 0xffc0 == 0xfe80
        }
    }
}

/// 收集所有接口地址
/// 参考AdGuardHome的CollectAllIfacesAddrs实现
pub fn collect_all_interface_addresses() -> Result<Vec<IpAddr>> {
    let interfaces = get_valid_network_interfaces()?;
    let mut addresses = Vec::new();

    for iface in interfaces {
        if iface.is_up {
            addresses.extend(iface.addresses);
        }
    }

    debug!("✅ 收集到 {} 个接口地址", addresses.len());
    Ok(addresses)
}

/// 智能处理绑定地址
/// 参考AdGuardHome的appendDNSAddrsWithIfaces实现
pub fn resolve_bind_addresses(bind_addr: &str, port: u16) -> Result<Vec<SocketAddr>> {
    let mut addresses = Vec::new();

    // 解析绑定地址
    let ip: IpAddr = bind_addr.parse()
        .context(format!("解析绑定地址失败: {}", bind_addr))?;

    if ip.is_unspecified() {
        // 如果是0.0.0.0或::，获取所有接口地址
        info!("🔍 检测到unspecified地址 {}，获取所有网络接口地址", bind_addr);

        let interface_addrs = collect_all_interface_addresses()?;
        for addr in interface_addrs {
            addresses.push(SocketAddr::new(addr, port));
        }

        // 如果没有找到接口地址，使用localhost作为fallback
        if addresses.is_empty() {
            warn!("⚠️ 未找到有效网络接口，使用localhost作为fallback");
            addresses.push(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port));
        }
    } else {
        // 使用指定的地址
        addresses.push(SocketAddr::new(ip, port));
    }

    info!("✅ 解析绑定地址完成，共 {} 个地址", addresses.len());
    for addr in &addresses {
        debug!("  绑定地址: {}", addr);
    }

    Ok(addresses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_parse_socket_addr() {
        let addr = parse_socket_addr("127.0.0.1:8080").unwrap();
        assert_eq!(addr.port(), 8080);
        assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));

        let result = parse_socket_addr("invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_is_private_ip() {
        // 私有IPv4地址
        assert!(is_private_ip(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1))));
        assert!(is_private_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(is_private_ip(IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1))));
        assert!(is_private_ip(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))));

        // 公共IPv4地址
        assert!(!is_private_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
        assert!(!is_private_ip(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
    }

    #[test]
    fn test_is_local_ip() {
        assert!(is_local_ip(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))));
        assert!(is_local_ip(IpAddr::V6(Ipv6Addr::from_str("::1").unwrap())));
        
        assert!(!is_local_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    }

    #[test]
    fn test_format_ip_addr() {
        let ipv4 = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1));
        assert_eq!(format_ip_addr(ipv4), "192.168.1.1");

        let ipv6 = IpAddr::V6(Ipv6Addr::from_str("::1").unwrap());
        assert_eq!(format_ip_addr(ipv6), "[::1]");
    }

    #[test]
    fn test_get_default_bind_addr() {
        let addr = get_default_bind_addr(8080);
        assert_eq!(addr.port(), 8080);
        assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)));
    }

    #[test]
    fn test_is_valid_port() {
        assert!(is_valid_port(80));
        assert!(is_valid_port(8080));
        assert!(is_valid_port(65535));
        assert!(!is_valid_port(0));
    }

    #[test]
    fn test_is_privileged_port() {
        assert!(is_privileged_port(80));
        assert!(is_privileged_port(443));
        assert!(is_privileged_port(53));
        assert!(!is_privileged_port(8080));
        assert!(!is_privileged_port(9000));
    }
}
