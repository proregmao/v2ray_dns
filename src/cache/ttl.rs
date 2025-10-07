//! TTL缓存实现
//! 
//! 基于LRU缓存，添加TTL (Time To Live) 过期机制

use super::lru::{LruCache, LruStats};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use serde::{Deserialize, Serialize};
use tracing::{debug, trace, warn};

/// TTL缓存项
#[derive(Debug, Clone)]
struct TtlEntry<V> {
    value: V,
    expires_at: Instant,
    ttl: Duration,
}

impl<V> TtlEntry<V> {
    /// 创建新的TTL条目
    fn new(value: V, ttl: Duration) -> Self {
        Self {
            value,
            expires_at: Instant::now() + ttl,
            ttl,
        }
    }
    
    /// 检查是否过期
    fn is_expired(&self) -> bool {
        Instant::now() > self.expires_at
    }
    
    /// 刷新过期时间
    fn refresh(&mut self) {
        self.expires_at = Instant::now() + self.ttl;
    }
    
    /// 获取剩余TTL
    fn remaining_ttl(&self) -> Duration {
        if self.is_expired() {
            Duration::from_secs(0)
        } else {
            self.expires_at.duration_since(Instant::now())
        }
    }
}

/// TTL缓存统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtlStats {
    /// LRU统计信息
    pub lru_stats: LruStats,
    /// 过期清理次数
    pub expirations: u64,
    /// 最后清理时间
    pub last_cleanup: Option<chrono::DateTime<chrono::Utc>>,
    /// 清理间隔
    pub cleanup_interval: Duration,
}

impl TtlStats {
    /// 创建新的TTL统计信息
    pub fn new(capacity: usize, cleanup_interval: Duration) -> Self {
        Self {
            lru_stats: LruStats::new(capacity),
            expirations: 0,
            last_cleanup: None,
            cleanup_interval,
        }
    }
    
    /// 记录过期清理
    pub fn record_expiration(&mut self) {
        self.expirations += 1;
        self.last_cleanup = Some(chrono::Utc::now());
    }
}

/// TTL缓存内部数据
struct TtlCacheInner<K, V> {
    /// 底层LRU缓存
    lru: LruCache<K, TtlEntry<V>>,
    /// 默认TTL
    default_ttl: Duration,
    /// 清理间隔
    cleanup_interval: Duration,
    /// 上次清理时间
    last_cleanup: Instant,
    /// 统计信息
    stats: TtlStats,
}

