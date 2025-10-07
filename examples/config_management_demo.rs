//! 配置管理系统演示程序
//! 
//! 展示YAML配置文件的加载、验证、合并和环境变量覆盖功能

use anyhow::Result;
use smart_dns_server::config::{SmartDnsConfig, CustomRule};
use std::env;
use tempfile::NamedTempFile;
use tracing::{info, warn, error};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 配置管理系统演示开始");

    // 1. 展示默认配置
    demo_default_config().await?;

    // 2. 展示配置验证
    demo_config_validation().await?;

    // 3. 展示配置文件操作
    demo_config_file_operations().await?;

    // 4. 展示配置合并
    demo_config_merge().await?;

    // 5. 展示环境变量覆盖
    demo_env_override().await?;

    // 6. 展示配置模板生成
    demo_template_generation().await?;

    info!("✅ 配置管理系统演示完成");
    Ok(())
}

/// 演示默认配置
async fn demo_default_config() -> Result<()> {
    info!("\n📋 1. 默认配置演示");
    
    let config = SmartDnsConfig::default();
    
    info!("默认配置内容:");
    info!("  监听地址: {}", config.server.listen);
    info!("  首选端口: {:?}", config.server.preferred_ports);
    info!("  iptables重定向: {}", config.server.enable_iptables_redirect);
    info!("  智能分流: {}", config.routing.enabled);
    info!("  直连DNS: {:?}", config.upstream.direct_dns);
    info!("  远程DNS: {:?}", config.upstream.remote_dns);
    info!("  缓存启用: {}", config.cache.enabled);
    info!("  缓存大小: {}", config.cache.size);
    info!("  日志级别: {}", config.logging.level);

    // 验证默认配置
    match config.validate() {
        Ok(_) => info!("✅ 默认配置验证通过"),
        Err(e) => error!("❌ 默认配置验证失败: {}", e),
    }

    Ok(())
}

/// 演示配置验证
async fn demo_config_validation() -> Result<()> {
    info!("\n🔍 2. 配置验证演示");

    // 测试有效配置
    let valid_config = SmartDnsConfig::default();
    match valid_config.validate() {
        Ok(_) => info!("✅ 有效配置验证通过"),
        Err(e) => error!("❌ 有效配置验证失败: {}", e),
    }

    // 测试无效配置 - 空监听地址
    let mut invalid_config = SmartDnsConfig::default();
    invalid_config.server.listen = "".to_string();
    match invalid_config.validate() {
        Ok(_) => warn!("⚠️  无效配置意外通过验证"),
        Err(e) => info!("✅ 无效配置正确被拒绝: {}", e),
    }

    // 测试无效配置 - 端口超出范围
    let mut invalid_config = SmartDnsConfig::default();
    invalid_config.server.preferred_ports = vec![0];
    match invalid_config.validate() {
        Ok(_) => warn!("⚠️  无效端口配置意外通过验证"),
        Err(e) => info!("✅ 无效端口配置正确被拒绝: {}", e),
    }

    // 测试无效配置 - 无效DNS地址
    let mut invalid_config = SmartDnsConfig::default();
    invalid_config.upstream.direct_dns = vec!["invalid_address".to_string()];
    match invalid_config.validate() {
        Ok(_) => warn!("⚠️  无效DNS地址意外通过验证"),
        Err(e) => info!("✅ 无效DNS地址正确被拒绝: {}", e),
    }

    // 测试自定义规则验证
    let invalid_rule = CustomRule {
        name: "".to_string(),  // 空名称
        pattern: "example.com".to_string(),
        rule_type: "domain".to_string(),
        dns_type: "direct".to_string(),
        priority: 100,
    };
    match invalid_rule.validate() {
        Ok(_) => warn!("⚠️  无效规则意外通过验证"),
        Err(e) => info!("✅ 无效规则正确被拒绝: {}", e),
    }

    Ok(())
}

/// 演示配置文件操作
async fn demo_config_file_operations() -> Result<()> {
    info!("\n💾 3. 配置文件操作演示");

    let config = SmartDnsConfig::default();
    
    // 创建临时文件
    let temp_file = NamedTempFile::new()?;
    let temp_path = temp_file.path();
    
    info!("临时配置文件路径: {}", temp_path.display());

    // 保存配置到文件
    match config.save_to_file(temp_path).await {
        Ok(_) => info!("✅ 配置保存成功"),
        Err(e) => error!("❌ 配置保存失败: {}", e),
    }

    // 从文件加载配置
    match SmartDnsConfig::load_from_file(temp_path).await {
        Ok(loaded_config) => {
            info!("✅ 配置加载成功");
            info!("  加载的监听地址: {}", loaded_config.server.listen);
            info!("  加载的端口列表: {:?}", loaded_config.server.preferred_ports);
            
            // 验证加载的配置
            match loaded_config.validate() {
                Ok(_) => info!("✅ 加载的配置验证通过"),
                Err(e) => error!("❌ 加载的配置验证失败: {}", e),
            }
        }
        Err(e) => error!("❌ 配置加载失败: {}", e),
    }

    // 测试加载现有配置文件
    if let Ok(existing_config) = SmartDnsConfig::load_from_file("config/smart-dns.yaml").await {
        info!("✅ 现有配置文件加载成功");
        info!("  自定义规则数量: {}", existing_config.routing.custom_rules.len());
        
        // 显示自定义规则
        for rule in &existing_config.routing.custom_rules {
            info!("  规则: {} -> {} ({})", rule.name, rule.pattern, rule.dns_type);
        }
    } else {
        warn!("⚠️  现有配置文件加载失败或不存在");
    }

    Ok(())
}

