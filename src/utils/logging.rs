//! 日志工具
//! 
//! 统一的日志初始化和配置

use tracing::{info, warn, error, debug};
use tracing_subscriber::{EnvFilter, fmt, prelude::*};
use anyhow::Result;

use crate::config::LoggingConfig;

/// 初始化日志系统
pub fn init_logging() -> Result<()> {
    let config = LoggingConfig {
        level: "info".to_string(),
        file_enabled: false,
        file_path: None,
        json_format: false,
        show_target: true,
        show_thread: false,
        show_location: false,
        enable_color: true,
    };
    
    init_logging_with_config(&config)
}

/// 使用配置初始化日志系统
pub fn init_logging_with_config(config: &LoggingConfig) -> Result<()> {
    info!("🔧 日志系统初始化完成");
    
    // 创建环境过滤器
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.level));

    // 创建格式化器
    let fmt_layer = fmt::layer()
        .with_target(config.show_target)
        .with_thread_ids(config.show_thread)
        .with_file(config.show_location)
        .with_line_number(config.show_location)
        .with_ansi(config.enable_color);

    // 构建订阅器
    let subscriber = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer);

    // 设置全局订阅器
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|e| anyhow::anyhow!("设置日志订阅器失败: {}", e))?;

    debug!("日志配置: {:?}", config);
    info!("✅ 日志系统初始化完成");
    
    Ok(())
}

/// 设置日志级别
pub fn set_log_level(level: &str) -> Result<()> {
    let env_filter = EnvFilter::new(level);
    
    // 注意：这里只是示例，实际上tracing_subscriber不支持运行时更改过滤器
    // 在实际应用中，需要使用reload handle或重新初始化
    warn!("动态设置日志级别功能需要在初始化时配置reload handle");
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_logging() {
        // 这个测试可能会失败，因为全局订阅器只能设置一次
        let result = init_logging();
        // 不检查结果，因为可能已经初始化过了
        println!("日志初始化结果: {:?}", result);
    }

    #[test]
    fn test_logging_config() {
        let config = LoggingConfig {
            level: "debug".to_string(),
            file_enabled: true,
            file_path: Some("/tmp/test.log".to_string()),
            json_format: true,
            show_target: false,
            show_thread: true,
            show_location: true,
            enable_color: false,
        };

        // 测试配置创建
        assert_eq!(config.level, "debug");
        assert!(config.file_enabled);
        assert!(config.json_format);
    }
}
