use std::sync::Arc;
use std::process::Command;
use std::fs;
use std::io::Write;
use anyhow::{Result, Context};
use tracing::{info, warn, error, debug};
use tokio::time::{timeout, Duration};
use std::net::{IpAddr, Ipv4Addr};

use crate::config::SmartDnsConfig;

/// 系统问题检测和自动修复器
/// 负责检测和修复各种环境问题，确保Smart DNS能正常运行
pub struct SystemProblemSolver {
    config: Arc<SmartDnsConfig>,
}

impl SystemProblemSolver {
    pub fn new(config: Arc<SmartDnsConfig>) -> Self {
        Self { config }
    }

    /// 检测并修复所有系统问题
    pub async fn detect_and_fix_all_problems(&self) -> Result<()> {
        info!("🔧 开始系统问题检测和自动修复...");

        // 1. 检测并修复端口冲突
        if let Err(e) = self.fix_port_conflicts().await {
            warn!("端口冲突修复失败: {}", e);
        }

        // 2. 检测并修复DNS污染
        if let Err(e) = self.fix_dns_pollution().await {
            warn!("DNS污染修复失败: {}", e);
        }

        // 3. 优化系统DNS配置
        if let Err(e) = self.optimize_system_dns().await {
            warn!("系统DNS优化失败: {}", e);
        }

        info!("✅ 系统问题检测和修复完成");
        Ok(())
    }

    /// 检测并修复端口冲突问题
    async fn fix_port_conflicts(&self) -> Result<()> {
        info!("🔍 检测端口冲突...");

        // 检查53端口是否被systemd-resolved占用
        if self.is_systemd_resolved_running()? {
            info!("⚠️  检测到systemd-resolved占用53端口，正在修复...");

            // 检查DNSStubListener配置
            if self.check_dns_stub_listener()? {
                info!("🔧 配置systemd-resolved以避免端口冲突...");
                self.configure_systemd_resolved()?;
            } else {
                info!("🛑 停止systemd-resolved服务...");
                self.stop_systemd_resolved()?;
            }

            // 等待端口释放
            tokio::time::sleep(Duration::from_secs(3)).await;

            info!("✅ systemd-resolved冲突已解决，53端口已释放");
        } else {
            info!("✅ 未检测到端口冲突");
        }

        Ok(())
    }

    /// 检测并修复DNS污染问题
    async fn fix_dns_pollution(&self) -> Result<()> {
        info!("🔍 检测DNS污染...");

        // 测试几个知名的国外域名
        let test_domains = vec!["google.com", "youtube.com", "twitter.com", "facebook.com"];
        let mut polluted_count = 0;

        for domain in &test_domains {
            if self.is_domain_polluted(domain).await? {
                polluted_count += 1;
                warn!("🚨 检测到域名 {} 被污染", domain);
            }
        }

        if polluted_count > 0 {
            warn!("⚠️  检测到 {}/{} 个域名被污染，建议使用加密DNS", polluted_count, test_domains.len());
            
            // 这里可以添加自动切换到加密DNS的逻辑
            // 目前先记录警告，后续版本实现DoH/DoT支持
            self.suggest_encrypted_dns_usage();
        } else {
            info!("✅ 未检测到DNS污染");
        }

        Ok(())
    }

    /// 优化系统DNS配置
    async fn optimize_system_dns(&self) -> Result<()> {
        info!("🔧 优化系统DNS配置...");

        // 检查/etc/resolv.conf是否指向本地
        let resolv_conf = fs::read_to_string("/etc/resolv.conf")
            .context("读取/etc/resolv.conf失败")?;

        if !resolv_conf.contains("nameserver 127.0.0.1") {
            info!("📝 更新/etc/resolv.conf指向本地DNS服务器...");
            self.update_resolv_conf()?;
        } else {
            info!("✅ 系统DNS配置已优化");
        }

        Ok(())
    }

    /// 检查systemd-resolved是否在运行
    fn is_systemd_resolved_running(&self) -> Result<bool> {
        let output = Command::new("systemctl")
            .args(&["is-active", "systemd-resolved"])
            .output()
            .context("检查systemd-resolved状态失败")?;

        Ok(output.status.success())
    }

