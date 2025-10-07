//! 统计指标
//!
//! 性能统计和监控指标

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use crate::classifier::domain_classifier::DomainCategory;

/// DNS查询统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsQueryStats {
    /// 总查询次数
    pub total_queries: u64,
    /// 成功查询次数
    pub successful_queries: u64,
    /// 失败查询次数
    pub failed_queries: u64,
    /// 平均响应时间（毫秒）
    pub avg_response_time_ms: f64,
    /// 最小响应时间（毫秒）
    pub min_response_time_ms: u64,
    /// 最大响应时间（毫秒）
    pub max_response_time_ms: u64,
    /// 查询类型分布
    pub query_type_distribution: HashMap<String, u64>,
    /// 每小时查询统计
    pub hourly_queries: Vec<u64>,
}

impl Default for DnsQueryStats {
    fn default() -> Self {
        Self {
            total_queries: 0,
            successful_queries: 0,
            failed_queries: 0,
            avg_response_time_ms: 0.0,
            min_response_time_ms: u64::MAX,
            max_response_time_ms: 0,
            query_type_distribution: HashMap::new(),
            hourly_queries: vec![0; 24], // 24小时统计
        }
    }
}

/// 分流决策统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingDecisionStats {
    /// 直连查询次数
    pub direct_queries: u64,
    /// 代理查询次数
    pub proxy_queries: u64,
    /// 阻断查询次数
    pub blocked_queries: u64,
    /// 默认处理查询次数
    pub default_queries: u64,
    /// 规则匹配统计
    pub rule_matches: HashMap<String, u64>,
    /// 分类置信度分布
    pub confidence_distribution: HashMap<String, u64>, // "high", "medium", "low"
}

impl Default for RoutingDecisionStats {
    fn default() -> Self {
        Self {
            direct_queries: 0,
            proxy_queries: 0,
            blocked_queries: 0,
            default_queries: 0,
            rule_matches: HashMap::new(),
            confidence_distribution: HashMap::new(),
        }
    }
}

/// 上游DNS性能统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamDnsStats {
    /// 服务器名称
    pub server_name: String,
    /// 服务器地址
    pub server_address: String,
    /// 总查询次数
    pub total_queries: u64,
    /// 成功查询次数
    pub successful_queries: u64,
    /// 超时查询次数
    pub timeout_queries: u64,
    /// 平均响应时间（毫秒）
    pub avg_response_time_ms: f64,
    /// 成功率
    pub success_rate: f64,
    /// 健康状态
    pub is_healthy: bool,
    /// 最后查询时间
    pub last_query_time: SystemTime,
}

impl UpstreamDnsStats {
    pub fn new(server_name: String, server_address: String) -> Self {
        Self {
            server_name,
            server_address,
            total_queries: 0,
            successful_queries: 0,
            timeout_queries: 0,
            avg_response_time_ms: 0.0,
            success_rate: 0.0,
            is_healthy: true,
            last_query_time: SystemTime::now(),
        }
    }

    /// 更新统计信息
    pub fn update(&mut self, success: bool, response_time: Duration) {
        self.total_queries += 1;
        self.last_query_time = SystemTime::now();

        if success {
            self.successful_queries += 1;
        } else {
            self.timeout_queries += 1;
        }

        // 更新平均响应时间
        let response_time_ms = response_time.as_millis() as f64;
        self.avg_response_time_ms = (self.avg_response_time_ms * (self.total_queries - 1) as f64 + response_time_ms) / self.total_queries as f64;

        // 更新成功率
        self.success_rate = self.successful_queries as f64 / self.total_queries as f64;

        // 更新健康状态（成功率低于80%认为不健康）
        self.is_healthy = self.success_rate >= 0.8;
    }
}

/// 缓存性能统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachePerformanceStats {
    /// DNS缓存统计
    pub dns_cache: CacheStats,
    /// 域名分类缓存统计
    pub classification_cache: CacheStats,
    /// GeoIP缓存统计
    pub geoip_cache: CacheStats,
}

impl Default for CachePerformanceStats {
    fn default() -> Self {
        Self {
            dns_cache: CacheStats::new("DNS缓存".to_string()),
            classification_cache: CacheStats::new("域名分类缓存".to_string()),
            geoip_cache: CacheStats::new("GeoIP缓存".to_string()),
        }
    }
}

