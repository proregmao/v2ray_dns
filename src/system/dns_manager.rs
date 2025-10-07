//! Linux DNS管理器
//!
//! 负责Linux系统DNS设置的接管和恢复

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs;
use tokio::process::Command;
use tracing::{info, warn, error, debug};

/// DNS管理方式
#[derive(Debug, Clone, PartialEq)]
pub enum DnsManagerType {
    /// systemd-resolved
    SystemdResolved,
    /// NetworkManager
    NetworkManager,
    /// 传统的 /etc/resolv.conf
    ResolvConf,
}

/// DNS备份信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsBackup {
    /// 管理方式
    pub manager_type: String,
    /// 原始DNS服务器列表
    pub original_nameservers: Vec<String>,
    /// 备份时间
    pub backup_time: String,
    /// 额外的配置信息
    pub extra_config: std::collections::HashMap<String, String>,
}

/// Linux DNS管理器
pub struct LinuxDnsManager {
    /// DNS管理方式
    manager_type: DnsManagerType,
    /// 备份信息
    backup: Option<DnsBackup>,
    /// 是否已接管DNS
    dns_taken_over: bool,
    /// 备份文件路径
    backup_file_path: String,
}

impl LinuxDnsManager {
    /// 创建新的DNS管理器
    pub fn new() -> Result<Self> {
        let manager_type = Self::detect_dns_manager()?;
        let backup_file_path = Self::get_backup_file_path()?;

        info!("检测到DNS管理方式: {:?}", manager_type);

        Ok(Self {
            manager_type,
            backup: None,
            dns_taken_over: false,
            backup_file_path,
        })
    }

    /// 接管系统DNS设置
    pub async fn takeover_dns(&mut self) -> Result<()> {
        if self.dns_taken_over {
            warn!("DNS已经被接管，跳过重复操作");
            return Ok(());
        }

        info!("🔧 开始接管Linux系统DNS设置...");

        // 备份当前DNS设置
        self.backup_current_dns().await?;

        // 设置新的DNS服务器
        self.set_dns_server("127.0.0.1").await?;

        self.dns_taken_over = true;
        info!("✅ DNS接管成功！系统现在使用本地DNS服务器");

        Ok(())
    }

    /// 恢复原始DNS设置
    pub async fn restore_dns(&mut self) -> Result<()> {
        if !self.dns_taken_over {
            debug!("DNS未被接管，无需恢复");
            return Ok(());
        }

        info!("🔄 开始恢复原始DNS设置...");

        if let Some(backup) = &self.backup {
            self.restore_from_backup(backup).await?;

            // 清理备份文件
            if Path::new(&self.backup_file_path).exists() {
                let _ = fs::remove_file(&self.backup_file_path).await;
            }

            self.dns_taken_over = false;
            self.backup = None;

            info!("✅ DNS设置已恢复到原始状态");
        } else {
            warn!("⚠️  没有找到备份信息，无法恢复DNS设置");
        }

        Ok(())
    }

    /// 检测DNS管理方式
    fn detect_dns_manager() -> Result<DnsManagerType> {
        debug!("检测系统DNS管理方式...");

        // 检查systemd-resolved
        if Path::new("/run/systemd/resolve/resolv.conf").exists() ||
           Path::new("/etc/systemd/resolved.conf").exists() {
            debug!("检测到systemd-resolved");
            return Ok(DnsManagerType::SystemdResolved);
        }

        // 检查NetworkManager
        if Path::new("/etc/NetworkManager/NetworkManager.conf").exists() {
            debug!("检测到NetworkManager");
            return Ok(DnsManagerType::NetworkManager);
        }

        // 默认使用传统resolv.conf
        debug!("使用传统resolv.conf方式");
        Ok(DnsManagerType::ResolvConf)
    }

    /// 获取备份文件路径
    fn get_backup_file_path() -> Result<String> {
        let home_dir = dirs::home_dir()
            .ok_or_else(|| anyhow::anyhow!("无法获取用户主目录"))?;

        let backup_path = home_dir.join(".smart_dns_backup.json");
        Ok(backup_path.to_string_lossy().to_string())
    }

