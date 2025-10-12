//! 统一的服务器启动器
//! 
//! 合并所有main文件中重复的启动逻辑

use std::sync::Arc;
use anyhow::{Result, Context};
use tracing::{info, error, warn};

use crate::cli::{CliArgs, ServerType};
use crate::config::{SmartDnsConfig, LoggingConfig};
use crate::utils::logging;
use crate::system::signal_handler::GracefulShutdown;

/// 统一的服务器启动器
pub struct ServerLauncher {
    /// 命令行参数
    args: CliArgs,
    /// 配置
    config: SmartDnsConfig,
    /// 优雅关闭处理器
    shutdown: Arc<GracefulShutdown>,
}

impl ServerLauncher {
    /// 创建新的服务器启动器
    pub async fn new(args: CliArgs) -> Result<Self> {
        // 初始化日志系统
        Self::init_logging(&args)?;
        
        // 显示启动信息
        crate::cli::show_startup_info(&args);
        
        // 加载配置文件
        let config = Self::load_config(&args).await?;
        
        // 创建优雅关闭处理器
        let shutdown = Arc::new(GracefulShutdown::new());
        
        Ok(Self {
            args,
            config,
            shutdown,
        })
    }
    
    /// 启动服务器
    pub async fn launch(self) -> Result<()> {
        info!("🎯 启动 {} 类型的DNS服务器", self.args.server_type);
        
        match self.args.server_type {
            ServerType::Smart => self.launch_smart_server().await,
            ServerType::Simple => self.launch_simple_server().await,
            ServerType::Optimized => self.launch_optimized_server().await,
            ServerType::Reliable => self.launch_reliable_server().await,
        }
    }
    
    /// 初始化日志系统
    fn init_logging(args: &CliArgs) -> Result<()> {
        let logging_config = LoggingConfig {
            level: args.log_level.clone(),
            file_enabled: false,
            file_path: None,
            json_format: false,
            show_target: true,
            show_thread: false,
            show_location: false,
            enable_color: true,
        };
        
        logging::init_logging_with_config(&logging_config)
            .context("初始化日志系统失败")
    }
    
    /// 加载配置文件
    async fn load_config(args: &CliArgs) -> Result<SmartDnsConfig> {
        info!("📋 加载配置文件: {}", args.config_path);
        
        let mut config = SmartDnsConfig::from_file(&args.config_path)
            .context("加载配置文件失败")?;
        
        info!("✅ 配置文件加载成功");
        
        // 应用命令行参数覆盖
        Self::apply_cli_overrides(&mut config, args);
        
        // 验证配置
        config.validate()
            .context("配置验证失败")?;
        
        info!("✅ 配置验证通过");
        
        Ok(config)
    }
    
    /// 应用命令行参数覆盖配置
    fn apply_cli_overrides(config: &mut SmartDnsConfig, args: &CliArgs) {
        if let Some(port) = args.port {
            info!("🔌 命令行覆盖端口: {}", port);
            config.server.preferred_ports = vec![port];
        }
        
        if let Some(bind_addr) = &args.bind_address {
            info!("🌐 命令行覆盖绑定地址: {}", bind_addr);
            config.server.listen = bind_addr.clone();
        }
        
        if args.debug {
            info!("🐛 启用调试模式");
            config.logging.level = "debug".to_string();
        }
    }
    
    /// 启动智能DNS服务器
    async fn launch_smart_server(self) -> Result<()> {
        use crate::dns::server::SmartDnsServer;
        
        info!("🚀 创建智能DNS服务器");
        
        let port = self.config.server.preferred_ports.first()
            .copied()
            .unwrap_or(9053);
            
        let mut server = SmartDnsServer::with_config(port, self.config)
            .await
            .context("创建智能DNS服务器失败")?;
        
        // 设置信号处理
        let shutdown_clone = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.expect("Failed to listen for ctrl+c");
            warn!("📨 收到Ctrl+C信号，开始优雅关闭...");
            shutdown_clone.trigger_shutdown().await;
        });
        
        // 启动服务器
        server.run().await
            .context("智能DNS服务器运行失败")?;
        
        info!("✅ 智能DNS服务器正常退出");
        Ok(())
    }
    
    /// 启动简单DNS服务器
    async fn launch_simple_server(self) -> Result<()> {
        use crate::dns::simple_server::SimpleDnsServer;
        
        info!("🚀 创建简单DNS服务器");
        
        let mut server = SimpleDnsServer::new(self.config)
            .await
            .context("创建简单DNS服务器失败")?;
        
        // 设置信号处理
        let shutdown_clone = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.expect("Failed to listen for ctrl+c");
            warn!("📨 收到Ctrl+C信号，开始优雅关闭...");
            shutdown_clone.trigger_shutdown().await;
        });
        
        // 启动服务器
        server.start().await
            .context("简单DNS服务器运行失败")?;
        
        info!("✅ 简单DNS服务器正常退出");
        Ok(())
    }
    
    /// 启动优化DNS服务器
    async fn launch_optimized_server(self) -> Result<()> {
        use crate::dns::optimized_server::{OptimizedDnsServer, OptimizedServerConfig};
        
        info!("🚀 创建优化DNS服务器");
        
        let server_config = OptimizedServerConfig {
            listen_addr: format!("{}:{}",
                self.config.server.listen,
                self.config.server.preferred_ports.first().copied().unwrap_or(9053)
            ),
            worker_threads: self.config.server.worker_threads.unwrap_or(4),
            max_concurrent_queries: self.config.server.max_concurrent_queries.unwrap_or(1000),
            query_timeout: self.config.server.request_timeout,
            cache_size: self.config.cache.size,
            cache_ttl: self.config.cache.ttl,
            upstream_timeout: self.config.upstream.timeout,
            retry_count: self.config.upstream.retry_count,
        };
        
        let mut server = OptimizedDnsServer::new(server_config).await
            .context("创建优化DNS服务器失败")?;
        
        // 设置信号处理
        let shutdown_clone = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.expect("Failed to listen for ctrl+c");
            warn!("📨 收到Ctrl+C信号，开始优雅关闭...");
            shutdown_clone.trigger_shutdown().await;
        });
        
        // 启动服务器
        server.start().await
            .context("优化DNS服务器运行失败")?;
        
        info!("✅ 优化DNS服务器正常退出");
        Ok(())
    }
    
    /// 启动可靠DNS服务器
    async fn launch_reliable_server(self) -> Result<()> {
        // TODO: 实现可靠DNS服务器启动逻辑
        // 暂时使用智能DNS服务器作为替代
        warn!("⚠️ 可靠DNS服务器尚未实现，使用智能DNS服务器替代");
        self.launch_smart_server().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ServerType;

    #[tokio::test]
    async fn test_launcher_creation() {
        let args = CliArgs {
            config_path: "config/smart-dns.yaml".to_string(),
            log_level: "info".to_string(),
            server_type: ServerType::Smart,
            port: Some(9053),
            bind_address: Some("127.0.0.1".to_string()),
            debug: false,
        };
        
        // 注意：这个测试需要实际的配置文件存在
        // 在实际测试中，我们应该使用模拟的配置
    }
}
