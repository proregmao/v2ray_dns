//! DNS管理器演示程序
//! 
//! 演示Linux DNS管理器的功能

use anyhow::Result;
use smart_dns_server::system::LinuxDnsManager;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 Linux DNS管理器演示程序");
    
    // 创建DNS管理器
    let mut dns_manager = LinuxDnsManager::new()?;
    
    info!("📊 初始状态: {:?}", dns_manager.get_status());
    info!("🔧 DNS管理方式: {:?}", dns_manager.get_manager_type());
    
    // 显示当前DNS设置
    info!("\n🔍 检查当前DNS设置...");
    match dns_manager.verify_dns_setting().await {
        Ok(has_localhost) => {
            if has_localhost {
                info!("✅ 当前DNS已包含本地服务器");
            } else {
                info!("📋 当前DNS不包含本地服务器");
            }
        }
        Err(e) => {
            warn!("❌ 无法检查DNS设置: {}", e);
        }
    }
    
    // 测试DNS接管（需要sudo权限）
    info!("\n🔧 测试DNS接管功能...");
    match dns_manager.takeover_dns().await {
        Ok(_) => {
            info!("✅ DNS接管成功");
            info!("📊 接管后状态: {:?}", dns_manager.get_status());
            
            // 验证DNS设置
            match dns_manager.verify_dns_setting().await {
                Ok(true) => info!("✅ DNS设置验证成功"),
                Ok(false) => warn!("⚠️  DNS设置验证失败"),
                Err(e) => warn!("❌ DNS设置验证出错: {}", e),
            }
            
            // 显示备份信息
            if let Some(backup) = dns_manager.get_backup() {
                info!("📋 备份信息:");
                info!("  管理方式: {}", backup.manager_type);
                info!("  原始DNS服务器: {:?}", backup.original_nameservers);
                info!("  备份时间: {}", backup.backup_time);
            }
            
            // 等待一段时间（模拟DNS服务器运行）
            info!("\n🌐 模拟DNS服务器运行...");
            tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
            
            // 恢复DNS设置
            info!("\n🔄 恢复原始DNS设置...");
            match dns_manager.restore_dns().await {
                Ok(_) => {
                    info!("✅ DNS设置已恢复");
                    info!("📊 恢复后状态: {:?}", dns_manager.get_status());
                    
                    // 验证恢复结果
                    match dns_manager.verify_dns_setting().await {
                        Ok(false) => info!("✅ DNS恢复验证成功"),
                        Ok(true) => warn!("⚠️  DNS可能未完全恢复"),
                        Err(e) => warn!("❌ DNS恢复验证出错: {}", e),
                    }
                }
                Err(e) => {
                    warn!("❌ DNS恢复失败: {}", e);
                }
            }
        }
        Err(e) => {
            warn!("❌ DNS接管失败: {}", e);
            warn!("💡 提示: 需要sudo权限来管理系统DNS设置");
            warn!("💡 请使用: sudo cargo run --example dns_manager_demo");
        }
    }
    
    info!("🎉 DNS管理器演示完成！");
    Ok(())
}
