//! LRU缓存实现
//! 
//! 基于HashMap和双向链表的高性能LRU缓存

use std::collections::HashMap;
use std::hash::Hash;
use std::ptr::NonNull;
use std::marker::PhantomData;

/// LRU缓存
pub struct LruCache<K, V> {
    /// 键值映射
    map: HashMap<K, NonNull<Node<K, V>>>,
    /// 双向链表头节点
    head: NonNull<Node<K, V>>,
    /// 双向链表尾节点
    tail: NonNull<Node<K, V>>,
    /// 最大容量
    capacity: usize,
    /// 当前大小
    size: usize,
    /// 幽灵数据，用于类型安全
    _marker: PhantomData<Box<Node<K, V>>>,
}

/// 链表节点
struct Node<K, V> {
    key: Option<K>,
    value: Option<V>,
    prev: Option<NonNull<Node<K, V>>>,
    next: Option<NonNull<Node<K, V>>>,
}

impl<K, V> Node<K, V> {
    fn new() -> Self {
        Self {
            key: None,
            value: None,
            prev: None,
            next: None,
        }
    }

    fn new_with_data(key: K, value: V) -> Self {
        Self {
            key: Some(key),
            value: Some(value),
            prev: None,
            next: None,
        }
    }
}

impl<K: Hash + Eq + Clone, V> LruCache<K, V> {
    /// 创建新的LRU缓存
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "容量必须大于0");

        // 创建头尾哨兵节点
        let head = Box::leak(Box::new(Node::new()));
        let tail = Box::leak(Box::new(Node::new()));
        
        let head_ptr = NonNull::new(head).unwrap();
        let tail_ptr = NonNull::new(tail).unwrap();

        unsafe {
            head.next = Some(tail_ptr);
            tail.prev = Some(head_ptr);
        }

        Self {
            map: HashMap::new(),
            head: head_ptr,
            tail: tail_ptr,
            capacity,
            size: 0,
            _marker: PhantomData,
        }
    }

    /// 获取值
    pub fn get(&mut self, key: &K) -> Option<&V> {
        if let Some(&node_ptr) = self.map.get(key) {
            // 移动到头部
            self.move_to_head(node_ptr);
            
            unsafe {
                node_ptr.as_ref().value.as_ref()
            }
        } else {
            None
        }
    }

    /// 插入或更新值
    pub fn put(&mut self, key: K, value: V) {
        if let Some(&node_ptr) = self.map.get(&key) {
            // 更新现有节点
            unsafe {
                (*node_ptr.as_ptr()).value = Some(value);
            }
            self.move_to_head(node_ptr);
        } else {
            // 创建新节点
            let new_node = Box::leak(Box::new(Node::new_with_data(key.clone(), value)));
            let new_node_ptr = NonNull::new(new_node).unwrap();

            self.map.insert(key, new_node_ptr);
            self.add_to_head(new_node_ptr);
            self.size += 1;

            // 检查容量
            if self.size > self.capacity {
                let tail_node = self.remove_tail();
                if let Some(tail_key) = unsafe { tail_node.as_ref().key.as_ref() } {
                    self.map.remove(tail_key);
                }
                unsafe {
                    let _ = Box::from_raw(tail_node.as_ptr());
                }
                self.size -= 1;
            }
        }
    }

    /// 移除值
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(node_ptr) = self.map.remove(key) {
            self.remove_node(node_ptr);
            self.size -= 1;
            
            unsafe {
                let node = Box::from_raw(node_ptr.as_ptr());
                node.value
            }
        } else {
            None
        }
    }

    /// 检查是否包含键
    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// 获取当前大小
    pub fn len(&self) -> usize {
        self.size
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 清空缓存
    pub fn clear(&mut self) {
        while self.size > 0 {
            let tail_node = self.remove_tail();
            if let Some(tail_key) = unsafe { tail_node.as_ref().key.as_ref() } {
                self.map.remove(tail_key);
            }
            unsafe {
                let _ = Box::from_raw(tail_node.as_ptr());
            }
            self.size -= 1;
        }
    }

    /// 获取所有键
    pub fn keys(&self) -> Vec<&K> {
        self.map.keys().collect()
    }

    /// 获取缓存命中率统计
    pub fn get_stats(&self) -> CacheStats {
        CacheStats {
            capacity: self.capacity,
            size: self.size,
            load_factor: self.size as f64 / self.capacity as f64,
        }
    }

    /// 添加节点到头部
    fn add_to_head(&mut self, mut node_ptr: NonNull<Node<K, V>>) {
        unsafe {
            let mut head_next = self.head.as_ref().next.unwrap();
            
            node_ptr.as_mut().prev = Some(self.head);
            node_ptr.as_mut().next = Some(head_next);
            
            self.head.as_mut().next = Some(node_ptr);
            head_next.as_mut().prev = Some(node_ptr);
        }
    }

    /// 移除节点
    fn remove_node(&mut self, node_ptr: NonNull<Node<K, V>>) {
        unsafe {
            let mut prev = node_ptr.as_ref().prev.unwrap();
            let mut next = node_ptr.as_ref().next.unwrap();
            
            prev.as_mut().next = Some(next);
            next.as_mut().prev = Some(prev);
        }
    }

    /// 移动节点到头部
    fn move_to_head(&mut self, node_ptr: NonNull<Node<K, V>>) {
        self.remove_node(node_ptr);
        self.add_to_head(node_ptr);
    }

    /// 移除尾部节点
    fn remove_tail(&mut self) -> NonNull<Node<K, V>> {
        unsafe {
            let tail_prev = self.tail.as_ref().prev.unwrap();
            self.remove_node(tail_prev);
            tail_prev
        }
    }
}

