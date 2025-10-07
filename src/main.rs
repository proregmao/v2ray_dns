use anyhow::{Result, Context};
use std::sync::Arc;
use std::path::Path;
use tokio::sync::RwLock;
use tokio::signal;
use tracing::{info, warn, error};

mod system;
mod dns;
mod classifier;
mod config;
mod cache;
mod stats;
mod utils;
mod upstream;
mod validator;
mod error;
mod logging;

use config::SmartDnsConfig;
use system::{PortManager, IptablesManager, LinuxDnsManager, SignalHandler};
use dns::{DnsRequestHandler, SmartDnsServer};
use classifier::DomainClassifier;
use upstream::UpstreamDnsManager;
use validator::ExpectedIpValidator;
use cache::{DnsCache, DomainClassificationCache};
use stats::{StatsManager, SystemMonitor, MonitorConfig};
use error::SmartDnsError;
use logging::{LoggingConfig, LogUtils};

/// 智能DNS服务器应用程序
pub struct SmartDnsApp {
    /// 配置
    config: SmartDnsConfig,
    /// 端口管理器
    port_manager: PortManager,
    /// iptables管理器
    iptables_manager: Option<IptablesManager>,
    /// DNS管理器
    dns_manager: Option<LinuxDnsManager>,
    /// 信号处理器
    signal_handler: SignalHandler,
    /// DNS服务器
    dns_server: Option<SmartDnsServer>,
    /// 统计管理器
    stats_manager: Arc<RwLock<StatsManager>>,
    /// 系统监控器
    system_monitor: Option<SystemMonitor>,
    /// 实际使用的端口
    actual_port: Option<u16>,
}

impl SmartDnsApp {
    /// 创建新的应用程序实例
    pub async fn new() -> Result<Self> {
        info!("🔧 初始化智能DNS服务器应用程序...");

        // 加载配置
        let config = Self::load_config().await?;

        // 初始化组件
        let port_manager = PortManager::with_ports(config.server.preferred_ports.clone());
        let signal_handler = SignalHandler::new();
        let stats_manager = Arc::new(RwLock::new(StatsManager::new()));

        Ok(Self {
            config,
            port_manager,
            iptables_manager: None,
            dns_manager: None,
            signal_handler,
            dns_server: None,
            stats_manager,
            system_monitor: None,
            actual_port: None,
        })
    }

    /// 加载配置文件
    async fn load_config() -> Result<SmartDnsConfig> {
        info!("📋 加载配置文件...");

        // 尝试从多个位置加载配置文件
        let config_paths = vec![
            "config/smart-dns.yaml",
            "/etc/smart-dns/config.yaml",
            "smart-dns.yaml",
        ];

        let mut config = SmartDnsConfig::default();

        for path in &config_paths {
            if Path::new(path).exists() {
                info!("📄 找到配置文件: {}", path);
                match SmartDnsConfig::load_from_file(path).await {
                    Ok(loaded_config) => {
                        config = loaded_config;
                        break;
                    }
                    Err(e) => {
                        warn!("⚠️ 加载配置文件失败 {}: {}", path, e);
                        continue;
                    }
                }
            }
        }

        // 从环境变量覆盖配置
        config.load_from_env();

        // 验证配置
        config.validate()
            .context("配置验证失败")?;

        info!("✅ 配置加载完成");
        info!("   监听地址: {}", config.server.listen);
        info!("   首选端口: {:?}", config.server.preferred_ports);
        info!("   iptables重定向: {}", config.server.enable_iptables_redirect);
        info!("   智能分流: {}", config.routing.enabled);

        Ok(config)
    }

    /// 启动应用程序
    pub async fn start(&mut self) -> Result<()> {
        info!("🚀 启动智能DNS服务器...");

        // 1. 初始化端口管理器
        self.init_port_manager().await?;

        // 2. 初始化iptables管理器（如果启用）
        if self.config.server.enable_iptables_redirect {
            self.init_iptables_manager().await?;
        }

        // 3. 初始化DNS管理器（如果需要接管系统DNS）
        if self.config.server.enable_dns_takeover {
            self.init_dns_manager().await?;
        } else {
            info!("🌐 DNS接管功能已禁用，跳过DNS管理器初始化");
        }

        // 4. 初始化DNS服务器核心组件
        self.init_dns_server().await?;

        // 5. 初始化系统监控器
        self.init_system_monitor().await?;

        // 6. 设置信号处理器
        self.setup_signal_handler().await?;

        // 7. 启动DNS服务器
        self.start_dns_server().await?;

        info!("✅ 智能DNS服务器启动完成");
        Ok(())
    }

