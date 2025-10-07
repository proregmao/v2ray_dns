//! 系统监控模块
//! 
//! 提供实时系统监控、健康检查和告警功能

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::RwLock;
use tokio::time::interval;
use tracing::{debug, info, warn, error};
use serde::{Deserialize, Serialize};

use super::metrics::{StatsManager, PerformanceMetrics};

/// 健康检查状态
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

/// 健康检查结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckResult {
    /// 组件名称
    pub component: String,
    /// 健康状态
    pub status: HealthStatus,
    /// 状态消息
    pub message: String,
    /// 检查时间
    pub timestamp: SystemTime,
    /// 响应时间（毫秒）
    pub response_time_ms: u64,
}

/// 告警级别
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AlertLevel {
    /// 信息
    Info,
    /// 警告
    Warning,
    /// 错误
    Error,
    /// 严重
    Critical,
}

/// 告警信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    /// 告警ID
    pub id: String,
    /// 告警级别
    pub level: AlertLevel,
    /// 告警标题
    pub title: String,
    /// 告警消息
    pub message: String,
    /// 组件名称
    pub component: String,
    /// 告警时间
    pub timestamp: SystemTime,
    /// 是否已确认
    pub acknowledged: bool,
}

/// 监控配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorConfig {
    /// 监控间隔（秒）
    pub monitor_interval_seconds: u64,
    /// 健康检查超时（秒）
    pub health_check_timeout_seconds: u64,
    /// 历史数据保留时间（小时）
    pub history_retention_hours: u64,
    /// CPU使用率告警阈值（百分比）
    pub cpu_alert_threshold: f64,
    /// 内存使用率告警阈值（百分比）
    pub memory_alert_threshold: f64,
    /// 响应时间告警阈值（毫秒）
    pub response_time_alert_threshold: u64,
    /// 成功率告警阈值（百分比）
    pub success_rate_alert_threshold: f64,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            monitor_interval_seconds: 30,
            health_check_timeout_seconds: 5,
            history_retention_hours: 24,
            cpu_alert_threshold: 80.0,
            memory_alert_threshold: 85.0,
            response_time_alert_threshold: 1000,
            success_rate_alert_threshold: 95.0,
        }
    }
}

/// 系统监控器
pub struct SystemMonitor {
    /// 统计管理器
    stats_manager: Arc<RwLock<StatsManager>>,
    /// 监控配置
    config: MonitorConfig,
    /// 健康检查结果历史
    health_history: VecDeque<HealthCheckResult>,
    /// 告警历史
    alert_history: VecDeque<Alert>,
    /// 性能指标历史
    performance_history: VecDeque<(SystemTime, PerformanceMetrics)>,
    /// 监控开始时间
    start_time: Instant,
    /// 最大历史记录数量
    max_history_size: usize,
}

impl SystemMonitor {
    /// 创建新的系统监控器
    pub fn new(stats_manager: Arc<RwLock<StatsManager>>, config: MonitorConfig) -> Self {
        Self {
            stats_manager,
            config,
            health_history: VecDeque::new(),
            alert_history: VecDeque::new(),
            performance_history: VecDeque::new(),
            start_time: Instant::now(),
            max_history_size: 1000,
        }
    }

    /// 启动监控
    pub async fn start_monitoring(&mut self) {
        info!("启动系统监控，监控间隔: {}秒", self.config.monitor_interval_seconds);
        
        let mut interval = interval(Duration::from_secs(self.config.monitor_interval_seconds));
        
        loop {
            interval.tick().await;
            
            // 执行健康检查
            self.perform_health_checks().await;
            
            // 检查告警条件
            self.check_alert_conditions().await;
            
            // 清理过期数据
            self.cleanup_expired_data().await;
        }
    }

    /// 执行健康检查
    pub async fn perform_health_checks(&mut self) {
        debug!("执行健康检查");
        
        let start_time = Instant::now();
        
        // 检查DNS服务健康状态
        let dns_health = self.check_dns_service_health().await;
        self.add_health_result(dns_health);
        
        // 检查上游DNS健康状态
        let upstream_health = self.check_upstream_dns_health().await;
        self.add_health_result(upstream_health);
        
        // 检查缓存系统健康状态
        let cache_health = self.check_cache_system_health().await;
        self.add_health_result(cache_health);
        
        // 检查系统资源健康状态
        let system_health = self.check_system_resources_health().await;
        self.add_health_result(system_health);
        
        let check_duration = start_time.elapsed();
        debug!("健康检查完成，耗时: {:?}", check_duration);
    }

