//! 域名分类器演示程序
//! 
//! 演示基于v2rayN算法的智能域名分类功能

use anyhow::Result;
use smart_dns_server::classifier::{DomainClassifier, DomainCategory};
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🧠 智能域名分类器演示程序");
    info!("💡 基于v2rayN算法的域名智能分流");
    
    // 创建域名分类器
    let mut classifier = DomainClassifier::new()?;
    
    info!("📊 初始状态: {} 条规则", classifier.get_rules_count());
    
    // 加载默认规则
    info!("\n🔧 加载默认v2rayN分类规则...");
    classifier.load_default_rules()?;
    
    info!("✅ 已加载 {} 条分类规则", classifier.get_rules_count());
    
    // 测试域名列表
    let test_domains = vec![
        // 国内网站（应该直连）
        "www.baidu.com",
        "www.qq.com", 
        "taobao.com",
        "jd.com",
        "bilibili.com",
        "zhihu.com",
        "example.cn",
        
        // 国外网站（应该代理）
        "www.google.com",
        "youtube.com",
        "facebook.com",
        "twitter.com",
        "github.com",
        
        // 未知域名（默认处理）
        "unknown-site.xyz",
        "test.local",
    ];
    
    info!("\n🎯 开始域名分类测试...");
    info!("📋 测试 {} 个域名", test_domains.len());
    
    let mut direct_count = 0;
    let mut proxy_count = 0;
    let mut default_count = 0;
    
    for domain in &test_domains {
        let result = classifier.classify(domain)?;
        
        let category_str = match result.category {
            DomainCategory::Direct => {
                direct_count += 1;
                "🇨🇳 直连"
            }
            DomainCategory::Proxy => {
                proxy_count += 1;
                "🌍 代理"
            }
            DomainCategory::Block => "🚫 阻断",
            DomainCategory::Default => {
                default_count += 1;
                "❓ 默认"
            }
        };
        
        info!(
            "📌 {} -> {} (规则: {}, 置信度: {:.2})",
            domain,
            category_str,
            result.matched_rule,
            result.confidence
        );
    }
    
    info!("\n📊 分类统计结果:");
    info!("  🇨🇳 直连域名: {} 个", direct_count);
    info!("  🌍 代理域名: {} 个", proxy_count);
    info!("  ❓ 默认处理: {} 个", default_count);
    
    // 测试批量分类
    info!("\n⚡ 测试批量分类功能...");
    let batch_domains: Vec<String> = test_domains.iter().map(|s| s.to_string()).collect();
    let batch_results = classifier.classify_batch(&batch_domains)?;
    
    info!("✅ 批量分类完成，处理了 {} 个域名", batch_results.len());
    
    // 显示缓存统计
    let cache_stats = classifier.get_cache_stats();
    info!("\n💾 缓存统计信息:");
    info!("  📦 结果缓存大小: {}", cache_stats.result_cache_size);
    info!("  🎯 缓存限制: {}", cache_stats.cache_limit);
    
    // 测试特定分类检查
    info!("\n🔍 测试特定分类检查...");
    
    let test_cases = vec![
        ("www.baidu.com", "国内网站"),
        ("www.google.com", "国外网站"),
        ("example.cn", ".cn域名"),
    ];
    
    for (domain, description) in test_cases {
        let is_direct = classifier.is_direct_domain(domain)?;
        let is_proxy = classifier.is_proxy_domain(domain)?;
        
        info!(
            "🧪 {} ({}): 直连={}, 代理={}",
            domain, description, is_direct, is_proxy
        );
    }
    
    info!("\n🎉 域名分类器演示完成！");
    info!("📋 功能特点:");
    info!("  ✅ 基于v2rayN算法的智能分类");
    info!("  ✅ 支持多种匹配规则（精确、后缀、关键词、正则、GeoSite）");
    info!("  ✅ 高性能缓存机制");
    info!("  ✅ 批量分类处理");
    info!("  ✅ 可扩展的规则系统");
    
    Ok(())
}
