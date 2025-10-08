//! 系统监控器
//! 
//! 监控系统资源使用情况和健康状态

use std::time::{Duration, Instant};
use serde::{Serialize, Deserialize};
use tokio::time::interval;
use tracing::{info, warn, error, debug};
use anyhow::Result;

/// 系统监控器
#[derive(Debug)]
pub struct SystemMonitor {
    /// 配置
    config: MonitorConfig,
    /// 监控数据
    metrics: SystemMetrics,
    /// 上次检查时间
    last_check: Instant,
    /// 告警状态
    alert_states: AlertStates,
}

/// 监控配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorConfig {
    /// 监控间隔
    pub check_interval: Duration,
    /// CPU使用率阈值
    pub cpu_threshold: f64,
    /// 内存使用率阈值
    pub memory_threshold: f64,
    /// DNS查询成功率阈值
    pub dns_success_rate_threshold: f64,
    /// 缓存命中率阈值
    pub cache_hit_rate_threshold: f64,
    /// 响应时间阈值（毫秒）
    pub response_time_threshold_ms: f64,
    /// 是否启用告警
    pub enable_alerts: bool,
}

/// 系统指标
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct SystemMetrics {
    /// CPU使用率（百分比）
    pub cpu_usage: f64,
    /// 内存使用率（百分比）
    pub memory_usage: f64,
    /// 磁盘使用率（百分比）
    pub disk_usage: f64,
    /// 网络接收字节数
    pub network_rx_bytes: u64,
    /// 网络发送字节数
    pub network_tx_bytes: u64,
    /// 系统负载
    pub load_average: f64,
    /// 进程数
    pub process_count: u32,
    /// 文件描述符使用数
    pub fd_count: u32,
    /// 检查时间
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// 健康检查结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheck {
    /// 组件名称
    pub component: String,
    /// 健康状态
    pub status: HealthStatus,
    /// 状态消息
    pub message: String,
    /// 检查时间
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// 响应时间
    pub response_time: Duration,
}

/// 健康状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    /// 健康
    Healthy,
    /// 警告
    Warning,
    /// 严重
    Critical,
    /// 未知
    Unknown,
}

/// 告警状态
#[derive(Debug, Default)]
struct AlertStates {
    cpu_alert_active: bool,
    memory_alert_active: bool,
    dns_success_rate_alert_active: bool,
    cache_hit_rate_alert_active: bool,
    response_time_alert_active: bool,
}

impl SystemMonitor {
    /// 创建新的系统监控器
    pub fn new(config: MonitorConfig) -> Self {
        Self {
            config,
            metrics: SystemMetrics::default(),
            last_check: Instant::now(),
            alert_states: AlertStates::default(),
        }
    }

    /// 启动监控
    pub async fn start_monitoring(&mut self) -> Result<()> {
        info!("🔍 启动系统监控");

        let mut interval = interval(self.config.check_interval);

        loop {
            interval.tick().await;
            
            if let Err(e) = self.perform_health_check().await {
                error!("健康检查失败: {}", e);
            }
        }
    }

    /// 执行健康检查
    pub async fn perform_health_check(&mut self) -> Result<Vec<HealthCheck>> {
        let start_time = Instant::now();
        debug!("🔍 开始健康检查");

        let mut checks = Vec::new();

        // 系统资源检查
        if let Ok(check) = self.check_system_resources().await {
            checks.push(check);
        }

        // DNS服务检查
        if let Ok(check) = self.check_dns_service().await {
            checks.push(check);
        }

        // 缓存系统检查
        if let Ok(check) = self.check_cache_system().await {
            checks.push(check);
        }

        // 网络连接检查
        if let Ok(check) = self.check_network_connectivity().await {
            checks.push(check);
        }

        let duration = start_time.elapsed();
        debug!("健康检查完成，耗时: {:?}", duration);

        // 处理告警
        if self.config.enable_alerts {
            self.process_alerts(&checks).await;
        }

        self.last_check = Instant::now();
        Ok(checks)
    }

    /// 检查系统资源
    async fn check_system_resources(&mut self) -> Result<HealthCheck> {
        let start_time = Instant::now();

        // 更新系统指标
        self.update_system_metrics().await?;

        let status = if self.metrics.cpu_usage > self.config.cpu_threshold 
            || self.metrics.memory_usage > self.config.memory_threshold {
            HealthStatus::Warning
        } else {
            HealthStatus::Healthy
        };

        let message = format!(
            "系统资源使用正常 - CPU: {:.1}%, 内存: {:.1}%",
            self.metrics.cpu_usage,
            self.metrics.memory_usage
        );

        Ok(HealthCheck {
            component: "系统资源".to_string(),
            status,
            message,
            timestamp: chrono::Utc::now(),
            response_time: start_time.elapsed(),
        })
    }