    /// 检查DNS服务健康状态
    async fn check_dns_service_health(&self) -> HealthCheckResult {
        let start_time = Instant::now();
        let stats = self.stats_manager.read().await;
        
        let total_queries = stats.dns_query_stats.total_queries;
        let success_rate = if total_queries > 0 {
            stats.dns_query_stats.successful_queries as f64 / total_queries as f64
        } else {
            1.0 // 如果没有查询，认为是健康的
        };
        
        let avg_response_time = stats.dns_query_stats.avg_response_time_ms;
        
        let (status, message) = if success_rate < 0.8 {
            (HealthStatus::Critical, format!("DNS服务成功率过低: {:.1}%", success_rate * 100.0))
        } else if success_rate < 0.95 {
            (HealthStatus::Warning, format!("DNS服务成功率较低: {:.1}%", success_rate * 100.0))
        } else if avg_response_time > 500.0 {
            (HealthStatus::Warning, format!("DNS服务响应时间较慢: {:.1}ms", avg_response_time))
        } else {
            (HealthStatus::Healthy, "DNS服务运行正常".to_string())
        };
        
        HealthCheckResult {
            component: "DNS服务".to_string(),
            status,
            message,
            timestamp: SystemTime::now(),
            response_time_ms: start_time.elapsed().as_millis() as u64,
        }
    }

    /// 检查上游DNS健康状态
    async fn check_upstream_dns_health(&self) -> HealthCheckResult {
        let start_time = Instant::now();
        let stats = self.stats_manager.read().await;
        
        let unhealthy_servers: Vec<_> = stats.upstream_dns_stats.values()
            .filter(|server| !server.is_healthy)
            .collect();
        
        let total_servers = stats.upstream_dns_stats.len();
        let healthy_servers = total_servers - unhealthy_servers.len();
        
        let (status, message) = if unhealthy_servers.len() == total_servers && total_servers > 0 {
            (HealthStatus::Critical, "所有上游DNS服务器不可用".to_string())
        } else if unhealthy_servers.len() > total_servers / 2 {
            (HealthStatus::Warning, format!("{}个上游DNS服务器不可用", unhealthy_servers.len()))
        } else if !unhealthy_servers.is_empty() {
            (HealthStatus::Warning, format!("{}个上游DNS服务器不可用", unhealthy_servers.len()))
        } else {
            (HealthStatus::Healthy, format!("所有{}个上游DNS服务器正常", healthy_servers))
        };
        
        HealthCheckResult {
            component: "上游DNS".to_string(),
            status,
            message,
            timestamp: SystemTime::now(),
            response_time_ms: start_time.elapsed().as_millis() as u64,
        }
    }

    /// 检查缓存系统健康状态
    async fn check_cache_system_health(&self) -> HealthCheckResult {
        let start_time = Instant::now();
        let stats = self.stats_manager.read().await;
        
        let dns_hit_rate = stats.cache_stats.dns_cache.hit_rate;
        let classification_hit_rate = stats.cache_stats.classification_cache.hit_rate;
        let geoip_hit_rate = stats.cache_stats.geoip_cache.hit_rate;
        
        let avg_hit_rate = (dns_hit_rate + classification_hit_rate + geoip_hit_rate) / 3.0;
        
        let (status, message) = if avg_hit_rate < 0.3 {
            (HealthStatus::Warning, format!("缓存命中率较低: {:.1}%", avg_hit_rate * 100.0))
        } else if avg_hit_rate < 0.6 {
            (HealthStatus::Warning, format!("缓存命中率中等: {:.1}%", avg_hit_rate * 100.0))
        } else {
            (HealthStatus::Healthy, format!("缓存系统运行正常，命中率: {:.1}%", avg_hit_rate * 100.0))
        };
        
        HealthCheckResult {
            component: "缓存系统".to_string(),
            status,
            message,
            timestamp: SystemTime::now(),
            response_time_ms: start_time.elapsed().as_millis() as u64,
        }
    }

    /// 检查系统资源健康状态
    async fn check_system_resources_health(&self) -> HealthCheckResult {
        let start_time = Instant::now();
        let stats = self.stats_manager.read().await;
        
        let cpu_usage = stats.system_stats.cpu_usage_percent;
        let memory_usage = stats.system_stats.memory_usage_percent;
        
        let (status, message) = if cpu_usage > 90.0 || memory_usage > 90.0 {
            (HealthStatus::Critical, format!("系统资源使用率过高 - CPU: {:.1}%, 内存: {:.1}%", cpu_usage, memory_usage))
        } else if cpu_usage > self.config.cpu_alert_threshold || memory_usage > self.config.memory_alert_threshold {
            (HealthStatus::Warning, format!("系统资源使用率较高 - CPU: {:.1}%, 内存: {:.1}%", cpu_usage, memory_usage))
        } else {
            (HealthStatus::Healthy, format!("系统资源使用正常 - CPU: {:.1}%, 内存: {:.1}%", cpu_usage, memory_usage))
        };
        
        HealthCheckResult {
            component: "系统资源".to_string(),
            status,
            message,
            timestamp: SystemTime::now(),
            response_time_ms: start_time.elapsed().as_millis() as u64,
        }
    }

