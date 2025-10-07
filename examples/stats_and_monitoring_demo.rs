//! 统计和监控系统演示程序
//! 
//! 展示统计管理器和监控系统的完整功能

use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::RwLock;
use tokio::time::sleep;
use tracing::{info, warn, error, debug};
use tracing_subscriber;

use smart_dns_server::stats::{
    StatsManager, SystemMonitor, MonitorConfig, HealthStatus, AlertLevel
};
use smart_dns_server::classifier::domain_classifier::DomainCategory;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 统计和监控系统演示开始");

    // 演示1: 统计管理器基本功能
    demo_stats_manager().await?;

    // 演示2: 性能指标计算
    demo_performance_metrics().await?;

    // 演示3: 统计报告生成
    demo_stats_reporting().await?;

    // 演示4: 监控系统功能
    demo_monitoring_system().await?;

    // 演示5: 健康检查和告警
    demo_health_checks_and_alerts().await?;

    // 演示6: 综合监控摘要
    demo_monitor_summary().await?;

    info!("✅ 统计和监控系统演示完成");
    Ok(())
}

/// 演示统计管理器基本功能
async fn demo_stats_manager() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n📊 1. 统计管理器基本功能演示");

    let mut stats_manager = StatsManager::new();

    // 模拟DNS查询统计
    info!("模拟DNS查询统计...");
    for i in 0..100 {
        let success = i % 10 != 0; // 90%成功率
        let response_time = Duration::from_millis(50 + (i % 200) as u64);
        let query_type = if i % 3 == 0 { "A" } else if i % 3 == 1 { "AAAA" } else { "CNAME" };
        
        stats_manager.record_dns_query(success, response_time, query_type);
    }

    // 模拟分流决策统计
    info!("模拟分流决策统计...");
    for i in 0..50 {
        let category = match i % 4 {
            0 => DomainCategory::Direct,
            1 => DomainCategory::Proxy,
            2 => DomainCategory::Block,
            _ => DomainCategory::Default,
        };
        let rule_name = format!("规则{}", i % 5 + 1);
        let confidence = 0.7 + (i % 3) as f64 * 0.1;
        
        stats_manager.record_routing_decision(&category, &rule_name, confidence);
    }

    // 模拟上游DNS查询统计
    info!("模拟上游DNS查询统计...");
    let upstream_servers = vec![
        ("114DNS", "114.114.114.114:53"),
        ("阿里DNS", "223.5.5.5:53"),
        ("GoogleDNS", "8.8.8.8:53"),
    ];

    for (name, addr) in &upstream_servers {
        for i in 0..20 {
            let success = i % 8 != 0; // 87.5%成功率
            let response_time = Duration::from_millis(30 + (i % 100) as u64);
            stats_manager.record_upstream_query(name, addr, success, response_time);
        }
    }

    // 模拟缓存操作统计
    info!("模拟缓存操作统计...");
    for i in 0..200 {
        let cache_type = match i % 3 {
            0 => "dns",
            1 => "classification",
            _ => "geoip",
        };
        let hit = i % 4 != 0; // 75%命中率
        stats_manager.record_cache_operation(cache_type, hit);
    }

    // 模拟IP验证统计
    info!("模拟IP验证统计...");
    for i in 0..80 {
        let success = i % 6 != 0; // 83.3%成功率
        let country = if i % 2 == 0 { Some("CN".to_string()) } else { Some("US".to_string()) };
        let confidence = 0.6 + (i % 4) as f64 * 0.1;
        let is_china = i % 2 == 0;
        stats_manager.record_ip_validation(success, country, confidence, is_china);
    }

    // 模拟系统资源更新
    info!("模拟系统资源更新...");
    stats_manager.update_system_stats(
        512 * 1024 * 1024, // 512MB
        45.5,              // 45.5%内存使用率
        25.3,              // 25.3%CPU使用率
    );

    // 显示统计结果
    info!("📈 统计结果:");
    info!("  DNS查询总数: {}", stats_manager.dns_query_stats.total_queries);
    info!("  DNS查询成功数: {}", stats_manager.dns_query_stats.successful_queries);
    info!("  平均响应时间: {:.2}ms", stats_manager.dns_query_stats.avg_response_time_ms);
    info!("  直连查询数: {}", stats_manager.routing_stats.direct_queries);
    info!("  代理查询数: {}", stats_manager.routing_stats.proxy_queries);
    info!("  上游DNS服务器数: {}", stats_manager.upstream_dns_stats.len());

    Ok(())
}