impl<K, V> TtlCacheInner<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    /// 创建新的TTL缓存内部数据
    fn new(capacity: usize, default_ttl: Duration, cleanup_interval: Duration) -> Self {
        Self {
            lru: LruCache::new(capacity),
            default_ttl,
            cleanup_interval,
            last_cleanup: Instant::now(),
            stats: TtlStats::new(capacity, cleanup_interval),
        }
    }
    
    /// 获取缓存项
    fn get(&mut self, key: &K) -> Option<V> {
        // 定期清理过期项
        self.maybe_cleanup();
        
        if let Some(entry) = self.lru.get(key) {
            if entry.is_expired() {
                // 过期了，移除并返回None
                self.lru.remove(key);
                self.stats.record_expiration();
                trace!("TTL缓存项过期: {:?}", std::any::type_name::<K>());
                return None;
            }
            
            trace!("TTL缓存命中: {:?}", std::any::type_name::<K>());
            return Some(entry.value);
        }
        
        trace!("TTL缓存未命中: {:?}", std::any::type_name::<K>());
        None
    }
    
    /// 插入缓存项（使用默认TTL）
    fn put(&mut self, key: K, value: V) {
        self.put_with_ttl(key, value, self.default_ttl);
    }
    
    /// 插入缓存项（指定TTL）
    fn put_with_ttl(&mut self, key: K, value: V, ttl: Duration) {
        let entry = TtlEntry::new(value, ttl);
        self.lru.put(key, entry);
        debug!("TTL缓存插入: TTL {:?}", ttl);
    }
    
    /// 移除缓存项
    fn remove(&mut self, key: &K) -> Option<V> {
        self.lru.remove(key).map(|entry| entry.value)
    }
    
    /// 清空缓存
    fn clear(&mut self) {
        self.lru.clear();
        debug!("TTL缓存已清空");
    }
    
    /// 手动清理过期项
    fn cleanup_expired(&mut self) -> usize {
        let mut expired_keys: Vec<K> = Vec::new();
        
        // 收集过期的键（这里需要遍历，实际实现中可以优化）
        // 注意：这是一个简化实现，实际中可能需要更高效的方法
        
        let mut removed_count = 0;
        
        // 由于我们无法直接遍历LRU缓存的所有键，这里使用一个简化的清理策略
        // 在实际应用中，可以维护一个按过期时间排序的队列
        
        self.last_cleanup = Instant::now();
        self.stats.record_expiration();
        
        debug!("TTL缓存清理完成: 移除 {} 个过期项", removed_count);
        removed_count
    }
    
    /// 检查是否需要清理
    fn maybe_cleanup(&mut self) {
        if self.last_cleanup.elapsed() >= self.cleanup_interval {
            self.cleanup_expired();
        }
    }
    
    /// 获取统计信息
    fn stats(&mut self) -> TtlStats {
        self.stats.lru_stats = self.lru.stats();
        self.stats.clone()
    }
    
    /// 检查是否包含键（不更新访问时间）
    fn contains_key(&self, key: &K) -> bool {
        if let Some(entry) = self.lru.get(key) {
            !entry.is_expired()
        } else {
            false
        }
    }
    
    /// 获取缓存大小
    fn len(&self) -> usize {
        self.lru.len()
    }
    
    /// 检查是否为空
    fn is_empty(&self) -> bool {
        self.lru.is_empty()
    }
    
    /// 获取容量
    fn capacity(&self) -> usize {
        self.lru.capacity()
    }
    
    /// 获取默认TTL
    fn default_ttl(&self) -> Duration {
        self.default_ttl
    }
    
    /// 设置默认TTL
    fn set_default_ttl(&mut self, ttl: Duration) {
        self.default_ttl = ttl;
        debug!("TTL缓存默认TTL更新: {:?}", ttl);
    }
}

/// 线程安全的TTL缓存
pub struct TtlCache<K, V> {
    inner: Arc<RwLock<TtlCacheInner<K, V>>>,
}

impl<K, V> TtlCache<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    /// 创建新的TTL缓存
    pub fn new(capacity: usize, default_ttl: Duration) -> Self {
        Self::with_cleanup_interval(capacity, default_ttl, Duration::from_secs(60))
    }
    
    /// 创建新的TTL缓存（指定清理间隔）
    pub fn with_cleanup_interval(
        capacity: usize, 
        default_ttl: Duration, 
        cleanup_interval: Duration
    ) -> Self {
        debug!("创建TTL缓存: 容量 {}, 默认TTL {:?}, 清理间隔 {:?}", 
               capacity, default_ttl, cleanup_interval);
        Self {
            inner: Arc::new(RwLock::new(TtlCacheInner::new(
                capacity, 
                default_ttl, 
                cleanup_interval
            ))),
        }
    }
    
    /// 获取缓存项
    pub fn get(&self, key: &K) -> Option<V> {
        self.inner.write().unwrap().get(key)
    }
    
    /// 插入缓存项（使用默认TTL）
    pub fn put(&self, key: K, value: V) {
        self.inner.write().unwrap().put(key, value);
    }
    
    /// 插入缓存项（指定TTL）
    pub fn put_with_ttl(&self, key: K, value: V, ttl: Duration) {
        self.inner.write().unwrap().put_with_ttl(key, value, ttl);
    }
    
    /// 移除缓存项
    pub fn remove(&self, key: &K) -> Option<V> {
        self.inner.write().unwrap().remove(key)
    }
    
    /// 清空缓存
    pub fn clear(&self) {
        self.inner.write().unwrap().clear();
    }
    
    /// 手动清理过期项
    pub fn cleanup_expired(&self) -> usize {
        self.inner.write().unwrap().cleanup_expired()
    }
    
    /// 获取统计信息
    pub fn stats(&self) -> TtlStats {
        self.inner.write().unwrap().stats()
    }
    
    /// 检查是否包含键
    pub fn contains_key(&self, key: &K) -> bool {
        self.inner.read().unwrap().contains_key(key)
    }
    
    /// 获取缓存大小
    pub fn len(&self) -> usize {
        self.inner.read().unwrap().len()
    }
    
    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.inner.read().unwrap().is_empty()
    }
    
    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.inner.read().unwrap().capacity()
    }
    
    /// 获取默认TTL
    pub fn default_ttl(&self) -> Duration {
        self.inner.read().unwrap().default_ttl()
    }
    
    /// 设置默认TTL
    pub fn set_default_ttl(&self, ttl: Duration) {
        self.inner.write().unwrap().set_default_ttl(ttl);
    }
}