    /// 检查DNS服务
    async fn check_dns_service(&self) -> Result<HealthCheck> {
        let start_time = Instant::now();

        // 这里应该检查DNS服务的实际状态
        // 由于我们没有直接访问DNS服务器实例，这里模拟检查
        let dns_success_rate = 95.0; // 模拟值，实际应该从统计管理器获取

        let status = if dns_success_rate < self.config.dns_success_rate_threshold {
            HealthStatus::Critical
        } else if dns_success_rate < 98.0 {
            HealthStatus::Warning
        } else {
            HealthStatus::Healthy
        };

        let message = if dns_success_rate < self.config.dns_success_rate_threshold {
            format!("DNS查询成功率过低 - DNS查询成功率为 {:.1}%，低于阈值 {:.1}%", 
                   dns_success_rate, self.config.dns_success_rate_threshold)
        } else {
            format!("DNS服务运行正常 - 成功率: {:.1}%", dns_success_rate)
        };

        Ok(HealthCheck {
            component: "DNS服务".to_string(),
            status,
            message,
            timestamp: chrono::Utc::now(),
            response_time: start_time.elapsed(),
        })
    }

    /// 检查缓存系统
    async fn check_cache_system(&self) -> Result<HealthCheck> {
        let start_time = Instant::now();

        // 模拟缓存命中率检查
        let cache_hit_rate = 85.0; // 模拟值

        let status = if cache_hit_rate < self.config.cache_hit_rate_threshold {
            HealthStatus::Warning
        } else {
            HealthStatus::Healthy
        };

        let message = if cache_hit_rate < self.config.cache_hit_rate_threshold {
            format!("缓存命中率较低: {:.1}%", cache_hit_rate)
        } else {
            format!("缓存系统运行正常 - 命中率: {:.1}%", cache_hit_rate)
        };

        Ok(HealthCheck {
            component: "缓存系统".to_string(),
            status,
            message,
            timestamp: chrono::Utc::now(),
            response_time: start_time.elapsed(),
        })
    }

    /// 检查网络连接
    async fn check_network_connectivity(&self) -> Result<HealthCheck> {
        let start_time = Instant::now();

        // 这里可以实现实际的网络连接检查
        // 比如ping上游DNS服务器
        let network_ok = true; // 模拟值

        let status = if network_ok {
            HealthStatus::Healthy
        } else {
            HealthStatus::Critical
        };

        let message = if network_ok {
            "网络连接正常".to_string()
        } else {
            "网络连接异常".to_string()
        };

        Ok(HealthCheck {
            component: "网络连接".to_string(),
            status,
            message,
            timestamp: chrono::Utc::now(),
            response_time: start_time.elapsed(),
        })
    }

    /// 更新系统指标
    async fn update_system_metrics(&mut self) -> Result<()> {
        // 这里应该实现实际的系统指标收集
        // 由于跨平台兼容性问题，这里使用模拟数据
        
        self.metrics = SystemMetrics {
            cpu_usage: self.get_cpu_usage().await?,
            memory_usage: self.get_memory_usage().await?,
            disk_usage: self.get_disk_usage().await?,
            network_rx_bytes: 0, // 模拟值
            network_tx_bytes: 0, // 模拟值
            load_average: 0.5,   // 模拟值
            process_count: 100,  // 模拟值
            fd_count: 50,        // 模拟值
            timestamp: chrono::Utc::now(),
        };

        Ok(())
    }

    /// 获取CPU使用率
    async fn get_cpu_usage(&self) -> Result<f64> {
        // 这里应该实现实际的CPU使用率获取
        // 使用模拟数据
        Ok(15.5)
    }

    /// 获取内存使用率
    async fn get_memory_usage(&self) -> Result<f64> {
        // 这里应该实现实际的内存使用率获取
        // 使用模拟数据
        Ok(45.2)
    }

    /// 获取磁盘使用率
    async fn get_disk_usage(&self) -> Result<f64> {
        // 这里应该实现实际的磁盘使用率获取
        // 使用模拟数据
        Ok(60.8)
    }

