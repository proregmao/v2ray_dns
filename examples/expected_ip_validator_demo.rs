//! 期望IP验证器演示程序
//! 
//! 演示基于地理位置的IP验证功能

use anyhow::Result;
use smart_dns_server::classifier::DomainCategory;
use smart_dns_server::validator::{ExpectedIpValidator, ValidationConfig};
use std::net::{IpAddr, Ipv4Addr};
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🔍 期望IP验证器演示程序");
    info!("🌍 基于地理位置的DNS响应验证");
    
    // 创建期望IP验证器
    let mut validator = ExpectedIpValidator::new()?;
    
    info!("📊 初始状态:");
    let stats = validator.get_stats();
    info!("  总验证次数: {}", stats.total_validations);
    info!("  验证通过次数: {}", stats.valid_count);
    info!("  验证失败次数: {}", stats.invalid_count);
    
    // 显示GeoIP数据库信息
    let geoip_stats = validator.get_geoip_stats();
    info!("\n🌍 GeoIP数据库信息:");
    info!("  IPv4范围数量: {}", geoip_stats.ipv4_ranges_count);
    info!("  IPv6范围数量: {}", geoip_stats.ipv6_ranges_count);
    info!("  缓存大小: {}", geoip_stats.cache_size);
    
    // 测试用例：域名、IP、期望分类
    let test_cases = vec![
        // 正确的情况
        ("baidu.com", "1.1.1.1", DomainCategory::Direct, "中国域名 -> 中国IP"),
        ("qq.com", "14.1.1.1", DomainCategory::Direct, "中国域名 -> 中国IP"),
        ("google.com", "8.8.8.8", DomainCategory::Proxy, "国外域名 -> 国外IP"),
        ("youtube.com", "4.4.4.4", DomainCategory::Proxy, "国外域名 -> 国外IP"),
        
        // 不匹配的情况
        ("baidu.com", "8.8.8.8", DomainCategory::Direct, "中国域名 -> 国外IP (不匹配)"),
        ("google.com", "1.1.1.1", DomainCategory::Proxy, "国外域名 -> 中国IP (不匹配)"),
        
        // 未知IP
        ("example.com", "192.168.1.1", DomainCategory::Default, "未知域名 -> 私有IP"),
        ("test.local", "10.0.0.1", DomainCategory::Default, "本地域名 -> 私有IP"),
    ];
    
    info!("\n🎯 开始IP验证测试...");
    info!("📋 测试 {} 个验证用例", test_cases.len());
    
    let mut valid_count = 0;
    let mut invalid_count = 0;
    
    for (domain, ip_str, category, description) in &test_cases {
        let ip: IpAddr = ip_str.parse()?;
        let result = validator.validate(domain, ip, category.clone())?;
        
        let status_icon = if result.is_valid { "✅" } else { "❌" };
        let location_info = if let Some(ref location) = result.actual_location {
            format!("{} (置信度: {:.2})", location.country, location.confidence)
        } else {
            "未知位置".to_string()
        };
        
        info!(
            "{} {} -> {} | {} | {}",
            status_icon,
            domain,
            ip_str,
            location_info,
            description
        );
        
        if !result.is_valid {
            warn!("   原因: {}", result.reason);
        }
        
        if result.is_valid {
            valid_count += 1;
        } else {
            invalid_count += 1;
        }
    }
    
    info!("\n📊 验证结果统计:");
    info!("  ✅ 验证通过: {} 个", valid_count);
    info!("  ❌ 验证失败: {} 个", invalid_count);
    info!("  📈 通过率: {:.1}%", (valid_count as f64 / test_cases.len() as f64) * 100.0);
    
    // 测试批量验证
    info!("\n⚡ 测试批量验证功能...");
    let batch_requests: Vec<_> = test_cases.iter()
        .map(|(domain, ip_str, category, _)| {
            (domain.to_string(), ip_str.parse::<IpAddr>().unwrap(), category.clone())
        })
        .collect();
    
    let batch_results = validator.validate_batch(&batch_requests)?;
    info!("✅ 批量验证完成，处理了 {} 个请求", batch_results.len());
    
    // 显示最终统计
    let final_stats = validator.get_stats();
    info!("\n📈 最终验证统计:");
    info!("  总验证次数: {}", final_stats.total_validations);
    info!("  验证通过次数: {}", final_stats.valid_count);
    info!("  验证失败次数: {}", final_stats.invalid_count);
    info!("  未知IP次数: {}", final_stats.unknown_ip_count);
    info!("  平均置信度: {:.2}", final_stats.average_confidence);
    
    // 显示分类统计
    info!("\n📋 各分类验证统计:");
    for (category, category_stats) in &final_stats.category_stats {
        info!(
            "  {:?}: {} 次验证, {} 次通过, 通过率 {:.1}%",
            category,
            category_stats.count,
            category_stats.valid_count,
            category_stats.success_rate * 100.0
        );
    }
    
    // 测试自定义配置
    info!("\n🔧 测试自定义配置...");
    let mut custom_config = ValidationConfig::default();
    custom_config.allow_unknown_ip = true;
    custom_config.min_confidence = 0.5;
    
    let mut custom_validator = ExpectedIpValidator::with_config(custom_config)?;
    
    // 测试未知IP（现在应该允许）
    let unknown_ip: IpAddr = "192.168.1.100".parse()?;
    let result = custom_validator.validate("unknown.local", unknown_ip, DomainCategory::Default)?;
    
    info!(
        "🧪 自定义配置测试: unknown.local -> {} | {} | 允许未知IP: {}",
        unknown_ip,
        if result.is_valid { "✅ 通过" } else { "❌ 失败" },
        custom_validator.get_config().allow_unknown_ip
    );
    
    // 显示最近的验证结果
    info!("\n📝 最近的验证结果 (最后5个):");
    let recent_results = validator.get_recent_results(5);
    for (i, result) in recent_results.iter().enumerate() {
        let status = if result.is_valid { "✅" } else { "❌" };
        info!(
            "  {}. {} {} -> {:?} | {}",
            i + 1,
            status,
            result.domain,
            result.actual_location.as_ref().map(|l| &l.country).unwrap_or(&smart_dns_server::validator::CountryCode::Other("UNKNOWN".to_string())),
            result.reason
        );
    }
    
    info!("\n🎉 期望IP验证器演示完成！");
    info!("📋 功能特点:");
    info!("  ✅ 基于GeoIP数据库的地理位置验证");
    info!("  ✅ 支持多种域名分类的期望IP规则");
    info!("  ✅ 高性能缓存机制");
    info!("  ✅ 批量验证处理");
    info!("  ✅ 详细的验证统计和历史记录");
    info!("  ✅ 可配置的验证策略");
    
    Ok(())
}
