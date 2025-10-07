use anyhow::Result;
use std::path::Path;
use tracing::{info, warn, error, debug};
use tracing_subscriber::{fmt, EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

/// 日志配置
#[derive(Debug, Clone)]
pub struct LoggingConfig {
    /// 日志级别
    pub level: String,
    /// 是否启用文件日志
    pub file_enabled: bool,
    /// 日志文件路径
    pub file_path: Option<String>,
    /// 是否启用JSON格式
    pub json_format: bool,
    /// 是否显示目标模块
    pub show_target: bool,
    /// 是否显示线程信息
    pub show_thread: bool,
    /// 是否显示文件和行号
    pub show_location: bool,
    /// 是否启用颜色
    pub enable_color: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            file_enabled: false,
            file_path: None,
            json_format: false,
            show_target: true,
            show_thread: false,
            show_location: false,
            enable_color: true,
        }
    }
}

/// 初始化日志系统
pub fn init_logging(config: &LoggingConfig) -> Result<()> {
    // 创建环境过滤器
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| {
            EnvFilter::new(format!("smart_dns_server={}", config.level))
        });

    let registry = tracing_subscriber::registry().with(env_filter);

    if config.json_format {
        // JSON格式日志
        let fmt_layer = fmt::layer()
            .json()
            .with_target(config.show_target)
            .with_thread_ids(config.show_thread)
            .with_thread_names(config.show_thread)
            .with_file(config.show_location)
            .with_line_number(config.show_location);

        registry.with(fmt_layer).init();
    } else {
        // 人类可读格式日志
        let fmt_layer = fmt::layer()
            .with_target(config.show_target)
            .with_thread_ids(config.show_thread)
            .with_thread_names(config.show_thread)
            .with_file(config.show_location)
            .with_line_number(config.show_location)
            .with_ansi(config.enable_color)
            .compact();

        registry.with(fmt_layer).init();
    }

    info!("🔧 日志系统初始化完成");
    debug!("日志配置: {:?}", config);
    
    Ok(())
}

/// 日志宏扩展
#[macro_export]
macro_rules! log_operation {
    ($level:ident, $operation:expr, $($arg:tt)*) => {
        tracing::$level!(
            operation = $operation,
            $($arg)*
        );
    };
}

#[macro_export]
macro_rules! log_error_with_context {
    ($error:expr, $context:expr) => {
        tracing::error!(
            error = %$error,
            error_type = $error.error_type(),
            recoverable = $error.is_recoverable(),
            should_retry = $error.should_retry(),
            context = $context,
            "操作失败"
        );
    };
}

#[macro_export]
macro_rules! log_performance {
    ($operation:expr, $duration:expr, $success:expr) => {
        if $success {
            tracing::info!(
                operation = $operation,
                duration_ms = $duration.as_millis() as u64,
                success = $success,
                "操作完成"
            );
        } else {
            tracing::warn!(
                operation = $operation,
                duration_ms = $duration.as_millis() as u64,
                success = $success,
                "操作失败"
            );
        }
    };
}

#[macro_export]
macro_rules! log_dns_query {
    ($domain:expr, $query_type:expr, $result:expr, $duration:expr) => {
        match $result {
            Ok(response) => {
                tracing::info!(
                    domain = $domain,
                    query_type = $query_type,
                    duration_ms = $duration.as_millis() as u64,
                    success = true,
                    "DNS查询成功"
                );
            }
            Err(ref error) => {
                tracing::warn!(
                    domain = $domain,
                    query_type = $query_type,
                    duration_ms = $duration.as_millis() as u64,
                    success = false,
                    error = %error,
                    "DNS查询失败"
                );
            }
        }
    };
}

#[macro_export]
macro_rules! log_cache_operation {
    ($cache_type:expr, $key:expr, $operation:expr, $hit:expr) => {
        tracing::debug!(
            cache_type = $cache_type,
            key = $key,
            operation = $operation,
            hit = $hit,
            "缓存操作"
        );
    };
}

#[macro_export]
macro_rules! log_system_resource {
    ($resource:expr, $usage:expr, $threshold:expr) => {
        if $usage > $threshold {
            tracing::warn!(
                resource = $resource,
                usage = $usage,
                threshold = $threshold,
                "系统资源使用率过高"
            );
        } else {
            tracing::debug!(
                resource = $resource,
                usage = $usage,
                threshold = $threshold,
                "系统资源使用正常"
            );
        }
    };
}

