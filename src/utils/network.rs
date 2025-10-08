//! 网络工具函数
//! 
//! 网络相关的实用工具

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use anyhow::{Result, Context};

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
