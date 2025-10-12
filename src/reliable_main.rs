//! 可靠的DNS服务器主程序
//! 包含完整的回滚机制和错误处理

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use clap::{Arg, Command};
use tokio::signal;
use tokio::sync::Mutex;
use tracing::{info, error, warn};
use anyhow::{Result, Context};

mod reliable_dns_server;
use reliable_dns_server::ReliableDnsServer;
use smart_dns_server::config::SmartDnsConfig;
use smart_dns_server::utils::logging;
use smart_dns_server::system::SystemProblemSolver;

/// 全局运行状态
static RUNNING: AtomicBool = AtomicBool::new(true);

#[tokio::main]
async fn main() -> Result<()> {
    // 解析命令行参数
    let matches = Command::new("reliable-dns-server")
        .version("1.0.0")
        .about("可靠的智能DNS分流服务器 - 基于examples实现")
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

    info!("🚀 可靠的智能DNS服务器启动中...");
    info!("📋 配置文件: {}", config_path);
    info!("🔧 日志级别: {}", log_level);

    // 设置恐慌处理器，确保在任何情况下都能回滚
    std::panic::set_hook(Box::new(|panic_info| {
        error!("🚨 程序发生恐慌: {}", panic_info);
        error!("🔄 执行紧急网络回滚...");
        
        // 执行紧急回滚
        if let Err(e) = std::process::Command::new("bash")
            .arg("scripts/network_rollback.sh")
            .output() {
            error!("紧急回滚失败: {}", e);
        } else {
            error!("✅ 紧急回滚完成");
        }
    }));

    // 加载配置文件
    let config = SmartDnsConfig::from_file(config_path)
        .unwrap_or_else(|e| {
            warn!("⚠️ 加载配置文件失败: {}，使用默认配置", e);
            SmartDnsConfig::default()
        });

    info!("📋 配置信息:");
    info!("   直连DNS: {:?}", config.upstream.direct_dns);
    info!("   远程DNS: {:?}", config.upstream.remote_dns);

    // 🔧 系统问题检测和自动修复
    let config_arc = Arc::new(config.clone());
    let problem_solver = SystemProblemSolver::new(config_arc.clone());

    info!("🔍 开始系统环境检测和自动修复...");
    if let Err(e) = problem_solver.detect_and_fix_all_problems().await {
        warn!("⚠️ 系统问题修复失败: {}", e);
        warn!("   程序将继续运行，但可能存在功能问题");
    } else {
        info!("✅ 系统环境检测和修复完成");
    }

    // 显示系统信息
    let system_info = problem_solver.get_system_info();
    info!("📊 系统状态:");
    info!("   systemd-resolved: {}", if system_info.systemd_resolved_active { "运行中" } else { "已停止" });
    info!("   端口53可用: {}", if system_info.port_53_available { "是" } else { "否" });
    info!("   DNS配置: {}", system_info.resolv_conf_content.lines().next().unwrap_or("未知"));
    info!("   缓存: {} (大小: {})",
          if config.cache.enabled { "启用" } else { "禁用" },
          config.cache.size);

    // 创建DNS服务器
    let dns_server = Arc::new(Mutex::new(
        ReliableDnsServer::new(config).await
            .context("创建DNS服务器失败")?
    ));

    let dns_server_clone = dns_server.clone();

    // 设置信号处理
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                info!("📨 收到Ctrl+C信号");
                info!("🛑 正在停止DNS服务器...");
                
                // 设置停止标志
                RUNNING.store(false, Ordering::SeqCst);
                
                // 执行网络回滚
                info!("🔄 执行网络回滚...");
                if let Err(e) = execute_network_rollback().await {
                    error!("网络回滚失败: {}", e);
                } else {
                    info!("✅ 网络回滚完成");
                }
                
                info!("👋 可靠DNS服务器已退出");
                std::process::exit(0);
            }
            Err(err) => {
                error!("监听Ctrl+C信号失败: {}", err);
            }
        }
    });

    // 启动DNS服务器
    info!("🎯 启动DNS服务器...");
    
    // 在单独的任务中运行DNS服务器
    let server_handle = {
        let dns_server = dns_server.clone();
        tokio::spawn(async move {
            let mut server = dns_server.lock().await;
            if let Err(e) = server.start().await {
                error!("DNS服务器运行失败: {}", e);
                
                // 设置停止标志
                RUNNING.store(false, Ordering::SeqCst);
                
                // 执行网络回滚
                error!("🔄 执行错误回滚...");
                if let Err(rollback_err) = execute_network_rollback().await {
                    error!("错误回滚失败: {}", rollback_err);
                } else {
                    error!("✅ 错误回滚完成");
                }
                
                std::process::exit(1);
            }
        })
    };

    // 等待服务器完成或收到停止信号
    tokio::select! {
        _ = server_handle => {
            warn!("DNS服务器任务已结束");
        }
        _ = wait_for_stop() => {
            info!("收到停止信号");
        }
    }

    // 执行最终清理
    info!("🧹 执行最终清理...");
    if let Err(e) = execute_network_rollback().await {
        error!("最终清理失败: {}", e);
    } else {
        info!("✅ 最终清理完成");
    }

    Ok(())
}

/// 等待停止信号
async fn wait_for_stop() {
    while RUNNING.load(Ordering::SeqCst) {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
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
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    info!("回滚脚本输出: {}", stdout);
    
    Ok(())
}

/// 测试网络连接
async fn test_network_connectivity() -> bool {
    use tokio::process::Command;
    
    // 测试基本网络连接
    let ping_result = Command::new("ping")
        .args(["-c", "1", "-W", "3", "8.8.8.8"])
        .output()
        .await;
    
    if let Ok(output) = ping_result {
        if output.status.success() {
            info!("✅ 网络连接测试通过");
            return true;
        }
    }
    
    warn!("⚠️ 网络连接测试失败");
    false
}

/// 测试DNS解析
async fn test_dns_resolution() -> bool {
    use tokio::process::Command;
    
    // 测试DNS解析
    let nslookup_result = Command::new("nslookup")
        .args(["google.com", "8.8.8.8"])
        .output()
        .await;
    
    if let Ok(output) = nslookup_result {
        if output.status.success() {
            info!("✅ DNS解析测试通过");
            return true;
        }
    }
    
    warn!("⚠️ DNS解析测试失败");
    false
}
