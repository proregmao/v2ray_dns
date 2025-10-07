//! 统计和监控模块
//!
//! 提供查询统计、性能监控等功能

pub mod metrics;
pub mod monitor;

// 重新导出主要类型
pub use metrics::{
    StatsManager,
    RoutingStats,
    DnsQueryStats,
    RoutingDecisionStats,
    UpstreamDnsStats,
    CachePerformanceStats,
    CacheStats,
    IpValidationStats,
    SystemResourceStats,
    StatsSummaryReport,
    PerformanceMetrics,
};

pub use monitor::{
    SystemMonitor,
    MonitorConfig,
    HealthStatus,
    HealthCheckResult,
    Alert,
    AlertLevel,
    MonitorSummary,
};
