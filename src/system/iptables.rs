//! iptables规则管理器
//!
//! 负责端口重定向规则的设置和清理

use anyhow::Result;
use tokio::process::Command;
use tracing::{info, warn, error, debug};

/// iptables规则管理器
///
/// 当DNS服务器使用非53端口时，设置iptables规则将53端口的流量重定向到实际端口
pub struct IptablesManager {
    /// 重定向的目标端口
    redirect_port: Option<u16>,
    /// 规则是否已应用
    rules_applied: bool,
    /// 是否启用规则管理
    enabled: bool,
}

impl IptablesManager {
    /// 创建新的iptables管理器
    pub fn new() -> Self {
        Self {
            redirect_port: None,
            rules_applied: false,
            enabled: true,
        }
    }

    /// 创建禁用的iptables管理器（用于测试）
    pub fn disabled() -> Self {
        Self {
            redirect_port: None,
            rules_applied: false,
            enabled: false,
        }
    }

    /// 设置端口重定向规则：53 -> target_port
    pub async fn setup_redirect(&mut self, target_port: u16) -> Result<()> {
        if !self.enabled {
            info!("iptables管理器已禁用，跳过重定向设置");
            return Ok(());
        }

        if target_port == 53 {
            info!("目标端口为53，无需设置重定向");
            return Ok(());
        }

        info!("🔧 设置iptables重定向规则: 53 -> {}", target_port);

        // 检查iptables是否可用
        self.check_iptables_available().await?;

        // 清理可能存在的旧规则
        self.cleanup_existing_rules().await?;

        // 添加OUTPUT链的DNAT规则（目标地址转换）
        self.add_dnat_rule(target_port).await?;

        self.redirect_port = Some(target_port);
        self.rules_applied = true;

        info!("✅ iptables重定向规则设置成功");
        Ok(())
    }

    /// 清理iptables重定向规则
    pub async fn cleanup_redirect(&mut self) -> Result<()> {
        if !self.enabled {
            debug!("iptables管理器已禁用，跳过规则清理");
            return Ok(());
        }

        if !self.rules_applied || self.redirect_port.is_none() {
            debug!("没有需要清理的iptables规则");
            return Ok(());
        }

        let target_port = self.redirect_port.unwrap();
        info!("🧹 清理iptables重定向规则...");

        // 删除DNAT规则
        self.remove_dnat_rule(target_port).await?;

        self.rules_applied = false;
        self.redirect_port = None;

        info!("✅ iptables规则已清理");
        Ok(())
    }

