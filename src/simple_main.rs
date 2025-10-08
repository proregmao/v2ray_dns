//! 简单DNS服务器主程序
//! 参考examples实现的简单可靠版本

use std::sync::Arc;
use clap::{Arg, Command};
use tokio::signal;
use tracing::{info, error};
use anyhow::{Result, Context};

use smart_dns_server::config::SmartDnsConfig;
use smart_dns_server::dns::simple_server::SimpleDnsServer;
use smart_dns_server::utils::logging;

#[tokio::main]
async fn main() -> Result<()> {
    // 解析命令行参数
    let matches = Command::new("smart-dns-server")
        .version("1.0.0")
        .about("基于v2rayN算法的智能DNS分流服务器")
        .arg(
            Arg::new("config")
                .short('c')
                .long("config")
                .value_name("FILE")
                .help("指定配置文件路径")
                .default_value("config/smart-dns.yaml")
        )
        .arg(
            Arg::new("log-level")
                .short('l')
                .long("log-level")
                .value_name("LEVEL")
                .help("设置日志级别")
                .default_value("info")
                .value_parser(["trace", "debug", "info", "warn", "error"])
        )
        .get_matches();

    let config_path = matches.get_one::<String>("config").unwrap();
    let log_level = matches.get_one::<String>("log-level").unwrap();

    // 初始化日志系统
    logging::init_logging()?;

    info!("🚀 智能DNS服务器启动中...");
    info!("📋 配置文件: {}", config_path);
    info!("🔧 日志级别: {}", log_level);

    // 加载配置文件
    info!("📋 加载配置文件: {}", config_path);
    let config = SmartDnsConfig::from_file(config_path)
        .context("加载配置文件失败")?;
    info!("✅ 配置文件加载成功");

    // 配置加载完成
    info!("✅ 配置加载完成");

    // 创建DNS服务器
    let mut dns_server = SimpleDnsServer::new(config).await
        .context("创建DNS服务器失败")?;

    // 设置信号处理
    let dns_server_arc = Arc::new(tokio::sync::Mutex::new(dns_server));
    let dns_server_clone = dns_server_arc.clone();

    // 启动信号处理任务
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                info!("📨 收到Ctrl+C信号");
                info!("🛑 正在停止DNS服务器...");
                
                let mut server = dns_server_clone.lock().await;
                if let Err(e) = server.stop().await {
                    error!("停止DNS服务器失败: {}", e);
                } else {
                    info!("✅ DNS服务器已停止");
                }
                
                info!("👋 智能DNS服务器已退出");
                std::process::exit(0);
            }
            Err(err) => {
                error!("监听Ctrl+C信号失败: {}", err);
            }
        }
    });

    // 启动DNS服务器
    info!("🎯 启动DNS服务器...");
    let mut server = dns_server_arc.lock().await;
    if let Err(e) = server.start().await {
        error!("DNS服务器启动失败: {}", e);
        
        // 尝试清理资源
        if let Err(cleanup_err) = server.stop().await {
            error!("清理资源失败: {}", cleanup_err);
        }
        
        // 执行网络回滚
        info!("🔄 执行网络回滚...");
        if let Err(rollback_err) = execute_network_rollback().await {
            error!("网络回滚失败: {}", rollback_err);
        }
        
        return Err(e);
    }

    Ok(())
}

/// 执行网络回滚
async fn execute_network_rollback() -> Result<()> {
    use tokio::process::Command;
    
    let output = Command::new("bash")
        .arg("scripts/network_rollback.sh")
        .output()
        .await
        .context("执行网络回滚脚本失败")?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("网络回滚脚本执行失败: {}", stderr));
    }
    
    info!("✅ 网络回滚完成");
    Ok(())
}