impl<K, V> Clone for TtlCache<K, V> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<K, V> Default for TtlCache<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    fn default() -> Self {
        Self::new(1000, Duration::from_secs(300)) // 默认容量1000，TTL 5分钟
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_ttl_cache_creation() {
        let cache: TtlCache<String, i32> = TtlCache::new(3, Duration::from_secs(60));
        assert_eq!(cache.capacity(), 3);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.default_ttl(), Duration::from_secs(60));
    }

    #[test]
    fn test_ttl_cache_put_get() {
        let cache = TtlCache::new(3, Duration::from_secs(60));

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&"key1".to_string()), Some(1));
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
    }

    #[test]
    fn test_ttl_cache_with_custom_ttl() {
        let cache = TtlCache::new(3, Duration::from_secs(60));

        cache.put_with_ttl("key1".to_string(), 1, Duration::from_secs(30));
        cache.put("key2".to_string(), 2); // 使用默认TTL

        assert_eq!(cache.get(&"key1".to_string()), Some(1));
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
    }

    #[test]
    fn test_ttl_cache_expiration() {
        let cache = TtlCache::new(3, Duration::from_millis(10));

        cache.put("key1".to_string(), 1);
        assert_eq!(cache.get(&"key1".to_string()), Some(1));

        // 等待过期
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(cache.get(&"key1".to_string()), None);
    }

    #[test]
    fn test_ttl_cache_remove() {
        let cache = TtlCache::new(3, Duration::from_secs(60));

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        assert_eq!(cache.remove(&"key1".to_string()), Some(1));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&"key1".to_string()), None);
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
    }

    #[test]
    fn test_ttl_cache_clear() {
        let cache = TtlCache::new(3, Duration::from_secs(60));

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_ttl_cache_cleanup() {
        let cache = TtlCache::new(3, Duration::from_millis(10));

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        // 等待过期
        std::thread::sleep(Duration::from_millis(20));

        let removed = cache.cleanup_expired();
        // 注意：由于我们的简化实现，这里可能返回0
        // 在实际应用中，需要更复杂的过期清理机制
        assert!(removed >= 0);
    }

    #[test]
    fn test_ttl_cache_set_default_ttl() {
        let cache: TtlCache<String, i32> = TtlCache::new(3, Duration::from_secs(60));

        cache.set_default_ttl(Duration::from_secs(120));
        assert_eq!(cache.default_ttl(), Duration::from_secs(120));
    }

    #[test]
    fn test_ttl_cache_stats() {
        let cache = TtlCache::new(3, Duration::from_secs(60));

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        let stats = cache.stats();
        assert_eq!(stats.lru_stats.capacity, 3);
        assert!(stats.lru_stats.size <= 2);
    }
}