    /// 添加健康检查结果
    fn add_health_result(&mut self, result: HealthCheckResult) {
        debug!("健康检查结果: {} - {:?} - {}", result.component, result.status, result.message);
        
        self.health_history.push_back(result);
        
        // 限制历史记录大小
        while self.health_history.len() > self.max_history_size {
            self.health_history.pop_front();
        }
    }

    /// 检查告警条件
    pub async fn check_alert_conditions(&mut self) {
        let (metrics, memory_percent) = {
            let stats = self.stats_manager.read().await;
            let metrics = stats.get_performance_metrics();
            let memory_percent = stats.system_stats.memory_usage_percent;
            (metrics, memory_percent)
        };

        // 检查CPU使用率告警
        if metrics.cpu_usage_percent > self.config.cpu_alert_threshold {
            self.create_alert(
                AlertLevel::Warning,
                "CPU使用率过高".to_string(),
                format!("CPU使用率达到 {:.1}%，超过阈值 {:.1}%",
                    metrics.cpu_usage_percent, self.config.cpu_alert_threshold),
                "系统资源".to_string(),
            );
        }

        // 检查内存使用率告警
        if metrics.memory_usage_mb > 0.0 {
            if memory_percent > self.config.memory_alert_threshold {
                self.create_alert(
                    AlertLevel::Warning,
                    "内存使用率过高".to_string(),
                    format!("内存使用率达到 {:.1}%，超过阈值 {:.1}%",
                        memory_percent, self.config.memory_alert_threshold),
                    "系统资源".to_string(),
                );
            }
        }

        // 检查响应时间告警
        if metrics.avg_response_time_ms > self.config.response_time_alert_threshold as f64 {
            self.create_alert(
                AlertLevel::Warning,
                "DNS响应时间过长".to_string(),
                format!("平均响应时间达到 {:.1}ms，超过阈值 {}ms",
                    metrics.avg_response_time_ms, self.config.response_time_alert_threshold),
                "DNS服务".to_string(),
            );
        }

        // 检查成功率告警
        if metrics.success_rate < self.config.success_rate_alert_threshold / 100.0 {
            let level = if metrics.success_rate < 0.8 {
                AlertLevel::Critical
            } else {
                AlertLevel::Warning
            };

            self.create_alert(
                level,
                "DNS查询成功率过低".to_string(),
                format!("DNS查询成功率为 {:.1}%，低于阈值 {:.1}%",
                    metrics.success_rate * 100.0, self.config.success_rate_alert_threshold),
                "DNS服务".to_string(),
            );
        }

        // 保存性能指标历史
        self.performance_history.push_back((SystemTime::now(), metrics));
        while self.performance_history.len() > self.max_history_size {
            self.performance_history.pop_front();
        }
    }

    /// 创建告警
    fn create_alert(&mut self, level: AlertLevel, title: String, message: String, component: String) {
        let alert_id = format!("{}-{}",
            SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(),
            rand::random::<u32>());

        let alert = Alert {
            id: alert_id,
            level: level.clone(),
            title: title.clone(),
            message: message.clone(),
            component: component.clone(),
            timestamp: SystemTime::now(),
            acknowledged: false,
        };

        match level {
            AlertLevel::Critical => error!("🚨 严重告警: {} - {}", title, message),
            AlertLevel::Error => error!("❌ 错误告警: {} - {}", title, message),
            AlertLevel::Warning => warn!("⚠️ 警告告警: {} - {}", title, message),
            AlertLevel::Info => info!("ℹ️ 信息告警: {} - {}", title, message),
        }

        self.alert_history.push_back(alert);

        // 限制告警历史大小
        while self.alert_history.len() > self.max_history_size {
            self.alert_history.pop_front();
        }
    }

    /// 清理过期数据
    async fn cleanup_expired_data(&mut self) {
        let retention_duration = Duration::from_secs(self.config.history_retention_hours * 3600);
        let cutoff_time = SystemTime::now() - retention_duration;

        // 清理过期的健康检查结果
        self.health_history.retain(|result| result.timestamp > cutoff_time);

        // 清理过期的告警
        self.alert_history.retain(|alert| alert.timestamp > cutoff_time);

        // 清理过期的性能指标
        self.performance_history.retain(|(timestamp, _)| *timestamp > cutoff_time);

        debug!("清理过期数据完成");
    }

