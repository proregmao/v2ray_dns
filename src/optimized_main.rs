//! 优化的智能DNS服务器主程序
//! 
//! 集成所有优化功能的高性能DNS服务器

use std::sync::Arc;
use std::time::Duration;
use clap::{Arg, Command};
use tokio::signal;
use tokio::sync::RwLock;
use tokio::time::{interval, sleep};
use tracing::{info, warn, error};
use anyhow::{Result, Context};

use smart_dns_server::config::SmartDnsConfig;
use smart_dns_server::utils::logging;

use smart_dns_server::stats::metrics::StatsManager;
use smart_dns_server::dns::OptimizedDnsServer;
use smart_dns_server::dns::optimized_server::OptimizedServerConfig;

/// 应用程序状态
struct AppState {
    /// DNS服务器
    dns_server: Option<OptimizedDnsServer>,
    /// 配置
    config: SmartDnsConfig,
    /// 统计管理器
    stats: Arc<RwLock<StatsManager>>,
    /// 是否正在运行
    running: Arc<std::sync::atomic::AtomicBool>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // 解析命令行参数
    let matches = Command::new("smart-dns-server")
        .version("0.2.0")
        .author("Smart DNS Team")
        .about("Linux智能DNS分流服务器 - 优化版")
        .arg(
            Arg::new("config")
                .short('c')
                .long("config")
                .value_name("FILE")
                .help("配置文件路径")
                .default_value("config/smart-dns.yaml")
        )
        .arg(
            Arg::new("log-level")
                .short('l')
                .long("log-level")
                .value_name("LEVEL")
                .help("日志级别 (trace, debug, info, warn, error)")
                .default_value("info")
        )
        .arg(
            Arg::new("port")
                .short('p')
                .long("port")
                .value_name("PORT")
                .help("监听端口")
        )
        .arg(
            Arg::new("workers")
                .short('w')
                .long("workers")
                .value_name("NUM")
                .help("工作线程数")
        )
        .arg(
            Arg::new("cache-size")
                .long("cache-size")
                .value_name("SIZE")
                .help("缓存大小")
        )
        .arg(
            Arg::new("stats")
                .long("stats")
                .help("启用统计报告")
                .action(clap::ArgAction::SetTrue)
        )
        .get_matches();

    // 加载配置
    let config_path = matches.get_one::<String>("config").unwrap();
    let mut config = SmartDnsConfig::from_file(config_path)
        .context("加载配置文件失败")?;

    // 命令行参数覆盖配置
    if let Some(log_level) = matches.get_one::<String>("log-level") {
        config.logging.level = log_level.clone();
    }

    if let Some(port_str) = matches.get_one::<String>("port") {
        let port: u16 = port_str.parse().context("无效的端口号")?;
        config.server.preferred_ports.insert(0, port);
    }

    if let Some(workers_str) = matches.get_one::<String>("workers") {
        let workers: usize = workers_str.parse().context("无效的工作线程数")?;
        config.server.worker_threads = Some(workers);
    }

    if let Some(cache_size_str) = matches.get_one::<String>("cache-size") {
        let cache_size: usize = cache_size_str.parse().context("无效的缓存大小")?;
        config.cache.size = cache_size;
    }

    // 初始化日志系统
    logging::init_logging()?;

    info!("🚀 启动优化的智能DNS服务器 v0.2.0");
    info!("📖 配置文件: {}", config_path);
    info!("📊 工作线程: {}", config.server.worker_threads.unwrap_or_else(num_cpus::get));
    info!("🗄️ 缓存大小: {}", config.cache.size);

    // 创建应用程序状态
    let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let stats = Arc::new(RwLock::new(StatsManager::new()));
    
    let mut app_state = AppState {
        dns_server: None,
        config: config.clone(),
        stats: stats.clone(),
        running: running.clone(),
    };

    // 设置信号处理器
    setup_signal_handlers(running.clone()).await?;

    // 创建优化的DNS服务器配置
    let server_config = OptimizedServerConfig {
        listen_addr: format!("{}:{}", 
                           config.server.listen, 
                           config.server.preferred_ports[0]),
        worker_threads: config.server.worker_threads.unwrap_or_else(num_cpus::get),
        max_concurrent_queries: config.server.max_concurrent_queries.unwrap_or(1000),
        query_timeout: config.server.request_timeout,
        cache_size: config.cache.size,
        cache_ttl: config.cache.ttl,
        upstream_timeout: config.upstream.timeout,
        retry_count: config.upstream.retry_count as usize,
    };

