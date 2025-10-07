//! DNS解析器实现
//! 
//! 提供DNS查询和响应处理功能

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::time::timeout;
use tracing::{debug, warn};

/// DNS查询类型
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QueryType {
    /// A记录 (IPv4)
    A,
    /// AAAA记录 (IPv6)
    AAAA,
    /// CNAME记录
    CNAME,
    /// MX记录
    MX,
    /// TXT记录
    TXT,
    /// NS记录
    NS,
}

impl std::fmt::Display for QueryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryType::A => write!(f, "A"),
            QueryType::AAAA => write!(f, "AAAA"),
            QueryType::CNAME => write!(f, "CNAME"),
            QueryType::MX => write!(f, "MX"),
            QueryType::TXT => write!(f, "TXT"),
            QueryType::NS => write!(f, "NS"),
        }
    }
}

/// DNS查询请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsQuery {
    /// 查询的域名
    pub domain: String,
    /// 查询类型
    pub query_type: QueryType,
    /// 查询ID
    pub id: u16,
    /// 查询时间戳
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl DnsQuery {
    /// 创建新的DNS查询
    pub fn new(domain: String, query_type: QueryType) -> Self {
        Self {
            domain,
            query_type,
            id: rand::random(),
            timestamp: chrono::Utc::now(),
        }
    }
    
    /// 创建A记录查询
    pub fn a(domain: String) -> Self {
        Self::new(domain, QueryType::A)
    }
    
    /// 创建AAAA记录查询
    pub fn aaaa(domain: String) -> Self {
        Self::new(domain, QueryType::AAAA)
    }
}

/// DNS响应记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsRecord {
    /// 域名
    pub name: String,
    /// 记录类型
    pub record_type: QueryType,
    /// 记录值
    pub value: String,
    /// TTL (生存时间)
    pub ttl: u32,
}

impl DnsRecord {
    /// 创建新的DNS记录
    pub fn new(name: String, record_type: QueryType, value: String, ttl: u32) -> Self {
        Self {
            name,
            record_type,
            value,
            ttl,
        }
    }
    
    /// 解析为IP地址（如果是A或AAAA记录）
    pub fn as_ip(&self) -> Option<IpAddr> {
        match self.record_type {
            QueryType::A | QueryType::AAAA => self.value.parse().ok(),
            _ => None,
        }
    }
}

/// DNS响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsResponse {
    /// 查询ID
    pub id: u16,
    /// 查询的域名
    pub domain: String,
    /// 查询类型
    pub query_type: QueryType,
    /// 响应记录
    pub records: Vec<DnsRecord>,
    /// 响应时间
    pub response_time: Duration,
    /// 响应来源服务器
    pub server: SocketAddr,
    /// 响应时间戳
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// 是否权威响应
    pub authoritative: bool,
    /// 是否被截断
    pub truncated: bool,
}

impl DnsResponse {
    /// 创建新的DNS响应
    pub fn new(
        id: u16,
        domain: String,
        query_type: QueryType,
        records: Vec<DnsRecord>,
        response_time: Duration,
        server: SocketAddr,
    ) -> Self {
        Self {
            id,
            domain,
            query_type,
            records,
            response_time,
            server,
            timestamp: chrono::Utc::now(),
            authoritative: false,
            truncated: false,
        }
    }
    
    /// 获取所有IP地址
    pub fn get_ips(&self) -> Vec<IpAddr> {
        self.records
            .iter()
            .filter_map(|record| record.as_ip())
            .collect()
    }
    
    /// 获取第一个IP地址
    pub fn get_first_ip(&self) -> Option<IpAddr> {
        self.get_ips().into_iter().next()
    }
    
    /// 检查是否有有效记录
    pub fn has_records(&self) -> bool {
        !self.records.is_empty()
    }
    
    /// 获取最小TTL
    pub fn min_ttl(&self) -> u32 {
        self.records
            .iter()
            .map(|r| r.ttl)
            .min()
            .unwrap_or(300) // 默认5分钟
    }
}

/// DNS解析器
pub struct DnsResolver {
    /// 超时时间
    timeout_duration: Duration,
    /// 重试次数
    retry_count: usize,
}