    /// 检查iptables是否可用
    async fn check_iptables_available(&self) -> Result<()> {
        debug!("检查iptables是否可用...");

        // 检查iptables命令是否存在
        let output = Command::new("which")
            .arg("iptables")
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("iptables未安装或不可用"));
        }

        // 检查是否有sudo权限
        let output = Command::new("sudo")
            .args(&["-n", "iptables", "-L", "-n", "-t", "nat"])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("需要sudo权限来管理iptables规则"));
        }

        debug!("✅ iptables可用且有足够权限");
        Ok(())
    }

    /// 清理可能存在的旧规则
    async fn cleanup_existing_rules(&self) -> Result<()> {
        debug!("清理可能存在的旧规则...");

        // 尝试删除可能存在的规则（忽略错误）
        let _ = self.execute_iptables_command(&[
            "sudo", "iptables", "-t", "nat", "-D", "OUTPUT",
            "-p", "udp", "--dport", "53", "-d", "127.0.0.1",
            "-j", "REDIRECT", "--to-port", "0"
        ]).await;

        Ok(())
    }

    /// 添加DNAT规则
    async fn add_dnat_rule(&self, target_port: u16) -> Result<()> {
        debug!("添加DNAT规则: 53 -> {}", target_port);

        // 使用REDIRECT目标，这是本地重定向的推荐方式
        let port_str = target_port.to_string();
        let args = vec![
            "sudo", "iptables", "-t", "nat", "-A", "OUTPUT",
            "-p", "udp", "--dport", "53", "-d", "127.0.0.1",
            "-j", "REDIRECT", "--to-port", &port_str
        ];

        self.execute_iptables_command(&args).await?;
        debug!("✅ DNAT规则添加成功");
        Ok(())
    }

    /// 删除DNAT规则
    async fn remove_dnat_rule(&self, target_port: u16) -> Result<()> {
        debug!("删除DNAT规则: 53 -> {}", target_port);

        let port_str = target_port.to_string();
        let args = vec![
            "sudo", "iptables", "-t", "nat", "-D", "OUTPUT",
            "-p", "udp", "--dport", "53", "-d", "127.0.0.1",
            "-j", "REDIRECT", "--to-port", &port_str
        ];

        // 删除规则时忽略"规则不存在"的错误
        match self.execute_iptables_command(&args).await {
            Ok(_) => {
                debug!("✅ DNAT规则删除成功");
                Ok(())
            }
            Err(e) => {
                let error_msg = e.to_string();
                if error_msg.contains("No such file or directory") ||
                   error_msg.contains("Bad rule") ||
                   error_msg.contains("does not exist") {
                    debug!("规则不存在，跳过删除");
                    Ok(())
                } else {
                    Err(e)
                }
            }
        }
    }

    /// 执行iptables命令
    async fn execute_iptables_command(&self, args: &[&str]) -> Result<()> {
        debug!("执行iptables命令: {:?}", args);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);

            error!("iptables命令执行失败:");
            error!("命令: {:?}", args);
            error!("stderr: {}", stderr);
            error!("stdout: {}", stdout);

            return Err(anyhow::anyhow!("iptables命令执行失败: {}", stderr));
        }

        debug!("iptables命令执行成功");
        Ok(())
    }

    /// 获取当前重定向端口
    pub fn get_redirect_port(&self) -> Option<u16> {
        self.redirect_port
    }

    /// 检查规则是否已应用
    pub fn is_rules_applied(&self) -> bool {
        self.rules_applied
    }

    /// 检查是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 获取iptables状态
    pub fn get_status(&self) -> IptablesStatus {
        IptablesStatus {
            enabled: self.enabled,
            rules_applied: self.rules_applied,
            redirect_port: self.redirect_port,
        }
    }

    /// 验证规则是否正确应用
    pub async fn verify_rules(&self) -> Result<bool> {
        if !self.enabled || !self.rules_applied || self.redirect_port.is_none() {
            return Ok(false);
        }

        let target_port = self.redirect_port.unwrap();
        debug!("验证iptables规则是否存在: 53 -> {}", target_port);

        // 列出nat表的OUTPUT链规则
        let output = Command::new("sudo")
            .args(&["iptables", "-t", "nat", "-L", "OUTPUT", "-n", "--line-numbers"])
            .output()
            .await?;

        if !output.status.success() {
            return Ok(false);
        }

        let rules_output = String::from_utf8_lossy(&output.stdout);
        let expected_rule = format!("REDIRECT   udp  --  0.0.0.0/0            127.0.0.1            udp dpt:53 redir ports {}", target_port);

        let rule_exists = rules_output.contains(&expected_rule) ||
                         rules_output.contains(&format!("redir ports {}", target_port));

        debug!("规则验证结果: {}", if rule_exists { "存在" } else { "不存在" });
        Ok(rule_exists)
    }
}

/// iptables状态信息
#[derive(Debug, Clone)]
pub struct IptablesStatus {
    /// 是否启用
    pub enabled: bool,
    /// 规则是否已应用
    pub rules_applied: bool,
    /// 重定向端口
    pub redirect_port: Option<u16>,
}

impl Default for IptablesManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IptablesManager {
    fn drop(&mut self) {
        if self.rules_applied && self.enabled {
            warn!("⚠️  程序异常退出，iptables规则可能未清理");
            warn!("请手动执行清理命令:");
            if let Some(port) = self.redirect_port {
                warn!("sudo iptables -t nat -D OUTPUT -p udp --dport 53 -d 127.0.0.1 -j REDIRECT --to-port {}", port);
            }
            warn!("或者执行: sudo iptables -t nat -F OUTPUT");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iptables_manager_creation() {
        let manager = IptablesManager::new();
        assert!(manager.is_enabled());
        assert!(!manager.is_rules_applied());
        assert_eq!(manager.get_redirect_port(), None);
    }

    #[test]
    fn test_disabled_manager() {
        let manager = IptablesManager::disabled();
        assert!(!manager.is_enabled());
        assert!(!manager.is_rules_applied());
    }

    #[tokio::test]
    async fn test_disabled_manager_operations() {
        let mut manager = IptablesManager::disabled();

        // 禁用的管理器应该跳过所有操作
        let result = manager.setup_redirect(8053).await;
        assert!(result.is_ok());
        assert!(!manager.is_rules_applied());

        let result = manager.cleanup_redirect().await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_status() {
        let manager = IptablesManager::new();
        let status = manager.get_status();

        assert!(status.enabled);
        assert!(!status.rules_applied);
        assert_eq!(status.redirect_port, None);
    }

    #[tokio::test]
    async fn test_no_redirect_for_port_53() {
        let mut manager = IptablesManager::new();

        // 端口53不需要重定向
        let result = manager.setup_redirect(53).await;
        assert!(result.is_ok());
        assert!(!manager.is_rules_applied());
        assert_eq!(manager.get_redirect_port(), None);
    }
}
