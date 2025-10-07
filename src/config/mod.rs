//! 配置管理模块
//! 
//! 处理YAML配置文件的加载、验证和管理

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartDnsConfig {
    /// DNS服务器配置
    pub server: ServerConfig,
    /// 分流规则配置
    pub routing: RoutingConfig,
    /// 上游DNS配置
    pub upstream: UpstreamConfig,
    /// 缓存配置
    pub cache: CacheConfig,
    /// 日志配置
    pub logging: LoggingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// 监听地址
    pub listen: String,
    /// 首选端口列表
    pub preferred_ports: Vec<u16>,
    /// 是否启用iptables重定向
    pub enable_iptables_redirect: bool,
    /// 是否自动接管系统DNS设置
    #[serde(default = "default_enable_dns_takeover")]
    pub enable_dns_takeover: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    /// 是否启用智能分流
    pub enabled: bool,
    /// GeoSite数据库路径
    pub geosite_db_path: Option<String>,
    /// 自定义规则
    pub custom_rules: Vec<CustomRule>,
    /// 是否启用期望IP验证
    pub enable_expected_ip_check: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRule {
    /// 规则名称
    pub name: String,
    /// 匹配模式
    pub pattern: String,
    /// 规则类型：domain, domain-suffix, domain-keyword, regex, geosite
    pub rule_type: String,
    /// DNS类型：direct, remote
    pub dns_type: String,
    /// 优先级
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamConfig {
    /// 直连DNS服务器
    pub direct_dns: Vec<String>,
    /// 远程DNS服务器
    pub remote_dns: Vec<String>,
    /// 查询超时时间（秒）
    pub timeout: u64,
    /// 重试次数
    pub retry_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// 是否启用缓存
    pub enabled: bool,
    /// 缓存大小
    pub size: usize,
    /// 缓存TTL（秒）
    pub ttl: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// 日志级别
    pub level: String,
    /// 是否启用文件日志
    pub file_enabled: bool,
    /// 日志文件路径
    pub file_path: Option<String>,
}

impl Default for SmartDnsConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                listen: "0.0.0.0".to_string(),
                preferred_ports: vec![53, 5353, 8053, 9053, 1053, 2053],
                enable_iptables_redirect: false,  // 默认禁用，避免权限问题
                enable_dns_takeover: false,
            },
            routing: RoutingConfig {
                enabled: true,
                geosite_db_path: None,
                custom_rules: vec![],
                enable_expected_ip_check: true,
            },
            upstream: UpstreamConfig {
                direct_dns: vec![
                    "223.5.5.5:53".to_string(),
                    "223.6.6.6:53".to_string(),
                    "119.29.29.29:53".to_string(),
                ],
                remote_dns: vec![
                    "1.1.1.1:53".to_string(),
                    "208.67.222.222:53".to_string(),
                ],
                timeout: 5,
                retry_count: 2,
            },
            cache: CacheConfig {
                enabled: true,
                size: 10000,
                ttl: 300,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                file_enabled: false,
                file_path: None,
            },
        }
    }
}