    /// 备份当前DNS设置
    async fn backup_current_dns(&mut self) -> Result<()> {
        debug!("备份当前DNS设置...");

        let nameservers = self.get_current_nameservers().await?;
        let mut extra_config = std::collections::HashMap::new();

        // 根据管理方式收集额外配置
        match self.manager_type {
            DnsManagerType::SystemdResolved => {
                // 备份systemd-resolved配置
                if let Ok(content) = fs::read_to_string("/etc/systemd/resolved.conf").await {
                    extra_config.insert("resolved_conf".to_string(), content);
                }
            }
            DnsManagerType::NetworkManager => {
                // 备份NetworkManager DNS配置
                // 这里可以添加更多NetworkManager特定的配置
            }
            DnsManagerType::ResolvConf => {
                // 备份resolv.conf
                if let Ok(content) = fs::read_to_string("/etc/resolv.conf").await {
                    extra_config.insert("resolv_conf".to_string(), content);
                }
            }
        }

        let backup = DnsBackup {
            manager_type: format!("{:?}", self.manager_type),
            original_nameservers: nameservers,
            backup_time: chrono::Utc::now().to_rfc3339(),
            extra_config,
        };

        // 保存备份到文件
        let backup_json = serde_json::to_string_pretty(&backup)?;
        fs::write(&self.backup_file_path, backup_json).await?;

        self.backup = Some(backup);
        info!("✅ DNS设置已备份");

        Ok(())
    }

    /// 获取当前DNS服务器列表
    async fn get_current_nameservers(&self) -> Result<Vec<String>> {
        match self.manager_type {
            DnsManagerType::SystemdResolved => {
                self.get_systemd_resolved_nameservers().await
            }
            DnsManagerType::NetworkManager => {
                self.get_networkmanager_nameservers().await
            }
            DnsManagerType::ResolvConf => {
                self.get_resolv_conf_nameservers().await
            }
        }
    }

    /// 获取systemd-resolved的DNS服务器
    async fn get_systemd_resolved_nameservers(&self) -> Result<Vec<String>> {
        // 尝试使用resolvectl（现代命令）
        let output = Command::new("resolvectl")
            .arg("status")
            .output()
            .await;

        let output = match output {
            Ok(output) => output,
            Err(_) => {
                // 回退到systemd-resolve（旧命令）
                Command::new("systemd-resolve")
                    .arg("--status")
                    .output()
                    .await?
            }
        };

        if !output.status.success() {
            return Err(anyhow::anyhow!("无法获取systemd-resolved状态"));
        }

        let status_output = String::from_utf8_lossy(&output.stdout);
        let mut nameservers = Vec::new();

        for line in status_output.lines() {
            if line.trim().starts_with("DNS Servers:") {
                let servers = line.split(':').nth(1).unwrap_or("").trim();
                for server in servers.split_whitespace() {
                    if !server.is_empty() {
                        nameservers.push(server.to_string());
                    }
                }
                break;
            }
        }

        if nameservers.is_empty() {
            // 尝试从resolved.conf读取
            if let Ok(content) = fs::read_to_string("/etc/systemd/resolved.conf").await {
                for line in content.lines() {
                    if line.starts_with("DNS=") {
                        let servers = line.split('=').nth(1).unwrap_or("").trim();
                        for server in servers.split_whitespace() {
                            nameservers.push(server.to_string());
                        }
                        break;
                    }
                }
            }
        }

        Ok(nameservers)
    }