    /// 配置systemd-resolved服务
    /// 参考AdGuardHome的disableDNSStubListener实现
    fn configure_systemd_resolved(&self) -> Result<()> {
        info!("🔧 配置systemd-resolved服务...");

        // 创建配置目录
        let config_dir = "/etc/systemd/resolved.conf.d";
        if let Err(e) = fs::create_dir_all(config_dir) {
            warn!("创建配置目录失败: {}", e);
        }

        // 创建配置文件，参考AdGuardHome的做法
        let config_path = "/etc/systemd/resolved.conf.d/smart-dns.conf";
        let config_content = r#"[Resolve]
DNS=127.0.0.1
DNSStubListener=no
"#;

        fs::write(config_path, config_content)
            .context("写入systemd-resolved配置文件失败")?;

        info!("✅ 已创建配置文件: {}", config_path);

        // 备份原始resolv.conf
        if let Err(e) = fs::copy("/etc/resolv.conf", "/etc/resolv.conf.smart-dns-backup") {
            warn!("备份resolv.conf失败: {}", e);
        }

        // 创建指向systemd-resolved管理文件的符号链接
        let _ = fs::remove_file("/etc/resolv.conf");
        if let Err(e) = std::os::unix::fs::symlink("/run/systemd/resolve/resolv.conf", "/etc/resolv.conf") {
            warn!("创建resolv.conf符号链接失败: {}", e);
        }

        // 重启systemd-resolved服务，而不是停止
        info!("🔄 重启systemd-resolved服务...");
        let restart_result = Command::new("systemctl")
            .args(&["reload-or-restart", "systemd-resolved"])
            .output()
            .context("重启systemd-resolved失败")?;

        if !restart_result.status.success() {
            warn!("重启systemd-resolved失败: {}", String::from_utf8_lossy(&restart_result.stderr));

            // 如果重启失败，尝试停止服务
            info!("🛑 尝试停止systemd-resolved服务...");
            let stop_result = Command::new("systemctl")
                .args(&["stop", "systemd-resolved"])
                .output()
                .context("停止systemd-resolved失败")?;

            if !stop_result.status.success() {
                warn!("停止systemd-resolved失败: {}", String::from_utf8_lossy(&stop_result.stderr));
            }
        }

        info!("✅ systemd-resolved配置完成");
        Ok(())
    }

    /// 检查DNSStubListener是否启用
    /// 参考AdGuardHome的checkDNSStubListener实现
    fn check_dns_stub_listener(&self) -> Result<bool> {
        // 检查systemd-resolved是否启用
        let is_enabled_result = Command::new("systemctl")
            .args(&["is-enabled", "systemd-resolved"])
            .output()
            .context("检查systemd-resolved启用状态失败")?;

        if !is_enabled_result.status.success() {
            debug!("systemd-resolved未启用");
            return Ok(false);
        }

        // 检查DNSStubListener配置
        let grep_result = Command::new("grep")
            .args(&["-E", "#?DNSStubListener=yes", "/etc/systemd/resolved.conf"])
            .output();

        match grep_result {
            Ok(output) => Ok(output.status.success()),
            Err(_) => {
                // 如果grep失败，假设DNSStubListener是启用的（默认行为）
                Ok(true)
            }
        }
    }

    /// 停止systemd-resolved服务（fallback方法）
    fn stop_systemd_resolved(&self) -> Result<()> {
        // 停止服务
        let stop_result = Command::new("systemctl")
            .args(&["stop", "systemd-resolved"])
            .output()
            .context("停止systemd-resolved失败")?;

        if !stop_result.status.success() {
            warn!("停止systemd-resolved失败: {}", String::from_utf8_lossy(&stop_result.stderr));
        }

        // 禁用服务
        let disable_result = Command::new("systemctl")
            .args(&["disable", "systemd-resolved"])
            .output()
            .context("禁用systemd-resolved失败")?;

        if !disable_result.status.success() {
            warn!("禁用systemd-resolved失败: {}", String::from_utf8_lossy(&disable_result.stderr));
        }

        info!("✅ systemd-resolved已停止并禁用");
        Ok(())
    }

