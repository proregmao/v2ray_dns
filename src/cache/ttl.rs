//! TTL缓存实现
//! 
//! 基于时间过期的缓存系统

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};
use tokio::time::interval;
use tracing::{debug, warn};

/// TTL缓存
#[derive(Debug)]
pub struct TtlCache<K, V> {
    /// 数据存储
    data: HashMap<K, CacheEntry<V>>,
    /// 默认TTL
    default_ttl: Duration,
    /// 最大容量
    max_capacity: usize,
    /// 统计信息
    stats: TtlCacheStats,
}

/// 缓存条目
#[derive(Debug, Clone)]
struct CacheEntry<V> {
    /// 值
    value: V,
    /// 过期时间
    expires_at: Instant,
    /// 创建时间
    created_at: Instant,
    /// 访问次数
    access_count: u64,
}

/// TTL缓存统计信息
#[derive(Debug, Default, Clone)]
pub struct TtlCacheStats {
    /// 总插入次数
    pub total_inserts: u64,
    /// 总查询次数
    pub total_gets: u64,
    /// 缓存命中次数
    pub cache_hits: u64,
    /// 缓存未命中次数
    pub cache_misses: u64,
    /// 过期清理次数
    pub expired_cleanups: u64,
    /// 容量清理次数
    pub capacity_cleanups: u64,
}

impl<K: Hash + Eq + Clone, V: Clone> TtlCache<K, V> {
    /// 创建新的TTL缓存
    pub fn new(max_capacity: usize, default_ttl: Duration) -> Self {
        Self {
            data: HashMap::new(),
            default_ttl,
            max_capacity,
            stats: TtlCacheStats::default(),
        }
    }

    /// 插入值（使用默认TTL）
    pub fn insert(&mut self, key: K, value: V) {
        self.insert_with_ttl(key, value, self.default_ttl);
    }

    /// 插入值（指定TTL）
    pub fn insert_with_ttl(&mut self, key: K, value: V, ttl: Duration) {
        let now = Instant::now();
        let entry = CacheEntry {
            value,
            expires_at: now + ttl,
            created_at: now,
            access_count: 0,
        };

        // 检查容量限制
        if self.data.len() >= self.max_capacity && !self.data.contains_key(&key) {
            self.evict_oldest();
            self.stats.capacity_cleanups += 1;
        }

        self.data.insert(key, entry);
        self.stats.total_inserts += 1;
    }

    /// 获取值
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.stats.total_gets += 1;

        // 先检查是否过期
        let now = Instant::now();
        if let Some(entry) = self.data.get(key) {
            if now > entry.expires_at {
                self.data.remove(key);
                self.stats.cache_misses += 1;
                return None;
            }
        }

        // 如果没有过期，获取并更新统计
        if let Some(entry) = self.data.get_mut(key) {
            entry.access_count += 1;
            self.stats.cache_hits += 1;
            Some(&entry.value)
        } else {
            self.stats.cache_misses += 1;
            None
        }
    }

    /// 获取值的克隆
    pub fn get_cloned(&mut self, key: &K) -> Option<V> {
        self.get(key).cloned()
    }

    /// 移除值
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.data.remove(key).map(|entry| entry.value)
    }

    /// 检查是否包含键
    pub fn contains(&self, key: &K) -> bool {
        if let Some(entry) = self.data.get(key) {
            Instant::now() <= entry.expires_at
        } else {
            false
        }
    }

    /// 获取当前大小
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.max_capacity
    }

    /// 清理过期条目
    pub fn cleanup_expired(&mut self) -> usize {
        let now = Instant::now();
        let initial_size = self.data.len();

        self.data.retain(|_, entry| now <= entry.expires_at);

        let cleaned_count = initial_size - self.data.len();
        if cleaned_count > 0 {
            self.stats.expired_cleanups += cleaned_count as u64;
            debug!("🧹 清理了 {} 个过期缓存条目", cleaned_count);
        }

        cleaned_count
    }

    /// 清空缓存
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// 获取所有键
    pub fn keys(&self) -> Vec<&K> {
        let now = Instant::now();
        self.data
            .iter()
            .filter(|(_, entry)| now <= entry.expires_at)
            .map(|(key, _)| key)
            .collect()
    }

    /// 获取统计信息
    pub fn get_stats(&self) -> TtlCacheStats {
        self.stats.clone()
    }

    /// 重置统计信息
    pub fn reset_stats(&mut self) {
        self.stats = TtlCacheStats::default();
    }

    /// 获取缓存命中率
    pub fn hit_rate(&self) -> f64 {
        if self.stats.total_gets == 0 {
            0.0
        } else {
            self.stats.cache_hits as f64 / self.stats.total_gets as f64
        }
    }

    /// 获取负载因子
    pub fn load_factor(&self) -> f64 {
        self.data.len() as f64 / self.max_capacity as f64
    }

    /// 淘汰最旧的条目
    fn evict_oldest(&mut self) {
        if let Some((oldest_key, _)) = self.data
            .iter()
            .min_by_key(|(_, entry)| entry.created_at)
            .map(|(k, v)| (k.clone(), v.clone()))
        {
            self.data.remove(&oldest_key);
            debug!("🗑️ 淘汰最旧的缓存条目");
        }
    }

    /// 获取条目信息
    pub fn get_entry_info(&self, key: &K) -> Option<EntryInfo> {
        self.data.get(key).map(|entry| {
            let now = Instant::now();
            EntryInfo {
                created_at: entry.created_at,
                expires_at: entry.expires_at,
                access_count: entry.access_count,
                is_expired: now > entry.expires_at,
                remaining_ttl: if now <= entry.expires_at {
                    Some(entry.expires_at - now)
                } else {
                    None
                },
            }
        })
    }

    /// 启动自动清理任务
    pub async fn start_auto_cleanup(&mut self, cleanup_interval: Duration) {
        let mut interval = interval(cleanup_interval);
        
        loop {
            interval.tick().await;
            let cleaned = self.cleanup_expired();
            if cleaned > 0 {
                debug!("🔄 自动清理了 {} 个过期条目", cleaned);
            }
        }
    }
}

