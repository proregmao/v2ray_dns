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
pub mod config;

/// 命令行接口模块
pub mod cli;

/// 服务器启动器模块
pub mod launcher;

/// 系统管理模块
pub mod system {
    pub mod port_manager;
    pub mod iptables;
    pub mod dns_manager;
    pub mod signal_handler;
    pub mod problem_solver;

    // 重新导出主要类型
    pub use port_manager::PortManager;
    pub use iptables::IptablesManager;
    pub use dns_manager::LinuxDnsManager;
    pub use signal_handler::SignalHandler;
    pub use problem_solver::{SystemProblemSolver, SystemInfo};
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
    pub use optimized_server::{OptimizedDnsServer, OptimizedServerConfig};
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
    pub mod encrypted_dns;

    // 重新导出主要类型
    pub use manager::UpstreamDnsManager;
    pub use pool::UpstreamPool;
    pub use encrypted_dns::{EncryptedDnsClient, EncryptedDnsType, EncryptedDnsFactory, EncryptedDnsConfig};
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

// 测试模块
pub mod test_duration;
pub mod test_simple_duration;
pub mod test_full_config;
pub mod test_network_improvements;