    // 创建并启动DNS服务器
    let mut dns_server = OptimizedDnsServer::new(server_config).await
        .context("创建DNS服务器失败")?;

    app_state.dns_server = Some(dns_server);

    // 启动统计报告任务（如果启用）
    if matches.get_flag("stats") || config.monitoring.as_ref().map_or(false, |m| m.enabled) {
        start_stats_reporter(stats.clone(), running.clone()).await;
    }

    // 启动DNS服务器
    info!("🎯 启动DNS服务器...");
    if let Some(ref mut server) = app_state.dns_server {
        if let Err(e) = server.start().await {
            error!("❌ DNS服务器启动失败: {}", e);
            
            // 执行清理和回滚
            cleanup_and_rollback().await?;
            return Err(e);
        }
    }

    // 等待关闭信号
    while running.load(std::sync::atomic::Ordering::SeqCst) {
        sleep(Duration::from_millis(100)).await;
    }

    info!("🛑 正在关闭DNS服务器...");
    
    // 执行优雅关闭
    graceful_shutdown(&mut app_state).await?;

    info!("✅ DNS服务器已安全关闭");
    Ok(())
}

/// 设置信号处理器
async fn setup_signal_handlers(running: Arc<std::sync::atomic::AtomicBool>) -> Result<()> {
    let running_clone = running.clone();
    
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                info!("🛑 收到Ctrl+C信号，正在关闭服务器...");
                running_clone.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            Err(err) => {
                error!("❌ 监听Ctrl+C信号失败: {}", err);
            }
        }
    });

    // Unix信号处理
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        
        let running_clone = running.clone();
        tokio::spawn(async move {
            let mut sigterm = signal(SignalKind::terminate()).unwrap();
            let mut sigint = signal(SignalKind::interrupt()).unwrap();
            
            tokio::select! {
                _ = sigterm.recv() => {
                    info!("🛑 收到SIGTERM信号，正在关闭服务器...");
                }
                _ = sigint.recv() => {
                    info!("🛑 收到SIGINT信号，正在关闭服务器...");
                }
            }
            
            running_clone.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }

    Ok(())
}

/// 启动统计报告任务
async fn start_stats_reporter(
    stats: Arc<RwLock<StatsManager>>,
    running: Arc<std::sync::atomic::AtomicBool>,
) {
    tokio::spawn(async move {
        let mut interval = interval(Duration::from_secs(60));
        
        while running.load(std::sync::atomic::Ordering::SeqCst) {
            interval.tick().await;
            
            let stats_guard = stats.read().await;
            let uptime = stats_guard.get_uptime();
            
            info!("📊 DNS服务器统计报告:");
            info!("   运行时间: {:?}", uptime);
            info!("   总查询数: {}", stats_guard.get_total_queries());
            info!("   成功查询: {}", stats_guard.get_successful_queries());
            info!("   失败查询: {}", stats_guard.get_failed_queries());
            info!("   成功率: {:.2}%", stats_guard.get_success_rate());
            info!("   平均响应时间: {:.2}ms", stats_guard.get_avg_response_time_ms());
            info!("   QPS: {:.2}", stats_guard.get_total_queries() as f64 / uptime.as_secs_f64());
        }
    });
}

/// 优雅关闭
async fn graceful_shutdown(app_state: &mut AppState) -> Result<()> {
    info!("🔄 执行优雅关闭...");

    // 停止接受新请求
    app_state.running.store(false, std::sync::atomic::Ordering::SeqCst);

    // 等待现有请求完成
    sleep(Duration::from_secs(2)).await;

    // 打印最终统计信息
    let stats_guard = app_state.stats.read().await;
    info!("📊 最终统计信息:");
    info!("   总查询数: {}", stats_guard.get_total_queries());
    info!("   成功率: {:.2}%", stats_guard.get_success_rate());
    info!("   运行时间: {:?}", stats_guard.get_uptime());

    // 执行网络回滚
    cleanup_and_rollback().await?;

    Ok(())
}

/// 清理和回滚
async fn cleanup_and_rollback() -> Result<()> {
    info!("🔄 执行网络设置回滚...");

    // 执行网络回滚脚本
    let output = tokio::process::Command::new("bash")
        .arg("scripts/network_rollback.sh")
        .output()
        .await;

    match output {
        Ok(output) => {
            if output.status.success() {
                info!("✅ 网络回滚成功");
            } else {
                warn!("⚠️ 网络回滚脚本执行失败");
                warn!("stderr: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
        Err(e) => {
            warn!("⚠️ 执行网络回滚脚本失败: {}", e);
        }
    }

    Ok(())
}
