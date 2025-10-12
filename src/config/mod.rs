//! 配置管理模块
//! 
//! 提供统一的配置管理和验证功能

use std::path::Path;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};
use tracing::{info, warn, error};

/// 主配置结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartDnsConfig {
    /// 服务器配置
    pub server: ServerConfig,
    /// 路由配置
    pub routing: RoutingConfig,
    /// 上游DNS配置
    pub upstream: UpstreamConfig,
    /// 缓存配置
    pub cache: CacheConfig,
    /// 日志配置
    pub logging: LoggingConfig,
    /// 监控配置
    pub monitoring: Option<MonitoringConfig>,
}

/// 服务器配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// 监听地址
    pub listen: String,
    /// 首选端口列表
    pub preferred_ports: Vec<u16>,
    /// 是否启用iptables重定向
    pub enable_iptables_redirect: bool,
    /// 是否自动接管系统DNS设置
    pub enable_dns_takeover: bool,
    /// 工作线程数
    pub worker_threads: Option<usize>,
    /// 请求超时时间
    #[serde(deserialize_with = "duration_serde::deserialize", serialize_with = "duration_serde::serialize", default = "default_request_timeout")]
    pub request_timeout: Duration,
    /// 最大并发查询数
    pub max_concurrent_queries: Option<usize>,
}

/// 路由配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    /// 是否启用智能分流
    pub smart_routing_enabled: bool,
    /// 是否启用期望IP验证
    pub expected_ip_check: bool,
    /// 自定义分流规则
    pub custom_rules: Vec<CustomRule>,
    /// GeoSite数据库路径
    pub geosite_db_path: Option<String>,
}

/// 自定义规则
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRule {
    /// 匹配模式
    pub pattern: String,
    /// 规则类型
    pub rule_type: String,
    /// DNS类型
    pub dns_type: String,
    /// 优先级
    pub priority: u32,
}

/// 上游DNS配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamConfig {
    /// 直连DNS服务器
    pub direct_dns: Vec<String>,
    /// 远程DNS服务器
    pub remote_dns: Vec<String>,
    /// 查询超时时间
    #[serde(deserialize_with = "duration_serde::deserialize", serialize_with = "duration_serde::serialize", default = "default_upstream_timeout")]
    pub timeout: Duration,
    /// 重试次数
    pub retry_count: usize,
    /// 健康检查间隔
    #[serde(deserialize_with = "duration_serde::deserialize", serialize_with = "duration_serde::serialize", default = "default_health_check_interval")]
    pub health_check_interval: Duration,
    /// 连接池大小
    pub pool_size: Option<usize>,
}

/// 缓存配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// 是否启用缓存
    pub enabled: bool,
    /// 缓存大小
    pub size: usize,
    /// 缓存TTL
    #[serde(deserialize_with = "duration_serde::deserialize", serialize_with = "duration_serde::serialize", default = "default_cache_ttl")]
    pub ttl: Duration,
    /// 是否启用预加载
    pub preload_enabled: Option<bool>,
    /// 预加载域名列表
    pub preload_domains: Option<Vec<String>>,
}

/// 日志配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// 日志级别
    pub level: String,
    /// 是否启用文件日志
    pub file_enabled: bool,
    /// 日志文件路径
    pub file_path: Option<String>,
    /// 是否使用JSON格式
    pub json_format: bool,
    /// 是否显示目标
    pub show_target: bool,
    /// 是否显示线程
    pub show_thread: bool,
    /// 是否显示位置
    pub show_location: bool,
    /// 是否启用颜色
    pub enable_color: bool,
}

/// 监控配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringConfig {
    /// 是否启用监控
    pub enabled: bool,
    /// 监控端口
    pub port: u16,
    /// 统计报告间隔
    #[serde(deserialize_with = "duration_serde::deserialize", serialize_with = "duration_serde::serialize", default = "default_report_interval")]
    pub report_interval: Duration,
    /// 是否启用Prometheus指标
    pub prometheus_enabled: bool,
}

impl SmartDnsConfig {
    /// 从文件加载配置
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        info!("📖 加载配置文件: {}", path.display());

        let content = std::fs::read_to_string(path)
            .context(format!("读取配置文件失败: {}", path.display()))?;

        let config: SmartDnsConfig = serde_yaml::from_str(&content)
            .map_err(|e| {
                error!("❌ YAML解析详细错误: {}", e);
                error!("📄 配置文件内容:\n{}", content);
                anyhow::anyhow!("解析YAML配置失败: {}", e)
            })?;