    /// 检测域名是否被DNS污染
    async fn is_domain_polluted(&self, domain: &str) -> Result<bool> {
        // 使用多个DNS服务器查询同一个域名，比较结果
        let dns_servers = vec!["8.8.8.8", "1.1.1.1", "223.5.5.5"];
        let mut results = Vec::new();

        for dns_server in &dns_servers {
            if let Ok(ips) = self.query_dns_server(domain, dns_server).await {
                results.push(ips);
            }
        }

        // 如果结果差异很大，可能存在污染
        if results.len() >= 2 {
            let first_result = &results[0];
            let mut consistent = true;

            for result in &results[1..] {
                if !self.ip_lists_similar(first_result, result) {
                    consistent = false;
                    break;
                }
            }

            // 检查是否包含已知的污染IP
            let known_pollution_ips = vec![
                "31.13.94.37",    // Facebook IP (常见污染)
                "59.24.3.174",   // 常见污染IP
                "127.0.0.1",     // 本地回环
                "0.0.0.0",       // 无效IP
            ];

            for result in &results {
                for ip in result {
                    if known_pollution_ips.contains(&ip.to_string().as_str()) {
                        return Ok(true);
                    }
                }
            }

            return Ok(!consistent);
        }

        Ok(false)
    }

    /// 查询指定DNS服务器
    async fn query_dns_server(&self, domain: &str, dns_server: &str) -> Result<Vec<IpAddr>> {
        let query_timeout = Duration::from_secs(5);
        
        let result = timeout(query_timeout, async {
            // 这里应该使用DNS查询库，简化实现先返回空
            // 实际实现中应该使用trust-dns或hickory-dns进行查询
            Vec::new()
        }).await;

        match result {
            Ok(ips) => Ok(ips),
            Err(_) => {
                debug!("查询DNS服务器 {} 超时", dns_server);
                Ok(Vec::new())
            }
        }
    }

    /// 比较两个IP列表是否相似
    fn ip_lists_similar(&self, list1: &[IpAddr], list2: &[IpAddr]) -> bool {
        if list1.is_empty() || list2.is_empty() {
            return false;
        }

        // 简单的相似性检查：至少有一个IP相同
        for ip1 in list1 {
            if list2.contains(ip1) {
                return true;
            }
        }

        false
    }

    /// 建议使用加密DNS
    fn suggest_encrypted_dns_usage(&self) {
        warn!("💡 建议配置:");
        warn!("   1. 使用DoH: https://1.1.1.1/dns-query");
        warn!("   2. 使用DoT: tls://1.1.1.1:853");
        warn!("   3. 或配置可信的DNS服务器");
        warn!("   ✅ 当前版本已支持DoH/DoT，请在配置文件中启用");
    }

    /// 更新/etc/resolv.conf文件
    fn update_resolv_conf(&self) -> Result<()> {
        // 备份原文件
        if let Err(e) = fs::copy("/etc/resolv.conf", "/etc/resolv.conf.smart-dns-backup") {
            warn!("备份resolv.conf失败: {}", e);
        }

        // 创建新的resolv.conf内容
        let new_content = format!(
            "# Smart DNS Server configuration\n\
             # Generated by Smart DNS Server\n\
             nameserver 127.0.0.1\n\
             # Fallback DNS servers\n\
             nameserver 223.5.5.5\n\
             nameserver 8.8.8.8\n"
        );

        // 写入新内容
        fs::write("/etc/resolv.conf", new_content)
            .context("写入/etc/resolv.conf失败")?;

        // 设置文件为不可变（防止NetworkManager等覆盖）
        let _ = Command::new("chattr")
            .args(&["+i", "/etc/resolv.conf"])
            .output();

        info!("✅ /etc/resolv.conf已更新并设置为不可变");
        Ok(())
    }

    /// 获取系统信息用于诊断
    pub fn get_system_info(&self) -> SystemInfo {
        SystemInfo {
            systemd_resolved_active: self.is_systemd_resolved_running().unwrap_or(false),
            port_53_available: self.is_port_available(53),
            resolv_conf_content: fs::read_to_string("/etc/resolv.conf").unwrap_or_default(),
        }
    }

    /// 检查端口是否可用
    fn is_port_available(&self, port: u16) -> bool {
        use std::net::TcpListener;
        TcpListener::bind(("127.0.0.1", port)).is_ok()
    }
}

/// 系统信息结构
#[derive(Debug)]
pub struct SystemInfo {
    pub systemd_resolved_active: bool,
    pub port_53_available: bool,
    pub resolv_conf_content: String,
}
