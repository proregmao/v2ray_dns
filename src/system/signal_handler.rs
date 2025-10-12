//! 信号处理器
//! 
//! 负责处理系统信号，确保程序优雅退出和资源正确清理

use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, RwLock};
use tokio::signal;
use tracing::{info, warn, debug, error};
use anyhow::Result;

/// 信号处理器
#[derive(Debug)]
pub struct SignalHandler {
    /// 关闭信号发送器
    shutdown_tx: broadcast::Sender<()>,
    /// 关闭信号接收器
    shutdown_rx: broadcast::Receiver<()>,
    /// 是否已启动
    started: Arc<RwLock<bool>>,
}

impl Clone for SignalHandler {
    fn clone(&self) -> Self {
        Self {
            shutdown_tx: self.shutdown_tx.clone(),
            shutdown_rx: self.shutdown_tx.subscribe(),
            started: self.started.clone(),
        }
    }
}

impl SignalHandler {
    /// 创建新的信号处理器
    pub fn new() -> Self {
        let (shutdown_tx, shutdown_rx) = broadcast::channel(1);
        
        Self {
            shutdown_tx,
            shutdown_rx,
            started: Arc::new(RwLock::new(false)),
        }
    }

    /// 启动信号处理
    pub async fn start(&self) -> Result<()> {
        let mut started = self.started.write().await;
        if *started {
            warn!("信号处理器已经启动");
            return Ok(());
        }

        info!("🎯 启动信号处理器");

        let shutdown_tx = self.shutdown_tx.clone();
        let started_flag = self.started.clone();

        // 启动信号监听任务
        tokio::spawn(async move {
            if let Err(e) = Self::signal_listener(shutdown_tx).await {
                error!("信号监听失败: {}", e);
            }
            
            // 标记为未启动
            let mut started = started_flag.write().await;
            *started = false;
        });

        *started = true;
        info!("✅ 信号处理器启动成功");
        Ok(())
    }

    /// 信号监听器
    async fn signal_listener(shutdown_tx: broadcast::Sender<()>) -> Result<()> {
        debug!("开始监听系统信号");

        #[cfg(unix)]
        {
            use signal::unix::{signal, SignalKind};
            
            let mut sigint = signal(SignalKind::interrupt())?;
            let mut sigterm = signal(SignalKind::terminate())?;
            let mut sigquit = signal(SignalKind::quit())?;

            tokio::select! {
                _ = sigint.recv() => {
                    info!("📨 收到SIGINT信号 (Ctrl+C)");
                }
                _ = sigterm.recv() => {
                    info!("📨 收到SIGTERM信号");
                }
                _ = sigquit.recv() => {
                    info!("📨 收到SIGQUIT信号");
                }
            }
        }

        #[cfg(not(unix))]
        {
            // Windows平台只支持Ctrl+C
            signal::ctrl_c().await?;
            info!("📨 收到Ctrl+C信号");
        }

        info!("🛑 发送关闭信号");
        if let Err(e) = shutdown_tx.send(()) {
            warn!("发送关闭信号失败: {}", e);
        }

        Ok(())
    }

    /// 等待关闭信号
    pub async fn wait_for_shutdown(&mut self) -> Result<()> {
        debug!("等待关闭信号");
        
        match self.shutdown_rx.recv().await {
            Ok(_) => {
                info!("🛑 收到关闭信号");
                Ok(())
            }
            Err(e) => {
                error!("等待关闭信号失败: {}", e);
                Err(anyhow::anyhow!("等待关闭信号失败: {}", e))
            }
        }
    }

    /// 手动触发关闭信号
    pub async fn trigger_shutdown(&self) -> Result<()> {
        info!("🛑 手动触发关闭信号");
        
        if let Err(e) = self.shutdown_tx.send(()) {
            warn!("发送关闭信号失败: {}", e);
            return Err(anyhow::anyhow!("发送关闭信号失败: {}", e));
        }

        Ok(())
    }

    /// 创建关闭信号接收器
    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.shutdown_tx.subscribe()
    }

    /// 是否已启动
    pub async fn is_started(&self) -> bool {
        *self.started.read().await
    }

    /// 获取订阅者数量
    pub fn subscriber_count(&self) -> usize {
        self.shutdown_tx.receiver_count()
    }
}

