//! iptables管理器演示程序
//! 
//! 演示iptables端口重定向功能

use anyhow::Result;
use smart_dns_server::system::IptablesManager;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 iptables管理器演示程序");
    
    // 创建iptables管理器
    let mut iptables_manager = IptablesManager::new();
    
    info!("📊 初始状态: {:?}", iptables_manager.get_status());
    
    // 测试端口53（不需要重定向）
    info!("\n🧪 测试端口53（不需要重定向）...");
    match iptables_manager.setup_redirect(53).await {
        Ok(_) => {
            info!("✅ 端口53设置成功（无需重定向）");
        }
        Err(e) => {
            warn!("❌ 端口53设置失败: {}", e);
        }
    }
    
    // 测试端口8053（需要重定向）
    info!("\n🧪 测试端口8053（需要重定向）...");
    match iptables_manager.setup_redirect(8053).await {
        Ok(_) => {
            info!("✅ 端口8053重定向设置成功");
            info!("📊 当前状态: {:?}", iptables_manager.get_status());
            
            // 验证规则是否正确应用
            match iptables_manager.verify_rules().await {
                Ok(true) => info!("✅ 规则验证成功"),
                Ok(false) => warn!("⚠️  规则验证失败"),
                Err(e) => warn!("❌ 规则验证出错: {}", e),
            }
            
            // 清理规则
            info!("\n🧹 清理iptables规则...");
            match iptables_manager.cleanup_redirect().await {
                Ok(_) => {
                    info!("✅ 规则清理成功");
                    info!("📊 清理后状态: {:?}", iptables_manager.get_status());
                }
                Err(e) => {
                    warn!("❌ 规则清理失败: {}", e);
                }
            }
        }
        Err(e) => {
            warn!("❌ 端口8053重定向设置失败: {}", e);
            warn!("💡 提示: 需要sudo权限来管理iptables规则");
        }
    }
    
    // 测试禁用的管理器
    info!("\n🧪 测试禁用的iptables管理器...");
    let mut disabled_manager = IptablesManager::disabled();
    
    match disabled_manager.setup_redirect(9053).await {
        Ok(_) => {
            info!("✅ 禁用管理器正确跳过了重定向设置");
        }
        Err(e) => {
            warn!("❌ 禁用管理器出现意外错误: {}", e);
        }
    }
    
    info!("🎉 演示完成！");
    Ok(())
}