/// 演示性能指标计算
async fn demo_performance_metrics() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n🚀 2. 性能指标计算演示");

    let mut stats_manager = StatsManager::new();

    // 添加一些测试数据
    for i in 0..1000 {
        let success = i % 20 != 0; // 95%成功率
        let response_time = Duration::from_millis(10 + (i % 50) as u64);
        stats_manager.record_dns_query(success, response_time, "A");
    }

    // 模拟缓存操作
    for i in 0..500 {
        let hit = i % 5 != 0; // 80%命中率
        stats_manager.record_cache_operation("dns", hit);
    }

    // 更新系统资源
    stats_manager.update_system_stats(
        256 * 1024 * 1024, // 256MB
        35.2,              // 35.2%内存使用率
        15.8,              // 15.8%CPU使用率
    );

    // 等待一秒以获得有意义的QPS
    sleep(Duration::from_secs(1)).await;

    let metrics = stats_manager.get_performance_metrics();

    info!("📊 性能指标:");
    info!("  QPS: {:.2}", metrics.queries_per_second);
    info!("  成功率: {:.1}%", metrics.success_rate * 100.0);
    info!("  平均响应时间: {:.1}ms", metrics.avg_response_time_ms);
    info!("  缓存命中率: {:.1}%", metrics.cache_hit_rate * 100.0);
    info!("  内存使用: {:.1}MB", metrics.memory_usage_mb);
    info!("  CPU使用率: {:.1}%", metrics.cpu_usage_percent);
    info!("  运行时间: {:.2}小时", metrics.uptime_hours);
    info!("  性能等级: {}", metrics.get_performance_grade());

    Ok(())
}

/// 演示统计报告生成
async fn demo_stats_reporting() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n📋 3. 统计报告生成演示");

    let mut stats_manager = StatsManager::new();

    // 添加测试数据
    for i in 0..50 {
        let success = i % 8 != 0;
        let response_time = Duration::from_millis(20 + (i % 80) as u64);
        stats_manager.record_dns_query(success, response_time, "A");
        
        let category = if i % 2 == 0 { DomainCategory::Direct } else { DomainCategory::Proxy };
        stats_manager.record_routing_decision(&category, "测试规则", 0.85);
    }

    stats_manager.update_system_stats(128 * 1024 * 1024, 28.5, 12.3);

    let report = stats_manager.get_summary_report();

    info!("📄 生成统计报告:");
    info!("  运行时间: {}秒", report.uptime_seconds);
    info!("  DNS查询总数: {}", report.dns_queries.total_queries);
    info!("  分流决策总数: {}", 
        report.routing_decisions.direct_queries + report.routing_decisions.proxy_queries);

    // 生成人类可读报告
    let human_readable = report.to_human_readable();
    info!("📖 人类可读报告:\n{}", human_readable);

    // 生成JSON报告
    match report.to_json() {
        Ok(json) => {
            info!("✅ JSON报告生成成功 ({} 字符)", json.len());
            debug!("JSON报告内容: {}", json);
        }
        Err(e) => error!("❌ JSON报告生成失败: {}", e),
    }

    Ok(())
}

/// 演示监控系统功能
async fn demo_monitoring_system() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n🔍 4. 监控系统功能演示");

    let stats_manager = Arc::new(RwLock::new(StatsManager::new()));
    let config = MonitorConfig {
        monitor_interval_seconds: 1, // 1秒间隔用于演示
        cpu_alert_threshold: 70.0,
        memory_alert_threshold: 75.0,
        response_time_alert_threshold: 200,
        success_rate_alert_threshold: 90.0,
        ..Default::default()
    };

    let mut monitor = SystemMonitor::new(stats_manager.clone(), config);

    // 添加一些测试数据
    {
        let mut stats = stats_manager.write().await;
        for i in 0..30 {
            let success = i % 15 != 0; // 93.3%成功率
            let response_time = Duration::from_millis(50 + (i % 150) as u64);
            stats.record_dns_query(success, response_time, "A");
        }
        
        // 模拟高CPU使用率以触发告警
        stats.update_system_stats(400 * 1024 * 1024, 78.5, 85.2);
    }

    info!("启动监控系统演示（运行3秒）...");
    
    // 在后台启动监控（实际应用中这会一直运行）
    let monitor_handle = tokio::spawn(async move {
        // 只运行几次检查用于演示
        for _ in 0..3 {
            monitor.perform_health_checks().await;
            monitor.check_alert_conditions().await;
            sleep(Duration::from_secs(1)).await;
        }
        monitor
    });

    // 等待监控完成
    sleep(Duration::from_secs(3)).await;
    let monitor = monitor_handle.await?;

    // 显示监控结果
    let health_status = monitor.get_current_health_status();
    info!("🏥 健康检查结果:");
    for health in &health_status {
        let status_emoji = match health.status {
            HealthStatus::Healthy => "✅",
            HealthStatus::Warning => "⚠️",
            HealthStatus::Critical => "🚨",
            HealthStatus::Unknown => "❓",
        };
        info!("  {} {}: {}", status_emoji, health.component, health.message);
    }

    let alerts = monitor.get_unacknowledged_alerts();
    info!("🔔 未确认告警数量: {}", alerts.len());
    for alert in &alerts {
        let level_emoji = match alert.level {
            AlertLevel::Critical => "🚨",
            AlertLevel::Error => "❌",
            AlertLevel::Warning => "⚠️",
            AlertLevel::Info => "ℹ️",
        };
        info!("  {} {}: {}", level_emoji, alert.title, alert.message);
    }

    Ok(())
}

