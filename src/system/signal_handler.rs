//! 信号处理器
//!
//! 负责优雅退出和资源清理

use anyhow::Result;
use tokio::signal;
use tracing::{info, warn, error, debug};
use std::sync::Arc;
use tokio::sync::Mutex;

use super::{LinuxDnsManager, IptablesManager};

/// 清理回调函数类型
pub type CleanupCallback = Box<dyn Fn() -> Result<()> + Send + Sync>;

/// 信号处理器
///
/// 监听SIGINT和SIGTERM信号，在程序退出时执行清理操作
pub struct SignalHandler {
    /// DNS管理器
    dns_manager: Option<Arc<Mutex<LinuxDnsManager>>>,
    /// iptables管理器
    iptables_manager: Option<Arc<Mutex<IptablesManager>>>,
    /// 自定义清理回调
    cleanup_callbacks: Vec<CleanupCallback>,
    /// 是否已经处理过信号
    signal_handled: Arc<Mutex<bool>>,
}

impl SignalHandler {
    /// 创建新的信号处理器
    pub fn new() -> Self {
        Self {
            dns_manager: None,
            iptables_manager: None,
            cleanup_callbacks: Vec::new(),
            signal_handled: Arc::new(Mutex::new(false)),
        }
    }

    /// 设置DNS管理器
    pub fn with_dns_manager(mut self, dns_manager: Arc<Mutex<LinuxDnsManager>>) -> Self {
        self.dns_manager = Some(dns_manager);
        self
    }

    /// 设置iptables管理器
    pub fn with_iptables_manager(mut self, iptables_manager: Arc<Mutex<IptablesManager>>) -> Self {
        self.iptables_manager = Some(iptables_manager);
        self
    }

    /// 添加自定义清理回调
    pub fn add_cleanup_callback<F>(mut self, callback: F) -> Self
    where
        F: Fn() -> Result<()> + Send + Sync + 'static,
    {
        self.cleanup_callbacks.push(Box::new(callback));
        self
    }

    /// 开始监听信号
    pub async fn start_monitoring(&self) -> Result<()> {
        info!("🔧 启动信号监听器...");

        let signal_handled = Arc::clone(&self.signal_handled);
        let dns_manager = self.dns_manager.clone();
        let iptables_manager = self.iptables_manager.clone();

        // 创建信号监听任务
        let signal_task = tokio::spawn(async move {
            tokio::select! {
                _ = Self::wait_for_sigint() => {
                    info!("收到SIGINT信号 (Ctrl+C)");
                }
                _ = Self::wait_for_sigterm() => {
                    info!("收到SIGTERM信号");
                }
            }

            // 检查是否已经处理过信号
            {
                let mut handled = signal_handled.lock().await;
                if *handled {
                    debug!("信号已经被处理过，跳过清理");
                    return;
                }
                *handled = true;
            }

            info!("🧹 开始优雅退出流程...");

            // 清理iptables规则
            if let Some(iptables_mgr) = iptables_manager {
                match iptables_mgr.lock().await.cleanup_redirect().await {
                    Ok(_) => info!("✅ iptables规则已清理"),
                    Err(e) => error!("❌ iptables规则清理失败: {}", e),
                }
            }

            // 恢复DNS设置
            if let Some(dns_mgr) = dns_manager {
                match dns_mgr.lock().await.restore_dns().await {
                    Ok(_) => info!("✅ DNS设置已恢复"),
                    Err(e) => error!("❌ DNS设置恢复失败: {}", e),
                }
            }

            info!("🎉 优雅退出完成");
        });

        // 等待信号处理完成
        signal_task.await?;

        Ok(())
    }

    /// 等待SIGINT信号
    async fn wait_for_sigint() {
        match signal::ctrl_c().await {
            Ok(_) => {}
            Err(e) => {
                error!("监听SIGINT信号失败: {}", e);
            }
        }
    }

    /// 等待SIGTERM信号
    async fn wait_for_sigterm() {
        #[cfg(unix)]
        {
            use signal::unix::{signal, SignalKind};

            match signal(SignalKind::terminate()) {
                Ok(mut stream) => {
                    stream.recv().await;
                }
                Err(e) => {
                    error!("监听SIGTERM信号失败: {}", e);
                }
            }
        }

        #[cfg(not(unix))]
        {
            // Windows不支持SIGTERM，只等待Ctrl+C
            warn!("Windows系统不支持SIGTERM信号");
            std::future::pending::<()>().await;
        }
    }

