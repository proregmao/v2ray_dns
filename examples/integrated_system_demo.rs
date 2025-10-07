//! 集成系统演示程序
//! 
//! 演示端口管理器、iptables管理器、DNS管理器和信号处理器的协同工作

use anyhow::Result;
use smart_dns_server::system::{
    PortManager, IptablesManager, LinuxDnsManager, SignalHandler
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn, error};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 智能DNS分流服务器集成演示");
    info!("💡 演示所有系统组件的协同工作");
    
    // 第一步：端口管理
    info!("\n📡 第一步：智能端口选择");
    let mut port_manager = PortManager::new();
    let selected_port = port_manager.find_available_port().await?;
    let needs_redirect = port_manager.needs_iptables_redirect();
    
    info!("✅ 选择端口: {}", selected_port);
    info!("🔄 需要端口重定向: {}", needs_redirect);
    
    // 第二步：iptables管理
    info!("\n🔥 第二步：iptables端口重定向");
    let iptables_manager = Arc::new(Mutex::new(IptablesManager::new()));
    
    if needs_redirect {
        match iptables_manager.lock().await.setup_redirect(selected_port).await {
            Ok(_) => info!("✅ iptables重定向设置成功: 53 -> {}", selected_port),
            Err(e) => {
                warn!("⚠️  iptables重定向设置失败: {}", e);
                info!("💡 这是正常的，因为演示环境可能没有sudo权限");
            }
        }
    } else {
        info!("✅ 使用标准端口53，无需重定向");
    }
    
    // 第三步：DNS管理
    info!("\n🌐 第三步：DNS系统接管");
    let dns_manager = Arc::new(Mutex::new(LinuxDnsManager::new()?));
    
    info!("📊 DNS管理器状态: {:?}", dns_manager.lock().await.get_status());
    
    // 这里不实际接管DNS，只是演示
    info!("💡 DNS接管功能已准备就绪（演示模式不实际执行）");
    
    // 第四步：信号处理
    info!("\n🛡️  第四步：信号处理和优雅退出");
    let signal_handler = SignalHandler::new()
        .with_dns_manager(Arc::clone(&dns_manager))
        .with_iptables_manager(Arc::clone(&iptables_manager))
        .add_cleanup_callback(|| {
            info!("🧹 执行服务器关闭清理");
            Ok(())
        });
    
    info!("📊 信号处理器状态: {:?}", signal_handler.get_status().await);
    
    // 第五步：模拟服务器运行
    info!("\n🌟 第五步：智能DNS服务器运行");
    info!("📋 系统配置总结:");
    info!("  🔌 监听端口: {}", selected_port);
    info!("  🔄 端口重定向: {}", if needs_redirect { "启用" } else { "禁用" });
    info!("  🌐 DNS接管: 已准备");
    info!("  🛡️  信号处理: 已启用");
    
    // 创建模拟的DNS服务器任务
    let server_task = tokio::spawn(async move {
        info!("🚀 DNS服务器启动成功！");
        
        for i in 1..=5 {
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
            info!("📊 处理DNS查询 #{}: example{}.com -> 智能分流", i, i);
        }
        
        info!("🔄 演示完成，准备退出");
    });
    
    // 启动信号监听
    let signal_task = tokio::spawn(async move {
        if let Err(e) = signal_handler.start_monitoring().await {
            error!("❌ 信号监听失败: {}", e);
        }
    });
    
    info!("\n⚠️  按 Ctrl+C 可以测试优雅退出功能");
    info!("⏰ 或者等待5次DNS查询演示完成");
    
    // 等待任务完成
    tokio::select! {
        _ = server_task => {
            info!("🎯 DNS服务器演示完成");
        }
        _ = signal_task => {
            info!("🎯 收到退出信号，优雅退出完成");
        }
    }
    
    info!("\n🎉 智能DNS分流服务器演示结束");
    info!("📋 演示内容总结:");
    info!("  ✅ 智能端口选择和冲突检测");
    info!("  ✅ 自动iptables端口重定向");
    info!("  ✅ Linux DNS系统接管管理");
    info!("  ✅ 信号处理和优雅退出");
    info!("  ✅ 多组件协同工作");
    
    Ok(())
}
