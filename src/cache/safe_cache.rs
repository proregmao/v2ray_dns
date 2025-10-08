//! 安全的DNS缓存实现
//! 
//! 使用标准库的安全实现替代unsafe代码

use std::net::IpAddr;
use std::time::{Duration, Instant};
use std::collections::HashMap;
use lru::LruCache;
use parking_lot::RwLock;
use tracing::{debug, info, warn};
use anyhow::Result;

/// DNS查询结果
#[derive(Debug, Clone)]
pub struct DnsRecord {
    /// IP地址列表
    pub ips: Vec<IpAddr>,
    /// 缓存时间
    pub cached_at: Instant,
    /// TTL（生存时间）
    pub ttl: Duration,
    /// 查询次数
    pub hit_count: u64,
}

impl DnsRecord {
    /// 创建新的DNS记录
    pub fn new(ips: Vec<IpAddr>, ttl: Duration) -> Self {
        Self {
            ips,
            cached_at: Instant::now(),
            ttl,
            hit_count: 0,
        }
    }

    /// 检查记录是否过期
    pub fn is_expired(&self) -> bool {
        self.cached_at.elapsed() > self.ttl
    }

    /// 增加命中次数
    pub fn increment_hit(&mut self) {
        self.hit_count += 1;
    }
}

/// 安全的DNS缓存
pub struct SafeDnsCache {
    /// LRU缓存（使用安全的第三方库）
    cache: RwLock<LruCache<String, DnsRecord>>,
    /// 缓存统计
    stats: RwLock<CacheStats>,
    /// 默认TTL
    default_ttl: Duration,
}

/// 缓存统计信息
#[derive(Debug, Default, Clone)]
pub struct CacheStats {
    /// 缓存命中次数
    pub hits: u64,
    /// 缓存未命中次数
    pub misses: u64,
    /// 过期清理次数
    pub evictions: u64,
    /// 当前缓存大小
    pub current_size: usize,
}

impl SafeDnsCache {
    /// 创建新的安全DNS缓存
    pub fn new(capacity: usize, default_ttl: Duration) -> Self {
        info!("🗄️ 初始化安全DNS缓存，容量: {}, 默认TTL: {:?}", capacity, default_ttl);
        
        Self {
            cache: RwLock::new(LruCache::new(capacity.try_into().unwrap())),
            stats: RwLock::new(CacheStats::default()),
            default_ttl,
        }
    }

    /// 获取缓存记录
    pub fn get(&self, domain: &str) -> Option<DnsRecord> {
        let mut cache = self.cache.write();
        let mut stats = self.stats.write();
        
        if let Some(mut record) = cache.get_mut(domain) {
            if record.is_expired() {
                debug!("🗑️ 缓存记录已过期: {}", domain);
                cache.pop(domain);
                stats.evictions += 1;
                stats.misses += 1;
                None
            } else {
                debug!("✅ 缓存命中: {}", domain);
                record.increment_hit();
                stats.hits += 1;
                Some(record.clone())
            }
        } else {
            debug!("❌ 缓存未命中: {}", domain);
            stats.misses += 1;
            None
        }
    }

    /// 插入缓存记录
    pub fn insert(&self, domain: String, ips: Vec<IpAddr>, ttl: Option<Duration>) -> Result<()> {
        let ttl = ttl.unwrap_or(self.default_ttl);
        let record = DnsRecord::new(ips, ttl);
        
        let mut cache = self.cache.write();
        let mut stats = self.stats.write();
        
        if cache.put(domain.clone(), record).is_some() {
            debug!("🔄 更新缓存记录: {}", domain);
        } else {
            debug!("➕ 新增缓存记录: {}", domain);
        }
        
        stats.current_size = cache.len();
        Ok(())
    }

    /// 清理过期记录
    pub fn cleanup_expired(&self) -> usize {
        let mut cache = self.cache.write();
        let mut stats = self.stats.write();
        
        let mut expired_keys = Vec::new();
        
        // 收集过期的键
        for (key, record) in cache.iter() {
            if record.is_expired() {
                expired_keys.push(key.clone());
            }
        }
        
        // 删除过期记录
        let removed_count = expired_keys.len();
        for key in expired_keys {
            cache.pop(&key);
        }
        
        stats.evictions += removed_count as u64;
        stats.current_size = cache.len();
        
        if removed_count > 0 {
            info!("🧹 清理了 {} 个过期缓存记录", removed_count);
        }
        
        removed_count
    }

    /// 获取缓存统计信息
    pub fn get_stats(&self) -> CacheStats {
        let stats = self.stats.read();
        let cache = self.cache.read();
        
        let mut stats_copy = stats.clone();
        stats_copy.current_size = cache.len();
        stats_copy
    }

    /// 清空缓存
    pub fn clear(&self) {
        let mut cache = self.cache.write();
        let mut stats = self.stats.write();
        
        let cleared_count = cache.len();
        cache.clear();
        
        stats.evictions += cleared_count as u64;
        stats.current_size = 0;
        
        info!("🗑️ 清空缓存，删除了 {} 个记录", cleared_count);
    }

    /// 获取缓存命中率
    pub fn hit_rate(&self) -> f64 {
        let stats = self.stats.read();
        let total = stats.hits + stats.misses;
        if total == 0 {
            0.0
        } else {
            stats.hits as f64 / total as f64
        }
    }
}

impl Default for SafeDnsCache {
    fn default() -> Self {
        Self::new(10000, Duration::from_secs(300))
    }
}