/// 单个缓存的统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    /// 缓存名称
    pub name: String,
    /// 总请求次数
    pub total_requests: u64,
    /// 缓存命中次数
    pub cache_hits: u64,
    /// 缓存未命中次数
    pub cache_misses: u64,
    /// 命中率
    pub hit_rate: f64,
    /// 当前缓存大小
    pub current_size: usize,
    /// 最大缓存大小
    pub max_size: usize,
    /// 过期清理次数
    pub evictions: u64,
    /// 最后更新时间
    pub last_updated: SystemTime,
}

impl CacheStats {
    pub fn new(name: String) -> Self {
        Self {
            name,
            total_requests: 0,
            cache_hits: 0,
            cache_misses: 0,
            hit_rate: 0.0,
            current_size: 0,
            max_size: 0,
            evictions: 0,
            last_updated: SystemTime::now(),
        }
    }

    /// 记录缓存命中
    pub fn record_hit(&mut self) {
        self.total_requests += 1;
        self.cache_hits += 1;
        self.update_hit_rate();
        self.last_updated = SystemTime::now();
    }

    /// 记录缓存未命中
    pub fn record_miss(&mut self) {
        self.total_requests += 1;
        self.cache_misses += 1;
        self.update_hit_rate();
        self.last_updated = SystemTime::now();
    }

    /// 记录缓存清理
    pub fn record_eviction(&mut self) {
        self.evictions += 1;
        self.last_updated = SystemTime::now();
    }

    /// 更新缓存大小
    pub fn update_size(&mut self, current_size: usize, max_size: usize) {
        self.current_size = current_size;
        self.max_size = max_size;
        self.last_updated = SystemTime::now();
    }

    /// 更新命中率
    fn update_hit_rate(&mut self) {
        if self.total_requests > 0 {
            self.hit_rate = self.cache_hits as f64 / self.total_requests as f64;
        }
    }
}

/// IP验证统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpValidationStats {
    /// 总验证次数
    pub total_validations: u64,
    /// 验证通过次数
    pub successful_validations: u64,
    /// 验证失败次数
    pub failed_validations: u64,
    /// 验证通过率
    pub success_rate: f64,
    /// 地理位置分布
    pub country_distribution: HashMap<String, u64>,
    /// 置信度分布
    pub confidence_distribution: HashMap<String, u64>,
    /// 中国IP验证次数
    pub china_ip_validations: u64,
    /// 国外IP验证次数
    pub foreign_ip_validations: u64,
}

impl Default for IpValidationStats {
    fn default() -> Self {
        Self {
            total_validations: 0,
            successful_validations: 0,
            failed_validations: 0,
            success_rate: 0.0,
            country_distribution: HashMap::new(),
            confidence_distribution: HashMap::new(),
            china_ip_validations: 0,
            foreign_ip_validations: 0,
        }
    }
}

impl IpValidationStats {
    /// 记录验证结果
    pub fn record_validation(&mut self, success: bool, country: Option<String>, confidence: f64, is_china: bool) {
        self.total_validations += 1;

        if success {
            self.successful_validations += 1;
        } else {
            self.failed_validations += 1;
        }

        // 更新成功率
        self.success_rate = self.successful_validations as f64 / self.total_validations as f64;

        // 更新地理位置分布
        if let Some(country_code) = country {
            *self.country_distribution.entry(country_code).or_insert(0) += 1;
        }

        // 更新置信度分布
        let confidence_level = if confidence >= 0.8 {
            "high"
        } else if confidence >= 0.5 {
            "medium"
        } else {
            "low"
        };
        *self.confidence_distribution.entry(confidence_level.to_string()).or_insert(0) += 1;

        // 更新中国/国外IP统计
        if is_china {
            self.china_ip_validations += 1;
        } else {
            self.foreign_ip_validations += 1;
        }
    }
}

/// 系统资源监控统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemResourceStats {
    /// 内存使用量（字节）
    pub memory_usage_bytes: u64,
    /// 内存使用率（百分比）
    pub memory_usage_percent: f64,
    /// CPU使用率（百分比）
    pub cpu_usage_percent: f64,
    /// 网络接收字节数
    pub network_rx_bytes: u64,
    /// 网络发送字节数
    pub network_tx_bytes: u64,
    /// 打开的文件描述符数量
    pub open_file_descriptors: u64,
    /// 系统启动时间
    pub system_uptime: Duration,
    /// 程序运行时间
    pub program_uptime: Duration,
    /// 最后更新时间
    pub last_updated: SystemTime,
}

