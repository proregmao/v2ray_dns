use smart_dns_server::cache::{LruCache, TtlCache, DnsCache, DomainClassificationCache};
use smart_dns_server::classifier::{ClassificationResult, DomainCategory};
use std::time::Duration;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 缓存系统演示程序启动");

    // 1. LRU缓存演示
    demo_lru_cache().await;
    
    // 2. TTL缓存演示
    demo_ttl_cache().await;
    
    // 3. DNS缓存演示
    demo_dns_cache().await;
    
    // 4. 域名分类缓存演示
    demo_domain_classification_cache().await;
    
    // 5. 性能测试
    performance_test().await;

    info!("✅ 缓存系统演示完成");
    Ok(())
}

async fn demo_lru_cache() {
    info!("\n📦 === LRU缓存演示 ===");
    
    let cache: LruCache<String, String> = LruCache::new(3);
    
    // 添加数据
    cache.put("user1".to_string(), "Alice".to_string());
    cache.put("user2".to_string(), "Bob".to_string());
    cache.put("user3".to_string(), "Charlie".to_string());
    
    info!("添加3个用户后，缓存大小: {}", cache.len());
    
    // 访问数据
    info!("获取user1: {:?}", cache.get(&"user1".to_string()));
    info!("获取user2: {:?}", cache.get(&"user2".to_string()));
    
    // 添加第4个用户，应该淘汰最久未使用的
    cache.put("user4".to_string(), "David".to_string());
    
    info!("添加user4后，缓存大小: {}", cache.len());
    info!("user3是否还存在: {}", cache.contains_key(&"user3".to_string()));
    
    // 显示统计信息
    let stats = cache.stats();
    info!("LRU缓存统计: 容量={}, 大小={}, 命中={}, 未命中={}, 命中率={:.2}%", 
          stats.capacity, stats.size, stats.hits, stats.misses, stats.hit_rate * 100.0);
}

async fn demo_ttl_cache() {
    info!("\n⏰ === TTL缓存演示 ===");
    
    let cache: TtlCache<String, String> = TtlCache::new(5, Duration::from_secs(2));
    
    // 添加数据
    cache.put("session1".to_string(), "active".to_string());
    cache.put_with_ttl("session2".to_string(), "temp".to_string(), Duration::from_millis(500));
    
    info!("添加2个会话后，缓存大小: {}", cache.len());
    
    // 立即获取
    info!("立即获取session1: {:?}", cache.get(&"session1".to_string()));
    info!("立即获取session2: {:?}", cache.get(&"session2".to_string()));
    
    // 等待session2过期
    tokio::time::sleep(Duration::from_millis(600)).await;
    
    info!("等待600ms后:");
    info!("获取session1: {:?}", cache.get(&"session1".to_string()));
    info!("获取session2: {:?}", cache.get(&"session2".to_string())); // 应该过期
    
    // 清理过期项
    let removed = cache.cleanup_expired();
    info!("清理过期项数量: {}", removed);
    
    // 显示统计信息
    let stats = cache.stats();
    info!("TTL缓存统计: 容量={}, 大小={}, 过期清理={}", 
          stats.lru_stats.capacity, stats.lru_stats.size, stats.expirations);
}

async fn demo_dns_cache() {
    info!("\n🌐 === DNS缓存演示 ===");
    
    let cache = DnsCache::new();
    
    // 缓存DNS查询结果
    cache.put("baidu.com".to_string(), "A".to_string(), "39.156.66.10".to_string());
    cache.put("google.com".to_string(), "A".to_string(), "8.8.8.8".to_string());
    cache.put("github.com".to_string(), "AAAA".to_string(), "2606:50c0:8000::153".to_string());
    
    info!("缓存3个DNS记录后，缓存大小: {}", cache.len());
    
    // 查询DNS记录
    info!("查询baidu.com A记录: {:?}", cache.get("baidu.com", "A"));
    info!("查询google.com A记录: {:?}", cache.get("google.com", "A"));
    info!("查询github.com AAAA记录: {:?}", cache.get("github.com", "AAAA"));
    info!("查询不存在的记录: {:?}", cache.get("notfound.com", "A"));
    
    // 检查是否包含
    info!("是否包含baidu.com A记录: {}", cache.contains("baidu.com", "A"));
    info!("是否包含notfound.com A记录: {}", cache.contains("notfound.com", "A"));
    
    // 移除记录
    let removed = cache.remove("google.com", "A");
    info!("移除google.com A记录: {:?}", removed);
    info!("移除后缓存大小: {}", cache.len());
    
    // 显示配置信息
    let config = cache.config();
    info!("DNS缓存配置: 容量={}, 默认TTL={:?}, 最小TTL={:?}, 最大TTL={:?}", 
          config.capacity, config.default_ttl, config.min_ttl, config.max_ttl);
}

