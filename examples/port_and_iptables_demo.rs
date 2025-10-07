//! 端口管理器和iptables管理器协同工作演示
//! 
//! 演示完整的端口选择和重定向设置流程

use anyhow::Result;
use smart_dns_server::system::{PortManager, IptablesManager};
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 端口管理器和iptables管理器协同演示");
    
    // 创建管理器
    let mut port_manager = PortManager::new();
    let mut iptables_manager = IptablesManager::new();
    
    info!("📋 首选端口列表: {:?}", port_manager.get_preferred_ports());
    
    // 第一步：查找可用端口
    info!("\n🔍 第一步：查找可用端口...");
    let selected_port = match port_manager.find_available_port().await {
        Ok(port) => {
            info!("✅ 找到可用端口: {}", port);
            port
        }
        Err(e) => {
            warn!("❌ 无法找到可用端口: {}", e);
            return Err(e);
        }
    };
    
    // 第二步：根据端口情况设置iptables重定向
    info!("\n🔧 第二步：设置iptables重定向...");
    if port_manager.needs_iptables_redirect() {
        info!("需要设置iptables重定向: 53 -> {}", selected_port);
        
        match iptables_manager.setup_redirect(selected_port).await {
            Ok(_) => {
                info!("✅ iptables重定向设置成功");
                
                // 验证规则
                match iptables_manager.verify_rules().await {
                    Ok(true) => info!("✅ 规则验证成功"),
                    Ok(false) => warn!("⚠️  规则验证失败"),
                    Err(e) => warn!("❌ 规则验证出错: {}", e),
                }
            }
            Err(e) => {
                warn!("❌ iptables重定向设置失败: {}", e);
                warn!("💡 提示: 需要sudo权限来管理iptables规则");
            }
        }
    } else {
        info!("✅ 使用标准DNS端口，无需设置重定向");
    }
    
    // 第三步：显示最终状态
    info!("\n📊 第三步：显示最终状态...");
    let port_status = port_manager.get_port_status();
    let iptables_status = iptables_manager.get_status();
    
    info!("端口状态: {:?}", port_status);
    info!("iptables状态: {:?}", iptables_status);
    
    // 模拟DNS服务器运行
    info!("\n🌐 模拟DNS服务器运行...");
    info!("DNS服务器将监听端口: {}", selected_port);
    if iptables_status.rules_applied {
        info!("客户端查询53端口将自动重定向到: {}", selected_port);
    }
    
    // 等待一段时间（模拟服务器运行）
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    
    // 第四步：优雅清理
    info!("\n🧹 第四步：优雅清理...");
    if iptables_manager.is_rules_applied() {
        match iptables_manager.cleanup_redirect().await {
            Ok(_) => {
                info!("✅ iptables规则清理成功");
            }
            Err(e) => {
                warn!("❌ iptables规则清理失败: {}", e);
            }
        }
    }
    
    // 重置端口管理器状态
    port_manager.reset();
    info!("✅ 端口管理器状态已重置");
    
    info!("🎉 协同演示完成！");
    Ok(())
}