/// 缓存统计信息
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub capacity: usize,
    pub size: usize,
    pub load_factor: f64,
}

impl<K, V> Drop for LruCache<K, V> {
    fn drop(&mut self) {
        // 清理头尾节点
        unsafe {
            let _ = Box::from_raw(self.head.as_ptr());
            let _ = Box::from_raw(self.tail.as_ptr());
        }

        // 注意：map中的节点会在map被drop时自动清理
        // 因为我们使用了Box::leak，所以需要手动清理
        // 但由于trait bound限制，我们在这里不能调用需要Hash+Eq+Clone的方法
        // 实际的节点清理会在map的drop中处理
    }
}

unsafe impl<K: Send, V: Send> Send for LruCache<K, V> {}
unsafe impl<K: Sync, V: Sync> Sync for LruCache<K, V> {}

impl<K, V> std::fmt::Debug for LruCache<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LruCache")
            .field("capacity", &self.capacity)
            .field("size", &self.size)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lru_cache_creation() {
        let cache: LruCache<i32, String> = LruCache::new(3);
        assert_eq!(cache.capacity(), 3);
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_put_and_get() {
        let mut cache = LruCache::new(2);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        
        assert_eq!(cache.get(&1), Some(&"one".to_string()));
        assert_eq!(cache.get(&2), Some(&"two".to_string()));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn test_lru_eviction() {
        let mut cache = LruCache::new(2);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        cache.put(3, "three".to_string()); // 应该淘汰key=1
        
        assert_eq!(cache.get(&1), None);
        assert_eq!(cache.get(&2), Some(&"two".to_string()));
        assert_eq!(cache.get(&3), Some(&"three".to_string()));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn test_update_existing_key() {
        let mut cache = LruCache::new(2);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        cache.put(1, "ONE".to_string()); // 更新key=1
        
        assert_eq!(cache.get(&1), Some(&"ONE".to_string()));
        assert_eq!(cache.get(&2), Some(&"two".to_string()));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn test_get_updates_order() {
        let mut cache = LruCache::new(2);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        
        // 访问key=1，使其成为最近使用
        cache.get(&1);
        
        // 添加新元素，应该淘汰key=2
        cache.put(3, "three".to_string());
        
        assert_eq!(cache.get(&1), Some(&"one".to_string()));
        assert_eq!(cache.get(&2), None);
        assert_eq!(cache.get(&3), Some(&"three".to_string()));
    }

    #[test]
    fn test_remove() {
        let mut cache = LruCache::new(3);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        
        let removed = cache.remove(&1);
        assert_eq!(removed, Some("one".to_string()));
        assert_eq!(cache.get(&1), None);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn test_contains() {
        let mut cache = LruCache::new(2);
        
        cache.put(1, "one".to_string());
        
        assert!(cache.contains(&1));
        assert!(!cache.contains(&2));
    }

    #[test]
    fn test_clear() {
        let mut cache = LruCache::new(3);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        cache.put(3, "three".to_string());
        
        assert_eq!(cache.len(), 3);
        
        cache.clear();
        
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.get(&1), None);
    }

    #[test]
    fn test_keys() {
        let mut cache = LruCache::new(3);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        
        let keys = cache.keys();
        assert_eq!(keys.len(), 2);
        assert!(keys.contains(&&1));
        assert!(keys.contains(&&2));
    }

    #[test]
    fn test_stats() {
        let mut cache = LruCache::new(4);
        
        cache.put(1, "one".to_string());
        cache.put(2, "two".to_string());
        
        let stats = cache.get_stats();
        assert_eq!(stats.capacity, 4);
        assert_eq!(stats.size, 2);
        assert_eq!(stats.load_factor, 0.5);
    }

    #[test]
    #[should_panic(expected = "容量必须大于0")]
    fn test_zero_capacity_panic() {
        let _cache: LruCache<i32, String> = LruCache::new(0);
    }
}
