//! 智能DNS服务器主程序
//! 
//! 基于v2rayN算法的智能DNS分流服务器
//! 
//! 统一的入口点，支持多种服务器类型：
//! - smart: 智能DNS服务器（默认）
//! - simple: 简单DNS服务器
//! - optimized: 优化DNS服务器  
//! - reliable: 可靠DNS服务器

use anyhow::Result;
use smart_dns_server::{cli, launcher::ServerLauncher};

#[tokio::main]
async fn main() -> Result<()> {
    // 解析命令行参数
    let args = cli::parse_args()?;
    
    // 创建并启动服务器
    let launcher = ServerLauncher::new(args).await?;
    launcher.launch().await
}
