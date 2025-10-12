//! 统一的命令行接口模块
//! 
//! 合并所有main文件中重复的命令行参数解析逻辑

use clap::{Arg, Command, ArgMatches};
use anyhow::{Result, Context};

/// 服务器类型
#[derive(Debug, Clone, PartialEq)]
pub enum ServerType {
    /// 智能DNS服务器（默认）
    Smart,
    /// 简单DNS服务器
    Simple,
    /// 优化DNS服务器
    Optimized,
    /// 可靠DNS服务器
    Reliable,
}

impl std::str::FromStr for ServerType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "smart" => Ok(ServerType::Smart),
            "simple" => Ok(ServerType::Simple),
            "optimized" => Ok(ServerType::Optimized),
            "reliable" => Ok(ServerType::Reliable),
            _ => Err(format!("未知的服务器类型: {}", s)),
        }
    }
}

impl std::fmt::Display for ServerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServerType::Smart => write!(f, "smart"),
            ServerType::Simple => write!(f, "simple"),
            ServerType::Optimized => write!(f, "optimized"),
            ServerType::Reliable => write!(f, "reliable"),
        }
    }
}

/// 命令行参数
#[derive(Debug, Clone)]
pub struct CliArgs {
    /// 配置文件路径
    pub config_path: String,
    /// 日志级别
    pub log_level: String,
    /// 服务器类型
    pub server_type: ServerType,
    /// 监听端口（可选）
    pub port: Option<u16>,
    /// 绑定地址（可选）
    pub bind_address: Option<String>,
    /// 是否启用调试模式
    pub debug: bool,
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            config_path: "config/smart-dns.yaml".to_string(),
            log_level: "info".to_string(),
            server_type: ServerType::Smart,
            port: None,
            bind_address: None,
            debug: false,
        }
    }
}

/// 解析命令行参数
pub fn parse_args() -> Result<CliArgs> {
    let matches = create_command().get_matches();
    parse_matches(&matches)
}

/// 创建命令行解析器
fn create_command() -> Command {
    Command::new("smart-dns-server")
        .version("1.0.0")
        .author("Smart DNS Server Team")
        .about("基于v2rayN算法的智能DNS分流服务器")
        .arg(
            Arg::new("config")
                .short('c')
                .long("config")
                .value_name("FILE")
                .help("指定配置文件路径")
                .default_value("config/smart-dns.yaml")
        )
        .arg(
            Arg::new("log-level")
                .short('l')
                .long("log-level")
                .value_name("LEVEL")
                .help("设置日志级别")
                .value_parser(["trace", "debug", "info", "warn", "error"])
                .default_value("info")
        )
        .arg(
            Arg::new("server-type")
                .short('t')
                .long("type")
                .value_name("TYPE")
                .help("服务器类型")
                .value_parser(["smart", "simple", "optimized", "reliable"])
                .default_value("smart")
        )
        .arg(
            Arg::new("port")
                .short('p')
                .long("port")
                .value_name("PORT")
                .help("监听端口")
                .value_parser(clap::value_parser!(u16))
        )
        .arg(
            Arg::new("bind")
                .short('b')
                .long("bind")
                .value_name("ADDRESS")
                .help("绑定地址（可选，默认使用配置文件中的设置）")
        )
        .arg(
            Arg::new("debug")
                .short('d')
                .long("debug")
                .help("启用调试模式")
                .action(clap::ArgAction::SetTrue)
        )
}

/// 解析命令行匹配结果
fn parse_matches(matches: &ArgMatches) -> Result<CliArgs> {
    let config_path = matches.get_one::<String>("config")
        .unwrap()
        .clone();

    let log_level = matches.get_one::<String>("log-level")
        .unwrap()
        .clone();

    let server_type = matches.get_one::<String>("server-type")
        .unwrap()
        .parse::<ServerType>()
        .map_err(|e| anyhow::anyhow!("解析服务器类型失败: {}", e))?;

    let port = matches.get_one::<u16>("port").copied();

    let bind_address = matches.get_one::<String>("bind").cloned();

    let debug = matches.get_flag("debug");

    Ok(CliArgs {
        config_path,
        log_level,
        server_type,
        port,
        bind_address,
        debug,
    })
}

/// 显示启动信息
pub fn show_startup_info(args: &CliArgs) {
    use tracing::info;
    
    info!("🚀 智能DNS服务器启动中...");
    info!("📋 配置文件: {}", args.config_path);
    info!("🔧 日志级别: {}", args.log_level);
    info!("🎯 服务器类型: {}", args.server_type);
    
    if let Some(port) = args.port {
        info!("🔌 指定端口: {}", port);
    }
    
    if let Some(bind_addr) = &args.bind_address {
        info!("🌐 绑定地址: {}", bind_addr);
    }
    
    if args.debug {
        info!("🐛 调试模式: 已启用");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_type_parsing() {
        assert_eq!("smart".parse::<ServerType>().unwrap(), ServerType::Smart);
        assert_eq!("simple".parse::<ServerType>().unwrap(), ServerType::Simple);
        assert_eq!("optimized".parse::<ServerType>().unwrap(), ServerType::Optimized);
        assert_eq!("reliable".parse::<ServerType>().unwrap(), ServerType::Reliable);
        
        assert!("invalid".parse::<ServerType>().is_err());
    }

    #[test]
    fn test_server_type_display() {
        assert_eq!(ServerType::Smart.to_string(), "smart");
        assert_eq!(ServerType::Simple.to_string(), "simple");
        assert_eq!(ServerType::Optimized.to_string(), "optimized");
        assert_eq!(ServerType::Reliable.to_string(), "reliable");
    }
}