impl Default for SystemResourceStats {
    fn default() -> Self {
        Self {
            memory_usage_bytes: 0,
            memory_usage_percent: 0.0,
            cpu_usage_percent: 0.0,
            network_rx_bytes: 0,
            network_tx_bytes: 0,
            open_file_descriptors: 0,
            system_uptime: Duration::from_secs(0),
            program_uptime: Duration::from_secs(0),
            last_updated: SystemTime::now(),
        }
    }
}

/// 综合统计管理器
#[derive(Debug)]
pub struct StatsManager {
    /// DNS查询统计
    pub dns_query_stats: DnsQueryStats,
    /// 分流决策统计
    pub routing_stats: RoutingDecisionStats,
    /// 上游DNS统计
    pub upstream_dns_stats: HashMap<String, UpstreamDnsStats>,
    /// 缓存性能统计
    pub cache_stats: CachePerformanceStats,
    /// IP验证统计
    pub ip_validation_stats: IpValidationStats,
    /// 系统资源统计
    pub system_stats: SystemResourceStats,
    /// 统计开始时间
    pub start_time: Instant,
    /// 最后重置时间
    pub last_reset_time: SystemTime,
    /// 响应时间历史记录（最近1000次）
    response_time_history: Vec<Duration>,
    /// 响应时间历史记录的最大长度
    max_history_length: usize,
}

impl StatsManager {
    /// 创建新的统计管理器
    pub fn new() -> Self {
        Self {
            dns_query_stats: DnsQueryStats::default(),
            routing_stats: RoutingDecisionStats::default(),
            upstream_dns_stats: HashMap::new(),
            cache_stats: CachePerformanceStats::default(),
            ip_validation_stats: IpValidationStats::default(),
            system_stats: SystemResourceStats::default(),
            start_time: Instant::now(),
            last_reset_time: SystemTime::now(),
            response_time_history: Vec::new(),
            max_history_length: 1000,
        }
    }

    /// 记录DNS查询
    pub fn record_dns_query(&mut self, success: bool, response_time: Duration, query_type: &str) {
        self.dns_query_stats.total_queries += 1;

        if success {
            self.dns_query_stats.successful_queries += 1;
        } else {
            self.dns_query_stats.failed_queries += 1;
        }

        // 更新响应时间统计
        let response_time_ms = response_time.as_millis() as u64;
        self.update_response_time_stats(response_time_ms);

        // 更新查询类型分布
        *self.dns_query_stats.query_type_distribution.entry(query_type.to_string()).or_insert(0) += 1;

        // 更新每小时统计
        self.update_hourly_stats();

        // 保存响应时间历史
        self.response_time_history.push(response_time);
        if self.response_time_history.len() > self.max_history_length {
            self.response_time_history.remove(0);
        }
    }

    /// 记录分流决策
    pub fn record_routing_decision(&mut self, category: &DomainCategory, rule_name: &str, confidence: f64) {
        match category {
            DomainCategory::Direct => self.routing_stats.direct_queries += 1,
            DomainCategory::Proxy => self.routing_stats.proxy_queries += 1,
            DomainCategory::Block => self.routing_stats.blocked_queries += 1,
            DomainCategory::Default => self.routing_stats.default_queries += 1,
        }

        // 更新规则匹配统计
        *self.routing_stats.rule_matches.entry(rule_name.to_string()).or_insert(0) += 1;

        // 更新置信度分布
        let confidence_level = if confidence >= 0.8 {
            "high"
        } else if confidence >= 0.5 {
            "medium"
        } else {
            "low"
        };
        *self.routing_stats.confidence_distribution.entry(confidence_level.to_string()).or_insert(0) += 1;
    }

    /// 记录上游DNS查询
    pub fn record_upstream_query(&mut self, server_name: &str, server_address: &str, success: bool, response_time: Duration) {
        let stats = self.upstream_dns_stats.entry(server_name.to_string())
            .or_insert_with(|| UpstreamDnsStats::new(server_name.to_string(), server_address.to_string()));

        stats.update(success, response_time);
    }

