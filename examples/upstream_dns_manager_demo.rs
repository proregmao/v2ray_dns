//! 上游DNS管理器演示程序
//! 
//! 展示多上游DNS服务器管理、并发查询、响应选择、故障转移等功能

use anyhow::Result;
use smart_dns_server::classifier::DomainCategory;
use smart_dns_server::upstream::{
    UpstreamDnsManager, UpstreamDnsServer, QueryStrategy,
    DnsQuery,
};
use std::time::Duration;
use tracing::{info, warn, Level};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .init();

    info!("🚀 启动上游DNS管理器演示程序");

    // 创建上游DNS管理器
    let manager = UpstreamDnsManager::new()
        .with_strategy(QueryStrategy::FastestResponse)
        .with_health_check_interval(Duration::from_secs(30));

    info!("📋 加载默认DNS服务器...");
    manager.load_default_servers().await?;

    let servers = manager.get_servers().await;
    info!("✅ 已加载 {} 个DNS服务器:", servers.len());
    for server in &servers {
        info!("  - {} ({}) 权重:{} 优先级:{} 分类:{:?}", 
              server.name, server.address, server.weight, server.priority, server.categories);
    }

    // 演示1: 基本DNS查询
    info!("\n🔍 演示1: 基本DNS查询");
    demo_basic_queries(&manager).await?;

    // 演示2: 不同查询策略
    info!("\n⚡ 演示2: 不同查询策略");
    demo_query_strategies(&manager).await?;

    // 演示3: 域名分类查询
    info!("\n🌐 演示3: 域名分类查询");
    demo_category_queries(&manager).await?;

    // 演示4: 批量查询和统计
    info!("\n📊 演示4: 批量查询和统计");
    demo_batch_queries_and_stats(&manager).await?;

    // 演示5: 自定义DNS服务器
    info!("\n🔧 演示5: 自定义DNS服务器");
    demo_custom_servers(&manager).await?;

    info!("✅ 上游DNS管理器演示完成！");
    Ok(())
}

/// 演示基本DNS查询
async fn demo_basic_queries(manager: &UpstreamDnsManager) -> Result<()> {
    let test_domains = vec![
        "baidu.com",
        "google.com", 
        "github.com",
        "cloudflare.com",
    ];

    for domain in test_domains {
        let query = DnsQuery::a(domain.to_string());
        
        match manager.query(&query, &DomainCategory::Default).await {
            Ok(result) => {
                let ips = result.response.get_ips();
                info!("✅ {} -> {} (服务器: {}, 响应时间: {:?}, IP数量: {})", 
                      domain, 
                      ips.first().map(|ip| ip.to_string()).unwrap_or("无IP".to_string()),
                      result.server,
                      result.response.response_time,
                      ips.len());
            }
            Err(e) => {
                warn!("❌ {} 查询失败: {}", domain, e);
            }
        }
    }

    Ok(())
}

/// 演示不同查询策略
async fn demo_query_strategies(manager: &UpstreamDnsManager) -> Result<()> {
    let domain = "example.com";
    let query = DnsQuery::a(domain.to_string());
    
    let strategies = vec![
        QueryStrategy::FastestResponse,
        QueryStrategy::Concurrent,
        QueryStrategy::RoundRobin,
        QueryStrategy::Weighted,
        QueryStrategy::Failover,
    ];

    for strategy in strategies {
        match manager.query_with_strategy(&query, &DomainCategory::Default, &strategy).await {
            Ok(result) => {
                info!("✅ 策略 {:?}: {} -> {} (服务器: {}, 响应时间: {:?})", 
                      strategy,
                      domain,
                      result.response.get_first_ip().map(|ip| ip.to_string()).unwrap_or("无IP".to_string()),
                      result.server,
                      result.response.response_time);
            }
            Err(e) => {
                warn!("❌ 策略 {:?} 查询失败: {}", strategy, e);
            }
        }
    }

    Ok(())
}

