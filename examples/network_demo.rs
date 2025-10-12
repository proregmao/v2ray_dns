//! 网络改进功能演示
//! 
//! 展示基于AdGuardHome实现的网络处理改进

use std::time::Duration;
use anyhow::Result;
use tracing::{info, warn, error};
use tokio::time::sleep;

use smart_dns_server::utils::network::{
    get_valid_network_interfaces,
    resolve_bind_addresses,
    collect_all_interface_addresses,
};
use smart_dns_server::system::SystemProblemSolver;
use smart_dns_server::config::SmartDnsConfig;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt::init();

    println!("🚀 智能DNS服务器网络改进演示");
    println!("📋 基于AdGuardHome的网络处理实现");

    info!("🚀 智能DNS服务器网络改进演示");
    info!("📋 基于AdGuardHome的网络处理实现");

    // 演示1: 网络接口发现
    println!("开始演示1: 网络接口发现");
    demo_network_interface_discovery().await?;
    
    // 演示2: 智能地址绑定
    println!("开始演示2: 智能地址绑定");
    demo_smart_address_binding().await?;
    
    // 演示3: systemd-resolved处理
    demo_systemd_resolved_handling().await?;
    
    // 演示4: 地址解析对比
    demo_address_resolution_comparison().await?;
    
    info!("✅ 演示完成");
    Ok(())
}

/// 演示网络接口发现功能
async fn demo_network_interface_discovery() -> Result<()> {
    info!("\n🌐 === 网络接口发现演示 ===");
    println!("开始调用 get_valid_network_interfaces()...");

    match get_valid_network_interfaces() {
        Ok(interfaces) => {
            println!("成功获取到 {} 个网络接口", interfaces.len());
            info!("✅ 发现 {} 个有效网络接口", interfaces.len());

            // 只显示前几个接口的基本信息，避免输出过多
            for (i, iface) in interfaces.iter().take(5).enumerate() {
                let status_icon = if iface.is_up { "🟢" } else { "🔴" };
                println!("{}. {} 接口: {} {} ({}个地址)",
                    i + 1, status_icon, iface.name,
                    if iface.is_up { "(UP)" } else { "(DOWN)" },
                    iface.addresses.len()
                );

                // 只显示第一个地址
                if let Some(addr) = iface.addresses.first() {
                    let addr_type = match addr {
                        std::net::IpAddr::V4(ipv4) => {
                            if ipv4.is_loopback() {
                                "🏠 本地回环"
                            } else if ipv4.is_private() {
                                "🏢 私有地址"
                            } else {
                                "🌍 公网地址"
                            }
                        },
                        std::net::IpAddr::V6(_) => "🔗 IPv6地址",
                    };
                    println!("   主要地址: {} ({})", addr, addr_type);
                }
            }

            if interfaces.len() > 5 {
                println!("   ... 还有 {} 个接口", interfaces.len() - 5);
            }
        },
        Err(e) => {
            println!("网络接口发现失败: {}", e);
            error!("❌ 网络接口发现失败: {}", e);
        }
    }

    println!("演示1完成，等待1秒...");
    sleep(Duration::from_secs(1)).await;
    println!("演示1结束");
    Ok(())
}

/// 演示智能地址绑定功能
async fn demo_smart_address_binding() -> Result<()> {
    info!("\n🎯 === 智能地址绑定演示 ===");
    
    let test_cases = vec![
        ("127.0.0.1", 53, "本地回环地址"),
        ("0.0.0.0", 53, "所有接口地址（AdGuardHome风格）"),
        ("192.168.1.100", 9053, "特定IP地址"),
        ("::", 53, "IPv6所有接口地址"),
    ];
    
    for (bind_addr, port, description) in test_cases {
        info!("🔍 测试: {} - {}", description, bind_addr);
        
        match resolve_bind_addresses(bind_addr, port) {
            Ok(addresses) => {
                if addresses.is_empty() {
                    warn!("  ⚠️ 未解析到任何地址");
                } else {
                    info!("  ✅ 解析成功，共 {} 个绑定地址:", addresses.len());
                    for (i, addr) in addresses.iter().enumerate() {
                        info!("    {}. 📍 {}", i + 1, addr);
                    }
                }
            },
            Err(e) => {
                error!("  ❌ 地址解析失败: {}", e);
            }
        }
        
        sleep(Duration::from_millis(500)).await;
    }
    
    Ok(())
}

