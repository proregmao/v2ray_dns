//! LRU缓存实现
//! 
//! 提供线程安全的LRU (Least Recently Used) 缓存机制

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use serde::{Deserialize, Serialize};
use tracing::{debug, trace};

/// LRU缓存节点
#[derive(Debug, Clone)]
struct LruNode<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
    access_time: Instant,
}

/// LRU缓存统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LruStats {
    /// 缓存容量
    pub capacity: usize,
    /// 当前大小
    pub size: usize,
    /// 命中次数
    pub hits: u64,
    /// 未命中次数
    pub misses: u64,
    /// 插入次数
    pub inserts: u64,
    /// 淘汰次数
    pub evictions: u64,
    /// 命中率
    pub hit_rate: f64,
}

impl LruStats {
    /// 创建新的统计信息
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            size: 0,
            hits: 0,
            misses: 0,
            inserts: 0,
            evictions: 0,
            hit_rate: 0.0,
        }
    }
    
    /// 更新命中率
    pub fn update_hit_rate(&mut self) {
        let total = self.hits + self.misses;
        self.hit_rate = if total > 0 {
            self.hits as f64 / total as f64
        } else {
            0.0
        };
    }
    
    /// 记录命中
    pub fn record_hit(&mut self) {
        self.hits += 1;
        self.update_hit_rate();
    }
    
    /// 记录未命中
    pub fn record_miss(&mut self) {
        self.misses += 1;
        self.update_hit_rate();
    }
    
    /// 记录插入
    pub fn record_insert(&mut self) {
        self.inserts += 1;
    }
    
    /// 记录淘汰
    pub fn record_eviction(&mut self) {
        self.evictions += 1;
    }
}

/// LRU缓存内部数据
struct LruCacheInner<K, V> {
    /// 存储键到节点索引的映射
    map: HashMap<K, usize>,
    /// 存储所有节点
    nodes: Vec<Option<LruNode<K, V>>>,
    /// 空闲节点索引列表
    free_list: Vec<usize>,
    /// 头节点索引（最近使用）
    head: Option<usize>,
    /// 尾节点索引（最久未使用）
    tail: Option<usize>,
    /// 缓存容量
    capacity: usize,
    /// 统计信息
    stats: LruStats,
}

impl<K, V> LruCacheInner<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    /// 创建新的LRU缓存内部数据
    fn new(capacity: usize) -> Self {
        Self {
            map: HashMap::with_capacity(capacity),
            nodes: Vec::with_capacity(capacity),
            free_list: Vec::new(),
            head: None,
            tail: None,
            capacity,
            stats: LruStats::new(capacity),
        }
    }
    
    /// 获取缓存项
    fn get(&mut self, key: &K) -> Option<V> {
        if let Some(&node_idx) = self.map.get(key) {
            // 移动到头部（标记为最近使用）
            self.move_to_head(node_idx);
            self.stats.record_hit();
            
            if let Some(ref node) = self.nodes[node_idx] {
                trace!("LRU缓存命中: {:?}", std::any::type_name::<K>());
                return Some(node.value.clone());
            }
        }
        
        self.stats.record_miss();
        trace!("LRU缓存未命中: {:?}", std::any::type_name::<K>());
        None
    }
    
    /// 插入缓存项
    fn put(&mut self, key: K, value: V) {
        if let Some(&node_idx) = self.map.get(&key) {
            // 更新现有节点
            if let Some(ref mut node) = self.nodes[node_idx] {
                node.value = value;
                node.access_time = Instant::now();
            }
            self.move_to_head(node_idx);
            return;
        }
        
        // 插入新节点
        let node_idx = self.allocate_node();
        let node = LruNode {
            key: key.clone(),
            value,
            prev: None,
            next: self.head,
            access_time: Instant::now(),
        };
        
        self.nodes[node_idx] = Some(node);
        self.map.insert(key, node_idx);
        
        // 更新链表
        if let Some(old_head) = self.head {
            if let Some(ref mut old_head_node) = self.nodes[old_head] {
                old_head_node.prev = Some(node_idx);
            }
        }
        
        self.head = Some(node_idx);
        
        if self.tail.is_none() {
            self.tail = Some(node_idx);
        }
        
        self.stats.size += 1;
        self.stats.record_insert();
        
        // 检查是否需要淘汰
        if self.stats.size > self.capacity {
            self.evict_tail();
        }
        
        debug!("LRU缓存插入: 大小 {}/{}", self.stats.size, self.capacity);
    }
    
    /// 移除缓存项
    fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(node_idx) = self.map.remove(key) {
            let node = self.nodes[node_idx].take();
            self.remove_from_list(node_idx);
            self.free_list.push(node_idx);
            self.stats.size -= 1;
            
            if let Some(node) = node {
                debug!("LRU缓存移除: 大小 {}/{}", self.stats.size, self.capacity);
                return Some(node.value);
            }
        }
        None
    }
    
    /// 清空缓存
    fn clear(&mut self) {
        self.map.clear();
        self.nodes.clear();
        self.free_list.clear();
        self.head = None;
        self.tail = None;
        self.stats.size = 0;
        debug!("LRU缓存已清空");
    }
    
    /// 分配新节点
    fn allocate_node(&mut self) -> usize {
        if let Some(idx) = self.free_list.pop() {
            idx
        } else {
            let idx = self.nodes.len();
            self.nodes.push(None);
            idx
        }
    }
    
    /// 移动节点到头部
    fn move_to_head(&mut self, node_idx: usize) {
        if self.head == Some(node_idx) {
            return; // 已经是头节点
        }
        
        // 从当前位置移除
        self.remove_from_list(node_idx);
        
        // 插入到头部
        if let Some(ref mut node) = self.nodes[node_idx] {
            node.prev = None;
            node.next = self.head;
            node.access_time = Instant::now();
        }
        
        if let Some(old_head) = self.head {
            if let Some(ref mut old_head_node) = self.nodes[old_head] {
                old_head_node.prev = Some(node_idx);
            }
        }
        
        self.head = Some(node_idx);
        
        if self.tail.is_none() {
            self.tail = Some(node_idx);
        }
    }
    
    /// 从链表中移除节点
    fn remove_from_list(&mut self, node_idx: usize) {
        if let Some(ref node) = self.nodes[node_idx] {
            let prev = node.prev;
            let next = node.next;
            
            // 更新前驱节点
            if let Some(prev_idx) = prev {
                if let Some(ref mut prev_node) = self.nodes[prev_idx] {
                    prev_node.next = next;
                }
            } else {
                self.head = next;
            }
            
            // 更新后继节点
            if let Some(next_idx) = next {
                if let Some(ref mut next_node) = self.nodes[next_idx] {
                    next_node.prev = prev;
                }
            } else {
                self.tail = prev;
            }
        }
    }
    
    /// 淘汰尾部节点
    fn evict_tail(&mut self) {
        if let Some(tail_idx) = self.tail {
            if let Some(ref tail_node) = self.nodes[tail_idx] {
                let key = tail_node.key.clone();
                self.map.remove(&key);
            }
            
            self.nodes[tail_idx] = None;
            self.remove_from_list(tail_idx);
            self.free_list.push(tail_idx);
            self.stats.size -= 1;
            self.stats.record_eviction();
            
            debug!("LRU缓存淘汰: 大小 {}/{}", self.stats.size, self.capacity);
        }
    }
    
    /// 获取统计信息
    fn stats(&self) -> LruStats {
        self.stats.clone()
    }
    
    /// 检查是否包含键
    fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }
    
    /// 获取缓存大小
    fn len(&self) -> usize {
        self.stats.size
    }
    
    /// 检查是否为空
    fn is_empty(&self) -> bool {
        self.stats.size == 0
    }
    
    /// 获取容量
    fn capacity(&self) -> usize {
        self.capacity
    }
}