impl SmartDnsConfig {
    /// 从文件加载配置
    pub async fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = tokio::fs::read_to_string(path).await?;
        let config: SmartDnsConfig = serde_yaml::from_str(&content)?;
        Ok(config)
    }
    
    /// 保存配置到文件
    pub async fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let content = serde_yaml::to_string(self)?;
        tokio::fs::write(path, content).await?;
        Ok(())
    }
    
    /// 验证配置有效性
    pub fn validate(&self) -> Result<()> {
        // 验证服务器配置
        self.server.validate()?;

        // 验证路由配置
        self.routing.validate()?;

        // 验证上游DNS配置
        self.upstream.validate()?;

        // 验证缓存配置
        self.cache.validate()?;

        // 验证日志配置
        self.logging.validate()?;

        Ok(())
    }

    /// 合并配置（用于覆盖默认配置）
    pub fn merge_with(&mut self, other: SmartDnsConfig) {
        // 合并服务器配置
        if other.server.listen != "0.0.0.0" {
            self.server.listen = other.server.listen;
        }
        if !other.server.preferred_ports.is_empty() {
            self.server.preferred_ports = other.server.preferred_ports;
        }
        self.server.enable_iptables_redirect = other.server.enable_iptables_redirect;

        // 合并路由配置
        self.routing.enabled = other.routing.enabled;
        if other.routing.geosite_db_path.is_some() {
            self.routing.geosite_db_path = other.routing.geosite_db_path;
        }
        if !other.routing.custom_rules.is_empty() {
            self.routing.custom_rules = other.routing.custom_rules;
        }
        self.routing.enable_expected_ip_check = other.routing.enable_expected_ip_check;

        // 合并上游DNS配置
        if !other.upstream.direct_dns.is_empty() {
            self.upstream.direct_dns = other.upstream.direct_dns;
        }
        if !other.upstream.remote_dns.is_empty() {
            self.upstream.remote_dns = other.upstream.remote_dns;
        }
        if other.upstream.timeout > 0 {
            self.upstream.timeout = other.upstream.timeout;
        }
        if other.upstream.retry_count > 0 {
            self.upstream.retry_count = other.upstream.retry_count;
        }

        // 合并缓存配置
        self.cache.enabled = other.cache.enabled;
        if other.cache.size > 0 {
            self.cache.size = other.cache.size;
        }
        if other.cache.ttl > 0 {
            self.cache.ttl = other.cache.ttl;
        }

        // 合并日志配置
        if !other.logging.level.is_empty() {
            self.logging.level = other.logging.level;
        }
        self.logging.file_enabled = other.logging.file_enabled;
        if other.logging.file_path.is_some() {
            self.logging.file_path = other.logging.file_path;
        }
    }

    /// 生成配置模板
    pub fn generate_template() -> String {
        let template_config = Self::default();
        serde_yaml::to_string(&template_config).unwrap_or_else(|_| "# 配置模板生成失败".to_string())
    }

    /// 从环境变量加载配置覆盖
    pub fn load_from_env(&mut self) {
        use std::env;

        // 服务器配置
        if let Ok(listen) = env::var("SMART_DNS_LISTEN") {
            self.server.listen = listen;
        }
        if let Ok(ports) = env::var("SMART_DNS_PORTS") {
            if let Ok(ports_vec) = ports.split(',')
                .map(|s| s.trim().parse::<u16>())
                .collect::<Result<Vec<_>, _>>() {
                self.server.preferred_ports = ports_vec;
            }
        }
        if let Ok(iptables) = env::var("SMART_DNS_IPTABLES") {
            self.server.enable_iptables_redirect = iptables.parse().unwrap_or(true);
        }
        if let Ok(dns_takeover) = env::var("SMART_DNS_TAKEOVER") {
            self.server.enable_dns_takeover = dns_takeover.parse().unwrap_or(false);
        }

        // 日志配置
        if let Ok(level) = env::var("SMART_DNS_LOG_LEVEL") {
            self.logging.level = level;
        }
        if let Ok(file_log) = env::var("SMART_DNS_FILE_LOG") {
            self.logging.file_enabled = file_log.parse().unwrap_or(false);
        }
        if let Ok(log_path) = env::var("SMART_DNS_LOG_PATH") {
            self.logging.file_path = Some(log_path);
        }
    }
}

impl ServerConfig {
    /// 验证服务器配置
    pub fn validate(&self) -> Result<()> {
        // 验证监听地址
        if self.listen.is_empty() {
            return Err(anyhow::anyhow!("监听地址不能为空"));
        }

        // 验证端口列表
        if self.preferred_ports.is_empty() {
            return Err(anyhow::anyhow!("首选端口列表不能为空"));
        }

        // 验证端口范围
        for &port in &self.preferred_ports {
            if port == 0 || port > 65535 {
                return Err(anyhow::anyhow!("端口 {} 超出有效范围 (1-65535)", port));
            }
        }

        Ok(())
    }
}

impl RoutingConfig {
    /// 验证路由配置
    pub fn validate(&self) -> Result<()> {
        // 验证自定义规则
        for rule in &self.custom_rules {
            rule.validate()?;
        }

        // 验证GeoSite数据库路径
        if let Some(ref path) = self.geosite_db_path {
            if !std::path::Path::new(path).exists() {
                return Err(anyhow::anyhow!("GeoSite数据库文件不存在: {}", path));
            }
        }

        Ok(())
    }
}

impl CustomRule {
    /// 验证自定义规则
    pub fn validate(&self) -> Result<()> {
        // 验证规则名称
        if self.name.is_empty() {
            return Err(anyhow::anyhow!("规则名称不能为空"));
        }

        // 验证匹配模式
        if self.pattern.is_empty() {
            return Err(anyhow::anyhow!("规则 '{}' 的匹配模式不能为空", self.name));
        }

        // 验证规则类型
        match self.rule_type.as_str() {
            "domain" | "domain-suffix" | "domain-keyword" | "regex" | "geosite" => {}
            _ => return Err(anyhow::anyhow!(
                "规则 '{}' 的类型 '{}' 无效，支持的类型: domain, domain-suffix, domain-keyword, regex, geosite",
                self.name, self.rule_type
            )),
        }

        // 验证DNS类型
        match self.dns_type.as_str() {
            "direct" | "remote" | "block" => {}
            _ => return Err(anyhow::anyhow!(
                "规则 '{}' 的DNS类型 '{}' 无效，支持的类型: direct, remote, block",
                self.name, self.dns_type
            )),
        }

        // 验证正则表达式
        if self.rule_type == "regex" {
            if let Err(e) = regex::Regex::new(&self.pattern) {
                return Err(anyhow::anyhow!(
                    "规则 '{}' 的正则表达式 '{}' 无效: {}",
                    self.name, self.pattern, e
                ));
            }
        }

        Ok(())
    }
}

