//! DNS服务器核心模块
//! 
//! 实现智能DNS分流服务器的核心功能

pub mod server;
pub mod handler;

// 重新导出主要类型
pub use server::SmartDnsServer;
pub use handler::DnsRequestHandler;
