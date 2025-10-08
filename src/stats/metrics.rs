//! 统计指标管理器
//! 
//! 收集和管理DNS服务器的各种统计指标

use std::time::{Duration, Instant};
use std::collections::HashMap;
use serde::{Serialize, Deserialize};
use tracing::{debug, info};

/// 统计管理器
#[derive(Debug)]
pub struct StatsManager {
    /// 查询统计
    query_stats: QueryStats,
    /// 分类统计
    classification_stats: ClassificationStats,
    /// 缓存统计
    cache_stats: CacheStats,
    /// 上游DNS统计
    upstream_stats: UpstreamStats,
    /// 启动时间
    start_time: Instant,
}

/// 查询统计信息
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct QueryStats {
    /// 总查询数
    pub total_queries: u64,
    /// 成功查询数
    pub successful_queries: u64,
    /// 失败查询数
    pub failed_queries: u64,
    /// 平均响应时间（毫秒）
    pub avg_response_time_ms: f64,
    /// 最小响应时间（毫秒）
    pub min_response_time_ms: f64,
    /// 最大响应时间（毫秒）
    pub max_response_time_ms: f64,
    /// 每秒查询数（QPS）
    pub queries_per_second: f64,
    /// 响应时间历史
    response_times: Vec<Duration>,
}

/// 分类统计信息
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ClassificationStats {
    /// 直连域名查询数
    pub direct_queries: u64,
    /// 代理域名查询数
    pub proxy_queries: u64,
    /// 分类缓存命中数
    pub classification_cache_hits: u64,
    /// 分类缓存未命中数
    pub classification_cache_misses: u64,
    /// 分类错误数
    pub classification_errors: u64,
}

/// 缓存统计信息
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    /// DNS缓存命中数
    pub dns_cache_hits: u64,
    /// DNS缓存未命中数
    pub dns_cache_misses: u64,
    /// 缓存大小
    pub cache_size: usize,
    /// 缓存容量
    pub cache_capacity: usize,
    /// 缓存命中率
    pub cache_hit_rate: f64,
}

/// 上游DNS统计信息
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UpstreamStats {
    /// 直连DNS查询数
    pub direct_dns_queries: u64,
    /// 远程DNS查询数
    pub remote_dns_queries: u64,
    /// 上游DNS响应时间统计
    pub upstream_response_times: HashMap<String, f64>,
    /// 上游DNS错误统计
    pub upstream_errors: HashMap<String, u64>,
}

impl StatsManager {
    /// 创建新的统计管理器
    pub fn new() -> Self {
        info!("📊 初始化统计管理器");
        Self {
            query_stats: QueryStats::default(),
            classification_stats: ClassificationStats::default(),
            cache_stats: CacheStats::default(),
            upstream_stats: UpstreamStats::default(),
            start_time: Instant::now(),
        }
    }

    /// 记录成功查询
    pub fn record_successful_query(&mut self, response_time: Duration) {
        self.query_stats.total_queries += 1;
        self.query_stats.successful_queries += 1;
        self.record_response_time(response_time);
    }

    /// 记录失败查询
    pub fn record_failed_query(&mut self, response_time: Duration) {
        self.query_stats.total_queries += 1;
        self.query_stats.failed_queries += 1;
        self.record_response_time(response_time);
    }

    /// 记录响应时间
    fn record_response_time(&mut self, response_time: Duration) {
        let response_time_ms = response_time.as_secs_f64() * 1000.0;

        self.query_stats.response_times.push(response_time);

        // 更新最小/最大响应时间
        if self.query_stats.min_response_time_ms == 0.0 || response_time_ms < self.query_stats.min_response_time_ms {
            self.query_stats.min_response_time_ms = response_time_ms;
        }
        if response_time_ms > self.query_stats.max_response_time_ms {
            self.query_stats.max_response_time_ms = response_time_ms;
        }

        // 计算平均响应时间
        let total_time: Duration = self.query_stats.response_times.iter().sum();
        self.query_stats.avg_response_time_ms = total_time.as_secs_f64() * 1000.0 / self.query_stats.response_times.len() as f64;

        // 计算QPS
        let uptime = self.start_time.elapsed().as_secs_f64();
        if uptime > 0.0 {
            self.query_stats.queries_per_second = self.query_stats.total_queries as f64 / uptime;
        }

        // 限制响应时间历史记录数量
        if self.query_stats.response_times.len() > 1000 {
            self.query_stats.response_times.remove(0);
        }
    }