    /// 获取NetworkManager的DNS服务器
    async fn get_networkmanager_nameservers(&self) -> Result<Vec<String>> {
        let output = Command::new("nmcli")
            .args(&["dev", "show"])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("无法获取NetworkManager状态"));
        }

        let status_output = String::from_utf8_lossy(&output.stdout);
        let mut nameservers = Vec::new();

        for line in status_output.lines() {
            if line.contains("IP4.DNS") {
                if let Some(server) = line.split(':').nth(1) {
                    let server = server.trim();
                    if !server.is_empty() {
                        nameservers.push(server.to_string());
                    }
                }
            }
        }

        Ok(nameservers)
    }

    /// 获取resolv.conf的DNS服务器
    async fn get_resolv_conf_nameservers(&self) -> Result<Vec<String>> {
        let content = fs::read_to_string("/etc/resolv.conf").await?;
        let mut nameservers = Vec::new();

        for line in content.lines() {
            let line = line.trim();
            if line.starts_with("nameserver ") {
                if let Some(server) = line.split_whitespace().nth(1) {
                    nameservers.push(server.to_string());
                }
            }
        }

        Ok(nameservers)
    }

    /// 设置DNS服务器
    async fn set_dns_server(&self, dns_server: &str) -> Result<()> {
        match self.manager_type {
            DnsManagerType::SystemdResolved => {
                self.set_systemd_resolved_dns(dns_server).await
            }
            DnsManagerType::NetworkManager => {
                self.set_networkmanager_dns(dns_server).await
            }
            DnsManagerType::ResolvConf => {
                self.set_resolv_conf_dns(dns_server).await
            }
        }
    }

    /// 设置systemd-resolved的DNS
    async fn set_systemd_resolved_dns(&self, dns_server: &str) -> Result<()> {
        debug!("设置systemd-resolved DNS: {}", dns_server);

        // 尝试使用resolvectl（现代命令）
        let output = Command::new("sudo")
            .args(&["resolvectl", "dns", "lo", dns_server])
            .output()
            .await;

        let output = match output {
            Ok(output) if output.status.success() => output,
            _ => {
                // 回退到systemd-resolve（旧命令）
                Command::new("sudo")
                    .args(&["systemd-resolve", "--set-dns", dns_server, "--interface", "lo"])
                    .output()
                    .await?
            }
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("设置systemd-resolved DNS失败: {}", stderr));
        }

        debug!("✅ systemd-resolved DNS设置成功");
        Ok(())
    }

    /// 设置NetworkManager的DNS
    async fn set_networkmanager_dns(&self, dns_server: &str) -> Result<()> {
        debug!("设置NetworkManager DNS: {}", dns_server);

        // 获取活动连接
        let output = Command::new("nmcli")
            .args(&["-t", "-f", "NAME", "connection", "show", "--active"])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("无法获取活动网络连接"));
        }

        let connections = String::from_utf8_lossy(&output.stdout);
        let active_connection = connections.lines().next()
            .ok_or_else(|| anyhow::anyhow!("没有找到活动的网络连接"))?;

        // 设置DNS
        let output = Command::new("sudo")
            .args(&["nmcli", "connection", "modify", active_connection, "ipv4.dns", dns_server])
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("设置NetworkManager DNS失败: {}", stderr));
        }

        // 重新激活连接
        let output = Command::new("sudo")
            .args(&["nmcli", "connection", "up", active_connection])
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("重新激活网络连接失败: {}", stderr);
        }

        debug!("✅ NetworkManager DNS设置成功");
        Ok(())
    }

    /// 设置resolv.conf的DNS
    async fn set_resolv_conf_dns(&self, dns_server: &str) -> Result<()> {
        debug!("设置resolv.conf DNS: {}", dns_server);

        let new_content = format!("nameserver {}\n", dns_server);

        // 写入新的resolv.conf
        let mut output = Command::new("sudo")
            .arg("tee")
            .arg("/etc/resolv.conf")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()?;

        if let Some(mut stdin) = output.stdin.take() {
            use tokio::io::AsyncWriteExt;
            stdin.write_all(new_content.as_bytes()).await?;
            stdin.shutdown().await?;
        }

        let result = output.wait_with_output().await?;

        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            return Err(anyhow::anyhow!("设置resolv.conf DNS失败: {}", stderr));
        }

        debug!("✅ resolv.conf DNS设置成功");
        Ok(())
    }

    /// 从备份恢复DNS设置
    async fn restore_from_backup(&self, backup: &DnsBackup) -> Result<()> {
        debug!("从备份恢复DNS设置...");

        match self.manager_type {
            DnsManagerType::SystemdResolved => {
                self.restore_systemd_resolved_dns(backup).await
            }
            DnsManagerType::NetworkManager => {
                self.restore_networkmanager_dns(backup).await
            }
            DnsManagerType::ResolvConf => {
                self.restore_resolv_conf_dns(backup).await
            }
        }
    }

    /// 恢复systemd-resolved DNS设置
    async fn restore_systemd_resolved_dns(&self, backup: &DnsBackup) -> Result<()> {
        debug!("恢复systemd-resolved DNS设置");

        // 如果有备份的resolved.conf，恢复它
        if let Some(resolved_conf) = backup.extra_config.get("resolved_conf") {
            let mut output = Command::new("sudo")
                .arg("tee")
                .arg("/etc/systemd/resolved.conf")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;

            if let Some(mut stdin) = output.stdin.take() {
                use tokio::io::AsyncWriteExt;
                stdin.write_all(resolved_conf.as_bytes()).await?;
                stdin.shutdown().await?;
            }

            let result = output.wait_with_output().await?;

            if !result.status.success() {
                warn!("恢复resolved.conf失败");
            }
        }

        // 重启systemd-resolved服务
        let _ = Command::new("sudo")
            .args(&["systemctl", "restart", "systemd-resolved"])
            .output()
            .await;

        debug!("✅ systemd-resolved DNS设置已恢复");
        Ok(())
    }

    /// 恢复NetworkManager DNS设置
    async fn restore_networkmanager_dns(&self, backup: &DnsBackup) -> Result<()> {
        debug!("恢复NetworkManager DNS设置");

        if backup.original_nameservers.is_empty() {
            debug!("没有原始DNS服务器，跳过恢复");
            return Ok(());
        }

        // 获取活动连接
        let output = Command::new("nmcli")
            .args(&["-t", "-f", "NAME", "connection", "show", "--active"])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("无法获取活动网络连接"));
        }

        let connections = String::from_utf8_lossy(&output.stdout);
        let active_connection = connections.lines().next()
            .ok_or_else(|| anyhow::anyhow!("没有找到活动的网络连接"))?;

        // 恢复DNS设置
        let dns_servers = backup.original_nameservers.join(" ");
        let output = Command::new("sudo")
            .args(&["nmcli", "connection", "modify", active_connection, "ipv4.dns", &dns_servers])
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("恢复NetworkManager DNS失败: {}", stderr));
        }

        // 重新激活连接
        let _ = Command::new("sudo")
            .args(&["nmcli", "connection", "up", active_connection])
            .output()
            .await;

        debug!("✅ NetworkManager DNS设置已恢复");
        Ok(())
    }

    /// 恢复resolv.conf DNS设置
    async fn restore_resolv_conf_dns(&self, backup: &DnsBackup) -> Result<()> {
        debug!("恢复resolv.conf DNS设置");

        // 如果有备份的resolv.conf，直接恢复
        if let Some(resolv_conf) = backup.extra_config.get("resolv_conf") {
            let mut output = Command::new("sudo")
                .arg("tee")
                .arg("/etc/resolv.conf")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;

            if let Some(mut stdin) = output.stdin.take() {
                use tokio::io::AsyncWriteExt;
                stdin.write_all(resolv_conf.as_bytes()).await?;
                stdin.shutdown().await?;
            }

            let result = output.wait_with_output().await?;

            if !result.status.success() {
                let stderr = String::from_utf8_lossy(&result.stderr);
                return Err(anyhow::anyhow!("恢复resolv.conf失败: {}", stderr));
            }
        } else {
            // 根据备份的nameservers重建resolv.conf
            let mut content = String::new();
            for nameserver in &backup.original_nameservers {
                content.push_str(&format!("nameserver {}\n", nameserver));
            }

            let mut output = Command::new("sudo")
                .arg("tee")
                .arg("/etc/resolv.conf")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;

            if let Some(mut stdin) = output.stdin.take() {
                use tokio::io::AsyncWriteExt;
                stdin.write_all(content.as_bytes()).await?;
                stdin.shutdown().await?;
            }

            let result = output.wait_with_output().await?;

            if !result.status.success() {
                let stderr = String::from_utf8_lossy(&result.stderr);
                return Err(anyhow::anyhow!("恢复resolv.conf失败: {}", stderr));
            }
        }

        debug!("✅ resolv.conf DNS设置已恢复");
        Ok(())
    }

    /// 获取DNS管理方式
    pub fn get_manager_type(&self) -> &DnsManagerType {
        &self.manager_type
    }

    /// 检查是否已接管DNS
    pub fn is_dns_taken_over(&self) -> bool {
        self.dns_taken_over
    }

    /// 获取备份信息
    pub fn get_backup(&self) -> Option<&DnsBackup> {
        self.backup.as_ref()
    }

    /// 验证DNS设置是否生效
    pub async fn verify_dns_setting(&self) -> Result<bool> {
        let current_nameservers = self.get_current_nameservers().await?;

        // 检查是否包含127.0.0.1
        let has_localhost = current_nameservers.iter().any(|ns| ns == "127.0.0.1");

        debug!("当前DNS服务器: {:?}", current_nameservers);
        debug!("是否包含本地DNS: {}", has_localhost);

        Ok(has_localhost)
    }

    /// 获取DNS状态信息
    pub fn get_status(&self) -> DnsManagerStatus {
        DnsManagerStatus {
            manager_type: self.manager_type.clone(),
            dns_taken_over: self.dns_taken_over,
            has_backup: self.backup.is_some(),
            backup_file_exists: Path::new(&self.backup_file_path).exists(),
        }
    }
}

