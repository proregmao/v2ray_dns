use std::fmt;
use thiserror::Error;

/// 智能DNS服务器的自定义错误类型
#[derive(Error, Debug)]
pub enum SmartDnsError {
    /// 配置相关错误
    #[error("配置错误: {message}")]
    Config { message: String },
    
    /// 网络相关错误
    #[error("网络错误: {message}")]
    Network { message: String },
    
    /// DNS解析相关错误
    #[error("DNS解析错误: {message}")]
    Dns { message: String },
    
    /// 系统相关错误
    #[error("系统错误: {message}")]
    System { message: String },
    
    /// 权限相关错误
    #[error("权限错误: {message}")]
    Permission { message: String },
    
    /// 端口相关错误
    #[error("端口错误: {message}")]
    Port { message: String },
    
    /// 缓存相关错误
    #[error("缓存错误: {message}")]
    Cache { message: String },
    
    /// 统计相关错误
    #[error("统计错误: {message}")]
    Stats { message: String },
    
    /// 监控相关错误
    #[error("监控错误: {message}")]
    Monitor { message: String },
    
    /// 验证相关错误
    #[error("验证错误: {message}")]
    Validation { message: String },
    
    /// 分类相关错误
    #[error("分类错误: {message}")]
    Classification { message: String },
    
    /// 上游DNS相关错误
    #[error("上游DNS错误: {message}")]
    Upstream { message: String },
    
    /// IO相关错误
    #[error("IO错误: {source}")]
    Io {
        #[from]
        source: std::io::Error,
    },
    
    /// 序列化相关错误
    #[error("序列化错误: {source}")]
    Serialization {
        #[from]
        source: serde_yaml::Error,
    },
    
    /// JSON序列化错误
    #[error("JSON序列化错误: {source}")]
    JsonSerialization {
        #[from]
        source: serde_json::Error,
    },
    
    /// 正则表达式错误
    #[error("正则表达式错误: {source}")]
    Regex {
        #[from]
        source: regex::Error,
    },
    
    /// 时间相关错误
    #[error("时间错误: {source}")]
    Time {
        #[from]
        source: std::time::SystemTimeError,
    },
    
    /// 其他未分类错误
    #[error("未知错误: {message}")]
    Other { message: String },
}

impl SmartDnsError {
    /// 创建配置错误
    pub fn config<S: Into<String>>(message: S) -> Self {
        Self::Config {
            message: message.into(),
        }
    }
    
    /// 创建网络错误
    pub fn network<S: Into<String>>(message: S) -> Self {
        Self::Network {
            message: message.into(),
        }
    }
    
    /// 创建DNS错误
    pub fn dns<S: Into<String>>(message: S) -> Self {
        Self::Dns {
            message: message.into(),
        }
    }
    
    /// 创建系统错误
    pub fn system<S: Into<String>>(message: S) -> Self {
        Self::System {
            message: message.into(),
        }
    }
    
    /// 创建权限错误
    pub fn permission<S: Into<String>>(message: S) -> Self {
        Self::Permission {
            message: message.into(),
        }
    }
    
    /// 创建端口错误
    pub fn port<S: Into<String>>(message: S) -> Self {
        Self::Port {
            message: message.into(),
        }
    }
    
    /// 创建缓存错误
    pub fn cache<S: Into<String>>(message: S) -> Self {
        Self::Cache {
            message: message.into(),
        }
    }
    
    /// 创建统计错误
    pub fn stats<S: Into<String>>(message: S) -> Self {
        Self::Stats {
            message: message.into(),
        }
    }
    
    /// 创建监控错误
    pub fn monitor<S: Into<String>>(message: S) -> Self {
        Self::Monitor {
            message: message.into(),
        }
    }
    
    /// 创建验证错误
    pub fn validation<S: Into<String>>(message: S) -> Self {
        Self::Validation {
            message: message.into(),
        }
    }
    
    /// 创建分类错误
    pub fn classification<S: Into<String>>(message: S) -> Self {
        Self::Classification {
            message: message.into(),
        }
    }
    
    /// 创建上游DNS错误
    pub fn upstream<S: Into<String>>(message: S) -> Self {
        Self::Upstream {
            message: message.into(),
        }
    }
    
