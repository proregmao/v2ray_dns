//! 测试网络改进功能
//! 
//! 验证基于AdGuardHome实现的网络处理改进

use std::net::{IpAddr, Ipv4Addr};
use anyhow::Result;
use tracing::{info, warn};

use crate::utils::network::{
    get_valid_network_interfaces, 
    collect_all_interface_addresses,
    resolve_bind_addresses,
    is_private_ip,
    is_local_ip,
};

/// 测试网络接口获取功能
pub async fn test_network_interfaces() -> Result<()> {
    info!("🧪 测试网络接口获取功能...");
    
    // 测试获取网络接口
    match get_valid_network_interfaces() {
        Ok(interfaces) => {
            info!("✅ 成功获取 {} 个网络接口", interfaces.len());
            
            for iface in &interfaces {
                info!("接口: {} (UP: {})", iface.name, iface.is_up);
                for addr in &iface.addresses {
                    let addr_info = format!(
                        "{} (私有: {}, 本地: {})", 
                        addr, 
                        is_private_ip(*addr), 
                        is_local_ip(*addr)
                    );
                    info!("  地址: {}", addr_info);
                }
            }
        },
        Err(e) => {
            warn!("❌ 获取网络接口失败: {}", e);
        }
    }
    
    Ok(())
}

/// 测试地址收集功能
pub async fn test_address_collection() -> Result<()> {
    info!("🧪 测试地址收集功能...");
    
    match collect_all_interface_addresses() {
        Ok(addresses) => {
            info!("✅ 收集到 {} 个接口地址", addresses.len());
            for addr in &addresses {
                info!("  地址: {}", addr);
            }
        },
        Err(e) => {
            warn!("❌ 收集接口地址失败: {}", e);
        }
    }
    
    Ok(())
}

/// 测试地址解析功能
pub async fn test_address_resolution() -> Result<()> {
    info!("🧪 测试地址解析功能...");
    
    let test_cases = vec![
        ("127.0.0.1", 53),
        ("0.0.0.0", 53),
        ("192.168.1.100", 9053),
        ("::", 53),
    ];
    
    for (bind_addr, port) in test_cases {
        info!("测试绑定地址: {}:{}", bind_addr, port);
        
        match resolve_bind_addresses(bind_addr, port) {
            Ok(addresses) => {
                info!("  ✅ 解析成功，得到 {} 个地址", addresses.len());
                for addr in &addresses {
                    info!("    📍 {}", addr);
                }
            },
            Err(e) => {
                warn!("  ❌ 解析失败: {}", e);
            }
        }
    }
    
    Ok(())
}

/// 测试IP地址分类功能
pub async fn test_ip_classification() -> Result<()> {
    info!("🧪 测试IP地址分类功能...");
    
    let test_ips = vec![
        IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),      // 本地回环
        IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)),        // 未指定
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)),    // 私有地址
        IpAddr::V4(Ipv4Addr::new(169, 254, 1, 1)),    // Link-local
        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),        // 公网地址
    ];
    
    for ip in test_ips {
        let classification = format!(
            "{} - 私有: {}, 本地: {}, 未指定: {}",
            ip,
            is_private_ip(ip),
            is_local_ip(ip),
            ip.is_unspecified()
        );
        info!("  {}", classification);
    }
    
    Ok(())
}

/// 运行所有网络测试
pub async fn run_network_tests() -> Result<()> {
    info!("🚀 开始网络功能测试...");
    
    test_network_interfaces().await?;
    test_address_collection().await?;
    test_address_resolution().await?;
    test_ip_classification().await?;
    
    info!("✅ 网络功能测试完成");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio;
    
    #[tokio::test]
    async fn test_network_improvements() {
        // 初始化日志
        let _ = tracing_subscriber::fmt::init();
        
        // 运行测试
        if let Err(e) = run_network_tests().await {
            panic!("网络测试失败: {}", e);
        }
    }
    
    #[test]
    fn test_ip_utilities() {
        use std::net::{IpAddr, Ipv4Addr};
        
        // 测试本地地址检测
        let localhost = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert!(is_local_ip(localhost));
        
        // 测试私有地址检测
        let private_ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1));
        assert!(is_private_ip(private_ip));
        
        // 测试公网地址
        let public_ip = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
        assert!(!is_private_ip(public_ip));
        assert!(!is_local_ip(public_ip));
    }
}