/// 演示域名分类查询
async fn demo_category_queries(manager: &UpstreamDnsManager) -> Result<()> {
    let test_cases = vec![
        ("baidu.com", DomainCategory::Direct, "中国域名"),
        ("qq.com", DomainCategory::Direct, "中国域名"),
        ("google.com", DomainCategory::Proxy, "国外域名"),
        ("youtube.com", DomainCategory::Proxy, "国外域名"),
        ("github.com", DomainCategory::Default, "默认域名"),
    ];

    for (domain, category, description) in test_cases {
        let query = DnsQuery::a(domain.to_string());
        
        match manager.query(&query, &category).await {
            Ok(result) => {
                info!("✅ {} ({}): {} -> {} (服务器: {})",
                      description,
                      domain,
                      category_to_string(&category),
                      result.response.get_first_ip().map(|ip| ip.to_string()).unwrap_or("无IP".to_string()),
                      result.server);
            }
            Err(e) => {
                warn!("❌ {} ({}) 查询失败: {}", description, domain, e);
            }
        }
    }

    Ok(())
}

/// 演示批量查询和统计
async fn demo_batch_queries_and_stats(manager: &UpstreamDnsManager) -> Result<()> {
    let domains = vec![
        "test1.example.com",
        "test2.example.com", 
        "test3.example.com",
        "test4.example.com",
        "test5.example.com",
    ];

    info!("执行 {} 个批量查询...", domains.len());
    
    for domain in domains {
        let query = DnsQuery::a(domain.to_string());
        let _ = manager.query(&query, &DomainCategory::Default).await;
    }

    // 显示统计信息
    let stats = manager.get_stats().await;
    info!("📊 查询统计:");
    info!("  总查询次数: {}", stats.total_queries);
    info!("  成功查询次数: {}", stats.successful_queries);
    info!("  失败查询次数: {}", stats.failed_queries);
    info!("  平均响应时间: {:?}", stats.avg_response_time);
    info!("  成功率: {:.2}%", 
          if stats.total_queries > 0 {
              stats.successful_queries as f64 / stats.total_queries as f64 * 100.0
          } else {
              0.0
          });

    info!("📊 服务器统计:");
    for (server_name, server_stats) in &stats.server_stats {
        info!("  - {}: {} 次查询, {} 次成功, 平均响应时间 {:?}", 
              server_name, 
              server_stats.query_count, 
              server_stats.success_count,
              server_stats.avg_response_time);
    }

    Ok(())
}

/// 演示自定义DNS服务器
async fn demo_custom_servers(manager: &UpstreamDnsManager) -> Result<()> {
    info!("添加自定义DNS服务器...");
    
    // 添加自定义DNS服务器
    let custom_server = UpstreamDnsServer::new(
        "自定义DNS".to_string(), 
        "114.114.114.114:53".parse()?
    )
    .with_weight(90)
    .with_priority(5)
    .with_categories(vec![DomainCategory::Direct, DomainCategory::Default]);

    manager.add_server(custom_server).await;

    let servers = manager.get_servers().await;
    info!("✅ 现在有 {} 个DNS服务器", servers.len());

    // 使用自定义服务器查询
    let query = DnsQuery::a("test.custom.com".to_string());
    match manager.query(&query, &DomainCategory::Direct).await {
        Ok(result) => {
            info!("✅ 自定义服务器查询成功: {} (服务器: {})", 
                  result.response.get_first_ip().map(|ip| ip.to_string()).unwrap_or("无IP".to_string()),
                  result.server);
        }
        Err(e) => {
            warn!("❌ 自定义服务器查询失败: {}", e);
        }
    }

    // 移除自定义服务器
    manager.remove_server("自定义DNS").await;
    let servers_after = manager.get_servers().await;
    info!("✅ 移除后还有 {} 个DNS服务器", servers_after.len());

    Ok(())
}

/// 将DomainCategory转换为字符串
fn category_to_string(category: &DomainCategory) -> &'static str {
    match category {
        DomainCategory::Direct => "直连",
        DomainCategory::Proxy => "代理",
        DomainCategory::Block => "阻断",
        DomainCategory::Default => "默认",
    }
}