    /// 获取总查询数
    pub fn get_total_queries(&self) -> u64 {
        self.query_stats.total_queries
    }

    /// 获取成功查询数
    pub fn get_successful_queries(&self) -> u64 {
        self.query_stats.successful_queries
    }

    /// 获取失败查询数
    pub fn get_failed_queries(&self) -> u64 {
        self.query_stats.failed_queries
    }

    /// 获取平均响应时间
    pub fn get_avg_response_time_ms(&self) -> f64 {
        self.query_stats.avg_response_time_ms
    }

    /// 获取成功率
    pub fn get_success_rate(&self) -> f64 {
        if self.query_stats.total_queries == 0 {
            0.0
        } else {
            self.query_stats.successful_queries as f64 / self.query_stats.total_queries as f64 * 100.0
        }
    }

    /// 获取运行时间
    pub fn get_uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// 记录查询
    pub fn record_query(&mut self, success: bool, response_time: Duration) {
        self.query_stats.total_queries += 1;
        
        if success {
            self.query_stats.successful_queries += 1;
        } else {
            self.query_stats.failed_queries += 1;
        }

        // 记录响应时间
        let response_time_ms = response_time.as_secs_f64() * 1000.0;
        self.query_stats.response_times.push(response_time);

        // 更新响应时间统计
        if self.query_stats.min_response_time_ms == 0.0 || response_time_ms < self.query_stats.min_response_time_ms {
            self.query_stats.min_response_time_ms = response_time_ms;
        }
        
        if response_time_ms > self.query_stats.max_response_time_ms {
            self.query_stats.max_response_time_ms = response_time_ms;
        }

        // 计算平均响应时间
        self.update_avg_response_time();

        // 计算QPS
        self.update_qps();

        debug!("📊 记录查询统计: 成功={}, 响应时间={:.2}ms", success, response_time_ms);
    }

    /// 记录域名分类
    pub fn record_classification(&mut self, is_direct: bool, cache_hit: bool) {
        if is_direct {
            self.classification_stats.direct_queries += 1;
        } else {
            self.classification_stats.proxy_queries += 1;
        }

        if cache_hit {
            self.classification_stats.classification_cache_hits += 1;
        } else {
            self.classification_stats.classification_cache_misses += 1;
        }
    }

    /// 记录分类错误
    pub fn record_classification_error(&mut self) {
        self.classification_stats.classification_errors += 1;
    }

    /// 记录缓存统计
    pub fn record_cache_stats(&mut self, hits: u64, misses: u64, size: usize, capacity: usize) {
        self.cache_stats.dns_cache_hits = hits;
        self.cache_stats.dns_cache_misses = misses;
        self.cache_stats.cache_size = size;
        self.cache_stats.cache_capacity = capacity;
        
        let total = hits + misses;
        self.cache_stats.cache_hit_rate = if total > 0 {
            hits as f64 / total as f64
        } else {
            0.0
        };
    }

    /// 记录上游DNS查询
    pub fn record_upstream_query(&mut self, is_direct: bool, server: &str, response_time: Duration) {
        if is_direct {
            self.upstream_stats.direct_dns_queries += 1;
        } else {
            self.upstream_stats.remote_dns_queries += 1;
        }

        let response_time_ms = response_time.as_secs_f64() * 1000.0;
        self.upstream_stats.upstream_response_times.insert(server.to_string(), response_time_ms);
    }

    /// 记录上游DNS错误
    pub fn record_upstream_error(&mut self, server: &str) {
        *self.upstream_stats.upstream_errors.entry(server.to_string()).or_insert(0) += 1;
    }

    /// 获取查询统计
    pub fn get_query_stats(&self) -> QueryStats {
        self.query_stats.clone()
    }

    /// 获取分类统计
    pub fn get_classification_stats(&self) -> ClassificationStats {
        self.classification_stats.clone()
    }

    /// 获取缓存统计
    pub fn get_cache_stats(&self) -> CacheStats {
        self.cache_stats.clone()
    }