/// DNS管理器状态
#[derive(Debug, Clone)]
pub struct DnsManagerStatus {
    /// DNS管理方式
    pub manager_type: DnsManagerType,
    /// 是否已接管DNS
    pub dns_taken_over: bool,
    /// 是否有备份
    pub has_backup: bool,
    /// 备份文件是否存在
    pub backup_file_exists: bool,
}

impl Default for LinuxDnsManager {
    fn default() -> Self {
        Self::new().expect("创建DNS管理器失败")
    }
}

impl Drop for LinuxDnsManager {
    fn drop(&mut self) {
        if self.dns_taken_over {
            warn!("⚠️  程序异常退出，DNS设置可能未恢复");
            warn!("请手动检查DNS设置或重启网络服务");
            if let Some(backup) = &self.backup {
                warn!("原始DNS服务器: {:?}", backup.original_nameservers);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dns_manager_creation() {
        let manager = LinuxDnsManager::new();
        assert!(manager.is_ok());

        let manager = manager.unwrap();
        assert!(!manager.is_dns_taken_over());
        assert!(manager.get_backup().is_none());
    }

    #[test]
    fn test_dns_manager_type_detection() {
        let manager_type = LinuxDnsManager::detect_dns_manager();
        assert!(manager_type.is_ok());

        // 应该检测到某种DNS管理方式
        let manager_type = manager_type.unwrap();
        assert!(matches!(
            manager_type,
            DnsManagerType::SystemdResolved |
            DnsManagerType::NetworkManager |
            DnsManagerType::ResolvConf
        ));
    }

    #[test]
    fn test_backup_file_path() {
        let path = LinuxDnsManager::get_backup_file_path();
        assert!(path.is_ok());

        let path = path.unwrap();
        assert!(path.contains(".smart_dns_backup.json"));
    }

    #[test]
    fn test_dns_backup_serialization() {
        let backup = DnsBackup {
            manager_type: "SystemdResolved".to_string(),
            original_nameservers: vec!["8.8.8.8".to_string(), "1.1.1.1".to_string()],
            backup_time: "2025-01-01T00:00:00Z".to_string(),
            extra_config: std::collections::HashMap::new(),
        };

        let json = serde_json::to_string(&backup);
        assert!(json.is_ok());

        let deserialized: Result<DnsBackup, _> = serde_json::from_str(&json.unwrap());
        assert!(deserialized.is_ok());

        let deserialized = deserialized.unwrap();
        assert_eq!(deserialized.manager_type, backup.manager_type);
        assert_eq!(deserialized.original_nameservers, backup.original_nameservers);
    }

    #[tokio::test]
    async fn test_get_resolv_conf_nameservers() {
        let manager = LinuxDnsManager::new().unwrap();

        // 这个测试只在有/etc/resolv.conf文件时运行
        if Path::new("/etc/resolv.conf").exists() {
            let result = manager.get_resolv_conf_nameservers().await;
            // 不要求一定成功，因为文件可能没有权限读取
            if let Ok(nameservers) = result {
                // 如果成功读取，应该是字符串向量
                assert!(nameservers.iter().all(|ns| !ns.is_empty()));
            }
        }
    }

    #[test]
    fn test_dns_manager_status() {
        let manager = LinuxDnsManager::new().unwrap();
        let status = manager.get_status();

        assert!(!status.dns_taken_over);
        assert!(!status.has_backup);
        assert!(matches!(
            status.manager_type,
            DnsManagerType::SystemdResolved |
            DnsManagerType::NetworkManager |
            DnsManagerType::ResolvConf
        ));
    }
}
