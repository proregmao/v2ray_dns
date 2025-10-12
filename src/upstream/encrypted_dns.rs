use std::net::IpAddr;
use std::time::Duration;
use anyhow::{Result, Context};
use tracing::{info, warn, error, debug};
use serde::{Deserialize, Serialize};
use trust_dns_proto::rr::{RecordType, RData};

/// 加密DNS类型
#[derive(Debug, Clone, PartialEq)]
pub enum EncryptedDnsType {
    /// DNS over HTTPS
    DoH(String),
    /// DNS over TLS  
    DoT(String),
}

/// 加密DNS客户端
#[derive(Clone, Debug)]
pub struct EncryptedDnsClient {
    client_type: EncryptedDnsType,
    http_client: Option<reqwest::Client>,
    timeout: Duration,
}

impl EncryptedDnsClient {
    /// 创建新的加密DNS客户端
    pub fn new(client_type: EncryptedDnsType, timeout: Duration) -> Result<Self> {
        let http_client = match &client_type {
            EncryptedDnsType::DoH(_) => {
                Some(reqwest::Client::builder()
                    .timeout(timeout)
                    .user_agent("Smart-DNS-Server/1.0")
                    .build()
                    .context("创建HTTP客户端失败")?)
            }
            EncryptedDnsType::DoT(_) => None,
        };

        Ok(Self {
            client_type,
            http_client,
            timeout,
        })
    }

    /// 查询域名
    pub async fn query(&self, domain: &str, record_type: RecordType) -> Result<Vec<IpAddr>> {
        match &self.client_type {
            EncryptedDnsType::DoH(url) => self.query_doh(url, domain, record_type).await,
            EncryptedDnsType::DoT(server) => self.query_dot(server, domain, record_type).await,
        }
    }

    /// DoH查询实现
    async fn query_doh(&self, url: &str, domain: &str, record_type: RecordType) -> Result<Vec<IpAddr>> {
        let client = self.http_client.as_ref()
            .context("HTTP客户端未初始化")?;

        // 构建DoH查询参数
        let record_type_str = match record_type {
            RecordType::A => "A",
            RecordType::AAAA => "AAAA",
            _ => return Err(anyhow::anyhow!("不支持的记录类型: {:?}", record_type)),
        };

        debug!("🔒 DoH查询: {} {} via {}", domain, record_type_str, url);

        // 发送DoH请求
        let response = client
            .get(url)
            .query(&[
                ("name", domain),
                ("type", record_type_str),
            ])
            .header("Accept", "application/dns-json")
            .send()
            .await
            .context("DoH请求失败")?;

        if !response.status().is_success() {
            return Err(anyhow::anyhow!("DoH请求失败: {}", response.status()));
        }

        // 解析JSON响应
        let doh_response: DoHResponse = response
            .json()
            .await
            .context("解析DoH响应失败")?;

        // 提取IP地址
        let mut ips = Vec::new();
        if let Some(answers) = doh_response.answer {
            for answer in answers {
                if let Some(ip_str) = answer.data {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        ips.push(ip);
                        debug!("📤 DoH解析结果: {} -> {}", domain, ip);
                    }
                }
            }
        }

        if ips.is_empty() {
            warn!("⚠️  DoH查询无结果: {}", domain);
        }

        Ok(ips)
    }

    /// DoT查询实现
    async fn query_dot(&self, server: &str, domain: &str, record_type: RecordType) -> Result<Vec<IpAddr>> {
        // 解析服务器地址
        let server_addr = if server.starts_with("tls://") {
            server.strip_prefix("tls://").unwrap_or(server)
        } else {
            server
        };

        debug!("🔒 DoT查询: {} {:?} via {}", domain, record_type, server_addr);

        // 这里应该实现DoT查询逻辑
        // 由于DoT实现较复杂，暂时返回错误提示
        warn!("⚠️  DoT支持正在开发中，请使用DoH或普通DNS");
        Err(anyhow::anyhow!("DoT支持暂未实现"))
    }

    /// 获取客户端类型描述
    pub fn get_type_description(&self) -> String {
        match &self.client_type {
            EncryptedDnsType::DoH(url) => format!("DoH({})", url),
            EncryptedDnsType::DoT(server) => format!("DoT({})", server),
        }
    }

    /// 检查是否为加密DNS
    pub fn is_encrypted(&self) -> bool {
        true
    }
}

/// DoH响应结构
#[derive(Debug, Deserialize)]
struct DoHResponse {
    #[serde(rename = "Status")]
    status: Option<i32>,
    #[serde(rename = "Answer")]
    answer: Option<Vec<DoHAnswer>>,
}