    /// 初始化端口管理器
    async fn init_port_manager(&mut self) -> Result<()> {
        LogUtils::log_component_init("端口管理器", false);

        let port = match self.port_manager.find_available_port().await {
            Ok(port) => port,
            Err(e) => {
                error!("端口管理器初始化失败: {}", e);
                return Err(e);
            }
        };

        self.actual_port = Some(port);
        LogUtils::log_port_info(port, self.config.server.preferred_ports.contains(&port));
        LogUtils::log_component_init("端口管理器", true);

        Ok(())
    }

    /// 初始化iptables管理器
    async fn init_iptables_manager(&mut self) -> Result<()> {
        info!("🔥 初始化iptables管理器...");

        let actual_port = self.actual_port.unwrap();
        let mut iptables_manager = IptablesManager::new();

        // 设置端口重定向规则（53 -> actual_port）
        if actual_port != 53 {
            iptables_manager.setup_redirect(actual_port).await
                .context("设置iptables重定向规则失败")?;
            info!("✅ iptables重定向规则已设置: 53 -> {}", actual_port);
        } else {
            info!("ℹ️ 使用端口53，无需iptables重定向");
        }

        self.iptables_manager = Some(iptables_manager);
        Ok(())
    }

    /// 初始化DNS管理器
    async fn init_dns_manager(&mut self) -> Result<()> {
        info!("🌐 初始化DNS管理器...");

        let mut dns_manager = LinuxDnsManager::new()
            .context("创建DNS管理器失败")?;

        // 接管系统DNS
        let actual_port = self.actual_port.unwrap();
        let dns_server = if actual_port == 53 {
            "127.0.0.1:53".to_string()
        } else {
            "127.0.0.1:53".to_string() // 用户看到的是53端口，iptables会重定向
        };

        dns_manager.takeover_dns().await
            .context("接管系统DNS失败")?;

        info!("✅ 系统DNS已接管，指向: {}", dns_server);
        self.dns_manager = Some(dns_manager);

        Ok(())
    }

    /// 初始化DNS服务器核心组件
    async fn init_dns_server(&mut self) -> Result<()> {
        info!("🧠 初始化DNS服务器核心组件...");

        let actual_port = self.actual_port.unwrap();

        // 创建域名分类器
        let domain_classifier = DomainClassifier::new()
            .context("创建域名分类器失败")?;

        // 创建上游DNS管理器
        let upstream_manager = UpstreamDnsManager::new();

        // 加载默认DNS服务器
        upstream_manager.load_default_servers().await
            .context("加载默认DNS服务器失败")?;

        // 创建IP验证器
        let ip_validator = ExpectedIpValidator::new()
            .context("创建IP验证器失败")?;

        // 创建缓存
        let dns_cache = DnsCache::new();
        let classification_cache = DomainClassificationCache::new(1000); // 1000个分类缓存

        // 创建路由统计
        let routing_stats = Arc::new(tokio::sync::Mutex::new(
            crate::dns::handler::RoutingStats::new()
        ));

        // 创建DNS请求处理器
        let dns_handler = DnsRequestHandler::new(
            Arc::new(tokio::sync::Mutex::new(domain_classifier)),
            Arc::new(classification_cache),
            Arc::new(dns_cache),
            Arc::new(upstream_manager),
            Arc::new(tokio::sync::Mutex::new(ip_validator)),
            routing_stats,
        );

        // 创建DNS服务器
        let dns_server = SmartDnsServer::new_with_stats(actual_port, self.stats_manager.clone()).await
            .context("创建DNS服务器失败")?;

        self.dns_server = Some(dns_server);
        info!("✅ DNS服务器核心组件初始化完成");

        Ok(())
    }

    /// 初始化系统监控器
    async fn init_system_monitor(&mut self) -> Result<()> {
        info!("📊 初始化系统监控器...");

        let monitor_config = MonitorConfig {
            monitor_interval_seconds: 30,
            cpu_alert_threshold: 80.0,
            memory_alert_threshold: 85.0,
            response_time_alert_threshold: 1000,
            success_rate_alert_threshold: 95.0,
            ..Default::default()
        };

        let system_monitor = SystemMonitor::new(
            self.stats_manager.clone(),
            monitor_config,
        );

        self.system_monitor = Some(system_monitor);
        info!("✅ 系统监控器初始化完成");

        Ok(())
    }

    /// 设置信号处理器
    async fn setup_signal_handler(&mut self) -> Result<()> {
        info!("📡 设置信号处理器...");

        // 设置清理回调（注意：SignalHandler的add_cleanup_callback会移动所有权）
        let mut signal_handler = std::mem::replace(&mut self.signal_handler, SignalHandler::new());

        if self.iptables_manager.is_some() {
            signal_handler = signal_handler.add_cleanup_callback(|| {
                info!("📝 记录iptables清理需求");
                Ok(())
            });
        }

        if self.dns_manager.is_some() {
            signal_handler = signal_handler.add_cleanup_callback(|| {
                info!("📝 记录DNS清理需求");
                Ok(())
            });
        }

        self.signal_handler = signal_handler;

        info!("✅ 信号处理器设置完成");
        Ok(())
    }

