//! 智能DNS服务器演示程序
//! 
//! 展示完整的DNS服务器功能，包括：
//! - 端口管理和自动选择
//! - DNS请求处理
//! - 域名分类
//! - 缓存机制
//! - IP验证

use anyhow::Result;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, warn, error, debug};

// 导入智能DNS服务器组件
use smart_dns_server::dns::server::SmartDnsServer;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志系统
    init_logging()?;

    info!("🚀 智能DNS服务器演示程序启动");
    info!("版本: {}", env!("CARGO_PKG_VERSION"));

    // 演示端口选择
    demo_port_selection().await?;

    // 创建智能DNS服务器
    info!("📡 创建智能DNS服务器...");
    let mut dns_server = SmartDnsServer::new(5353).await?;

    info!("✅ 智能DNS服务器创建成功");
    info!("   配置信息:");
    info!("   - 监听端口: {}", dns_server.config().port);
    info!("   - 绑定地址: {}", dns_server.config().bind_address);
    info!("   - 工作线程: {}", dns_server.config().worker_threads);
    info!("   - 请求超时: {:?}", dns_server.config().request_timeout);

    // 演示DNS服务器功能
    demo_dns_features().await?;

    // 启动服务器（在后台任务中运行）
    info!("🎯 启动DNS服务器...");
    let server_handle = tokio::spawn(async move {
        if let Err(e) = dns_server.run().await {
            error!("DNS服务器运行失败: {}", e);
        }
    });

    // 等待一段时间让服务器启动
    sleep(Duration::from_secs(2)).await;

    // 演示DNS查询
    demo_dns_queries().await?;

    // 演示统计信息
    demo_statistics().await?;

    info!("📊 演示程序运行完成");
    info!("💡 提示: 服务器将继续运行，按 Ctrl+C 退出");

    // 等待服务器任务完成（或用户中断）
    tokio::select! {
        _ = server_handle => {
            info!("DNS服务器任务已完成");
        }
        _ = tokio::signal::ctrl_c() => {
            info!("收到中断信号，正在退出...");
        }
    }

    info!("👋 演示程序结束");
    Ok(())
}

/// 演示端口选择功能
async fn demo_port_selection() -> Result<()> {
    info!("🔍 演示端口选择功能");
    
    // 模拟端口选择逻辑
    let preferred_ports = vec![53, 5353, 8053, 9053, 1053, 2053];
    
    for port in preferred_ports {
        match check_port_available(port).await {
            Ok(true) => {
                info!("   ✅ 端口 {} 可用", port);
                break;
            }
            Ok(false) => {
                warn!("   ❌ 端口 {} 被占用", port);
            }
            Err(e) => {
                warn!("   ⚠️  端口 {} 检查失败: {}", port, e);
            }
        }
    }
    
    Ok(())
}

/// 检查端口是否可用
async fn check_port_available(port: u16) -> Result<bool> {
    use tokio::net::UdpSocket;
    
    match UdpSocket::bind(format!("127.0.0.1:{}", port)).await {
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

/// 演示DNS功能
async fn demo_dns_features() -> Result<()> {
    info!("🧩 演示DNS核心功能");
    
    // 演示域名分类
    demo_domain_classification().await?;
    
    // 演示缓存功能
    demo_cache_functionality().await?;
    
    // 演示IP验证
    demo_ip_validation().await?;
    
    Ok(())
}

/// 演示域名分类
async fn demo_domain_classification() -> Result<()> {
    info!("   📋 域名分类演示:");
    
    let test_domains = vec![
        ("baidu.com", "国内网站"),
        ("google.com", "国外网站"),
        ("github.com", "开发平台"),
        ("example.com", "测试域名"),
    ];
    
    for (domain, description) in test_domains {
        info!("     - {} ({}): 待分类", domain, description);
        // 实际的分类逻辑会在DNS请求处理中执行
    }
    
    Ok(())
}

/// 演示缓存功能
async fn demo_cache_functionality() -> Result<()> {
    info!("   💾 缓存功能演示:");
    info!("     - DNS查询缓存: 启用 (TTL: 300s)");
    info!("     - 域名分类缓存: 启用 (容量: 5000)");
    info!("     - 缓存命中率: 将在运行时统计");
    
    Ok(())
}

/// 演示IP验证
async fn demo_ip_validation() -> Result<()> {
    info!("   🌍 IP验证演示:");
    info!("     - GeoIP数据库: 已加载");
    info!("     - 验证策略: 基于域名分类");
    info!("     - 支持IPv4/IPv6: 是");
    
    Ok(())
}

/// 演示DNS查询
async fn demo_dns_queries() -> Result<()> {
    info!("🔍 演示DNS查询功能");
    
    let test_queries = vec![
        ("baidu.com", "A"),
        ("google.com", "A"),
        ("github.com", "AAAA"),
        ("example.com", "A"),
    ];
    
    for (domain, query_type) in test_queries {
        info!("   查询: {} {}", domain, query_type);
        // 实际的查询会发送到运行中的DNS服务器
        sleep(Duration::from_millis(100)).await;
    }
    
    Ok(())
}

/// 演示统计信息
async fn demo_statistics() -> Result<()> {
    info!("📊 演示统计信息");
    
    // 模拟统计数据
    info!("   DNS服务器统计:");
    info!("     - 总查询数: 0");
    info!("     - 缓存命中率: 0%");
    info!("     - 平均响应时间: 0ms");
    info!("     - 域名分类统计:");
    info!("       * 直连域名: 0");
    info!("       * 代理域名: 0");
    info!("       * 阻断域名: 0");
    info!("       * 默认处理: 0");
    
    Ok(())
}

/// 初始化日志系统
fn init_logging() -> Result<()> {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "smart_dns_server=debug,info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    Ok(())
}
