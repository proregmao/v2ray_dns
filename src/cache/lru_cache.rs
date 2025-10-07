//! DNS查询结果缓存实现
//!
//! 基于TTL缓存实现DNS查询结果的缓存机制

use super::ttl::{TtlCache, TtlStats};
// use crate::upstream::{DnsQuery, DnsResponse, QueryType};
use std::time::Duration;
use std::hash::{Hash, Hasher};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

/// DNS查询缓存键
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DnsQueryKey {
    /// 域名
    pub domain: String,
    /// 查询类型（字符串形式）
    pub query_type: String,
}

impl DnsQueryKey {
    /// 创建新的DNS查询键
    pub fn new(domain: String, query_type: String) -> Self {
        Self { domain, query_type }
    }
}

impl std::fmt::Display for DnsQueryKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.domain, self.query_type)
    }
}

/// DNS缓存配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsCacheConfig {
    /// 缓存容量
    pub capacity: usize,
    /// 默认TTL
    pub default_ttl: Duration,
    /// 最小TTL
    pub min_ttl: Duration,
    /// 最大TTL
    pub max_ttl: Duration,
    /// 清理间隔
    pub cleanup_interval: Duration,
}

impl Default for DnsCacheConfig {
    fn default() -> Self {
        Self {
            capacity: 10000,
            default_ttl: Duration::from_secs(300), // 5分钟
            min_ttl: Duration::from_secs(30),      // 30秒
            max_ttl: Duration::from_secs(3600),    // 1小时
            cleanup_interval: Duration::from_secs(60), // 1分钟
        }
    }
}

/// DNS查询结果缓存
pub struct DnsCache {
    /// TTL缓存（暂时使用String作为值类型）
    cache: TtlCache<DnsQueryKey, String>,
    /// 配置
    config: DnsCacheConfig,
}

impl DnsCache {
    /// 创建新的DNS缓存
    pub fn new() -> Self {
        Self::with_config(DnsCacheConfig::default())
    }

    /// 使用指定配置创建DNS缓存
    pub fn with_config(config: DnsCacheConfig) -> Self {
        info!("创建DNS查询缓存: 容量 {}, 默认TTL {:?}",
              config.capacity, config.default_ttl);

        let cache = TtlCache::with_cleanup_interval(
            config.capacity,
            config.default_ttl,
            config.cleanup_interval,
        );

        Self { cache, config }
    }

    /// 获取缓存的DNS响应
    pub fn get(&self, domain: &str, query_type: &str) -> Option<String> {
        let key = DnsQueryKey::new(domain.to_string(), query_type.to_string());
        if let Some(response) = self.cache.get(&key) {
            debug!("DNS缓存命中: {}", key);
            Some(response)
        } else {
            debug!("DNS缓存未命中: {}", key);
            None
        }
    }

    /// 缓存DNS响应
    pub fn put(&self, domain: String, query_type: String, response: String) {
        let key = DnsQueryKey::new(domain, query_type);

        // 使用默认TTL
        let ttl = self.config.default_ttl;

        self.cache.put_with_ttl(key.clone(), response, ttl);
        debug!("DNS缓存存储: {} (TTL: {:?})", key, ttl);
    }

    /// 移除缓存项
    pub fn remove(&self, domain: &str, query_type: &str) -> Option<String> {
        let key = DnsQueryKey::new(domain.to_string(), query_type.to_string());
        if let Some(response) = self.cache.remove(&key) {
            debug!("DNS缓存移除: {}", key);
            Some(response)
        } else {
            None
        }
    }

    /// 清空缓存
    pub fn clear(&self) {
        self.cache.clear();
        info!("DNS缓存已清空");
    }

    /// 手动清理过期项
    pub fn cleanup_expired(&self) -> usize {
        let removed = self.cache.cleanup_expired();
        if removed > 0 {
            info!("DNS缓存清理: 移除 {} 个过期项", removed);
        }
        removed
    }

    /// 获取统计信息
    pub fn stats(&self) -> TtlStats {
        self.cache.stats()
    }

    /// 检查是否包含查询
    pub fn contains(&self, domain: &str, query_type: &str) -> bool {
        let key = DnsQueryKey::new(domain.to_string(), query_type.to_string());
        self.cache.contains_key(&key)
    }

    /// 获取缓存大小
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.cache.capacity()
    }

    /// 获取配置
    pub fn config(&self) -> &DnsCacheConfig {
        &self.config
    }

    /// 计算TTL（简化版本）
    fn calculate_ttl(&self, _response_data: &str) -> Duration {
        // 使用默认TTL，限制在配置的范围内
        self.config.default_ttl
            .max(self.config.min_ttl)
            .min(self.config.max_ttl)
    }
}

impl Default for DnsCache {
    fn default() -> Self {
        Self::new()
    }
}

/// 域名分类结果缓存
pub struct DomainClassificationCache {
    /// LRU缓存（分类结果通常不需要TTL）
    cache: super::lru::LruCache<String, crate::classifier::ClassificationResult>,
}

impl DomainClassificationCache {
    /// 创建新的域名分类缓存
    pub fn new(capacity: usize) -> Self {
        info!("创建域名分类缓存: 容量 {}", capacity);
        Self {
            cache: super::lru::LruCache::new(capacity),
        }
    }

    /// 获取缓存的分类结果
    pub fn get(&self, domain: &str) -> Option<crate::classifier::ClassificationResult> {
        if let Some(result) = self.cache.get(&domain.to_string()) {
            debug!("域名分类缓存命中: {}", domain);
            Some(result)
        } else {
            debug!("域名分类缓存未命中: {}", domain);
            None
        }
    }

