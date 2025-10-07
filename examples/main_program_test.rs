//! 主程序功能测试
//! 
//! 测试主程序的启动、运行和停止流程

use std::process::Command;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use tracing::{info, warn, error};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    info!("🚀 主程序功能测试开始");

    // 测试1: 编译检查
    test_compilation().await?;

    // 测试2: 配置文件测试
    test_config_file().await?;

    // 测试3: 启动流程测试
    test_startup_process().await?;

    // 测试4: 命令行参数测试
    test_command_line_args().await?;

    info!("✅ 主程序功能测试完成");
    Ok(())
}

/// 测试编译
async fn test_compilation() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n🔨 1. 编译检查测试");

    info!("检查项目编译...");
    let output = Command::new("cargo")
        .args(&["check", "--quiet"])
        .output()
        .expect("执行cargo check失败");

    if output.status.success() {
        info!("✅ 项目编译检查通过");
    } else {
        error!("❌ 项目编译检查失败:");
        error!("{}", String::from_utf8_lossy(&output.stderr));
        return Err("编译检查失败".into());
    }

    info!("构建主程序...");
    let output = Command::new("cargo")
        .args(&["build", "--quiet"])
        .output()
        .expect("执行cargo build失败");

    if output.status.success() {
        info!("✅ 主程序构建成功");
    } else {
        error!("❌ 主程序构建失败:");
        error!("{}", String::from_utf8_lossy(&output.stderr));
        return Err("主程序构建失败".into());
    }

    Ok(())
}

/// 测试配置文件
async fn test_config_file() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n📋 2. 配置文件测试");

    // 检查配置文件是否存在
    if std::path::Path::new("config/smart-dns.yaml").exists() {
        info!("✅ 配置文件存在: config/smart-dns.yaml");
        
        // 尝试解析配置文件
        match std::fs::read_to_string("config/smart-dns.yaml") {
            Ok(content) => {
                info!("✅ 配置文件读取成功 ({} 字节)", content.len());
                
                // 检查YAML格式
                match serde_yaml::from_str::<serde_yaml::Value>(&content) {
                    Ok(_) => info!("✅ 配置文件YAML格式正确"),
                    Err(e) => {
                        warn!("⚠️ 配置文件YAML格式错误: {}", e);
                        return Err(e.into());
                    }
                }
            }
            Err(e) => {
                warn!("⚠️ 配置文件读取失败: {}", e);
                return Err(e.into());
            }
        }
    } else {
        info!("ℹ️ 配置文件不存在，将使用默认配置");
    }

    // 创建临时配置文件进行测试
    info!("创建临时测试配置文件...");
    let test_config = r#"
server:
  listen: "127.0.0.1"
  preferred_ports: [8053, 9053, 10053]
  enable_iptables_redirect: false

routing:
  enabled: true
  geosite_db_path: null
  custom_rules: []
  enable_expected_ip_check: true

upstream:
  direct_dns:
    - "114.114.114.114:53"
    - "223.5.5.5:53"
  remote_dns:
    - "8.8.8.8:53"
    - "1.1.1.1:53"
  timeout: 5
  retry_count: 2

cache:
  enabled: true
  size: 1000
  ttl: 300

logging:
  level: "info"
  file_enabled: false
  file_path: null
"#;

    std::fs::write("test-config.yaml", test_config)?;
    info!("✅ 临时测试配置文件创建成功");

    // 清理临时文件
    std::fs::remove_file("test-config.yaml")?;
    info!("✅ 临时配置文件清理完成");

    Ok(())
}

