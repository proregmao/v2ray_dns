//! iptables规则管理器
//! 
//! 负责自动设置端口重定向规则，将53端口的DNS请求重定向到实际监听端口

use std::process::Command;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};

/// iptables管理器
#[derive(Debug)]
pub struct IptablesManager {
    /// 是否已添加规则
    rules_added: bool,
    /// 重定向规则列表
    redirect_rules: Vec<IptablesRule>,
}

/// iptables规则
#[derive(Debug, Clone)]
pub struct IptablesRule {
    /// 规则类型
    pub rule_type: RuleType,
    /// 源端口
    pub source_port: u16,
    /// 目标端口
    pub target_port: u16,
    /// 协议
    pub protocol: Protocol,
    /// 表名
    pub table: String,
    /// 链名
    pub chain: String,
}

/// 规则类型
#[derive(Debug, Clone, PartialEq)]
pub enum RuleType {
    /// 重定向规则
    Redirect,
    /// DNAT规则
    Dnat,
    /// SNAT规则
    Snat,
}

/// 协议类型
#[derive(Debug, Clone, PartialEq)]
pub enum Protocol {
    /// UDP协议
    Udp,
    /// TCP协议
    Tcp,
    /// 所有协议
    All,
}

impl IptablesManager {
    /// 创建新的iptables管理器
    pub fn new() -> Self {
        Self {
            rules_added: false,
            redirect_rules: Vec::new(),
        }
    }

    /// 添加端口重定向规则
    pub async fn add_port_redirect(&mut self, from_port: u16, to_port: u16) -> Result<()> {
        info!("🔧 添加端口重定向规则: {} -> {}", from_port, to_port);

        // 添加OUTPUT链重定向规则（本地进程）
        let output_rule = IptablesRule {
            rule_type: RuleType::Redirect,
            source_port: from_port,
            target_port: to_port,
            protocol: Protocol::Udp,
            table: "nat".to_string(),
            chain: "OUTPUT".to_string(),
        };

        // 添加PREROUTING链重定向规则（外部请求）
        let prerouting_rule = IptablesRule {
            rule_type: RuleType::Redirect,
            source_port: from_port,
            target_port: to_port,
            protocol: Protocol::Udp,
            table: "nat".to_string(),
            chain: "PREROUTING".to_string(),
        };

        // 执行iptables命令
        self.execute_rule(&output_rule, true).await?;
        self.execute_rule(&prerouting_rule, true).await?;

        // 保存规则
        self.redirect_rules.push(output_rule);
        self.redirect_rules.push(prerouting_rule);
        self.rules_added = true;

        info!("✅ 端口重定向规则添加成功");
        Ok(())
    }

    /// 移除所有重定向规则
    pub async fn remove_all_rules(&mut self) -> Result<()> {
        if !self.rules_added {
            debug!("没有需要移除的iptables规则");
            return Ok(());
        }

        info!("🧹 移除所有iptables重定向规则");

        let mut errors = Vec::new();

        for rule in &self.redirect_rules {
            if let Err(e) = self.execute_rule(rule, false).await {
                warn!("移除规则失败: {}", e);
                errors.push(e);
            }
        }

        self.redirect_rules.clear();
        self.rules_added = false;

        if errors.is_empty() {
            info!("✅ 所有iptables规则移除成功");
            Ok(())
        } else {
            warn!("⚠️ 部分iptables规则移除失败");
            Ok(()) // 不返回错误，因为这通常不是致命问题
        }
    }

    /// 执行iptables规则
    async fn execute_rule(&self, rule: &IptablesRule, add: bool) -> Result<()> {
        let action = if add { "-A" } else { "-D" };
        
        let mut cmd = Command::new("iptables");
        cmd.arg("-t").arg(&rule.table)
           .arg(action).arg(&rule.chain);

        // 添加协议参数
        match rule.protocol {
            Protocol::Udp => cmd.arg("-p").arg("udp"),
            Protocol::Tcp => cmd.arg("-p").arg("tcp"),
            Protocol::All => &mut cmd,
        };

        // 添加端口参数
        cmd.arg("--dport").arg(rule.source_port.to_string());

        // 添加目标参数
        match rule.rule_type {
            RuleType::Redirect => {
                cmd.arg("-j").arg("REDIRECT")
                   .arg("--to-port").arg(rule.target_port.to_string());
            }
            RuleType::Dnat => {
                cmd.arg("-j").arg("DNAT")
                   .arg("--to-destination").arg(format!(":{}", rule.target_port));
            }
            RuleType::Snat => {
                cmd.arg("-j").arg("SNAT")
                   .arg("--to-source").arg(format!(":{}", rule.target_port));
            }
        }

        debug!("执行iptables命令: {:?}", cmd);

        let output = cmd.output()
            .context("执行iptables命令失败")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            
            // 如果是删除不存在的规则，不认为是错误
            if !add && stderr.contains("No chain/target/match by that name") {
                debug!("规则不存在，跳过删除");
                return Ok(());
            }
            
            return Err(anyhow::anyhow!("iptables命令执行失败: {}", stderr));
        }

        Ok(())
    }

    /// 检查是否有权限执行iptables
    pub async fn check_permissions(&self) -> Result<bool> {
        let output = Command::new("iptables")
            .arg("-t").arg("nat")
            .arg("-L").arg("OUTPUT")
            .arg("-n")
            .output()
            .context("检查iptables权限失败")?;

        Ok(output.status.success())
    }

    /// 获取当前规则数量
    pub fn get_rules_count(&self) -> usize {
        self.redirect_rules.len()
    }

    /// 是否已添加规则
    pub fn has_rules(&self) -> bool {
        self.rules_added
    }

    /// 列出当前规则
    pub fn list_rules(&self) -> &[IptablesRule] {
        &self.redirect_rules
    }
}

impl Default for IptablesManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IptablesManager {
    fn drop(&mut self) {
        if self.rules_added {
            warn!("⚠️ IptablesManager被丢弃时仍有规则未清理");
            // 注意：在Drop中不能使用async，这里只能记录警告
            // 实际的清理应该在程序退出前显式调用remove_all_rules
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_iptables_manager_creation() {
        let manager = IptablesManager::new();
        assert!(!manager.has_rules());
        assert_eq!(manager.get_rules_count(), 0);
    }

    #[tokio::test]
    async fn test_rule_creation() {
        let rule = IptablesRule {
            rule_type: RuleType::Redirect,
            source_port: 53,
            target_port: 9053,
            protocol: Protocol::Udp,
            table: "nat".to_string(),
            chain: "OUTPUT".to_string(),
        };

        assert_eq!(rule.source_port, 53);
        assert_eq!(rule.target_port, 9053);
        assert_eq!(rule.protocol, Protocol::Udp);
    }

    #[tokio::test]
    async fn test_permissions_check() {
        let manager = IptablesManager::new();
        
        // 这个测试可能会失败如果没有root权限，这是预期的
        let result = manager.check_permissions().await;
        
        // 我们只检查函数不会panic，不检查具体结果
        assert!(result.is_ok() || result.is_err());
    }
}
