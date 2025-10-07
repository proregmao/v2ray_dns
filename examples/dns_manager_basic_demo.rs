//! DNS管理器基础演示程序
//! 
//! 演示DNS管理器的基本功能（不需要实际修改系统DNS）

use anyhow::Result;
use smart_dns_server::system::{LinuxDnsManager, DnsManagerType};
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 Linux DNS管理器基础演示程序");
    
    // 创建DNS管理器
    let dns_manager = LinuxDnsManager::new()?;
    
    info!("📊 DNS管理器状态: {:?}", dns_manager.get_status());
    info!("🔧 检测到的DNS管理方式: {:?}", dns_manager.get_manager_type());
    
    // 显示不同DNS管理方式的特点
    match dns_manager.get_manager_type() {
        DnsManagerType::SystemdResolved => {
            info!("📋 SystemdResolved特点:");
            info!("  - 现代Linux发行版的默认DNS管理器");
            info!("  - 支持DNS over TLS和DNS over HTTPS");
            info!("  - 提供本地DNS缓存");
            info!("  - 使用127.0.0.53作为stub resolver");
        }
        DnsManagerType::NetworkManager => {
            info!("📋 NetworkManager特点:");
            info!("  - 桌面Linux环境常用的网络管理器");
            info!("  - 集成网络连接和DNS管理");
            info!("  - 支持多种网络配置");
        }
        DnsManagerType::ResolvConf => {
            info!("📋 传统resolv.conf特点:");
            info!("  - 最传统的DNS配置方式");
            info!("  - 直接编辑/etc/resolv.conf文件");
            info!("  - 简单直接，兼容性好");
        }
    }
    
    // 显示当前DNS设置
    info!("\n🔍 检查当前DNS设置...");
    match dns_manager.verify_dns_setting().await {
        Ok(has_localhost) => {
            if has_localhost {
                info!("✅ 当前DNS已包含本地服务器(127.0.0.1)");
            } else {
                info!("📋 当前DNS不包含本地服务器");
                info!("💡 这是正常状态，系统使用默认DNS服务器");
            }
        }
        Err(e) => {
            warn!("❌ 无法检查DNS设置: {}", e);
        }
    }
    
    // 显示DNS管理器的功能
    info!("\n🛠️  DNS管理器功能说明:");
    info!("  ✅ 自动检测DNS管理方式");
    info!("  ✅ 备份当前DNS设置");
    info!("  ✅ 设置本地DNS服务器(127.0.0.1)");
    info!("  ✅ 恢复原始DNS设置");
    info!("  ✅ 支持多种Linux DNS管理系统");
    
    info!("\n📋 使用场景:");
    info!("  🎯 智能DNS分流服务器启动时接管系统DNS");
    info!("  🎯 服务器停止时自动恢复原始DNS设置");
    info!("  🎯 确保用户无感知的DNS切换体验");
    
    info!("\n⚠️  注意事项:");
    info!("  🔐 需要sudo权限来修改系统DNS设置");
    info!("  💾 会自动备份原始DNS配置到用户主目录");
    info!("  🔄 程序异常退出时会提示手动恢复DNS");
    
    info!("\n🧪 要测试完整功能，请使用sudo权限运行:");
    info!("  sudo ./target/debug/examples/dns_manager_demo");
    
    info!("🎉 基础演示完成！");
    Ok(())
}