    /// 手动执行清理操作
    pub async fn cleanup(&self) -> Result<()> {
        info!("🧹 手动执行清理操作...");

        // 检查是否已经处理过
        {
            let mut handled = self.signal_handled.lock().await;
            if *handled {
                debug!("清理操作已经执行过，跳过");
                return Ok(());
            }
            *handled = true;
        }

        let mut cleanup_errors = Vec::new();

        // 清理iptables规则
        if let Some(iptables_mgr) = &self.iptables_manager {
            match iptables_mgr.lock().await.cleanup_redirect().await {
                Ok(_) => info!("✅ iptables规则已清理"),
                Err(e) => {
                    error!("❌ iptables规则清理失败: {}", e);
                    cleanup_errors.push(format!("iptables清理失败: {}", e));
                }
            }
        }

        // 恢复DNS设置
        if let Some(dns_mgr) = &self.dns_manager {
            match dns_mgr.lock().await.restore_dns().await {
                Ok(_) => info!("✅ DNS设置已恢复"),
                Err(e) => {
                    error!("❌ DNS设置恢复失败: {}", e);
                    cleanup_errors.push(format!("DNS恢复失败: {}", e));
                }
            }
        }

        // 执行自定义清理回调
        for (i, callback) in self.cleanup_callbacks.iter().enumerate() {
            match callback() {
                Ok(_) => debug!("✅ 清理回调 {} 执行成功", i),
                Err(e) => {
                    error!("❌ 清理回调 {} 执行失败: {}", i, e);
                    cleanup_errors.push(format!("清理回调{}失败: {}", i, e));
                }
            }
        }

        if cleanup_errors.is_empty() {
            info!("🎉 所有清理操作完成");
            Ok(())
        } else {
            error!("⚠️  部分清理操作失败: {:?}", cleanup_errors);
            Err(anyhow::anyhow!("清理操作部分失败: {}", cleanup_errors.join(", ")))
        }
    }

    /// 检查是否已经处理过信号
    pub async fn is_signal_handled(&self) -> bool {
        *self.signal_handled.lock().await
    }

    /// 重置信号处理状态
    pub async fn reset(&self) {
        let mut handled = self.signal_handled.lock().await;
        *handled = false;
        debug!("信号处理状态已重置");
    }

    /// 获取信号处理器状态
    pub async fn get_status(&self) -> SignalHandlerStatus {
        SignalHandlerStatus {
            signal_handled: *self.signal_handled.lock().await,
            has_dns_manager: self.dns_manager.is_some(),
            has_iptables_manager: self.iptables_manager.is_some(),
            cleanup_callbacks_count: self.cleanup_callbacks.len(),
        }
    }
}

/// 信号处理器状态
#[derive(Debug, Clone)]
pub struct SignalHandlerStatus {
    /// 是否已处理信号
    pub signal_handled: bool,
    /// 是否有DNS管理器
    pub has_dns_manager: bool,
    /// 是否有iptables管理器
    pub has_iptables_manager: bool,
    /// 清理回调数量
    pub cleanup_callbacks_count: usize,
}

impl Default for SignalHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn test_signal_handler_creation() {
        let handler = SignalHandler::new();
        let status = handler.get_status().await;

        assert!(!status.signal_handled);
        assert!(!status.has_dns_manager);
        assert!(!status.has_iptables_manager);
        assert_eq!(status.cleanup_callbacks_count, 0);
    }

    #[tokio::test]
    async fn test_signal_handler_with_managers() {
        let dns_manager = Arc::new(Mutex::new(LinuxDnsManager::new().unwrap()));
        let iptables_manager = Arc::new(Mutex::new(IptablesManager::disabled()));

        let handler = SignalHandler::new()
            .with_dns_manager(dns_manager)
            .with_iptables_manager(iptables_manager);

        let status = handler.get_status().await;

        assert!(status.has_dns_manager);
        assert!(status.has_iptables_manager);
    }

    #[tokio::test]
    async fn test_cleanup_callbacks() {
        let callback_executed = Arc::new(AtomicBool::new(false));
        let callback_executed_clone = Arc::clone(&callback_executed);

        let handler = SignalHandler::new()
            .add_cleanup_callback(move || {
                callback_executed_clone.store(true, Ordering::SeqCst);
                Ok(())
            });

        let status = handler.get_status().await;
        assert_eq!(status.cleanup_callbacks_count, 1);

        // 执行清理
        handler.cleanup().await.unwrap();

        // 验证回调被执行
        assert!(callback_executed.load(Ordering::SeqCst));

        // 验证状态已更新
        assert!(handler.is_signal_handled().await);
    }

    #[tokio::test]
    async fn test_signal_handler_reset() {
        let handler = SignalHandler::new();

        // 执行清理
        handler.cleanup().await.unwrap();
        assert!(handler.is_signal_handled().await);

        // 重置状态
        handler.reset().await;
        assert!(!handler.is_signal_handled().await);
    }

    #[tokio::test]
    async fn test_multiple_cleanup_calls() {
        let callback_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let callback_count_clone = Arc::clone(&callback_count);

        let handler = SignalHandler::new()
            .add_cleanup_callback(move || {
                callback_count_clone.fetch_add(1, Ordering::SeqCst);
                Ok(())
            });

        // 第一次清理
        handler.cleanup().await.unwrap();
        assert_eq!(callback_count.load(Ordering::SeqCst), 1);

        // 第二次清理应该被跳过
        handler.cleanup().await.unwrap();
        assert_eq!(callback_count.load(Ordering::SeqCst), 1);
    }
}