/// 条目信息
#[derive(Debug, Clone)]
pub struct EntryInfo {
    pub created_at: Instant,
    pub expires_at: Instant,
    pub access_count: u64,
    pub is_expired: bool,
    pub remaining_ttl: Option<Duration>,
}

impl<K, V> Default for TtlCache<K, V>
where
    K: Hash + Eq + Clone,
    V: Clone,
{
    fn default() -> Self {
        Self::new(1000, Duration::from_secs(300)) // 默认1000容量，5分钟TTL
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{sleep, Duration};

    #[tokio::test]
    async fn test_ttl_cache_creation() {
        let cache: TtlCache<String, i32> = TtlCache::new(100, Duration::from_secs(60));
        assert_eq!(cache.capacity(), 100);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[tokio::test]
    async fn test_insert_and_get() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 42);
        assert_eq!(cache.get(&"key1".to_string()), Some(&42));
        assert_eq!(cache.len(), 1);
    }

    #[tokio::test]
    async fn test_ttl_expiration() {
        let mut cache = TtlCache::new(10, Duration::from_millis(100));
        
        cache.insert("key1".to_string(), 42);
        assert_eq!(cache.get(&"key1".to_string()), Some(&42));
        
        // 等待过期
        sleep(Duration::from_millis(150)).await;
        assert_eq!(cache.get(&"key1".to_string()), None);
    }

    #[tokio::test]
    async fn test_custom_ttl() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert_with_ttl("key1".to_string(), 42, Duration::from_millis(100));
        assert_eq!(cache.get(&"key1".to_string()), Some(&42));
        
        // 等待过期
        sleep(Duration::from_millis(150)).await;
        assert_eq!(cache.get(&"key1".to_string()), None);
    }

    #[tokio::test]
    async fn test_capacity_limit() {
        let mut cache = TtlCache::new(2, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        cache.insert("key3".to_string(), 3); // 应该淘汰最旧的
        
        assert_eq!(cache.len(), 2);
        // key1应该被淘汰
        assert_eq!(cache.get(&"key1".to_string()), None);
        assert_eq!(cache.get(&"key2".to_string()), Some(&2));
        assert_eq!(cache.get(&"key3".to_string()), Some(&3));
    }

    #[tokio::test]
    async fn test_cleanup_expired() {
        let mut cache = TtlCache::new(10, Duration::from_millis(100));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        
        // 等待过期
        sleep(Duration::from_millis(150)).await;
        
        let cleaned = cache.cleanup_expired();
        assert_eq!(cleaned, 2);
        assert_eq!(cache.len(), 0);
    }

    #[tokio::test]
    async fn test_contains() {
        let mut cache = TtlCache::new(10, Duration::from_millis(100));
        
        cache.insert("key1".to_string(), 42);
        assert!(cache.contains(&"key1".to_string()));
        
        // 等待过期
        sleep(Duration::from_millis(150)).await;
        assert!(!cache.contains(&"key1".to_string()));
    }

    #[tokio::test]
    async fn test_remove() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 42);
        let removed = cache.remove(&"key1".to_string());
        
        assert_eq!(removed, Some(42));
        assert_eq!(cache.get(&"key1".to_string()), None);
    }

    #[tokio::test]
    async fn test_statistics() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        
        cache.get(&"key1".to_string()); // 命中
        cache.get(&"key3".to_string()); // 未命中
        
        let stats = cache.get_stats();
        assert_eq!(stats.total_inserts, 2);
        assert_eq!(stats.total_gets, 2);
        assert_eq!(stats.cache_hits, 1);
        assert_eq!(stats.cache_misses, 1);
        
        assert_eq!(cache.hit_rate(), 0.5);
    }

    #[tokio::test]
    async fn test_entry_info() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 42);
        cache.get(&"key1".to_string()); // 增加访问次数
        
        let info = cache.get_entry_info(&"key1".to_string()).unwrap();
        assert_eq!(info.access_count, 1);
        assert!(!info.is_expired);
        assert!(info.remaining_ttl.is_some());
    }

    #[tokio::test]
    async fn test_keys() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        
        let keys = cache.keys();
        assert_eq!(keys.len(), 2);
        assert!(keys.contains(&&"key1".to_string()));
        assert!(keys.contains(&&"key2".to_string()));
    }

    #[tokio::test]
    async fn test_clear() {
        let mut cache = TtlCache::new(10, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        
        assert_eq!(cache.len(), 2);
        
        cache.clear();
        
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[tokio::test]
    async fn test_load_factor() {
        let mut cache = TtlCache::new(4, Duration::from_secs(60));
        
        cache.insert("key1".to_string(), 1);
        cache.insert("key2".to_string(), 2);
        
        assert_eq!(cache.load_factor(), 0.5);
    }
}
