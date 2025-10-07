//! 端口管理器演示程序
//! 
//! 演示端口管理器的功能

use anyhow::Result;
use smart_dns_server::system::PortManager;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 端口管理器演示程序");
    
    // 创建端口管理器
    let mut port_manager = PortManager::new();
    
    info!("📋 首选端口列表: {:?}", port_manager.get_preferred_ports());
    
    // 查找可用端口
    match port_manager.find_available_port().await {
        Ok(port) => {
            info!("✅ 找到可用端口: {}", port);
            
            if port_manager.needs_iptables_redirect() {
                warn!("⚠️  需要设置iptables重定向: 53 -> {}", port);
            } else {
                info!("✅ 使用标准DNS端口，无需重定向");
            }
            
            // 显示端口状态
            let status = port_manager.get_port_status();
            info!("📊 端口状态: {:?}", status);
        }
        Err(e) => {
            warn!("❌ 无法找到可用端口: {}", e);
        }
    }
    
    // 测试自定义端口列表
    info!("\n🔧 测试自定义端口列表...");
    let custom_ports = vec![8053, 9053, 10053];
    let mut custom_manager = PortManager::with_ports(custom_ports);
    
    match custom_manager.find_available_port().await {
        Ok(port) => {
            info!("✅ 自定义端口管理器找到端口: {}", port);
        }
        Err(e) => {
            warn!("❌ 自定义端口管理器失败: {}", e);
        }
    }
    
    info!("🎉 演示完成！");
    Ok(())
}