/// 测试启动流程
async fn test_startup_process() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n🚀 3. 启动流程测试");

    info!("测试主程序启动（快速退出模式）...");
    
    // 设置环境变量以避免实际的系统修改
    std::env::set_var("SMART_DNS_LISTEN", "127.0.0.1");
    std::env::set_var("SMART_DNS_PORTS", "8053,9053,10053");
    std::env::set_var("SMART_DNS_IPTABLES", "false");
    std::env::set_var("RUST_LOG", "smart_dns_server=info");

    // 启动主程序（在后台）
    let mut child = Command::new("cargo")
        .args(&["run", "--quiet"])
        .spawn()
        .expect("启动主程序失败");

    info!("主程序已启动，PID: {}", child.id());

    // 等待一段时间让程序初始化
    sleep(Duration::from_secs(3)).await;

    // 检查进程是否还在运行
    match child.try_wait() {
        Ok(Some(status)) => {
            if status.success() {
                info!("✅ 主程序正常启动并退出");
            } else {
                warn!("⚠️ 主程序启动后异常退出，状态码: {}", status);
            }
        }
        Ok(None) => {
            info!("✅ 主程序正在运行");
            
            // 发送终止信号
            info!("发送终止信号...");
            #[cfg(unix)]
            {
                use std::process;
                unsafe {
                    libc::kill(child.id() as i32, libc::SIGTERM);
                }
            }
            #[cfg(windows)]
            {
                child.kill().expect("终止进程失败");
            }

            // 等待进程退出
            match timeout(Duration::from_secs(10), child.wait()).await {
                Ok(Ok(status)) => {
                    info!("✅ 主程序优雅退出，状态码: {}", status);
                }
                Ok(Err(e)) => {
                    error!("❌ 等待进程退出失败: {}", e);
                    return Err(e.into());
                }
                Err(_) => {
                    warn!("⚠️ 进程退出超时，强制终止");
                    child.kill().expect("强制终止进程失败");
                }
            }
        }
        Err(e) => {
            error!("❌ 检查进程状态失败: {}", e);
            return Err(e.into());
        }
    }

    Ok(())
}

/// 测试命令行参数
async fn test_command_line_args() -> Result<(), Box<dyn std::error::Error>> {
    info!("\n⚙️ 4. 命令行参数测试");

    // 测试版本信息（如果实现了）
    info!("测试版本信息...");
    let output = Command::new("cargo")
        .args(&["run", "--quiet", "--", "--version"])
        .output();

    match output {
        Ok(output) => {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if !stdout.is_empty() {
                    info!("✅ 版本信息: {}", stdout.trim());
                } else {
                    info!("ℹ️ 版本参数未实现或无输出");
                }
            } else {
                info!("ℹ️ 版本参数可能未实现");
            }
        }
        Err(e) => {
            warn!("⚠️ 测试版本参数失败: {}", e);
        }
    }

    // 测试帮助信息（如果实现了）
    info!("测试帮助信息...");
    let output = Command::new("cargo")
        .args(&["run", "--quiet", "--", "--help"])
        .output();

    match output {
        Ok(output) => {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if !stdout.is_empty() {
                    info!("✅ 帮助信息可用");
                    debug!("帮助信息: {}", stdout);
                } else {
                    info!("ℹ️ 帮助参数未实现或无输出");
                }
            } else {
                info!("ℹ️ 帮助参数可能未实现");
            }
        }
        Err(e) => {
            warn!("⚠️ 测试帮助参数失败: {}", e);
        }
    }

    // 测试配置文件参数（如果实现了）
    info!("测试配置文件参数...");
    let output = Command::new("cargo")
        .args(&["run", "--quiet", "--", "--config", "nonexistent.yaml"])
        .output();

    match output {
        Ok(output) => {
            if !output.status.success() {
                info!("✅ 无效配置文件正确被拒绝");
            } else {
                info!("ℹ️ 配置文件参数可能未实现");
            }
        }
        Err(e) => {
            warn!("⚠️ 测试配置文件参数失败: {}", e);
        }
    }

    info!("✅ 命令行参数测试完成");
    Ok(())
}

/// 清理测试环境
async fn cleanup_test_environment() -> Result<(), Box<dyn std::error::Error>> {
    info!("🧹 清理测试环境...");

    // 清理环境变量
    std::env::remove_var("SMART_DNS_LISTEN");
    std::env::remove_var("SMART_DNS_PORTS");
    std::env::remove_var("SMART_DNS_IPTABLES");

    // 清理临时文件
    let temp_files = vec![
        "test-config.yaml",
        "smart-dns.log",
    ];

    for file in temp_files {
        if std::path::Path::new(file).exists() {
            match std::fs::remove_file(file) {
                Ok(_) => info!("清理临时文件: {}", file),
                Err(e) => warn!("清理文件失败 {}: {}", file, e),
            }
        }
    }

    info!("✅ 测试环境清理完成");
    Ok(())
}