/// 演示systemd-resolved处理
async fn demo_systemd_resolved_handling() -> Result<()> {
    info!("\n🔧 === systemd-resolved处理演示 ===");

    // 创建一个默认配置用于演示
    let config = Arc::new(SmartDnsConfig::default());
    let problem_solver = SystemProblemSolver::new(config);

    info!("🔍 检查systemd-resolved状态...");

    // 注意：这里只是演示，实际使用时需要root权限
    match problem_solver.detect_and_fix_all_problems().await {
        Ok(_) => {
            info!("✅ 系统问题检查完成");
            info!("📋 systemd-resolved处理策略:");
            info!("  1. 检测服务状态");
            info!("  2. 创建配置文件 /etc/systemd/resolved.conf.d/smart-dns.conf");
            info!("  3. 设置 DNS=127.0.0.1, DNSStubListener=no");
            info!("  4. 使用 reload-or-restart 重启服务");
            info!("  5. 创建 resolv.conf 符号链接");
        },
        Err(e) => {
            warn!("⚠️ 系统问题检查失败: {}", e);
            info!("💡 这通常是因为权限不足，实际部署时需要root权限");
        }
    }
    
    sleep(Duration::from_secs(1)).await;
    Ok(())
}

/// 演示地址解析对比
async fn demo_address_resolution_comparison() -> Result<()> {
    info!("\n📊 === 地址解析对比演示 ===");
    
    info!("🔄 传统方式 vs AdGuardHome风格:");
    
    // 传统方式：简单绑定
    info!("1️⃣ 传统方式:");
    info!("   绑定 0.0.0.0:53 → 仅绑定到 0.0.0.0:53");
    info!("   问题：客户端可能无法正确访问");
    
    // AdGuardHome风格：智能扩展
    info!("2️⃣ AdGuardHome风格（我们的实现）:");
    info!("   绑定 0.0.0.0:53 → 自动扩展到所有接口:");
    
    if let Ok(addresses) = collect_all_interface_addresses() {
        for (i, addr) in addresses.iter().enumerate() {
            info!("     {}. {}:53", i + 1, addr);
        }
        
        info!("   ✅ 优势：客户端可以通过任何接口地址访问DNS服务");
    } else {
        warn!("   ⚠️ 无法获取接口地址进行演示");
    }
    
    info!("\n🎯 实际应用场景:");
    info!("   📱 移动设备: 可通过WiFi接口地址访问");
    info!("   💻 有线设备: 可通过以太网接口地址访问");
    info!("   🌐 远程访问: 可通过公网接口地址访问（如果有）");
    
    sleep(Duration::from_secs(1)).await;
    Ok(())
}

/// 显示配置建议
fn show_configuration_recommendations() {
    info!("\n💡 === 配置建议 ===");
    
    info!("🏠 家庭环境:");
    info!("   listen: \"0.0.0.0\"  # 绑定所有接口");
    info!("   port: 53");
    info!("   systemd_resolved_strategy: \"configure\"");
    
    info!("🏢 服务器环境:");
    info!("   listen: \"0.0.0.0\"");
    info!("   port: 53");
    info!("   interface_filter:");
    info!("     exclude_patterns: [\"docker*\", \"veth*\"]");
    
    info!("🧪 开发测试:");
    info!("   listen: \"127.0.0.1\"  # 仅本地访问");
    info!("   port: 9053");
    info!("   systemd_resolved_strategy: \"ignore\"");
}



#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_demo_functions() {
        // 初始化日志
        let _ = tracing_subscriber::fmt::try_init();
        
        // 测试各个演示函数
        assert!(demo_network_interface_discovery().await.is_ok());
        assert!(demo_smart_address_binding().await.is_ok());
        assert!(demo_address_resolution_comparison().await.is_ok());
    }
}