    /// 记录缓存操作
    pub fn record_cache_operation(&mut self, cache_type: &str, hit: bool) {
        let cache_stats = match cache_type {
            "dns" => &mut self.cache_stats.dns_cache,
            "classification" => &mut self.cache_stats.classification_cache,
            "geoip" => &mut self.cache_stats.geoip_cache,
            _ => return,
        };

        if hit {
            cache_stats.record_hit();
        } else {
            cache_stats.record_miss();
        }
    }

    /// 记录IP验证
    pub fn record_ip_validation(&mut self, success: bool, country: Option<String>, confidence: f64, is_china: bool) {
        self.ip_validation_stats.record_validation(success, country, confidence, is_china);
    }

    /// 更新系统资源统计
    pub fn update_system_stats(&mut self, memory_bytes: u64, memory_percent: f64, cpu_percent: f64) {
        self.system_stats.memory_usage_bytes = memory_bytes;
        self.system_stats.memory_usage_percent = memory_percent;
        self.system_stats.cpu_usage_percent = cpu_percent;
        self.system_stats.program_uptime = self.start_time.elapsed();
        self.system_stats.last_updated = SystemTime::now();
    }

    /// 获取综合统计报告
    pub fn get_summary_report(&self) -> StatsSummaryReport {
        StatsSummaryReport {
            dns_queries: self.dns_query_stats.clone(),
            routing_decisions: self.routing_stats.clone(),
            upstream_dns: self.upstream_dns_stats.values().cloned().collect(),
            cache_performance: self.cache_stats.clone(),
            ip_validation: self.ip_validation_stats.clone(),
            system_resources: self.system_stats.clone(),
            uptime_seconds: self.start_time.elapsed().as_secs(),
            report_time: SystemTime::now(),
        }
    }

    /// 重置所有统计
    pub fn reset_stats(&mut self) {
        self.dns_query_stats = DnsQueryStats::default();
        self.routing_stats = RoutingDecisionStats::default();
        self.upstream_dns_stats.clear();
        self.cache_stats = CachePerformanceStats::default();
        self.ip_validation_stats = IpValidationStats::default();
        self.system_stats = SystemResourceStats::default();
        self.last_reset_time = SystemTime::now();
        self.response_time_history.clear();
    }

    /// 获取性能指标
    pub fn get_performance_metrics(&self) -> PerformanceMetrics {
        let total_queries = self.dns_query_stats.total_queries;
        let success_rate = if total_queries > 0 {
            self.dns_query_stats.successful_queries as f64 / total_queries as f64
        } else {
            0.0
        };

        let avg_upstream_response_time = if !self.upstream_dns_stats.is_empty() {
            self.upstream_dns_stats.values()
                .map(|stats| stats.avg_response_time_ms)
                .sum::<f64>() / self.upstream_dns_stats.len() as f64
        } else {
            0.0
        };

        PerformanceMetrics {
            queries_per_second: self.calculate_qps(),
            success_rate,
            avg_response_time_ms: self.dns_query_stats.avg_response_time_ms,
            avg_upstream_response_time_ms: avg_upstream_response_time,
            cache_hit_rate: self.calculate_overall_cache_hit_rate(),
            memory_usage_mb: self.system_stats.memory_usage_bytes as f64 / 1024.0 / 1024.0,
            cpu_usage_percent: self.system_stats.cpu_usage_percent,
            uptime_hours: self.start_time.elapsed().as_secs() as f64 / 3600.0,
        }
    }

    /// 更新响应时间统计
    fn update_response_time_stats(&mut self, response_time_ms: u64) {
        let total = self.dns_query_stats.total_queries;

        // 更新平均响应时间
        self.dns_query_stats.avg_response_time_ms =
            (self.dns_query_stats.avg_response_time_ms * (total - 1) as f64 + response_time_ms as f64) / total as f64;

        // 更新最小和最大响应时间
        if response_time_ms < self.dns_query_stats.min_response_time_ms {
            self.dns_query_stats.min_response_time_ms = response_time_ms;
        }
        if response_time_ms > self.dns_query_stats.max_response_time_ms {
            self.dns_query_stats.max_response_time_ms = response_time_ms;
        }
    }