    /// 获取上游DNS统计
    pub fn get_upstream_stats(&self) -> UpstreamStats {
        self.upstream_stats.clone()
    }

    /// 获取运行时间（第二个定义，删除重复）

    /// 获取综合统计报告
    pub fn get_summary_report(&self) -> StatsSummary {
        let uptime = self.get_uptime();
        let success_rate = if self.query_stats.total_queries > 0 {
            self.query_stats.successful_queries as f64 / self.query_stats.total_queries as f64
        } else {
            0.0
        };

        StatsSummary {
            uptime_seconds: uptime.as_secs(),
            total_queries: self.query_stats.total_queries,
            success_rate,
            avg_response_time_ms: self.query_stats.avg_response_time_ms,
            queries_per_second: self.query_stats.queries_per_second,
            cache_hit_rate: self.cache_stats.cache_hit_rate,
            direct_queries_ratio: if self.query_stats.total_queries > 0 {
                self.classification_stats.direct_queries as f64 / self.query_stats.total_queries as f64
            } else {
                0.0
            },
            proxy_queries_ratio: if self.query_stats.total_queries > 0 {
                self.classification_stats.proxy_queries as f64 / self.query_stats.total_queries as f64
            } else {
                0.0
            },
        }
    }

    /// 重置统计信息
    pub fn reset_stats(&mut self) {
        self.query_stats = QueryStats::default();
        self.classification_stats = ClassificationStats::default();
        self.cache_stats = CacheStats::default();
        self.upstream_stats = UpstreamStats::default();
        self.start_time = Instant::now();
        
        info!("📊 统计信息已重置");
    }

    /// 更新平均响应时间
    fn update_avg_response_time(&mut self) {
        if !self.query_stats.response_times.is_empty() {
            let total_ms: f64 = self.query_stats.response_times
                .iter()
                .map(|d| d.as_secs_f64() * 1000.0)
                .sum();
            
            self.query_stats.avg_response_time_ms = total_ms / self.query_stats.response_times.len() as f64;
        }
    }

    /// 更新QPS
    fn update_qps(&mut self) {
        let uptime = self.start_time.elapsed();
        if uptime.as_secs() > 0 {
            self.query_stats.queries_per_second = self.query_stats.total_queries as f64 / uptime.as_secs_f64();
        }
    }

    /// 清理旧的响应时间数据（保持最近1000条）
    pub fn cleanup_old_response_times(&mut self) {
        const MAX_RESPONSE_TIMES: usize = 1000;
        
        if self.query_stats.response_times.len() > MAX_RESPONSE_TIMES {
            let excess = self.query_stats.response_times.len() - MAX_RESPONSE_TIMES;
            self.query_stats.response_times.drain(0..excess);
            debug!("🧹 清理了 {} 条旧的响应时间记录", excess);
        }
    }

    /// 获取响应时间百分位数
    pub fn get_response_time_percentiles(&self) -> ResponseTimePercentiles {
        if self.query_stats.response_times.is_empty() {
            return ResponseTimePercentiles::default();
        }

        let mut times: Vec<f64> = self.query_stats.response_times
            .iter()
            .map(|d| d.as_secs_f64() * 1000.0)
            .collect();
        
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let len = times.len();
        ResponseTimePercentiles {
            p50: times[len * 50 / 100],
            p90: times[len * 90 / 100],
            p95: times[len * 95 / 100],
            p99: times[len * 99 / 100],
        }
    }
}

/// 统计摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsSummary {
    pub uptime_seconds: u64,
    pub total_queries: u64,
    pub success_rate: f64,
    pub avg_response_time_ms: f64,
    pub queries_per_second: f64,
    pub cache_hit_rate: f64,
    pub direct_queries_ratio: f64,
    pub proxy_queries_ratio: f64,
}

/// 响应时间百分位数
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ResponseTimePercentiles {
    pub p50: f64,
    pub p90: f64,
    pub p95: f64,
    pub p99: f64,
}

impl Default for StatsManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_stats_manager_creation() {
        let manager = StatsManager::new();
        let stats = manager.get_query_stats();
        