async fn demo_domain_classification_cache() {
    info!("\n🏷️ === 域名分类缓存演示 ===");
    
    let cache = DomainClassificationCache::new(1000);
    
    // 创建分类结果
    let baidu_result = ClassificationResult {
        domain: "baidu.com".to_string(),
        category: DomainCategory::Direct,
        matched_rule: "cn_domains".to_string(),
        confidence: 0.95,
    };
    
    let google_result = ClassificationResult {
        domain: "google.com".to_string(),
        category: DomainCategory::Proxy,
        matched_rule: "global_sites".to_string(),
        confidence: 0.90,
    };
    
    let github_result = ClassificationResult {
        domain: "github.com".to_string(),
        category: DomainCategory::Default,
        matched_rule: "tech_sites".to_string(),
        confidence: 0.85,
    };
    
    // 缓存分类结果
    cache.put("baidu.com".to_string(), baidu_result);
    cache.put("google.com".to_string(), google_result);
    cache.put("github.com".to_string(), github_result);
    
    info!("缓存3个域名分类后，缓存大小: {}", cache.len());
    
    // 查询分类结果
    if let Some(result) = cache.get("baidu.com") {
        info!("baidu.com分类: {:?}, 规则: {}, 置信度: {:.2}", 
              result.category, result.matched_rule, result.confidence);
    }
    
    if let Some(result) = cache.get("google.com") {
        info!("google.com分类: {:?}, 规则: {}, 置信度: {:.2}", 
              result.category, result.matched_rule, result.confidence);
    }
    
    if let Some(result) = cache.get("github.com") {
        info!("github.com分类: {:?}, 规则: {}, 置信度: {:.2}", 
              result.category, result.matched_rule, result.confidence);
    }
    
    // 检查是否包含
    info!("是否包含baidu.com: {}", cache.contains("baidu.com"));
    info!("是否包含unknown.com: {}", cache.contains("unknown.com"));
    
    // 显示统计信息
    let stats = cache.stats();
    info!("域名分类缓存统计: 容量={}, 大小={}, 命中={}, 未命中={}, 命中率={:.2}%", 
          stats.capacity, stats.size, stats.hits, stats.misses, stats.hit_rate * 100.0);
}

async fn performance_test() {
    info!("\n⚡ === 性能测试 ===");
    
    let cache: LruCache<String, String> = LruCache::new(10000);
    
    let start = std::time::Instant::now();
    
    // 插入10000个项目
    for i in 0..10000 {
        cache.put(format!("key_{}", i), format!("value_{}", i));
    }
    
    let insert_time = start.elapsed();
    info!("插入10000个项目耗时: {:?}", insert_time);
    
    let start = std::time::Instant::now();
    
    // 查询10000个项目
    let mut hit_count = 0;
    for i in 0..10000 {
        if cache.get(&format!("key_{}", i)).is_some() {
            hit_count += 1;
        }
    }
    
    let query_time = start.elapsed();
    info!("查询10000个项目耗时: {:?}, 命中数: {}", query_time, hit_count);
    
    // 显示最终统计
    let stats = cache.stats();
    info!("性能测试统计: 容量={}, 大小={}, 命中={}, 未命中={}, 命中率={:.2}%", 
          stats.capacity, stats.size, stats.hits, stats.misses, stats.hit_rate * 100.0);
    
    if insert_time.as_millis() > 100 {
        warn!("⚠️  插入性能较慢: {:?}", insert_time);
    } else {
        info!("✅ 插入性能良好: {:?}", insert_time);
    }
    
    if query_time.as_millis() > 50 {
        warn!("⚠️  查询性能较慢: {:?}", query_time);
    } else {
        info!("✅ 查询性能良好: {:?}", query_time);
    }
}
