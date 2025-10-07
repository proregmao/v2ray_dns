//! 缓存系统模块
//!
//! 实现高性能的LRU缓存机制

pub mod lru;
pub mod ttl;
pub mod lru_cache;

// 重新导出主要类型
pub use lru::{LruCache, LruStats};
pub use ttl::{TtlCache, TtlStats};
pub use lru_cache::{DnsCache, DnsQueryKey, DnsCacheConfig, DomainClassificationCache};