/// 线程安全的LRU缓存
pub struct LruCache<K, V> {
    inner: Arc<RwLock<LruCacheInner<K, V>>>,
}

impl<K, V> LruCache<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    /// 创建新的LRU缓存
    pub fn new(capacity: usize) -> Self {
        debug!("创建LRU缓存: 容量 {}", capacity);
        Self {
            inner: Arc::new(RwLock::new(LruCacheInner::new(capacity))),
        }
    }
    
    /// 获取缓存项
    pub fn get(&self, key: &K) -> Option<V> {
        self.inner.write().unwrap().get(key)
    }
    
    /// 插入缓存项
    pub fn put(&self, key: K, value: V) {
        self.inner.write().unwrap().put(key, value);
    }
    
    /// 移除缓存项
    pub fn remove(&self, key: &K) -> Option<V> {
        self.inner.write().unwrap().remove(key)
    }
    
    /// 清空缓存
    pub fn clear(&self) {
        self.inner.write().unwrap().clear();
    }
    
    /// 获取统计信息
    pub fn stats(&self) -> LruStats {
        self.inner.read().unwrap().stats()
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
}

impl<K, V> Clone for LruCache<K, V> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<K, V> Default for LruCache<K, V>
where
    K: Clone + Hash + Eq,
    V: Clone,
{
    fn default() -> Self {
        Self::new(1000) // 默认容量1000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lru_cache_creation() {
        let cache: LruCache<String, i32> = LruCache::new(3);
        assert_eq!(cache.capacity(), 3);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_lru_cache_put_get() {
        let cache = LruCache::new(3);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);
        cache.put("key3".to_string(), 3);

        assert_eq!(cache.len(), 3);
        assert_eq!(cache.get(&"key1".to_string()), Some(1));
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
        assert_eq!(cache.get(&"key3".to_string()), Some(3));
    }

    #[test]
    fn test_lru_cache_eviction() {
        let cache = LruCache::new(2);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);
        cache.put("key3".to_string(), 3); // 应该淘汰key1

        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&"key1".to_string()), None); // 被淘汰
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
        assert_eq!(cache.get(&"key3".to_string()), Some(3));
    }

    #[test]
    fn test_lru_cache_update() {
        let cache = LruCache::new(2);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);
        cache.put("key1".to_string(), 10); // 更新key1

        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&"key1".to_string()), Some(10));
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
    }

    #[test]
    fn test_lru_cache_remove() {
        let cache = LruCache::new(3);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        assert_eq!(cache.remove(&"key1".to_string()), Some(1));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&"key1".to_string()), None);
        assert_eq!(cache.get(&"key2".to_string()), Some(2));
    }

    #[test]
    fn test_lru_cache_clear() {
        let cache = LruCache::new(3);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.get(&"key1".to_string()), None);
    }

    #[test]
    fn test_lru_cache_stats() {
        let cache = LruCache::new(3);

        cache.put("key1".to_string(), 1);
        cache.put("key2".to_string(), 2);

        // 命中
        let _ = cache.get(&"key1".to_string());
        let _ = cache.get(&"key1".to_string());

        // 未命中
        let _ = cache.get(&"key3".to_string());

        let stats = cache.stats();
        assert_eq!(stats.size, 2);
        assert_eq!(stats.capacity, 3);
        assert_eq!(stats.hits, 2);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.inserts, 2);
        assert!(stats.hit_rate > 0.0);
    }

    #[test]
    fn test_lru_cache_contains() {
        let cache = LruCache::new(3);

        cache.put("key1".to_string(), 1);

        assert!(cache.contains_key(&"key1".to_string()));
        assert!(!cache.contains_key(&"key2".to_string()));
    }
}