        assert_eq!(stats.total_queries, 0);
        assert_eq!(stats.successful_queries, 0);
        assert_eq!(stats.failed_queries, 0);
    }

    #[test]
    fn test_record_query() {
        let mut manager = StatsManager::new();
        
        manager.record_query(true, Duration::from_millis(50));
        manager.record_query(false, Duration::from_millis(100));
        
        let stats = manager.get_query_stats();
        assert_eq!(stats.total_queries, 2);
        assert_eq!(stats.successful_queries, 1);
        assert_eq!(stats.failed_queries, 1);
        assert_eq!(stats.min_response_time_ms, 50.0);
        assert_eq!(stats.max_response_time_ms, 100.0);
        assert_eq!(stats.avg_response_time_ms, 75.0);
    }

    #[test]
    fn test_record_classification() {
        let mut manager = StatsManager::new();
        
        manager.record_classification(true, true);   // 直连，缓存命中
        manager.record_classification(false, false); // 代理，缓存未命中
        
        let stats = manager.get_classification_stats();
        assert_eq!(stats.direct_queries, 1);
        assert_eq!(stats.proxy_queries, 1);
        assert_eq!(stats.classification_cache_hits, 1);
        assert_eq!(stats.classification_cache_misses, 1);
    }

    #[test]
    fn test_record_cache_stats() {
        let mut manager = StatsManager::new();
        
        manager.record_cache_stats(80, 20, 500, 1000);
        
        let stats = manager.get_cache_stats();
        assert_eq!(stats.dns_cache_hits, 80);
        assert_eq!(stats.dns_cache_misses, 20);
        assert_eq!(stats.cache_size, 500);
        assert_eq!(stats.cache_capacity, 1000);
        assert_eq!(stats.cache_hit_rate, 0.8);
    }

    #[test]
    fn test_record_upstream_query() {
        let mut manager = StatsManager::new();
        
        manager.record_upstream_query(true, "223.5.5.5:53", Duration::from_millis(30));
        manager.record_upstream_query(false, "1.1.1.1:53", Duration::from_millis(50));
        
        let stats = manager.get_upstream_stats();
        assert_eq!(stats.direct_dns_queries, 1);
        assert_eq!(stats.remote_dns_queries, 1);
        assert_eq!(stats.upstream_response_times.len(), 2);
    }

    #[test]
    fn test_summary_report() {
        let mut manager = StatsManager::new();
        
        manager.record_query(true, Duration::from_millis(50));
        manager.record_query(true, Duration::from_millis(60));
        manager.record_classification(true, true);
        manager.record_classification(false, false);
        manager.record_cache_stats(8, 2, 100, 200);
        
        let summary = manager.get_summary_report();
        assert_eq!(summary.total_queries, 2);
        assert_eq!(summary.success_rate, 1.0);
        assert_eq!(summary.avg_response_time_ms, 55.0);
        assert_eq!(summary.cache_hit_rate, 0.8);
        assert_eq!(summary.direct_queries_ratio, 0.5);
        assert_eq!(summary.proxy_queries_ratio, 0.5);
    }

    #[test]
    fn test_response_time_percentiles() {
        let mut manager = StatsManager::new();
        
        // 添加一些响应时间数据
        for i in 1..=100 {
            manager.record_query(true, Duration::from_millis(i));
        }
        
        let percentiles = manager.get_response_time_percentiles();
        assert!(percentiles.p50 > 0.0);
        assert!(percentiles.p90 > percentiles.p50);
        assert!(percentiles.p95 > percentiles.p90);
        assert!(percentiles.p99 > percentiles.p95);
    }

    #[test]
    fn test_reset_stats() {
        let mut manager = StatsManager::new();
        
        manager.record_query(true, Duration::from_millis(50));
        assert_eq!(manager.get_query_stats().total_queries, 1);
        
        manager.reset_stats();
        assert_eq!(manager.get_query_stats().total_queries, 0);
    }

    #[test]
    fn test_cleanup_old_response_times() {
        let mut manager = StatsManager::new();
        
        // 添加超过1000条记录
        for i in 1..=1200 {
            manager.record_query(true, Duration::from_millis(i));
        }
        
        assert_eq!(manager.query_stats.response_times.len(), 1200);
        
        manager.cleanup_old_response_times();
        assert_eq!(manager.query_stats.response_times.len(), 1000);
    }
}