    /// 启动DNS服务器
    async fn start_dns_server(&mut self) -> Result<()> {
        info!("🌐 启动DNS服务器...");

        if let Some(mut dns_server) = self.dns_server.take() {
            // 在后台启动DNS服务器（使用已创建的实例）
            let server_handle = tokio::spawn(async move {
                if let Err(e) = dns_server.run().await {
                    error!("DNS服务器运行失败: {}", e);
                }
            });

            // 启动系统监控器
            if let Some(ref monitor) = self.system_monitor {
                let stats_manager = self.stats_manager.clone();
                let monitor_config = MonitorConfig {
                    monitor_interval_seconds: 30,
                    cpu_alert_threshold: 80.0,
                    memory_alert_threshold: 85.0,
                    response_time_alert_threshold: 1000,
                    success_rate_alert_threshold: 95.0,
                    ..Default::default()
                };
                tokio::spawn(async move {
                    let mut monitor = SystemMonitor::new(stats_manager, monitor_config);
                    monitor.start_monitoring().await;
                });
            }

            info!("✅ DNS服务器已启动，端口: {}", self.actual_port.unwrap());
            info!("📊 系统监控器已启动");

            // 等待信号或服务器完成
            tokio::select! {
                _ = signal::ctrl_c() => {
                    info!("📡 收到Ctrl+C信号，开始优雅退出...");
                }
                result = server_handle => {
                    match result {
                        Ok(_) => info!("DNS服务器正常退出"),
                        Err(e) => error!("DNS服务器异常退出: {}", e),
                    }
                }
            }
        }

        Ok(())
    }

    /// 停止应用程序
    pub async fn stop(&mut self) -> Result<()> {
        info!("🛑 停止智能DNS服务器...");

        // 执行清理操作
        if let Err(e) = self.signal_handler.cleanup().await {
            error!("清理操作失败: {}", e);
        }

        // 手动清理iptables和DNS设置
        if let Some(ref mut iptables_manager) = self.iptables_manager {
            if let Err(e) = iptables_manager.cleanup_redirect().await {
                error!("清理iptables规则失败: {}", e);
            } else {
                info!("✅ iptables规则已清理");
            }
        }

        if let Some(ref mut dns_manager) = self.dns_manager {
            if let Err(e) = dns_manager.restore_dns().await {
                error!("恢复DNS设置失败: {}", e);
            } else {
                info!("✅ DNS设置已恢复");
            }
        }

        info!("✅ 智能DNS服务器已停止");
        Ok(())
    }

    /// 获取运行状态
    pub async fn get_status(&self) -> Result<String> {
        let stats = self.stats_manager.read().await;
        let report = stats.get_summary_report();

        let mut status = String::new();
        status.push_str("=== 智能DNS服务器状态 ===\n");
        status.push_str(&format!("端口: {}\n", self.actual_port.unwrap_or(0)));
        status.push_str(&format!("运行时间: {:.2}小时\n", report.uptime_seconds as f64 / 3600.0));
        status.push_str(&format!("DNS查询总数: {}\n", report.dns_queries.total_queries));
        status.push_str(&format!("成功率: {:.1}%\n",
            if report.dns_queries.total_queries > 0 {
                report.dns_queries.successful_queries as f64 / report.dns_queries.total_queries as f64 * 100.0
            } else {
                0.0
            }
        ));

        Ok(status)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志系统
    init_logging()?;

    LogUtils::log_startup_info(env!("CARGO_PKG_VERSION"), None);

    // 创建应用程序实例
    let mut app = SmartDnsApp::new().await
        .context("创建应用程序实例失败")?;

    // 启动应用程序
    if let Err(e) = app.start().await {
        error!("❌ 应用程序启动失败: {}", e);

        // 尝试清理
        LogUtils::log_cleanup_operation("应用程序", false);
        if let Err(cleanup_err) = app.stop().await {
            error!("清理失败: {}", cleanup_err);
        } else {
            LogUtils::log_cleanup_operation("应用程序", true);
        }

        return Err(e);
    }

    // 停止应用程序
    app.stop().await
        .context("停止应用程序失败")?;

    info!("👋 程序退出");
    Ok(())
}



/// 初始化日志系统
fn init_logging() -> Result<()> {
    let config = LoggingConfig {
        level: std::env::var("RUST_LOG").unwrap_or_else(|_| "smart_dns_server=info".to_string()),
        show_target: true,
        show_location: false,
        enable_color: true,
        ..Default::default()
    };

    logging::init_logging(&config)
        .context("日志系统初始化失败")?;

    Ok(())
}
