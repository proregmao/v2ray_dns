#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::*;

    #[test]
    fn test_duration_parsing() {
        let yaml_content = r#"
server:
  listen: "127.0.0.1"
  preferred_ports: [53]
  enable_iptables_redirect: false
  enable_dns_takeover: true
  request_timeout: 10s

routing:
  smart_routing_enabled: true
  expected_ip_check: true
  custom_rules: []

upstream:
  direct_dns:
    - "223.5.5.5:53"
  remote_dns:
    - "https://1.1.1.1/dns-query"
  timeout: 5s
  retry_count: 2

cache:
  enabled: true
  size: 10000
  ttl: 300s

logging:
  level: "info"
  file_enabled: true
  json_format: false
  show_target: false
  show_thread: false
  show_location: false
  enable_color: true
"#;

        println!("🧪 测试Duration解析...");
        println!("YAML内容:\n{}", yaml_content);

        match serde_yaml::from_str::<SmartDnsConfig>(yaml_content) {
            Ok(config) => {
                println!("✅ 解析成功!");
                println!("request_timeout: {:?}", config.server.request_timeout);
                println!("timeout: {:?}", config.upstream.timeout);
                println!("ttl: {:?}", config.cache.ttl);
            }
            Err(e) => {
                println!("❌ 解析失败: {}", e);
                panic!("Duration解析失败: {}", e);
            }
        }
    }
}
