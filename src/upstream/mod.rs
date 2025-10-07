//! 上游DNS管理器模块
//! 
//! 实现多上游DNS服务器管理，支持并发查询、响应选择、故障转移等功能

pub mod manager;
pub mod resolver;

pub use manager::{UpstreamDnsManager, UpstreamDnsServer, QueryStrategy, HealthStatus, QueryResult, UpstreamStats, ServerStats};
pub use resolver::{DnsResolver, DnsQuery, DnsResponse, QueryType, DnsRecord};