    /// 获取当前健康状态
    pub fn get_current_health_status(&self) -> Vec<HealthCheckResult> {
        // 获取每个组件的最新健康检查结果
        let mut latest_results = std::collections::HashMap::new();

        for result in &self.health_history {
            latest_results.insert(result.component.clone(), result.clone());
        }

        latest_results.into_values().collect()
    }

    /// 获取未确认的告警
    pub fn get_unacknowledged_alerts(&self) -> Vec<Alert> {
        self.alert_history.iter()
            .filter(|alert| !alert.acknowledged)
            .cloned()
            .collect()
    }

    /// 确认告警
    pub fn acknowledge_alert(&mut self, alert_id: &str) -> bool {
        for alert in &mut self.alert_history {
            if alert.id == alert_id {
                alert.acknowledged = true;
                info!("告警已确认: {}", alert_id);
                return true;
            }
        }
        false
    }

    /// 获取性能指标历史
    pub fn get_performance_history(&self, hours: u64) -> Vec<(SystemTime, PerformanceMetrics)> {
        let cutoff_time = SystemTime::now() - Duration::from_secs(hours * 3600);

        self.performance_history.iter()
            .filter(|(timestamp, _)| *timestamp > cutoff_time)
            .cloned()
            .collect()
    }

    /// 获取监控摘要
    pub async fn get_monitor_summary(&self) -> MonitorSummary {
        let stats = self.stats_manager.read().await;
        let current_health = self.get_current_health_status();
        let unack_alerts = self.get_unacknowledged_alerts();

        let overall_status = if current_health.iter().any(|h| h.status == HealthStatus::Critical) {
            HealthStatus::Critical
        } else if current_health.iter().any(|h| h.status == HealthStatus::Warning) {
            HealthStatus::Warning
        } else if current_health.iter().all(|h| h.status == HealthStatus::Healthy) {
            HealthStatus::Healthy
        } else {
            HealthStatus::Unknown
        };

        MonitorSummary {
            overall_status,
            component_health: current_health,
            unacknowledged_alerts: unack_alerts.len(),
            total_alerts: self.alert_history.len(),
            performance_metrics: stats.get_performance_metrics(),
            uptime_seconds: self.start_time.elapsed().as_secs(),
            last_check_time: SystemTime::now(),
        }
    }
}

/// 监控摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorSummary {
    /// 总体健康状态
    pub overall_status: HealthStatus,
    /// 各组件健康状态
    pub component_health: Vec<HealthCheckResult>,
    /// 未确认告警数量
    pub unacknowledged_alerts: usize,
    /// 总告警数量
    pub total_alerts: usize,
    /// 性能指标
    pub performance_metrics: PerformanceMetrics,
    /// 运行时间（秒）
    pub uptime_seconds: u64,
    /// 最后检查时间
    pub last_check_time: SystemTime,
}

impl MonitorSummary {
    /// 生成人类可读的摘要报告
    pub fn to_human_readable(&self) -> String {
        let mut report = String::new();

        report.push_str("=== 系统监控摘要 ===\n\n");

        // 总体状态
        let status_emoji = match self.overall_status {
            HealthStatus::Healthy => "✅",
            HealthStatus::Warning => "⚠️",
            HealthStatus::Critical => "🚨",
            HealthStatus::Unknown => "❓",
        };
        report.push_str(&format!("{} 总体状态: {:?}\n", status_emoji, self.overall_status));
        report.push_str(&format!("⏱️ 运行时间: {:.2} 小时\n", self.uptime_seconds as f64 / 3600.0));
        report.push_str(&format!("🔔 未确认告警: {} / {}\n\n", self.unacknowledged_alerts, self.total_alerts));

        // 组件健康状态
        report.push_str("📊 组件健康状态:\n");
        for health in &self.component_health {
            let emoji = match health.status {
                HealthStatus::Healthy => "✅",
                HealthStatus::Warning => "⚠️",
                HealthStatus::Critical => "🚨",
                HealthStatus::Unknown => "❓",
            };
            report.push_str(&format!("  {} {}: {}\n", emoji, health.component, health.message));
        }

        // 性能指标
        report.push_str(&format!("\n🚀 性能指标:\n"));
        report.push_str(&format!("  QPS: {:.2}\n", self.performance_metrics.queries_per_second));
        report.push_str(&format!("  成功率: {:.1}%\n", self.performance_metrics.success_rate * 100.0));
        report.push_str(&format!("  响应时间: {:.1}ms\n", self.performance_metrics.avg_response_time_ms));
        report.push_str(&format!("  缓存命中率: {:.1}%\n", self.performance_metrics.cache_hit_rate * 100.0));
        report.push_str(&format!("  性能等级: {}\n", self.performance_metrics.get_performance_grade()));

        report
    }
}