    /// 更新每小时统计
    fn update_hourly_stats(&mut self) {
        let now = SystemTime::now();
        if let Ok(duration) = now.duration_since(UNIX_EPOCH) {
            let hour = (duration.as_secs() / 3600) % 24;
            if let Some(count) = self.dns_query_stats.hourly_queries.get_mut(hour as usize) {
                *count += 1;
            }
        }
    }

    /// 计算QPS（每秒查询数）
    fn calculate_qps(&self) -> f64 {
        let uptime_seconds = self.start_time.elapsed().as_secs();
        if uptime_seconds > 0 {
            self.dns_query_stats.total_queries as f64 / uptime_seconds as f64
        } else {
            0.0
        }
    }

    /// 计算总体缓存命中率
    fn calculate_overall_cache_hit_rate(&self) -> f64 {
        let total_requests = self.cache_stats.dns_cache.total_requests +
                           self.cache_stats.classification_cache.total_requests +
                           self.cache_stats.geoip_cache.total_requests;

        let total_hits = self.cache_stats.dns_cache.cache_hits +
                        self.cache_stats.classification_cache.cache_hits +
                        self.cache_stats.geoip_cache.cache_hits;

        if total_requests > 0 {
            total_hits as f64 / total_requests as f64
        } else {
            0.0
        }
    }
}

/// 统计摘要报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsSummaryReport {
    /// DNS查询统计
    pub dns_queries: DnsQueryStats,
    /// 分流决策统计
    pub routing_decisions: RoutingDecisionStats,
    /// 上游DNS统计
    pub upstream_dns: Vec<UpstreamDnsStats>,
    /// 缓存性能统计
    pub cache_performance: CachePerformanceStats,
    /// IP验证统计
    pub ip_validation: IpValidationStats,
    /// 系统资源统计
    pub system_resources: SystemResourceStats,
    /// 运行时间（秒）
    pub uptime_seconds: u64,
    /// 报告生成时间
    pub report_time: SystemTime,
}

impl StatsSummaryReport {
    /// 导出为JSON格式
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// 导出为YAML格式
    pub fn to_yaml(&self) -> Result<String, serde_yaml::Error> {
        serde_yaml::to_string(self)
    }

    /// 生成人类可读的报告
    pub fn to_human_readable(&self) -> String {
        let mut report = String::new();

        report.push_str("=== 智能DNS服务器统计报告 ===\n\n");

        // 基本信息
        report.push_str(&format!("运行时间: {:.2} 小时\n", self.uptime_seconds as f64 / 3600.0));
        report.push_str(&format!("报告时间: {:?}\n\n", self.report_time));

        // DNS查询统计
        report.push_str("📊 DNS查询统计:\n");
        report.push_str(&format!("  总查询数: {}\n", self.dns_queries.total_queries));
        report.push_str(&format!("  成功查询: {}\n", self.dns_queries.successful_queries));
        report.push_str(&format!("  失败查询: {}\n", self.dns_queries.failed_queries));
        let success_rate = if self.dns_queries.total_queries > 0 {
            self.dns_queries.successful_queries as f64 / self.dns_queries.total_queries as f64 * 100.0
        } else {
            0.0
        };
        report.push_str(&format!("  成功率: {:.2}%\n", success_rate));
        report.push_str(&format!("  平均响应时间: {:.2}ms\n\n", self.dns_queries.avg_response_time_ms));

        // 分流决策统计
        report.push_str("🔀 分流决策统计:\n");
        report.push_str(&format!("  直连查询: {}\n", self.routing_decisions.direct_queries));
        report.push_str(&format!("  代理查询: {}\n", self.routing_decisions.proxy_queries));
        report.push_str(&format!("  阻断查询: {}\n", self.routing_decisions.blocked_queries));
        report.push_str(&format!("  默认查询: {}\n\n", self.routing_decisions.default_queries));

        // 缓存性能统计
        report.push_str("💾 缓存性能统计:\n");
        report.push_str(&format!("  DNS缓存命中率: {:.2}%\n", self.cache_performance.dns_cache.hit_rate * 100.0));
        report.push_str(&format!("  分类缓存命中率: {:.2}%\n", self.cache_performance.classification_cache.hit_rate * 100.0));
        report.push_str(&format!("  GeoIP缓存命中率: {:.2}%\n\n", self.cache_performance.geoip_cache.hit_rate * 100.0));

        // 系统资源统计
        report.push_str("🖥️ 系统资源统计:\n");
        report.push_str(&format!("  内存使用: {:.2}MB ({:.1}%)\n",
            self.system_resources.memory_usage_bytes as f64 / 1024.0 / 1024.0,
            self.system_resources.memory_usage_percent));
        report.push_str(&format!("  CPU使用率: {:.1}%\n", self.system_resources.cpu_usage_percent));

        report
    }
}