/// 日志工具函数
pub struct LogUtils;

impl LogUtils {
    /// 记录启动信息
    pub fn log_startup_info(version: &str, config_path: Option<&Path>) {
        info!("🚀 启动智能DNS分流服务器");
        info!("版本: {}", version);
        
        if let Some(path) = config_path {
            info!("配置文件: {}", path.display());
        } else {
            info!("使用默认配置");
        }
    }
    
    /// 记录组件初始化
    pub fn log_component_init(component: &str, success: bool) {
        if success {
            info!("✅ {} 初始化成功", component);
        } else {
            error!("❌ {} 初始化失败", component);
        }
    }
    
    /// 记录端口信息
    pub fn log_port_info(port: u16, is_preferred: bool) {
        if is_preferred {
            info!("🔌 使用首选端口: {}", port);
        } else {
            warn!("⚠️  使用备用端口: {}", port);
        }
    }
    
    /// 记录DNS服务器状态
    pub fn log_dns_server_status(listening: bool, address: &str, port: u16) {
        if listening {
            info!("🌐 DNS服务器正在监听: {}:{}", address, port);
        } else {
            error!("❌ DNS服务器启动失败: {}:{}", address, port);
        }
    }
    
    /// 记录统计信息
    pub fn log_stats_summary(
        total_queries: u64,
        success_rate: f64,
        avg_response_time: f64,
        cache_hit_rate: f64,
    ) {
        info!("📊 统计摘要:");
        info!("   总查询数: {}", total_queries);
        info!("   成功率: {:.1}%", success_rate * 100.0);
        info!("   平均响应时间: {:.2}ms", avg_response_time);
        info!("   缓存命中率: {:.1}%", cache_hit_rate * 100.0);
    }
    
    /// 记录错误恢复尝试
    pub fn log_recovery_attempt(error_type: &str, attempt: u32, max_attempts: u32) {
        warn!(
            "🔄 错误恢复尝试 {}/{}: {}",
            attempt, max_attempts, error_type
        );
    }
    
    /// 记录清理操作
    pub fn log_cleanup_operation(component: &str, success: bool) {
        if success {
            info!("🧹 {} 清理完成", component);
        } else {
            warn!("⚠️  {} 清理失败", component);
        }
    }
    
    /// 记录性能警告
    pub fn log_performance_warning(operation: &str, duration_ms: u64, threshold_ms: u64) {
        warn!(
            "⏱️  性能警告: {} 耗时 {}ms (阈值: {}ms)",
            operation, duration_ms, threshold_ms
        );
    }
    
    /// 记录配置变更
    pub fn log_config_change(key: &str, old_value: &str, new_value: &str) {
        info!(
            "🔧 配置变更: {} {} -> {}",
            key, old_value, new_value
        );
    }
    
    /// 记录健康检查结果
    pub fn log_health_check(component: &str, healthy: bool, details: Option<&str>) {
        if healthy {
            debug!("💚 健康检查通过: {}", component);
        } else {
            warn!(
                "💔 健康检查失败: {} - {}",
                component,
                details.unwrap_or("无详细信息")
            );
        }
    }
}

/// 性能监控日志
pub struct PerformanceLogger {
    operation: String,
    start_time: std::time::Instant,
}

impl PerformanceLogger {
    /// 开始性能监控
    pub fn start(operation: impl Into<String>) -> Self {
        let operation = operation.into();
        debug!("⏱️  开始操作: {}", operation);
        
        Self {
            operation,
            start_time: std::time::Instant::now(),
        }
    }
    
    /// 结束性能监控
    pub fn finish(self, success: bool) {
        let duration = self.start_time.elapsed();
        log_performance!(self.operation, duration, success);
    }
    
    /// 结束性能监控并返回结果
    pub fn finish_with_result<T, E>(self, result: &Result<T, E>) -> std::time::Duration
    where
        E: std::fmt::Display,
    {
        let duration = self.start_time.elapsed();
        let success = result.is_ok();
        log_performance!(self.operation, duration, success);
        duration
    }
}