/// 演示配置合并
async fn demo_config_merge() -> Result<()> {
    info!("\n🔄 4. 配置合并演示");

    let mut base_config = SmartDnsConfig::default();
    info!("基础配置监听地址: {}", base_config.server.listen);
    info!("基础配置端口: {:?}", base_config.server.preferred_ports);

    // 创建覆盖配置
    let mut override_config = SmartDnsConfig::default();
    override_config.server.listen = "192.168.1.100".to_string();
    override_config.server.preferred_ports = vec![8053, 9053, 10053];
    override_config.server.enable_iptables_redirect = false;
    override_config.logging.level = "debug".to_string();

    info!("覆盖配置监听地址: {}", override_config.server.listen);
    info!("覆盖配置端口: {:?}", override_config.server.preferred_ports);

    // 执行合并
    base_config.merge_with(override_config);

    info!("合并后配置:");
    info!("  监听地址: {}", base_config.server.listen);
    info!("  端口列表: {:?}", base_config.server.preferred_ports);
    info!("  iptables重定向: {}", base_config.server.enable_iptables_redirect);
    info!("  日志级别: {}", base_config.logging.level);

    // 验证合并后的配置
    match base_config.validate() {
        Ok(_) => info!("✅ 合并后配置验证通过"),
        Err(e) => error!("❌ 合并后配置验证失败: {}", e),
    }

    Ok(())
}

/// 演示环境变量覆盖
async fn demo_env_override() -> Result<()> {
    info!("\n🌍 5. 环境变量覆盖演示");

    // 设置环境变量
    env::set_var("SMART_DNS_LISTEN", "10.0.0.1");
    env::set_var("SMART_DNS_PORTS", "8053,9053,10053");
    env::set_var("SMART_DNS_IPTABLES", "false");
    env::set_var("SMART_DNS_LOG_LEVEL", "debug");
    env::set_var("SMART_DNS_FILE_LOG", "true");
    env::set_var("SMART_DNS_LOG_PATH", "/tmp/smart-dns.log");

    info!("设置的环境变量:");
    info!("  SMART_DNS_LISTEN=10.0.0.1");
    info!("  SMART_DNS_PORTS=8053,9053,10053");
    info!("  SMART_DNS_IPTABLES=false");
    info!("  SMART_DNS_LOG_LEVEL=debug");
    info!("  SMART_DNS_FILE_LOG=true");
    info!("  SMART_DNS_LOG_PATH=/tmp/smart-dns.log");

    let mut config = SmartDnsConfig::default();
    info!("环境变量覆盖前:");
    info!("  监听地址: {}", config.server.listen);
    info!("  端口列表: {:?}", config.server.preferred_ports);
    info!("  日志级别: {}", config.logging.level);

    // 从环境变量加载覆盖
    config.load_from_env();

    info!("环境变量覆盖后:");
    info!("  监听地址: {}", config.server.listen);
    info!("  端口列表: {:?}", config.server.preferred_ports);
    info!("  iptables重定向: {}", config.server.enable_iptables_redirect);
    info!("  日志级别: {}", config.logging.level);
    info!("  文件日志: {}", config.logging.file_enabled);
    info!("  日志路径: {:?}", config.logging.file_path);

    // 验证环境变量覆盖后的配置
    match config.validate() {
        Ok(_) => info!("✅ 环境变量覆盖后配置验证通过"),
        Err(e) => error!("❌ 环境变量覆盖后配置验证失败: {}", e),
    }

    // 清理环境变量
    env::remove_var("SMART_DNS_LISTEN");
    env::remove_var("SMART_DNS_PORTS");
    env::remove_var("SMART_DNS_IPTABLES");
    env::remove_var("SMART_DNS_LOG_LEVEL");
    env::remove_var("SMART_DNS_FILE_LOG");
    env::remove_var("SMART_DNS_LOG_PATH");

    Ok(())
}

/// 演示配置模板生成
async fn demo_template_generation() -> Result<()> {
    info!("\n📝 6. 配置模板生成演示");

    let template = SmartDnsConfig::generate_template();
    
    info!("生成的配置模板:");
    println!("{}", template);

    // 验证模板是否包含必要的部分
    let required_sections = ["server:", "routing:", "upstream:", "cache:", "logging:"];
    for section in &required_sections {
        if template.contains(section) {
            info!("✅ 模板包含 {}", section);
        } else {
            error!("❌ 模板缺少 {}", section);
        }
    }

    Ok(())
}