impl UpstreamConfig {
    /// 验证上游DNS配置
    pub fn validate(&self) -> Result<()> {
        // 验证直连DNS服务器
        if self.direct_dns.is_empty() {
            return Err(anyhow::anyhow!("直连DNS服务器列表不能为空"));
        }

        for dns in &self.direct_dns {
            self.validate_dns_address(dns, "直连DNS")?;
        }

        // 验证远程DNS服务器
        if self.remote_dns.is_empty() {
            return Err(anyhow::anyhow!("远程DNS服务器列表不能为空"));
        }

        for dns in &self.remote_dns {
            self.validate_dns_address(dns, "远程DNS")?;
        }

        // 验证超时时间
        if self.timeout == 0 || self.timeout > 60 {
            return Err(anyhow::anyhow!("超时时间必须在1-60秒之间，当前值: {}", self.timeout));
        }

        // 验证重试次数
        if self.retry_count > 10 {
            return Err(anyhow::anyhow!("重试次数不能超过10次，当前值: {}", self.retry_count));
        }

        Ok(())
    }

    /// 验证DNS地址格式
    fn validate_dns_address(&self, address: &str, dns_type: &str) -> Result<()> {
        // 检查格式：IP:PORT
        if !address.contains(':') {
            return Err(anyhow::anyhow!("{} 地址格式错误: {}，应为 IP:PORT 格式", dns_type, address));
        }

        let parts: Vec<&str> = address.split(':').collect();
        if parts.len() != 2 {
            return Err(anyhow::anyhow!("{} 地址格式错误: {}，应为 IP:PORT 格式", dns_type, address));
        }

        // 验证IP地址
        if let Err(_) = parts[0].parse::<std::net::IpAddr>() {
            return Err(anyhow::anyhow!("{} IP地址无效: {}", dns_type, parts[0]));
        }

        // 验证端口
        match parts[1].parse::<u16>() {
            Ok(port) if port > 0 => {}
            _ => return Err(anyhow::anyhow!("{} 端口无效: {}", dns_type, parts[1])),
        }

        Ok(())
    }
}

impl CacheConfig {
    /// 验证缓存配置
    pub fn validate(&self) -> Result<()> {
        // 验证缓存大小
        if self.enabled && self.size == 0 {
            return Err(anyhow::anyhow!("启用缓存时，缓存大小不能为0"));
        }

        if self.size > 1_000_000 {
            return Err(anyhow::anyhow!("缓存大小不能超过1,000,000，当前值: {}", self.size));
        }

        // 验证TTL
        if self.enabled && self.ttl == 0 {
            return Err(anyhow::anyhow!("启用缓存时，TTL不能为0"));
        }

        if self.ttl > 86400 {
            return Err(anyhow::anyhow!("TTL不能超过86400秒（24小时），当前值: {}", self.ttl));
        }

        Ok(())
    }
}

