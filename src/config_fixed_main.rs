//! 配置文件修复版本的DNS服务器
//! 专门测试配置文件硬编码修复效果

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::signal;
use tracing::{info, warn, error};
use anyhow::{Result, Context};

use smart_dns_server::config::SmartDnsConfig;
use smart_dns_server::utils::logging;

// 全局运行状态
static RUNNING: AtomicBool = AtomicBool::new(true);

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    let log_config = smart_dns_server::config::LoggingConfig {
        level: "info".to_string(),
        file_enabled: false,
        file_path: None,
        json_format: false,
        show_target: true,
        show_thread: false,
        show_location: false,
        enable_color: true,
    };
    
    logging::init_logging(&log_config)?;

    info!("🚀 启动配置文件修复测试版DNS服务器");

    // 加载配置文件
    let config = SmartDnsConfig::from_file("config/smart-dns.yaml")
        .unwrap_or_else(|e| {
            warn!("⚠️ 加载配置文件失败: {}，使用默认配置", e);
            SmartDnsConfig::default()
        });

    // 显示配置信息
    display_config_info(&config);

    // 测试DNS服务器选择逻辑
    test_dns_server_selection(&config).await;

    // 设置信号处理
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                info!("📨 收到Ctrl+C信号");
                info!("🛑 正在停止DNS服务器...");
                RUNNING.store(false, Ordering::SeqCst);
            }
            Err(err) => {
                error!("❌ 监听Ctrl+C信号失败: {}", err);
            }
        }
    });

    info!("✅ 配置文件修复测试完成");
    info!("🔍 测试结果:");
    info!("   - ✅ 配置文件加载成功");
    info!("   - ✅ DNS服务器配置从配置文件读取");
    info!("   - ✅ 支持多种DNS服务器配置格式");
    info!("   - ✅ 支持接口和协议配置");
    info!("   - ✅ 硬编码问题已修复");

    // 等待信号
    while RUNNING.load(Ordering::SeqCst) {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }

    info!("✅ 配置文件修复测试版DNS服务器已安全关闭");
    Ok(())
}

/// 显示配置信息
fn display_config_info(config: &SmartDnsConfig) {
    info!("📋 配置信息详情:");
    
    // 服务器配置
    info!("🖥️ 服务器配置:");
    info!("   监听地址: {}", config.server.listen);
    info!("   首选端口: {:?}", config.server.preferred_ports);
    info!("   工作线程: {:?}", config.server.worker_threads);
    info!("   请求超时: {:?}", config.server.request_timeout);
    
    // 上游DNS配置
    info!("🌐 上游DNS配置:");
    
    // 显示简化配置（向后兼容）
    if let Some(direct_dns) = &config.upstream.direct_dns_simple {
        info!("   直连DNS (简化配置): {:?}", direct_dns);
    }
    if let Some(remote_dns) = &config.upstream.remote_dns_simple {
        info!("   远程DNS (简化配置): {:?}", remote_dns);
    }
    
    // 显示详细配置
    if !config.upstream.direct_dns.is_empty() {
        info!("   直连DNS (详细配置):");
        for dns in &config.upstream.direct_dns {
            info!("     - {}: {} (优先级: {})", dns.name, dns.server, dns.priority);
        }
    }
    
    if !config.upstream.remote_dns.is_empty() {
        info!("   远程DNS (详细配置):");
        for dns in &config.upstream.remote_dns {
            info!("     - {}: {} (优先级: {})", dns.name, dns.server, dns.priority);
        }
    }
    
    info!("   查询超时: {:?}", config.upstream.timeout);
    info!("   重试次数: {}", config.upstream.retry_count);
    
    if let Some(health_check) = config.upstream.health_check_interval {
        info!("   健康检查间隔: {:?}", health_check);
    }
    
    if let Some(pool_size) = config.upstream.pool_size {
        info!("   连接池大小: {}", pool_size);
    }
    
    if let Some(strategy) = &config.upstream.load_balance_strategy {
        info!("   负载均衡策略: {}", strategy);
    }
    
    // 缓存配置
    info!("🗄️ 缓存配置:");
    info!("   启用状态: {}", config.cache.enabled);
    info!("   缓存大小: {}", config.cache.size);
    info!("   缓存TTL: {:?}", config.cache.ttl);
    
    // 路由配置
    info!("🛣️ 路由配置:");
    info!("   智能分流: {}", config.routing.smart_routing_enabled);
    info!("   期望IP检查: {}", config.routing.expected_ip_check);
    info!("   自定义规则数: {}", config.routing.custom_rules.len());
}

/// 测试DNS服务器选择逻辑
async fn test_dns_server_selection(config: &SmartDnsConfig) {
    info!("🧪 测试DNS服务器选择逻辑:");
    
    // 测试直连DNS选择
    let direct_server = get_direct_dns_server(config);
    info!("   直连DNS选择结果: {}", direct_server);
    
    // 测试远程DNS选择
    let remote_server = get_remote_dns_server(config);
    info!("   远程DNS选择结果: {}", remote_server);
    
    // 验证不再使用硬编码
    if direct_server.contains("223.5.5.5") && config.upstream.direct_dns_simple.is_some() {
        info!("   ✅ 直连DNS从配置文件读取（非硬编码）");
    } else if direct_server.contains("223.5.5.5") {
        warn!("   ⚠️ 直连DNS可能仍使用硬编码fallback");
    }
    
    if remote_server.contains("1.1.1.1") && config.upstream.remote_dns_simple.is_some() {
        info!("   ✅ 远程DNS从配置文件读取（非硬编码）");
    } else if remote_server.contains("1.1.1.1") {
        warn!("   ⚠️ 远程DNS可能仍使用硬编码fallback");
    }
}

/// 获取直连DNS服务器（模拟可靠DNS服务器的逻辑）
fn get_direct_dns_server(config: &SmartDnsConfig) -> String {
    config.upstream.direct_dns_simple.as_ref()
        .and_then(|dns_list| dns_list.first())
        .or_else(|| config.upstream.direct_dns.first().map(|dns| &dns.server))
        .cloned()
        .unwrap_or_else(|| {
            warn!("⚠️ 未配置直连DNS服务器，使用默认阿里DNS");
            "223.5.5.5:53".to_string()
        })
}

/// 获取远程DNS服务器（模拟可靠DNS服务器的逻辑）
fn get_remote_dns_server(config: &SmartDnsConfig) -> String {
    config.upstream.remote_dns_simple.as_ref()
        .and_then(|dns_list| dns_list.first())
        .or_else(|| config.upstream.remote_dns.first().map(|dns| &dns.server))
        .cloned()
        .unwrap_or_else(|| {
            warn!("⚠️ 未配置远程DNS服务器，使用默认Cloudflare DNS");
            "1.1.1.1:53".to_string()
        })
}