/// 演示健康检查和告警
async fn demo_health_checks_and_alerts() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n🏥 5. 健康检查和告警演示");

    let stats_manager = Arc::new(RwLock::new(StatsManager::new()));
    let config = MonitorConfig {
        cpu_alert_threshold: 60.0,    // 降低阈值以触发告警
        memory_alert_threshold: 70.0, // 降低阈值以触发告警
        response_time_alert_threshold: 100, // 降低阈值以触发告警
        success_rate_alert_threshold: 95.0,  // 提高阈值以触发告警
        ..Default::default()
    };

    let mut monitor = SystemMonitor::new(stats_manager.clone(), config);

    // 场景1: 正常状态
    info!("场景1: 系统正常状态");
    {
        let mut stats = stats_manager.write().await;
        for i in 0..20 {
            let success = true; // 100%成功率
            let response_time = Duration::from_millis(30 + (i % 20) as u64);
            stats.record_dns_query(success, response_time, "A");
        }
        stats.update_system_stats(200 * 1024 * 1024, 45.0, 25.0);
    }

    monitor.perform_health_checks().await;
    monitor.check_alert_conditions().await;

    let health_status = monitor.get_current_health_status();
    for health in &health_status {
        info!("  ✅ {}: {}", health.component, health.message);
    }

    // 场景2: 高资源使用率
    info!("\n场景2: 高资源使用率告警");
    {
        let mut stats = stats_manager.write().await;
        stats.update_system_stats(800 * 1024 * 1024, 85.0, 75.0); // 高CPU和内存使用率
    }

    monitor.perform_health_checks().await;
    monitor.check_alert_conditions().await;

    let alerts = monitor.get_unacknowledged_alerts();
    for alert in &alerts {
        warn!("  ⚠️ {}: {}", alert.title, alert.message);
    }

    // 场景3: DNS服务问题
    info!("\n场景3: DNS服务性能问题");
    {
        let mut stats = stats_manager.write().await;
        // 重置统计以模拟新的问题
        stats.reset_stats();

        for i in 0..30 {
            let success = i % 4 != 0; // 75%成功率（低于阈值）
            let response_time = Duration::from_millis(150 + (i % 100) as u64); // 高响应时间
            stats.record_dns_query(success, response_time, "A");
        }
    }

    monitor.perform_health_checks().await;
    monitor.check_alert_conditions().await;

    let health_status = monitor.get_current_health_status();
    for health in &health_status {
        let emoji = match health.status {
            HealthStatus::Healthy => "✅",
            HealthStatus::Warning => "⚠️",
            HealthStatus::Critical => "🚨",
            HealthStatus::Unknown => "❓",
        };
        info!("  {} {}: {}", emoji, health.component, health.message);
    }

    // 场景4: 告警确认
    info!("\n场景4: 告警确认演示");
    let unack_alerts = monitor.get_unacknowledged_alerts();
    info!("未确认告警数量: {}", unack_alerts.len());

    if let Some(alert) = unack_alerts.first() {
        info!("确认告警: {}", alert.id);
        let acknowledged = monitor.acknowledge_alert(&alert.id);
        if acknowledged {
            info!("✅ 告警已确认");
        } else {
            error!("❌ 告警确认失败");
        }
    }

    let remaining_alerts = monitor.get_unacknowledged_alerts();
    info!("剩余未确认告警: {}", remaining_alerts.len());

    Ok(())
}

