#[cfg(test)]
mod tests {
    use crate::config::*;

    #[test]
    fn test_full_config_parsing() {
        // 使用与build-enhanced-deb.sh中完全相同的配置内容
        let yaml_content = r#"# Smart DNS Server v2.0 Enhanced Configuration
# 支持DoH/DoT加密DNS和系统问题自动修复

# 服务器配置
server:
  listen: "127.0.0.1"
  preferred_ports: [53, 5353, 8053]
  enable_iptables_redirect: false
  enable_dns_takeover: true
  request_timeout: 10s

# 路由配置
routing:
  smart_routing_enabled: true
  expected_ip_check: true
  custom_rules: []

# 上游DNS配置 (支持DoH/DoT)
upstream:
  # 国内直连DNS (支持普通DNS和DoH)
  direct_dns:
    - "223.5.5.5:53"
    - "114.114.114.114:53"
  
  # 国外代理DNS (支持DoH/DoT)
  remote_dns:
    - "https://1.1.1.1/dns-query"     # Cloudflare DoH
    - "https://8.8.8.8/dns-query"     # Google DoH
    - "1.1.1.1:53"                    # Cloudflare DNS (备用)
  
  timeout: 5s
  retry_count: 2
  health_check_interval: 30s

# 缓存配置
cache:
  enabled: true
  size: 10000
  ttl: 300s

# 日志配置
logging:
  level: "info"
  file_enabled: true
  json_format: false
  show_target: false
  show_thread: false
  show_location: false
  enable_color: true


"#;

        println!("🧪 测试完整配置解析...");
        println!("YAML内容:\n{}", yaml_content);

        match serde_yaml::from_str::<SmartDnsConfig>(yaml_content) {
            Ok(config) => {
                println!("✅ 解析成功!");
                println!("server.request_timeout: {:?}", config.server.request_timeout);
                println!("upstream.timeout: {:?}", config.upstream.timeout);
                println!("upstream.health_check_interval: {:?}", config.upstream.health_check_interval);
                println!("cache.ttl: {:?}", config.cache.ttl);
                
                // 验证DoH URL是否正确解析
                println!("remote_dns: {:?}", config.upstream.remote_dns);
                
                // 检查是否包含DoH URL
                let has_doh = config.upstream.remote_dns.iter()
                    .any(|dns| dns.starts_with("https://"));
                println!("包含DoH URL: {}", has_doh);
                
                assert!(has_doh, "配置应该包含DoH URL");
            }
            Err(e) => {
                println!("❌ 解析失败: {}", e);
                panic!("完整配置解析失败: {}", e);
            }
        }
    }
}