    /// 缓存分类结果
    pub fn put(&self, domain: String, result: crate::classifier::ClassificationResult) {
        self.cache.put(domain.clone(), result);
        debug!("域名分类缓存存储: {}", domain);
    }

    /// 移除缓存项
    pub fn remove(&self, domain: &str) -> Option<crate::classifier::ClassificationResult> {
        if let Some(result) = self.cache.remove(&domain.to_string()) {
            debug!("域名分类缓存移除: {}", domain);
            Some(result)
        } else {
            None
        }
    }

    /// 清空缓存
    pub fn clear(&self) {
        self.cache.clear();
        info!("域名分类缓存已清空");
    }

    /// 获取统计信息
    pub fn stats(&self) -> super::lru::LruStats {
        self.cache.stats()
    }

    /// 检查是否包含域名
    pub fn contains(&self, domain: &str) -> bool {
        self.cache.contains_key(&domain.to_string())
    }

    /// 获取缓存大小
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.cache.capacity()
    }
}

impl Default for DomainClassificationCache {
    fn default() -> Self {
        Self::new(5000) // 默认容量5000
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_dns_query_key_creation() {
        let key = DnsQueryKey::new("example.com".to_string(), "A".to_string());
        assert_eq!(key.domain, "example.com");
        assert_eq!(key.query_type, "A");
        assert_eq!(key.to_string(), "example.com:A");
    }

    #[test]
    fn test_dns_cache_config_default() {
        let config = DnsCacheConfig::default();
        assert_eq!(config.capacity, 10000);
        assert_eq!(config.default_ttl, Duration::from_secs(300));
        assert_eq!(config.min_ttl, Duration::from_secs(30));
        assert_eq!(config.max_ttl, Duration::from_secs(3600));
        assert_eq!(config.cleanup_interval, Duration::from_secs(60));
    }

    #[test]
    fn test_dns_cache_creation() {
        let cache = DnsCache::new();
        assert_eq!(cache.capacity(), 10000);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_dns_cache_put_get() {
        let cache = DnsCache::new();

        cache.put("example.com".to_string(), "A".to_string(), "1.2.3.4".to_string());
        cache.put("google.com".to_string(), "AAAA".to_string(), "2001:db8::1".to_string());

        assert_eq!(cache.get("example.com", "A"), Some("1.2.3.4".to_string()));
        assert_eq!(cache.get("google.com", "AAAA"), Some("2001:db8::1".to_string()));
        assert_eq!(cache.get("notfound.com", "A"), None);
    }

    #[test]
    fn test_dns_cache_remove() {
        let cache = DnsCache::new();

        cache.put("example.com".to_string(), "A".to_string(), "1.2.3.4".to_string());

        assert_eq!(cache.remove("example.com", "A"), Some("1.2.3.4".to_string()));
        assert_eq!(cache.get("example.com", "A"), None);
        assert_eq!(cache.remove("notfound.com", "A"), None);
    }

    #[test]
    fn test_dns_cache_contains() {
        let cache = DnsCache::new();

        cache.put("example.com".to_string(), "A".to_string(), "1.2.3.4".to_string());

        assert!(cache.contains("example.com", "A"));
        assert!(!cache.contains("notfound.com", "A"));
    }

    #[test]
    fn test_dns_cache_clear() {
        let cache = DnsCache::new();

        cache.put("example.com".to_string(), "A".to_string(), "1.2.3.4".to_string());
        cache.put("google.com".to_string(), "A".to_string(), "8.8.8.8".to_string());

        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.get("example.com", "A"), None);
    }

    #[test]
    fn test_domain_classification_cache_creation() {
        let cache = DomainClassificationCache::new(1000);
        assert_eq!(cache.capacity(), 1000);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_domain_classification_cache_put_get() {
        let cache = DomainClassificationCache::new(1000);

        // 创建测试分类结果
        let result = crate::classifier::ClassificationResult {
            domain: "example.com".to_string(),
            category: crate::classifier::DomainCategory::Direct,
            matched_rule: "test_rule".to_string(),
            confidence: 0.9,
        };

        cache.put("example.com".to_string(), result.clone());

        let retrieved = cache.get("example.com");
        assert!(retrieved.is_some());
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.domain, "example.com");
        assert_eq!(retrieved.confidence, 0.9);
    }

    #[test]
    fn test_domain_classification_cache_remove() {
        let cache = DomainClassificationCache::new(1000);

        let result = crate::classifier::ClassificationResult {
            domain: "example.com".to_string(),
            category: crate::classifier::DomainCategory::Direct,
            matched_rule: "test_rule".to_string(),
            confidence: 0.9,
        };

        cache.put("example.com".to_string(), result);

        let removed = cache.remove("example.com");
        assert!(removed.is_some());
        assert_eq!(cache.get("example.com"), None);
    }

    #[test]
    fn test_domain_classification_cache_contains() {
        let cache = DomainClassificationCache::new(1000);

        let result = crate::classifier::ClassificationResult {
            domain: "example.com".to_string(),
            category: crate::classifier::DomainCategory::Direct,
            matched_rule: "test_rule".to_string(),
            confidence: 0.9,
        };

        cache.put("example.com".to_string(), result);

        assert!(cache.contains("example.com"));
        assert!(!cache.contains("notfound.com"));
    }

    #[test]
    fn test_domain_classification_cache_clear() {
        let cache = DomainClassificationCache::new(1000);

        let result = crate::classifier::ClassificationResult {
            domain: "example.com".to_string(),
            category: crate::classifier::DomainCategory::Direct,
            matched_rule: "test_rule".to_string(),
            confidence: 0.9,
        };

        cache.put("example.com".to_string(), result);

        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.get("example.com"), None);
    }
}