impl LoggingConfig {
    /// 验证日志配置
    pub fn validate(&self) -> Result<()> {
        // 验证日志级别
        match self.level.to_lowercase().as_str() {
            "trace" | "debug" | "info" | "warn" | "error" => {}
            _ => return Err(anyhow::anyhow!(
                "日志级别 '{}' 无效，支持的级别: trace, debug, info, warn, error",
                self.level
            )),
        }

        // 验证文件路径
        if self.file_enabled {
            if let Some(ref path) = self.file_path {
                // 检查父目录是否存在
                if let Some(parent) = std::path::Path::new(path).parent() {
                    if !parent.exists() {
                        return Err(anyhow::anyhow!("日志文件目录不存在: {}", parent.display()));
                    }
                }
            } else {
                return Err(anyhow::anyhow!("启用文件日志时必须指定日志文件路径"));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[test]
    fn test_default_config_validation() {
        let config = SmartDnsConfig::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_server_config_validation() {
        // 有效配置
        let valid_config = ServerConfig {
            listen: "127.0.0.1".to_string(),
            preferred_ports: vec![53, 5353],
            enable_iptables_redirect: true,
            enable_dns_takeover: false,
        };
        assert!(valid_config.validate().is_ok());

        // 无效配置 - 空监听地址
        let invalid_config = ServerConfig {
            listen: "".to_string(),
            preferred_ports: vec![53],
            enable_iptables_redirect: true,
            enable_dns_takeover: false,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 空端口列表
        let invalid_config = ServerConfig {
            listen: "127.0.0.1".to_string(),
            preferred_ports: vec![],
            enable_iptables_redirect: true,
            enable_dns_takeover: false,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 端口超出范围
        let invalid_config = ServerConfig {
            listen: "127.0.0.1".to_string(),
            preferred_ports: vec![0],
            enable_iptables_redirect: true,
            enable_dns_takeover: false,
        };
        assert!(invalid_config.validate().is_err());
    }

    #[test]
    fn test_custom_rule_validation() {
        // 有效规则
        let valid_rule = CustomRule {
            name: "测试规则".to_string(),
            pattern: "example.com".to_string(),
            rule_type: "domain".to_string(),
            dns_type: "direct".to_string(),
            priority: 100,
        };
        assert!(valid_rule.validate().is_ok());

        // 无效规则 - 空名称
        let invalid_rule = CustomRule {
            name: "".to_string(),
            pattern: "example.com".to_string(),
            rule_type: "domain".to_string(),
            dns_type: "direct".to_string(),
            priority: 100,
        };
        assert!(invalid_rule.validate().is_err());

        // 无效规则 - 无效规则类型
        let invalid_rule = CustomRule {
            name: "测试".to_string(),
            pattern: "example.com".to_string(),
            rule_type: "invalid".to_string(),
            dns_type: "direct".to_string(),
            priority: 100,
        };
        assert!(invalid_rule.validate().is_err());

        // 无效规则 - 无效DNS类型
        let invalid_rule = CustomRule {
            name: "测试".to_string(),
            pattern: "example.com".to_string(),
            rule_type: "domain".to_string(),
            dns_type: "invalid".to_string(),
            priority: 100,
        };
        assert!(invalid_rule.validate().is_err());

        // 无效规则 - 无效正则表达式
        let invalid_rule = CustomRule {
            name: "测试".to_string(),
            pattern: "[invalid".to_string(),
            rule_type: "regex".to_string(),
            dns_type: "direct".to_string(),
            priority: 100,
        };
        assert!(invalid_rule.validate().is_err());
    }

    #[test]
    fn test_upstream_config_validation() {
        // 有效配置
        let valid_config = UpstreamConfig {
            direct_dns: vec!["114.114.114.114:53".to_string()],
            remote_dns: vec!["8.8.8.8:53".to_string()],
            timeout: 5,
            retry_count: 2,
        };
        assert!(valid_config.validate().is_ok());

        // 无效配置 - 空直连DNS
        let invalid_config = UpstreamConfig {
            direct_dns: vec![],
            remote_dns: vec!["8.8.8.8:53".to_string()],
            timeout: 5,
            retry_count: 2,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 无效DNS地址格式
        let invalid_config = UpstreamConfig {
            direct_dns: vec!["invalid_address".to_string()],
            remote_dns: vec!["8.8.8.8:53".to_string()],
            timeout: 5,
            retry_count: 2,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 超时时间过长
        let invalid_config = UpstreamConfig {
            direct_dns: vec!["114.114.114.114:53".to_string()],
            remote_dns: vec!["8.8.8.8:53".to_string()],
            timeout: 100,
            retry_count: 2,
        };
        assert!(invalid_config.validate().is_err());
    }

    #[test]
    fn test_cache_config_validation() {
        // 有效配置
        let valid_config = CacheConfig {
            enabled: true,
            size: 1000,
            ttl: 300,
        };
        assert!(valid_config.validate().is_ok());

        // 无效配置 - 启用缓存但大小为0
        let invalid_config = CacheConfig {
            enabled: true,
            size: 0,
            ttl: 300,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 缓存大小过大
        let invalid_config = CacheConfig {
            enabled: true,
            size: 2_000_000,
            ttl: 300,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - TTL过长
        let invalid_config = CacheConfig {
            enabled: true,
            size: 1000,
            ttl: 100_000,
        };
        assert!(invalid_config.validate().is_err());
    }

    #[test]
    fn test_logging_config_validation() {
        // 有效配置
        let valid_config = LoggingConfig {
            level: "info".to_string(),
            file_enabled: false,
            file_path: None,
        };
        assert!(valid_config.validate().is_ok());

        // 无效配置 - 无效日志级别
        let invalid_config = LoggingConfig {
            level: "invalid".to_string(),
            file_enabled: false,
            file_path: None,
        };
        assert!(invalid_config.validate().is_err());

        // 无效配置 - 启用文件日志但未指定路径
        let invalid_config = LoggingConfig {
            level: "info".to_string(),
            file_enabled: true,
            file_path: None,
        };
        assert!(invalid_config.validate().is_err());
    }

    #[tokio::test]
    async fn test_config_file_operations() {
        let config = SmartDnsConfig::default();

        // 测试保存到文件
        let mut temp_file = NamedTempFile::new().unwrap();
        let temp_path = temp_file.path().to_path_buf();

        assert!(config.save_to_file(&temp_path).await.is_ok());

        // 测试从文件加载
        let loaded_config = SmartDnsConfig::load_from_file(&temp_path).await.unwrap();

        // 验证加载的配置
        assert_eq!(config.server.listen, loaded_config.server.listen);
        assert_eq!(config.server.preferred_ports, loaded_config.server.preferred_ports);
        assert_eq!(config.upstream.direct_dns, loaded_config.upstream.direct_dns);
    }

    #[test]
    fn test_config_merge() {
        let mut base_config = SmartDnsConfig::default();

        let override_config = SmartDnsConfig {
            server: ServerConfig {
                listen: "192.168.1.1".to_string(),
                preferred_ports: vec![8053, 9053],
                enable_iptables_redirect: false,
                enable_dns_takeover: true,
            },
            routing: RoutingConfig {
                enabled: false,
                geosite_db_path: Some("/custom/path".to_string()),
                custom_rules: vec![],
                enable_expected_ip_check: false,
            },
            upstream: UpstreamConfig {
                direct_dns: vec!["1.2.3.4:53".to_string()],
                remote_dns: vec!["5.6.7.8:53".to_string()],
                timeout: 10,
                retry_count: 5,
            },
            cache: CacheConfig {
                enabled: false,
                size: 5000,
                ttl: 600,
            },
            logging: LoggingConfig {
                level: "debug".to_string(),
                file_enabled: true,
                file_path: Some("/var/log/smart-dns.log".to_string()),
            },
        };

        base_config.merge_with(override_config);

        // 验证合并结果
        assert_eq!(base_config.server.listen, "192.168.1.1");
        assert_eq!(base_config.server.preferred_ports, vec![8053, 9053]);
        assert_eq!(base_config.server.enable_iptables_redirect, false);
        assert_eq!(base_config.routing.enabled, false);
        assert_eq!(base_config.upstream.direct_dns, vec!["1.2.3.4:53"]);
        assert_eq!(base_config.cache.enabled, false);
        assert_eq!(base_config.logging.level, "debug");
    }

    #[test]
    fn test_generate_template() {
        let template = SmartDnsConfig::generate_template();
        assert!(!template.is_empty());
        assert!(template.contains("server:"));
        assert!(template.contains("routing:"));
        assert!(template.contains("upstream:"));
        assert!(template.contains("cache:"));
        assert!(template.contains("logging:"));
    }

    #[test]
    fn test_load_from_env() {
        use std::env;

        // 设置环境变量
        env::set_var("SMART_DNS_LISTEN", "10.0.0.1");
        env::set_var("SMART_DNS_PORTS", "8053,9053,10053");
        env::set_var("SMART_DNS_IPTABLES", "false");
        env::set_var("SMART_DNS_LOG_LEVEL", "debug");
        env::set_var("SMART_DNS_FILE_LOG", "true");
        env::set_var("SMART_DNS_LOG_PATH", "/tmp/test.log");

        let mut config = SmartDnsConfig::default();
        config.load_from_env();

        // 验证环境变量加载
        assert_eq!(config.server.listen, "10.0.0.1");
        assert_eq!(config.server.preferred_ports, vec![8053, 9053, 10053]);
        assert_eq!(config.server.enable_iptables_redirect, false);
        assert_eq!(config.logging.level, "debug");
        assert_eq!(config.logging.file_enabled, true);
        assert_eq!(config.logging.file_path, Some("/tmp/test.log".to_string()));

        // 清理环境变量
        env::remove_var("SMART_DNS_LISTEN");
        env::remove_var("SMART_DNS_PORTS");
        env::remove_var("SMART_DNS_IPTABLES");
        env::remove_var("SMART_DNS_LOG_LEVEL");
        env::remove_var("SMART_DNS_FILE_LOG");
        env::remove_var("SMART_DNS_LOG_PATH");
    }
}

// 默认值函数
fn default_enable_dns_takeover() -> bool {
    false
}