/// 性能指标
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMetrics {
    /// 每秒查询数
    pub queries_per_second: f64,
    /// 成功率
    pub success_rate: f64,
    /// 平均响应时间（毫秒）
    pub avg_response_time_ms: f64,
    /// 上游DNS平均响应时间（毫秒）
    pub avg_upstream_response_time_ms: f64,
    /// 缓存命中率
    pub cache_hit_rate: f64,
    /// 内存使用量（MB）
    pub memory_usage_mb: f64,
    /// CPU使用率（百分比）
    pub cpu_usage_percent: f64,
    /// 运行时间（小时）
    pub uptime_hours: f64,
}

impl PerformanceMetrics {
    /// 获取性能等级
    pub fn get_performance_grade(&self) -> String {
        let mut score = 0;

        // QPS评分 (0-25分)
        if self.queries_per_second >= 1000.0 {
            score += 25;
        } else if self.queries_per_second >= 500.0 {
            score += 20;
        } else if self.queries_per_second >= 100.0 {
            score += 15;
        } else if self.queries_per_second >= 50.0 {
            score += 10;
        } else if self.queries_per_second >= 10.0 {
            score += 5;
        }

        // 成功率评分 (0-25分)
        if self.success_rate >= 0.99 {
            score += 25;
        } else if self.success_rate >= 0.95 {
            score += 20;
        } else if self.success_rate >= 0.90 {
            score += 15;
        } else if self.success_rate >= 0.80 {
            score += 10;
        } else if self.success_rate >= 0.70 {
            score += 5;
        }

        // 响应时间评分 (0-25分)
        if self.avg_response_time_ms <= 10.0 {
            score += 25;
        } else if self.avg_response_time_ms <= 50.0 {
            score += 20;
        } else if self.avg_response_time_ms <= 100.0 {
            score += 15;
        } else if self.avg_response_time_ms <= 200.0 {
            score += 10;
        } else if self.avg_response_time_ms <= 500.0 {
            score += 5;
        }

        // 缓存命中率评分 (0-25分)
        if self.cache_hit_rate >= 0.90 {
            score += 25;
        } else if self.cache_hit_rate >= 0.80 {
            score += 20;
        } else if self.cache_hit_rate >= 0.70 {
            score += 15;
        } else if self.cache_hit_rate >= 0.60 {
            score += 10;
        } else if self.cache_hit_rate >= 0.50 {
            score += 5;
        }

        // 根据总分返回等级
        match score {
            90..=100 => "A+ (优秀)".to_string(),
            80..=89 => "A (良好)".to_string(),
            70..=79 => "B+ (中上)".to_string(),
            60..=69 => "B (中等)".to_string(),
            50..=59 => "C+ (中下)".to_string(),
            40..=49 => "C (较差)".to_string(),
            _ => "D (差)".to_string(),
        }
    }
}

/// 旧的RoutingStats结构（保持向后兼容）
pub struct RoutingStats {
    inner: StatsManager,
}

impl RoutingStats {
    pub fn new() -> Self {
        Self {
            inner: StatsManager::new(),
        }
    }

    /// 获取内部统计管理器的引用
    pub fn get_manager(&self) -> &StatsManager {
        &self.inner
    }