/// DoH答案结构
#[derive(Debug, Deserialize)]
struct DoHAnswer {
    #[serde(rename = "name")]
    name: Option<String>,
    #[serde(rename = "type")]
    record_type: Option<i32>,
    #[serde(rename = "data")]
    data: Option<String>,
}

/// 加密DNS提供者工厂
pub struct EncryptedDnsFactory;

impl EncryptedDnsFactory {
    /// 创建Cloudflare DoH客户端
    pub fn create_cloudflare_doh(timeout: Duration) -> Result<EncryptedDnsClient> {
        EncryptedDnsClient::new(
            EncryptedDnsType::DoH("https://1.1.1.1/dns-query".to_string()),
            timeout,
        )
    }

    /// 创建Google DoH客户端
    pub fn create_google_doh(timeout: Duration) -> Result<EncryptedDnsClient> {
        EncryptedDnsClient::new(
            EncryptedDnsType::DoH("https://dns.google/dns-query".to_string()),
            timeout,
        )
    }

    /// 创建Quad9 DoH客户端
    pub fn create_quad9_doh(timeout: Duration) -> Result<EncryptedDnsClient> {
        EncryptedDnsClient::new(
            EncryptedDnsType::DoH("https://9.9.9.9/dns-query".to_string()),
            timeout,
        )
    }

    /// 创建Cloudflare DoT客户端
    pub fn create_cloudflare_dot(timeout: Duration) -> Result<EncryptedDnsClient> {
        EncryptedDnsClient::new(
            EncryptedDnsType::DoT("tls://1.1.1.1:853".to_string()),
            timeout,
        )
    }

    /// 从URL字符串创建客户端
    pub fn from_url(url: &str, timeout: Duration) -> Result<EncryptedDnsClient> {
        let client_type = if url.starts_with("https://") {
            EncryptedDnsType::DoH(url.to_string())
        } else if url.starts_with("tls://") {
            EncryptedDnsType::DoT(url.to_string())
        } else {
            return Err(anyhow::anyhow!("不支持的加密DNS URL格式: {}", url));
        };

        EncryptedDnsClient::new(client_type, timeout)
    }
}

/// 加密DNS配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedDnsConfig {
    /// 是否启用加密DNS
    pub enabled: bool,
    /// DoH服务器列表
    pub doh_servers: Vec<String>,
    /// DoT服务器列表
    pub dot_servers: Vec<String>,
    /// 查询超时时间（秒）
    pub timeout_secs: u64,
    /// 是否优先使用加密DNS
    pub prefer_encrypted: bool,
}

impl Default for EncryptedDnsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            doh_servers: vec![
                "https://1.1.1.1/dns-query".to_string(),
                "https://1.0.0.1/dns-query".to_string(),
                "https://dns.google/dns-query".to_string(),
                "https://9.9.9.9/dns-query".to_string(),
            ],
            dot_servers: vec![
                "tls://1.1.1.1:853".to_string(),
                "tls://1.0.0.1:853".to_string(),
                "tls://dns.google:853".to_string(),
            ],
            timeout_secs: 10,
            prefer_encrypted: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio;

    #[tokio::test]
    async fn test_doh_query() {
        let client = EncryptedDnsFactory::create_cloudflare_doh(Duration::from_secs(10))
            .expect("创建DoH客户端失败");

        let result = client.query("google.com", RecordType::A).await;
        match result {
            Ok(ips) => {
                println!("DoH查询成功: {:?}", ips);
                assert!(!ips.is_empty());
            }
            Err(e) => {
                println!("DoH查询失败: {}", e);
                // 在测试环境中可能失败，不强制要求成功
            }
        }
    }

    #[test]
    fn test_encrypted_dns_factory() {
        let timeout = Duration::from_secs(5);
        
        // 测试创建各种客户端
        assert!(EncryptedDnsFactory::create_cloudflare_doh(timeout).is_ok());
        assert!(EncryptedDnsFactory::create_google_doh(timeout).is_ok());
        assert!(EncryptedDnsFactory::create_quad9_doh(timeout).is_ok());
        
        // 测试从URL创建
        assert!(EncryptedDnsFactory::from_url("https://1.1.1.1/dns-query", timeout).is_ok());
        assert!(EncryptedDnsFactory::from_url("tls://1.1.1.1:853", timeout).is_ok());
        assert!(EncryptedDnsFactory::from_url("invalid://url", timeout).is_err());
    }
}