    /// 处理告警
    async fn process_alerts(&mut self, checks: &[HealthCheck]) {
        for check in checks {
            match check.status {
                HealthStatus::Critical => {
                    error!("🚨 严重告警: {} - {}", check.component, check.message);
                }
                HealthStatus::Warning => {
                    warn!("⚠️ 警告: {} - {}", check.component, check.message);
                }
                HealthStatus::Healthy => {
                    info!("健康检查结果: {} - {}", check.component, check.message);
                }
                HealthStatus::Unknown => {
                    warn!("❓ 未知状态: {} - {}", check.component, check.message);
                }
            }
        }
    }

    /// 获取当前系统指标
    pub fn get_current_metrics(&self) -> SystemMetrics {
        self.metrics.clone()
    }

    /// 获取监控配置
    pub fn get_config(&self) -> &MonitorConfig {
        &self.config
    }

    /// 更新监控配置
    pub fn update_config(&mut self, config: MonitorConfig) {
        self.config = config;
        info!("📝 监控配置已更新");
    }

    /// 获取上次检查时间
    pub fn get_last_check_time(&self) -> Instant {
        self.last_check
    }
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            check_interval: Duration::from_secs(30),
            cpu_threshold: 80.0,
            memory_threshold: 85.0,
            dns_success_rate_threshold: 95.0,
            cache_hit_rate_threshold: 70.0,
            response_time_threshold_ms: 1000.0,
            enable_alerts: true,
        }
    }
}

impl std::fmt::Display for HealthStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HealthStatus::Healthy => write!(f, "Healthy"),
            HealthStatus::Warning => write!(f, "Warning"),
            HealthStatus::Critical => write!(f, "Critical"),
            HealthStatus::Unknown => write!(f, "Unknown"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_system_monitor_creation() {
        let config = MonitorConfig::default();
        let monitor = SystemMonitor::new(config);
        
        assert_eq!(monitor.config.cpu_threshold, 80.0);
        assert_eq!(monitor.config.memory_threshold, 85.0);
    }

    #[tokio::test]
    async fn test_health_check() {
        let config = MonitorConfig::default();
        let mut monitor = SystemMonitor::new(config);
        
        let checks = monitor.perform_health_check().await.unwrap();
        assert!(!checks.is_empty());
        
        // 检查是否包含所有组件
        let components: Vec<&str> = checks.iter().map(|c| c.component.as_str()).collect();
        assert!(components.contains(&"系统资源"));
        assert!(components.contains(&"DNS服务"));
        assert!(components.contains(&"缓存系统"));
        assert!(components.contains(&"网络连接"));
    }

    #[tokio::test]
    async fn test_system_metrics_update() {
        let config = MonitorConfig::default();
        let mut monitor = SystemMonitor::new(config);
        
        monitor.update_system_metrics().await.unwrap();
        
        let metrics = monitor.get_current_metrics();
        assert!(metrics.cpu_usage >= 0.0);
        assert!(metrics.memory_usage >= 0.0);
        assert!(metrics.disk_usage >= 0.0);
    }

    #[test]
    fn test_health_status_display() {
        assert_eq!(HealthStatus::Healthy.to_string(), "Healthy");
        assert_eq!(HealthStatus::Warning.to_string(), "Warning");
        assert_eq!(HealthStatus::Critical.to_string(), "Critical");
        assert_eq!(HealthStatus::Unknown.to_string(), "Unknown");
    }

    #[test]
    fn test_monitor_config_default() {
        let config = MonitorConfig::default();
        
        assert_eq!(config.check_interval, Duration::from_secs(30));
        assert_eq!(config.cpu_threshold, 80.0);
        assert_eq!(config.memory_threshold, 85.0);
        assert_eq!(config.dns_success_rate_threshold, 95.0);
        assert_eq!(config.cache_hit_rate_threshold, 70.0);
        assert_eq!(config.response_time_threshold_ms, 1000.0);
        assert!(config.enable_alerts);
    }

    #[tokio::test]
    async fn test_config_update() {
        let config = MonitorConfig::default();
        let mut monitor = SystemMonitor::new(config);
        
        let new_config = MonitorConfig {
            cpu_threshold: 90.0,
            memory_threshold: 95.0,
            ..MonitorConfig::default()
        };
        
        monitor.update_config(new_config);
        
        assert_eq!(monitor.get_config().cpu_threshold, 90.0);
        assert_eq!(monitor.get_config().memory_threshold, 95.0);
    }
}