/// 演示综合监控摘要
async fn demo_monitor_summary() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n📊 6. 综合监控摘要演示");

    let stats_manager = Arc::new(RwLock::new(StatsManager::new()));
    let config = MonitorConfig::default();
    let mut monitor = SystemMonitor::new(stats_manager.clone(), config);

    // 添加综合测试数据
    {
        let mut stats = stats_manager.write().await;

        // DNS查询统计
        for i in 0..200 {
            let success = i % 12 != 0; // 91.7%成功率
            let response_time = Duration::from_millis(25 + (i % 75) as u64);
            let query_type = match i % 4 {
                0 => "A",
                1 => "AAAA",
                2 => "CNAME",
                _ => "MX",
            };
            stats.record_dns_query(success, response_time, query_type);
        }

        // 分流决策统计
        for i in 0..150 {
            let category = match i % 5 {
                0 | 1 => DomainCategory::Direct,  // 40%
                2 | 3 => DomainCategory::Proxy,   // 40%
                4 => DomainCategory::Block,       // 20%
                _ => DomainCategory::Default,
            };
            let rule_name = format!("规则组{}", (i % 8) + 1);
            let confidence = 0.75 + (i % 3) as f64 * 0.08;
            stats.record_routing_decision(&category, &rule_name, confidence);
        }

        // 上游DNS统计
        let servers = vec![
            ("国内DNS1", "114.114.114.114:53"),
            ("国内DNS2", "223.5.5.5:53"),
            ("国外DNS1", "8.8.8.8:53"),
            ("国外DNS2", "1.1.1.1:53"),
        ];

        for (name, addr) in &servers {
            for i in 0..25 {
                let success = i % 10 != 0; // 90%成功率
                let response_time = Duration::from_millis(40 + (i % 60) as u64);
                stats.record_upstream_query(name, addr, success, response_time);
            }
        }

        // 缓存统计
        for i in 0..400 {
            let cache_type = match i % 3 {
                0 => "dns",
                1 => "classification",
                _ => "geoip",
            };
            let hit = i % 5 != 0; // 80%命中率
            stats.record_cache_operation(cache_type, hit);
        }

        // IP验证统计
        for i in 0..120 {
            let success = i % 7 != 0; // 85.7%成功率
            let countries = vec!["CN", "US", "JP", "DE", "UK"];
            let country = Some(countries[i % countries.len()].to_string());
            let confidence = 0.65 + (i % 4) as f64 * 0.08;
            let is_china = i % 3 == 0; // 33%中国IP
            stats.record_ip_validation(success, country, confidence, is_china);
        }

        // 系统资源
        stats.update_system_stats(
            384 * 1024 * 1024, // 384MB
            52.3,               // 52.3%内存使用率
            38.7,               // 38.7%CPU使用率
        );
    }

    // 执行健康检查
    monitor.perform_health_checks().await;
    monitor.check_alert_conditions().await;

    // 等待一秒以获得准确的运行时间
    sleep(Duration::from_secs(1)).await;

    // 获取监控摘要
    let summary = monitor.get_monitor_summary().await;

    info!("📋 监控摘要报告:");
    info!("  总体状态: {:?}", summary.overall_status);
    info!("  运行时间: {:.2}小时", summary.uptime_seconds as f64 / 3600.0);
    info!("  未确认告警: {} / {}", summary.unacknowledged_alerts, summary.total_alerts);

    info!("\n🎯 性能指标:");
    let metrics = &summary.performance_metrics;
    info!("  QPS: {:.2}", metrics.queries_per_second);
    info!("  成功率: {:.1}%", metrics.success_rate * 100.0);
    info!("  平均响应时间: {:.1}ms", metrics.avg_response_time_ms);
    info!("  缓存命中率: {:.1}%", metrics.cache_hit_rate * 100.0);
    info!("  内存使用: {:.1}MB ({:.1}%)", metrics.memory_usage_mb,
        summary.performance_metrics.memory_usage_mb / 1024.0 * 100.0);
    info!("  CPU使用率: {:.1}%", metrics.cpu_usage_percent);
    info!("  性能等级: {}", metrics.get_performance_grade());

    info!("\n📊 组件健康状态:");
    for health in &summary.component_health {
        let emoji = match health.status {
            HealthStatus::Healthy => "✅",
            HealthStatus::Warning => "⚠️",
            HealthStatus::Critical => "🚨",
            HealthStatus::Unknown => "❓",
        };
        info!("  {} {}: {}", emoji, health.component, health.message);
    }

    // 生成人类可读的摘要报告
    let readable_summary = summary.to_human_readable();
    info!("\n📖 完整摘要报告:\n{}", readable_summary);

    Ok(())
}
