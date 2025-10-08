//! Smart DNS Server Library
//! 
//! Linux智能DNS分流服务器库，基于v2rayN算法实现智能域名分流
//! 
//! ## 功能特性
//! 
//! - **智能分流**: 基于v2rayN算法的域名分类和智能分流
//! - **自动端口管理**: 优先使用53端口，被占用时自动选择备用端口
//! - **iptables集成**: 自动设置端口重定向规则
//! - **系统DNS接管**: 启动时自动接管系统DNS，退出时自动恢复
//! - **高性能缓存**: LRU缓存机制提升响应速度
//! - **期望IP验证**: 验证DNS响应IP是否符合预期
//! - **优雅退出**: 信号处理确保资源正确清理
//! 
//! ## 模块结构
//! 
//! - [`config`] - 配置管理系统
//! - [`system`] - 系统管理模块（端口、iptables、DNS管理）
//! - [`dns`] - DNS服务器核心
//! - [`classifier`] - 域名分类器
//! - [`upstream`] - 上游DNS管理器
//! - [`validator`] - 期望IP验证器
//! - [`cache`] - 高性能缓存系统
//! - [`stats`] - 统计和监控功能
//! - [`utils`] - 工具函数

use std::time::Duration;

// 重新导出主要类型和函数
pub use config::SmartDnsConfig;
pub use dns::server::SmartDnsServer;
pub use dns::handler::DnsRequestHandler;

/// 配置管理模块
pub mod config {
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;
    use std::time::Duration;

    /// 智能DNS服务器配置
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
        pub request_timeout: Duration,
    }

    /// 路由配置
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RoutingConfig {
        /// 是否启用智能分流
        pub smart_routing_enabled: bool,
        /// 自定义规则
        pub custom_rules: Vec<CustomRule>,
        /// 是否启用期望IP检查
        pub expected_ip_check: bool,
    }

    /// 自定义规则
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CustomRule {
        /// 规则模式
        pub pattern: String,
        /// 规则类型
        pub rule_type: String,
        /// DNS类型
        pub dns_type: String,
        /// 优先级
        pub priority: i32,
    }

    /// DNS服务器信息
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct DnsServerInfo {
        /// 服务器地址
        pub server: String,
        /// 服务器名称
        pub name: String,
        /// 协议类型
        pub protocol: String,
        /// 优先级
        pub priority: u32,
    }

    /// 上游DNS配置
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct UpstreamConfig {
        /// 直连DNS服务器（保持原有格式）
        pub direct_dns: Vec<String>,
        /// 远程DNS服务器（保持原有格式）
        pub remote_dns: Vec<String>,
        /// 查询超时时间
        pub timeout: Duration,
        /// 重试次数
        pub retry_count: u32,
    }

    /// 缓存配置
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CacheConfig {
        /// 是否启用缓存
        pub enabled: bool,
        /// 缓存大小
        pub size: usize,
        /// 缓存TTL
        pub ttl: Duration,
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

    impl Default for SmartDnsConfig {
        fn default() -> Self {
            Self {
                server: ServerConfig {
                    listen: "0.0.0.0".to_string(),
                    preferred_ports: vec![53, 5353, 8053, 9053, 1053, 2053, 10053],
                    enable_iptables_redirect: true,
                    enable_dns_takeover: false,
                    worker_threads: None,
                    request_timeout: Duration::from_secs(5),
                },
                routing: RoutingConfig {
                    smart_routing_enabled: true,
                    custom_rules: Vec::new(),
                    expected_ip_check: true,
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
                    timeout: Duration::from_secs(5),
                    retry_count: 2,
                },
                cache: CacheConfig {
                    enabled: true,
                    size: 10000,
                    ttl: Duration::from_secs(300),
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
            }
        }
    }

    impl SmartDnsConfig {
        /// 从YAML文件加载配置
        pub fn from_file(path: &str) -> anyhow::Result<Self> {
            let content = std::fs::read_to_string(path)?;
            let config: Self = serde_yaml::from_str(&content)?;
            Ok(config)
        }

        /// 保存配置到YAML文件
        pub fn save_to_file(&self, path: &str) -> anyhow::Result<()> {
            let content = serde_yaml::to_string(self)?;
            std::fs::write(path, content)?;
            Ok(())
        }
    }
}

/// 系统管理模块
pub mod system {
    pub mod port_manager;
    pub mod iptables;
    pub mod dns_manager;
    pub mod signal_handler;

    // 重新导出主要类型
    pub use port_manager::PortManager;
    pub use iptables::IptablesManager;
    pub use dns_manager::LinuxDnsManager;
    pub use signal_handler::SignalHandler;
}

/// DNS服务器核心模块
pub mod dns {
    pub mod server;
    pub mod handler;
    pub mod simple_server;
    pub mod optimized_server;

    // 重新导出主要类型
    pub use server::SmartDnsServer;
    pub use simple_server::SimpleDnsServer;
    pub use handler::DnsRequestHandler;
    pub use optimized_server::OptimizedDnsServer;
}

/// 域名分类器模块
pub mod classifier {
    pub mod domain_classifier;
    pub mod geosite;
    pub mod rules;

    // 重新导出主要类型
    pub use domain_classifier::{DomainClassifier, DomainCategory};
    pub use geosite::GeoSiteDatabase;
}

/// 上游DNS管理器模块
pub mod upstream {
    pub mod manager;
    pub mod pool;

    // 重新导出主要类型
    pub use manager::UpstreamDnsManager;
    pub use pool::UpstreamPool;
}

/// 期望IP验证器模块
pub mod validator {
    pub mod expected_ip;

    // 重新导出主要类型
    pub use expected_ip::ExpectedIpValidator;
}

/// 缓存系统模块
pub mod cache {
    pub mod lru_cache;
    pub mod ttl;
    pub mod safe_cache;

    // 重新导出主要类型
    pub use lru_cache::LruCache;
    pub use ttl::TtlCache;
    pub use safe_cache::SafeDnsCache;

    /// DNS缓存类型别名
    pub type DnsCache = LruCache<String, trust_dns_proto::op::Message>;

    /// 域名分类缓存类型别名
    pub type DomainClassificationCache = TtlCache<String, crate::classifier::DomainCategory>;
}

/// 统计和监控模块
pub mod stats {
    pub mod metrics;
    pub mod monitor;

    // 重新导出主要类型
    pub use metrics::StatsManager;
    pub use monitor::{SystemMonitor, MonitorConfig};
}

/// 工具函数模块
pub mod utils {
    pub mod logging;
    pub mod network;

    // 重新导出主要函数
    pub use logging::init_logging;
    pub use network::*;
}

/// 错误类型定义
pub mod error {
    use thiserror::Error;

    /// 智能DNS服务器错误类型
    #[derive(Error, Debug)]
    pub enum SmartDnsError {
        #[error("配置错误: {0}")]
        Config(String),
        
        #[error("网络错误: {0}")]
        Network(String),
        
        #[error("DNS错误: {0}")]
        Dns(String),
        
        #[error("系统错误: {0}")]
        System(String),
        
        #[error("IO错误: {0}")]
        Io(#[from] std::io::Error),
        
        #[error("序列化错误: {0}")]
        Serialization(#[from] serde_yaml::Error),
    }

    /// 结果类型别名
    pub type Result<T> = std::result::Result<T, SmartDnsError>;
}

// 重新导出错误类型
pub use error::{SmartDnsError, Result};