    /// 创建其他错误
    pub fn other<S: Into<String>>(message: S) -> Self {
        Self::Other {
            message: message.into(),
        }
    }
    
    /// 获取错误类型字符串
    pub fn error_type(&self) -> &'static str {
        match self {
            Self::Config { .. } => "CONFIG",
            Self::Network { .. } => "NETWORK",
            Self::Dns { .. } => "DNS",
            Self::System { .. } => "SYSTEM",
            Self::Permission { .. } => "PERMISSION",
            Self::Port { .. } => "PORT",
            Self::Cache { .. } => "CACHE",
            Self::Stats { .. } => "STATS",
            Self::Monitor { .. } => "MONITOR",
            Self::Validation { .. } => "VALIDATION",
            Self::Classification { .. } => "CLASSIFICATION",
            Self::Upstream { .. } => "UPSTREAM",
            Self::Io { .. } => "IO",
            Self::Serialization { .. } => "SERIALIZATION",
            Self::JsonSerialization { .. } => "JSON_SERIALIZATION",
            Self::Regex { .. } => "REGEX",
            Self::Time { .. } => "TIME",
            Self::Other { .. } => "OTHER",
        }
    }
    
    /// 判断是否为可恢复错误
    pub fn is_recoverable(&self) -> bool {
        match self {
            Self::Network { .. } => true,
            Self::Dns { .. } => true,
            Self::Cache { .. } => true,
            Self::Stats { .. } => true,
            Self::Monitor { .. } => true,
            Self::Upstream { .. } => true,
            _ => false,
        }
    }
    
    /// 判断是否需要重试
    pub fn should_retry(&self) -> bool {
        match self {
            Self::Network { .. } => true,
            Self::Dns { .. } => true,
            Self::Upstream { .. } => true,
            _ => false,
        }
    }
    
    /// 获取建议的重试延迟（毫秒）
    pub fn retry_delay_ms(&self) -> u64 {
        match self {
            Self::Network { .. } => 1000,
            Self::Dns { .. } => 500,
            Self::Upstream { .. } => 2000,
            _ => 0,
        }
    }
}

/// 结果类型别名
pub type Result<T> = std::result::Result<T, SmartDnsError>;

/// 错误上下文扩展trait
pub trait ErrorContext<T> {
    /// 添加配置错误上下文
    fn with_config_context<S: Into<String>>(self, message: S) -> Result<T>;
    
    /// 添加网络错误上下文
    fn with_network_context<S: Into<String>>(self, message: S) -> Result<T>;
    
    /// 添加DNS错误上下文
    fn with_dns_context<S: Into<String>>(self, message: S) -> Result<T>;
    
    /// 添加系统错误上下文
    fn with_system_context<S: Into<String>>(self, message: S) -> Result<T>;
}

impl<T, E> ErrorContext<T> for std::result::Result<T, E>
where
    E: std::error::Error + Send + Sync + 'static,
{
    fn with_config_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|_| SmartDnsError::config(message))
    }
    
    fn with_network_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|_| SmartDnsError::network(message))
    }
    
    fn with_dns_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|_| SmartDnsError::dns(message))
    }
    
    fn with_system_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|_| SmartDnsError::system(message))
    }
}

/// 错误恢复策略
#[derive(Debug, Clone)]
pub struct RecoveryStrategy {
    /// 最大重试次数
    pub max_retries: u32,
    /// 基础延迟（毫秒）
    pub base_delay_ms: u64,
    /// 是否使用指数退避
    pub exponential_backoff: bool,
    /// 最大延迟（毫秒）
    pub max_delay_ms: u64,
}

impl Default for RecoveryStrategy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_delay_ms: 1000,
            exponential_backoff: true,
            max_delay_ms: 30000,
        }
    }
}

impl RecoveryStrategy {
    /// 计算重试延迟
    pub fn calculate_delay(&self, attempt: u32) -> u64 {
        if self.exponential_backoff {
            let delay = self.base_delay_ms * (2_u64.pow(attempt));
            delay.min(self.max_delay_ms)
        } else {
            self.base_delay_ms
        }
    }
}
