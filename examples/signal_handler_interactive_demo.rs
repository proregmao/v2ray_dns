//! 信号处理器交互式演示程序
//! 
//! 演示Ctrl+C信号处理和优雅退出功能

use anyhow::Result;
use smart_dns_server::system::{SignalHandler, LinuxDnsManager, IptablesManager};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 信号处理器交互式演示程序");
    info!("💡 按 Ctrl+C 测试优雅退出功能");
    info!("⏰ 程序将持续运行直到收到信号");
    
    // 创建管理器
    let dns_manager = Arc::new(Mutex::new(LinuxDnsManager::new()?));
    let iptables_manager = Arc::new(Mutex::new(IptablesManager::disabled()));
    
    // 创建信号处理器
    let signal_handler = SignalHandler::new()
        .with_dns_manager(Arc::clone(&dns_manager))
        .with_iptables_manager(Arc::clone(&iptables_manager))
        .add_cleanup_callback(|| {
            info!("🧹 执行自定义清理回调");
            Ok(())
        });
    
    info!("📊 信号处理器状态: {:?}", signal_handler.get_status().await);
    
    // 模拟一些初始化操作
    info!("\n🔧 模拟系统初始化...");
    info!("✅ 端口选择完成: 8053");
    info!("✅ iptables规则设置完成");
    info!("✅ DNS接管完成");
    
    info!("\n🌐 智能DNS服务器正在运行...");
    info!("📋 功能说明:");
    info!("  - 监听SIGINT (Ctrl+C) 和SIGTERM信号");
    info!("  - 自动清理iptables规则");
    info!("  - 自动恢复DNS设置");
    info!("  - 执行自定义清理回调");
    info!("\n⚠️  现在按 Ctrl+C 来测试优雅退出功能！");
    
    // 创建一个持续运行的服务器任务
    let server_task = tokio::spawn(async {
        let mut counter = 0;
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
            counter += 1;
            info!("📊 DNS查询处理中... ({})", counter);
        }
    });
    
    // 启动信号监听
    let signal_task = tokio::spawn(async move {
        if let Err(e) = signal_handler.start_monitoring().await {
            warn!("❌ 信号监听失败: {}", e);
        }
    });
    
    // 等待任务完成
    tokio::select! {
        _ = server_task => {
            info!("🎯 服务器任务完成");
        }
        _ = signal_task => {
            info!("🎯 信号处理完成");
        }
    }
    
    info!("🎉 演示程序结束");
    Ok(())
}