impl Default for SignalHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// 优雅关闭管理器
#[derive(Clone)]
pub struct GracefulShutdown {
    /// 信号处理器
    signal_handler: SignalHandler,
    /// 清理任务列表
    cleanup_tasks: Arc<Mutex<Vec<Box<dyn Fn() -> Result<()> + Send + Sync>>>>,
}

impl GracefulShutdown {
    /// 创建新的优雅关闭管理器
    pub fn new() -> Self {
        Self {
            signal_handler: SignalHandler::new(),
            cleanup_tasks: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// 启动信号处理
    pub async fn start(&self) -> Result<()> {
        self.signal_handler.start().await
    }

    /// 添加清理任务
    pub fn add_cleanup_task<F>(&self, task: F)
    where
        F: Fn() -> Result<()> + Send + Sync + 'static,
    {
        self.cleanup_tasks.lock().unwrap().push(Box::new(task));
    }

    /// 等待关闭信号并执行清理
    pub async fn wait_for_shutdown_and_cleanup(&self) -> Result<()> {
        // 等待关闭信号
        let mut rx = self.signal_handler.shutdown_tx.subscribe();
        match rx.recv().await {
            Ok(_) => {
                info!("🛑 收到关闭信号");
            }
            Err(e) => {
                error!("等待关闭信号失败: {}", e);
                return Err(anyhow::anyhow!("等待关闭信号失败: {}", e));
            }
        }

        // 执行清理任务
        self.execute_cleanup().await?;

        Ok(())
    }

    /// 执行所有清理任务
    async fn execute_cleanup(&self) -> Result<()> {
        let cleanup_tasks = self.cleanup_tasks.lock().unwrap();
        info!("🧹 开始执行清理任务 ({} 个任务)", cleanup_tasks.len());

        let mut errors = Vec::new();

        for (i, task) in cleanup_tasks.iter().enumerate() {
            debug!("执行清理任务 {}/{}", i + 1, cleanup_tasks.len());

            if let Err(e) = task() {
                error!("清理任务 {} 失败: {}", i + 1, e);
                errors.push(e);
            }
        }

        if errors.is_empty() {
            info!("✅ 所有清理任务执行成功");
            Ok(())
        } else {
            warn!("⚠️ {} 个清理任务执行失败", errors.len());
            // 返回第一个错误，但记录所有错误
            Err(errors.into_iter().next().unwrap())
        }
    }

    /// 手动触发关闭
    pub async fn trigger_shutdown(&self) -> Result<()> {
        self.signal_handler.trigger_shutdown().await
    }

    /// 创建关闭信号接收器
    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.signal_handler.subscribe()
    }
}

impl Default for GracefulShutdown {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::timeout;

    #[tokio::test]
    async fn test_signal_handler_creation() {
        let handler = SignalHandler::new();
        assert!(!handler.is_started().await);
        assert_eq!(handler.subscriber_count(), 0);
    }

    #[tokio::test]
    async fn test_signal_handler_start() {
        let handler = SignalHandler::new();
        
        let result = handler.start().await;
        assert!(result.is_ok());
        assert!(handler.is_started().await);
    }

    #[tokio::test]
    async fn test_manual_shutdown() {
        let mut handler = SignalHandler::new();
        handler.start().await.unwrap();

        // 在另一个任务中触发关闭
        let handler_clone = handler.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            handler_clone.trigger_shutdown().await.unwrap();
        });

        // 等待关闭信号
        let result = timeout(Duration::from_secs(1), handler.wait_for_shutdown()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_graceful_shutdown() {
        let mut shutdown = GracefulShutdown::new();
        
        // 添加清理任务
        let cleanup_executed = Arc::new(RwLock::new(false));
        let cleanup_flag = cleanup_executed.clone();
        
        shutdown.add_cleanup_task(move || {
            // 这里不能使用async，所以用阻塞方式
            Ok(())
        });

        shutdown.start().await.unwrap();

        // 触发关闭
        let shutdown_clone = shutdown.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            shutdown_clone.trigger_shutdown().await.unwrap();
        });

        // 等待关闭和清理
        let result = timeout(Duration::from_secs(1), shutdown.wait_for_shutdown_and_cleanup()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_subscribe() {
        let handler = SignalHandler::new();
        
        let mut receiver = handler.subscribe();
        assert_eq!(handler.subscriber_count(), 1);

        // 触发关闭
        handler.trigger_shutdown().await.unwrap();

        // 接收信号
        let result = timeout(Duration::from_millis(100), receiver.recv()).await;
        assert!(result.is_ok());
    }
}