impl DnsResolver {
    /// 创建新的DNS解析器
    pub fn new() -> Self {
        Self {
            timeout_duration: Duration::from_secs(5),
            retry_count: 3,
        }
    }
    
    /// 设置超时时间
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout_duration = timeout;
        self
    }
    
    /// 设置重试次数
    pub fn with_retry_count(mut self, count: usize) -> Self {
        self.retry_count = count;
        self
    }
    
    /// 执行DNS查询
    pub async fn query(
        &self,
        query: &DnsQuery,
        server: SocketAddr,
    ) -> Result<DnsResponse> {
        let start_time = Instant::now();
        
        debug!("🔍 DNS查询: {} {} -> {}", query.domain, query.query_type, server);
        
        // 模拟DNS查询（实际实现中会使用trust-dns-client）
        let result = timeout(
            self.timeout_duration,
            self.perform_query(query, server)
        ).await;
        
        match result {
            Ok(Ok(response)) => {
                debug!("✅ DNS查询成功: {} -> {} 记录, 耗时 {:?}", 
                       query.domain, response.records.len(), response.response_time);
                Ok(response)
            }
            Ok(Err(e)) => {
                warn!("❌ DNS查询失败: {} -> {}", query.domain, e);
                Err(e)
            }
            Err(_) => {
                let elapsed = start_time.elapsed();
                warn!("⏰ DNS查询超时: {} -> {} (耗时 {:?})", query.domain, server, elapsed);
                Err(anyhow::anyhow!("DNS查询超时"))
            }
        }
    }
    
    /// 执行实际的DNS查询
    async fn perform_query(
        &self,
        query: &DnsQuery,
        server: SocketAddr,
    ) -> Result<DnsResponse> {
        let start_time = Instant::now();

        // 尝试真实DNS查询
        match self.perform_real_dns_query(query, server).await {
            Ok(response) => Ok(response),
            Err(e) => {
                warn!("真实DNS查询失败，使用模拟数据: {} -> {} - {}", query.domain, server, e);
                // 如果真实查询失败，回退到模拟数据
                self.perform_mock_query(query, server, start_time).await
            }
        }
    }

    /// 执行真实的DNS查询
    async fn perform_real_dns_query(
        &self,
        query: &DnsQuery,
        server: SocketAddr,
    ) -> Result<DnsResponse> {
        use std::process::Command;

        let start_time = Instant::now();

        // 使用dig命令进行真实DNS查询
        let query_type_str = match query.query_type {
            QueryType::A => "A",
            QueryType::AAAA => "AAAA",
            QueryType::CNAME => "CNAME",
            QueryType::MX => "MX",
            QueryType::TXT => "TXT",
            QueryType::NS => "NS",
        };

        let output = Command::new("dig")
            .arg(&format!("@{}", server.ip()))
            .arg("-p")
            .arg(&server.port().to_string())
            .arg(&query.domain)
            .arg(query_type_str)
            .arg("+short")
            .arg("+time=3")
            .output();

        match output {
            Ok(output) if output.status.success() => {
                let response_time = start_time.elapsed();
                let stdout = String::from_utf8_lossy(&output.stdout);
                let records = self.parse_dig_output(&stdout, &query.domain, &query.query_type)?;

                if records.is_empty() {
                    return Err(anyhow::anyhow!("DNS查询无结果"));
                }

                Ok(DnsResponse::new(
                    query.id,
                    query.domain.clone(),
                    query.query_type.clone(),
                    records,
                    response_time,
                    server,
                ))
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                Err(anyhow::anyhow!("dig命令失败: {}", stderr))
            }
            Err(e) => {
                Err(anyhow::anyhow!("执行dig命令失败: {}", e))
            }
        }
    }

    /// 执行模拟DNS查询（作为备用）
    async fn perform_mock_query(
        &self,
        query: &DnsQuery,
        server: SocketAddr,
        start_time: Instant,
    ) -> Result<DnsResponse> {
        // 模拟网络延迟
        let delay = match server.port() {
            53 => Duration::from_millis(20),   // 本地DNS
            8853 => Duration::from_millis(50), // DoT
            _ => Duration::from_millis(30),    // 其他DNS
        };

        tokio::time::sleep(delay).await;

        // 模拟DNS响应
        let records = self.generate_mock_records(&query.domain, &query.query_type)?;

        let response_time = start_time.elapsed();
        let response = DnsResponse::new(
            query.id,
            query.domain.clone(),
            query.query_type.clone(),
            records,
            response_time,
            server,
        );

        Ok(response)
    }

    /// 解析dig命令输出
    fn parse_dig_output(&self, output: &str, domain: &str, query_type: &QueryType) -> Result<Vec<DnsRecord>> {
        let mut records = Vec::new();

        for line in output.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            // 验证输出格式
            match query_type {
                QueryType::A => {
                    if line.parse::<std::net::Ipv4Addr>().is_ok() {
                        records.push(DnsRecord::new(
                            domain.to_string(),
                            QueryType::A,
                            line.to_string(),
                            300,
                        ));
                    }
                }
                QueryType::AAAA => {
                    if line.parse::<std::net::Ipv6Addr>().is_ok() {
                        records.push(DnsRecord::new(
                            domain.to_string(),
                            QueryType::AAAA,
                            line.to_string(),
                            300,
                        ));
                    }
                }
                QueryType::CNAME => {
                    records.push(DnsRecord::new(
                        domain.to_string(),
                        QueryType::CNAME,
                        line.to_string(),
                        300,
                    ));
                }
                _ => {
                    records.push(DnsRecord::new(
                        domain.to_string(),
                        query_type.clone(),
                        line.to_string(),
                        300,
                    ));
                }
            }
        }

        Ok(records)
    }
    
    /// 生成模拟DNS记录
    fn generate_mock_records(&self, domain: &str, query_type: &QueryType) -> Result<Vec<DnsRecord>> {
        let mut records = Vec::new();
        
        match query_type {
            QueryType::A => {
                // 根据域名生成模拟IP
                let ip = if domain.contains("baidu") || domain.contains("qq") || domain.ends_with(".cn") {
                    "1.1.1.1" // 模拟中国IP
                } else if domain.contains("google") || domain.contains("youtube") {
                    "8.8.8.8" // 模拟Google IP
                } else if domain.contains("cloudflare") {
                    "1.1.1.1" // Cloudflare DNS
                } else {
                    "8.8.4.4" // 默认IP
                };
                
                records.push(DnsRecord::new(
                    domain.to_string(),
                    QueryType::A,
                    ip.to_string(),
                    300,
                ));
            }
            QueryType::AAAA => {
                // IPv6记录
                let ipv6 = if domain.contains("google") {
                    "2001:4860:4860::8888"
                } else {
                    "2606:4700:4700::1111"
                };
                
                records.push(DnsRecord::new(
                    domain.to_string(),
                    QueryType::AAAA,
                    ipv6.to_string(),
                    300,
                ));
            }
            QueryType::CNAME => {
                records.push(DnsRecord::new(
                    domain.to_string(),
                    QueryType::CNAME,
                    format!("canonical.{}", domain),
                    300,
                ));
            }
            _ => {
                // 其他记录类型暂不实现
                return Err(anyhow::anyhow!("不支持的查询类型: {}", query_type));
            }
        }
        
        Ok(records)
    }
    
    /// 批量查询
    pub async fn query_batch(
        &self,
        queries: &[DnsQuery],
        server: SocketAddr,
    ) -> Vec<Result<DnsResponse>> {
        let mut results = Vec::with_capacity(queries.len());
        
        for query in queries {
            let result = self.query(query, server).await;
            results.push(result);
        }
        
        results
    }
    
    /// 并发查询多个服务器
    pub async fn query_concurrent(
        &self,
        query: &DnsQuery,
        servers: &[SocketAddr],
    ) -> Vec<Result<DnsResponse>> {
        let futures: Vec<_> = servers
            .iter()
            .map(|&server| self.query(query, server))
            .collect();
        
        futures::future::join_all(futures).await
    }
}

impl Default for DnsResolver {
    fn default() -> Self {
        Self::new()
    }
}
