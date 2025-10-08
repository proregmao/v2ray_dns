//! 智能DNS服务器主程序
//! 
//! 基于v2rayN算法的智能DNS分流服务器

use std::sync::Arc;
use clap::{Arg, Command};
use tokio::signal;
use tracing::{info, error, warn};
use anyhow::{Result, Context};

use smart_dns_server::{
    config::{SmartDnsConfig, LoggingConfig},
    dns::server::SmartDnsServer,
    utils::logging,
    system::signal_handler::GracefulShutdown,
};

#[tokio::main]
async fn main() -> Result<()> {
    // 解析命令行参数
    let matches = Command::new("smart-dns-server")
        .version("1.0.0")
        .author("Smart DNS Server Team")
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
                .value_parser(["trace", "debug", "info", "warn", "error"])
                .default_value("info")
        )
        .get_matches();

    // 获取配置文件路径
    let config_path = matches.get_one::<String>("config").unwrap();
    let log_level = matches.get_one::<String>("log-level").unwrap();

    // 初始化日志系统
    let logging_config = LoggingConfig {
        level: log_level.clone(),
        file_enabled: false,
        file_path: None,
        json_format: false,
        show_target: true,
        show_thread: false,
        show_location: false,
        enable_color: true,
    };

    logging::init_logging_with_config(&logging_config)
        .context("初始化日志系统失败")?;

    info!("🚀 智能DNS服务器启动中...");
    info!("📋 配置文件: {}", config_path);
    info!("🔧 日志级别: {}", log_level);

    // 加载配置文件
    let config = load_config(config_path).await
        .context("加载配置文件失败")?;

    info!("📋 配置文件加载完成");
    info!("🔧 日志级别: {}", log_level);

    // 验证配置
    validate_config(&config)?;
    info!("✅ 智能DNS服务器配置验证完成！");

    // 创建优雅关闭管理器
    let shutdown = Arc::new(GracefulShutdown::new());
    let shutdown_clone = shutdown.clone();

    // 设置信号处理
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                info!("📡 收到Ctrl+C信号，开始优雅关闭...");
                shutdown_clone.trigger_shutdown().await;
            }
            Err(err) => {
                error!("❌ 监听Ctrl+C信号失败: {}", err);
            }
        }
    });

    // 创建并启动DNS服务器
    let mut dns_server = SmartDnsServer::with_config(9053, config).await
        .context("创建DNS服务器失败")?;

    // 启动服务器
    match dns_server.run().await {
        Ok(()) => {
            info!("✅ 智能DNS服务器正常退出");
        }
        Err(e) => {
            error!("❌ 智能DNS服务器运行失败: {}", e);
            return Err(e);
        }
    }

    info!("👋 智能DNS服务器已停止");
    Ok(())
}

/// 加载配置文件
async fn load_config(config_path: &str) -> Result<SmartDnsConfig> {
    info!("📋 加载配置文件: {}", config_path);

    // 检查配置文件是否存在
    if !std::path::Path::new(config_path).exists() {
        warn!("⚠️ 配置文件不存在: {}", config_path);
        info!("📋 使用默认配置");
        return Ok(SmartDnsConfig::default());
    }

    // 读取配置文件
    let config_content = tokio::fs::read_to_string(config_path).await
        .context(format!("读取配置文件失败: {}", config_path))?;

    // 解析YAML配置
    let config: SmartDnsConfig = serde_yaml::from_str(&config_content)
        .context(format!("解析配置文件失败: {}", config_path))?;

    info!("✅ 配置文件加载成功");
    Ok(config)
}

/// 验证配置
fn validate_config(config: &SmartDnsConfig) -> Result<()> {
    info!("🔍 验证配置...");

    // 验证服务器配置
    if config.server.preferred_ports.is_empty() {
        return Err(anyhow::anyhow!("服务器配置错误: 没有指定监听端口"));
    }

    // 验证上游DNS配置
    if config.upstream.direct_dns.is_empty() {
        return Err(anyhow::anyhow!("上游DNS配置错误: 没有配置直连DNS服务器"));
    }

    if config.upstream.remote_dns.is_empty() {
        return Err(anyhow::anyhow!("上游DNS配置错误: 没有配置远程DNS服务器"));
    }

    // 验证缓存配置
    if config.cache.enabled && config.cache.size == 0 {
        return Err(anyhow::anyhow!("缓存配置错误: 缓存大小不能为0"));
    }

    info!("✅ 配置验证通过");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_load_default_config() {
        let config = SmartDnsConfig::default();
        assert!(validate_config(&config).is_ok());
    }

    #[tokio::test]
    async fn test_load_nonexistent_config() {
        let result = load_config("nonexistent.yaml").await;
        assert!(result.is_ok()); // 应该返回默认配置
    }

    #[test]
    fn test_validate_config() {
        let mut config = SmartDnsConfig::default();
        
        // 正常配置应该通过验证
        assert!(validate_config(&config).is_ok());
        
        // 空端口列表应该失败
        config.server.preferred_ports.clear();
        assert!(validate_config(&config).is_err());
        
        // 恢复端口配置
        config.server.preferred_ports = vec![53, 5353, 8053, 9053];
        
        // 空直连DNS应该失败
        config.upstream.direct_dns.clear();
        assert!(validate_config(&config).is_err());
        
        // 恢复直连DNS配置
        config.upstream.direct_dns = vec!["223.5.5.5:53".to_string()];
        
        // 空远程DNS应该失败
        config.upstream.remote_dns.clear();
        assert!(validate_config(&config).is_err());
        
        // 恢复远程DNS配置
        config.upstream.remote_dns = vec!["1.1.1.1:53".to_string()];
        
        // 缓存大小为0应该失败
        config.cache.enabled = true;
        config.cache.size = 0;
        assert!(validate_config(&config).is_err());
    }
}