    /// 获取内部统计管理器的可变引用
    pub fn get_manager_mut(&mut self) -> &mut StatsManager {
        &mut self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_dns_query_stats_default() {
        let stats = DnsQueryStats::default();
        assert_eq!(stats.total_queries, 0);
        assert_eq!(stats.successful_queries, 0);
        assert_eq!(stats.failed_queries, 0);
        assert_eq!(stats.avg_response_time_ms, 0.0);
        assert_eq!(stats.min_response_time_ms, u64::MAX);
        assert_eq!(stats.max_response_time_ms, 0);
        assert_eq!(stats.hourly_queries.len(), 24);
    }

    #[test]
    fn test_upstream_dns_stats_update() {
        let mut stats = UpstreamDnsStats::new("TestDNS".to_string(), "8.8.8.8:53".to_string());

        // 测试成功查询
        stats.update(true, Duration::from_millis(50));
        assert_eq!(stats.total_queries, 1);
        assert_eq!(stats.successful_queries, 1);
        assert_eq!(stats.timeout_queries, 0);
        assert_eq!(stats.avg_response_time_ms, 50.0);
        assert_eq!(stats.success_rate, 1.0);
        assert!(stats.is_healthy);

        // 测试失败查询
        stats.update(false, Duration::from_millis(100));
        assert_eq!(stats.total_queries, 2);
        assert_eq!(stats.successful_queries, 1);
        assert_eq!(stats.timeout_queries, 1);
        assert_eq!(stats.avg_response_time_ms, 75.0);
        assert_eq!(stats.success_rate, 0.5);
        assert!(!stats.is_healthy); // 成功率低于80%
    }

    #[test]
    fn test_cache_stats_operations() {
        let mut cache_stats = CacheStats::new("TestCache".to_string());

        // 测试缓存命中
        cache_stats.record_hit();
        assert_eq!(cache_stats.total_requests, 1);
        assert_eq!(cache_stats.cache_hits, 1);
        assert_eq!(cache_stats.cache_misses, 0);
        assert_eq!(cache_stats.hit_rate, 1.0);

        // 测试缓存未命中
        cache_stats.record_miss();
        assert_eq!(cache_stats.total_requests, 2);
        assert_eq!(cache_stats.cache_hits, 1);
        assert_eq!(cache_stats.cache_misses, 1);
        assert_eq!(cache_stats.hit_rate, 0.5);

        // 测试缓存清理
        cache_stats.record_eviction();
        assert_eq!(cache_stats.evictions, 1);

        // 测试更新大小
        cache_stats.update_size(100, 1000);
        assert_eq!(cache_stats.current_size, 100);
        assert_eq!(cache_stats.max_size, 1000);
    }

    #[test]
    fn test_ip_validation_stats() {
        let mut stats = IpValidationStats::default();

        // 测试成功验证
        stats.record_validation(true, Some("CN".to_string()), 0.9, true);
        assert_eq!(stats.total_validations, 1);
        assert_eq!(stats.successful_validations, 1);
        assert_eq!(stats.failed_validations, 0);
        assert_eq!(stats.success_rate, 1.0);
        assert_eq!(stats.china_ip_validations, 1);
        assert_eq!(stats.foreign_ip_validations, 0);
        assert_eq!(stats.country_distribution.get("CN"), Some(&1));
        assert_eq!(stats.confidence_distribution.get("high"), Some(&1));

        // 测试失败验证
        stats.record_validation(false, Some("US".to_string()), 0.3, false);
        assert_eq!(stats.total_validations, 2);
        assert_eq!(stats.successful_validations, 1);
        assert_eq!(stats.failed_validations, 1);
        assert_eq!(stats.success_rate, 0.5);
        assert_eq!(stats.china_ip_validations, 1);
        assert_eq!(stats.foreign_ip_validations, 1);
        assert_eq!(stats.country_distribution.get("US"), Some(&1));
        assert_eq!(stats.confidence_distribution.get("low"), Some(&1));
    }

    #[test]
    fn test_stats_manager_dns_query_recording() {
        let mut manager = StatsManager::new();

        // 记录成功查询
        manager.record_dns_query(true, Duration::from_millis(100), "A");
        assert_eq!(manager.dns_query_stats.total_queries, 1);
        assert_eq!(manager.dns_query_stats.successful_queries, 1);
        assert_eq!(manager.dns_query_stats.failed_queries, 0);
        assert_eq!(manager.dns_query_stats.avg_response_time_ms, 100.0);
        assert_eq!(manager.dns_query_stats.query_type_distribution.get("A"), Some(&1));

        // 记录失败查询
        manager.record_dns_query(false, Duration::from_millis(200), "AAAA");
        assert_eq!(manager.dns_query_stats.total_queries, 2);
        assert_eq!(manager.dns_query_stats.successful_queries, 1);
        assert_eq!(manager.dns_query_stats.failed_queries, 1);
        assert_eq!(manager.dns_query_stats.avg_response_time_ms, 150.0);
        assert_eq!(manager.dns_query_stats.query_type_distribution.get("AAAA"), Some(&1));
    }

    #[test]
    fn test_stats_manager_routing_decision_recording() {
        let mut manager = StatsManager::new();

        // 记录直连决策
        manager.record_routing_decision(&DomainCategory::Direct, "rule1", 0.9);
        assert_eq!(manager.routing_stats.direct_queries, 1);
        assert_eq!(manager.routing_stats.proxy_queries, 0);
        assert_eq!(manager.routing_stats.rule_matches.get("rule1"), Some(&1));
        assert_eq!(manager.routing_stats.confidence_distribution.get("high"), Some(&1));

        // 记录代理决策
        manager.record_routing_decision(&DomainCategory::Proxy, "rule2", 0.6);
        assert_eq!(manager.routing_stats.direct_queries, 1);
        assert_eq!(manager.routing_stats.proxy_queries, 1);
        assert_eq!(manager.routing_stats.rule_matches.get("rule2"), Some(&1));
        assert_eq!(manager.routing_stats.confidence_distribution.get("medium"), Some(&1));
    }

    #[test]
    fn test_stats_manager_performance_metrics() {
        let mut manager = StatsManager::new();

        // 添加测试数据
        for i in 0..10 {
            let success = i % 10 != 0; // 90%成功率
            manager.record_dns_query(success, Duration::from_millis(50), "A");
        }

        // 添加缓存操作
        for i in 0..20 {
            let hit = i % 4 != 0; // 75%命中率
            manager.record_cache_operation("dns", hit);
        }

        manager.update_system_stats(100 * 1024 * 1024, 50.0, 25.0);

        let metrics = manager.get_performance_metrics();
        assert_eq!(metrics.success_rate, 0.9);
        assert_eq!(metrics.avg_response_time_ms, 50.0);
        assert_eq!(metrics.cache_hit_rate, 0.75);
        assert_eq!(metrics.memory_usage_mb, 100.0);
        assert_eq!(metrics.cpu_usage_percent, 25.0);
    }

    #[test]
    fn test_performance_metrics_grade() {
        let metrics = PerformanceMetrics {
            queries_per_second: 1000.0,
            success_rate: 0.99,
            avg_response_time_ms: 10.0,
            avg_upstream_response_time_ms: 20.0,
            cache_hit_rate: 0.90,
            memory_usage_mb: 100.0,
            cpu_usage_percent: 20.0,
            uptime_hours: 1.0,
        };

        let grade = metrics.get_performance_grade();
        assert!(grade.contains("A")); // 应该是A级或A+级
    }

    #[test]
    fn test_stats_summary_report_generation() {
        let manager = StatsManager::new();
        let report = manager.get_summary_report();

        assert_eq!(report.dns_queries.total_queries, 0);
        assert_eq!(report.routing_decisions.direct_queries, 0);
        assert!(report.upstream_dns.is_empty());
        assert_eq!(report.cache_performance.dns_cache.total_requests, 0);
        assert_eq!(report.ip_validation.total_validations, 0);

        // 测试报告格式化
        let json_result = report.to_json();
        assert!(json_result.is_ok());

        let yaml_result = report.to_yaml();
        assert!(yaml_result.is_ok());

        let human_readable = report.to_human_readable();
        assert!(human_readable.contains("智能DNS服务器统计报告"));
    }

    #[test]
    fn test_stats_manager_reset() {
        let mut manager = StatsManager::new();

        // 添加一些数据
        manager.record_dns_query(true, Duration::from_millis(100), "A");
        manager.record_routing_decision(&DomainCategory::Direct, "rule1", 0.9);
        manager.record_cache_operation("dns", true);

        assert_eq!(manager.dns_query_stats.total_queries, 1);
        assert_eq!(manager.routing_stats.direct_queries, 1);
        assert_eq!(manager.cache_stats.dns_cache.total_requests, 1);

        // 重置统计
        manager.reset_stats();

        assert_eq!(manager.dns_query_stats.total_queries, 0);
        assert_eq!(manager.routing_stats.direct_queries, 0);
        assert_eq!(manager.cache_stats.dns_cache.total_requests, 0);
        assert!(manager.upstream_dns_stats.is_empty());
    }
}