        config.validate()?;
        info!("✅ 配置文件加载成功");
        Ok(config)
    }

    /// 保存配置到文件
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let path = path.as_ref();
        info!("💾 保存配置文件: {}", path.display());

        let content = serde_yaml::to_string(self)
            .context("序列化配置失败")?;

        std::fs::write(path, content)
            .context(format!("写入配置文件失败: {}", path.display()))?;

        info!("✅ 配置文件保存成功");
        Ok(())
    }

    /// 验证配置
    pub fn validate(&self) -> Result<()> {
        info!("🔍 验证配置...");

        // 验证端口范围
        for &port in &self.server.preferred_ports {
            if port == 0 || port > 65535 {
                return Err(anyhow::anyhow!("无效的端口号: {}", port));
            }
        }

        // 验证上游DNS服务器地址
        for dns in &self.upstream.direct_dns {
            if !Self::is_valid_dns_address(dns) {
                return Err(anyhow::anyhow!("无效的直连DNS地址: {}", dns));
            }
        }

        for dns in &self.upstream.remote_dns {
            if !Self::is_valid_dns_address(dns) {
                return Err(anyhow::anyhow!("无效的远程DNS地址: {}", dns));
            }
        }

        // 验证缓存大小
        if self.cache.size == 0 {
            warn!("⚠️ 缓存大小为0，缓存功能将被禁用");
        }

        // 验证超时时间
        if self.server.request_timeout.as_secs() == 0 {
            return Err(anyhow::anyhow!("请求超时时间不能为0"));
        }

        if self.upstream.timeout.as_secs() == 0 {
            return Err(anyhow::anyhow!("上游DNS超时时间不能为0"));
        }

        info!("✅ 配置验证通过");
        Ok(())
    }

    /// 获取默认配置
    pub fn default() -> Self {
        Self {
            server: ServerConfig {
                // 默认使用127.0.0.1确保本地访问正常，如需外部访问可配置为0.0.0.0
                listen: "127.0.0.1".to_string(),
                preferred_ports: vec![53, 5353, 8053, 9053, 1053, 2053, 10053],
                enable_iptables_redirect: true,
                enable_dns_takeover: false,
                worker_threads: None,
                request_timeout: Duration::from_secs(10),
                max_concurrent_queries: Some(1000),
            },
            routing: RoutingConfig {
                smart_routing_enabled: true,
                expected_ip_check: true,
                custom_rules: vec![],
                geosite_db_path: None,
            },
            upstream: UpstreamConfig {
                direct_dns: vec![
                    "223.5.5.5:53".to_string(),
                    "223.6.6.6:53".to_string(),
                    "119.29.29.29:53".to_string(),
                ],
                remote_dns: vec![
                    "1.1.1.1:53".to_string(),
                    "8.8.8.8:53".to_string(),
                    "208.67.222.222:53".to_string(),
                ],
                timeout: Duration::from_secs(5),
                retry_count: 2,
                health_check_interval: Duration::from_secs(30),
                pool_size: Some(10),
            },
            cache: CacheConfig {
                enabled: true,
                size: 10000,
                ttl: Duration::from_secs(300),
                preload_enabled: Some(false),
                preload_domains: None,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                file_enabled: false,
                file_path: None,
                json_format: false,
                show_target: true,
                show_thread: false,
                show_location: false,
                enable_color: true,
            },
            monitoring: Some(MonitoringConfig {
                enabled: false,
                port: 8080,
                report_interval: Duration::from_secs(60),
                prometheus_enabled: false,
            }),
        }
    }

    /// 合并配置（用于配置覆盖）
    pub fn merge_with(&mut self, other: &SmartDnsConfig) {
        // 这里可以实现配置合并逻辑
        // 例如：命令行参数覆盖配置文件参数
        info!("🔄 合并配置");
    }

    /// 验证DNS地址是否有效（支持普通DNS、DoH、DoT）
    fn is_valid_dns_address(dns: &str) -> bool {
        // 检查DoH URL
        if dns.starts_with("https://") {
            return dns.parse::<url::Url>().is_ok();
        }

        // 检查DoT URL
        if dns.starts_with("tls://") {
            // 移除tls://前缀并验证主机:端口格式
            let addr = dns.strip_prefix("tls://").unwrap_or(dns);
            return addr.parse::<std::net::SocketAddr>().is_ok();
        }

        // 检查普通DNS地址
        dns.parse::<std::net::SocketAddr>().is_ok()
    }
}

/// Duration序列化辅助模块
mod duration_serde {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use std::time::Duration;

    pub fn serialize<S>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // 序列化为简单的秒数字符串格式
        let secs = duration.as_secs();
        serializer.serialize_str(&format!("{}s", secs))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Duration, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        parse_duration(&s).map_err(D::Error::custom)
    }

    /// 解析Duration字符串
    /// 支持格式: "10s", "5m", "1h", "30ms", "500us", "1000ns"
    fn parse_duration(s: &str) -> Result<Duration, String> {
        if s.is_empty() {
            return Err("Duration string is empty".to_string());
        }

        let s = s.trim();

        // 尝试解析数字和单位
        let (num_str, unit) = if s.ends_with("ns") {
            (&s[..s.len()-2], "ns")
        } else if s.ends_with("us") || s.ends_with("μs") {
            (&s[..s.len()-2], "us")
        } else if s.ends_with("ms") {
            (&s[..s.len()-2], "ms")
        } else if s.ends_with('s') {
            (&s[..s.len()-1], "s")
        } else if s.ends_with('m') {
            (&s[..s.len()-1], "m")
        } else if s.ends_with('h') {
            (&s[..s.len()-1], "h")
        } else {
            // 默认为秒
            (s, "s")
        };

        let num: f64 = num_str.parse()
            .map_err(|_| format!("Invalid number in duration: {}", num_str))?;

        if num < 0.0 {
            return Err("Duration cannot be negative".to_string());
        }

        let duration = match unit {
            "ns" => Duration::from_nanos(num as u64),
            "us" => Duration::from_micros((num * 1000.0) as u64),
            "ms" => Duration::from_millis((num * 1000.0) as u64),
            "s" => Duration::from_secs_f64(num),
            "m" => Duration::from_secs_f64(num * 60.0),
            "h" => Duration::from_secs_f64(num * 3600.0),
            _ => return Err(format!("Unknown duration unit: {}", unit)),
        };

        Ok(duration)
    }
}

/// 默认健康检查间隔
fn default_health_check_interval() -> Duration {
    Duration::from_secs(30)
}

/// 默认请求超时时间
fn default_request_timeout() -> Duration {
    Duration::from_secs(10)
}

/// 默认上游DNS超时时间
fn default_upstream_timeout() -> Duration {
    Duration::from_secs(5)
}

/// 默认缓存TTL
fn default_cache_ttl() -> Duration {
    Duration::from_secs(300)
}

/// 默认报告间隔
fn default_report_interval() -> Duration {
    Duration::from_secs(60)
}
