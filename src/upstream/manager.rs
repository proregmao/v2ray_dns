//! 上游DNS管理器实现
//! 
//! 管理多个上游DNS服务器，支持并发查询、响应选择、故障转移等功能

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use trust_dns_proto::op::{Message, ResponseCode};
use trust_dns_proto::rr::{Name, RecordType};

use crate::classifier::DomainCategory;
use super::resolver::{DnsResolver, DnsQuery, DnsResponse};

/// 查询策略
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueryStrategy {
    /// 最快响应 - 选择最快返回的结果
    FastestResponse,
    /// 并发查询 - 同时查询多个服务器，选择最佳结果
    Concurrent,
    /// 轮询 - 按顺序轮询服务器
    RoundRobin,
    /// 权重 - 根据权重选择服务器
    Weighted,
    /// 故障转移 - 主服务器失败时切换到备用服务器
    Failover,
}

/// 健康状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    /// 健康
    Healthy,
    /// 不健康
    Unhealthy,
    /// 未知
    Unknown,
}

/// 上游DNS服务器
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamDnsServer {
    /// 服务器名称
    pub name: String,
    /// 服务器地址
    pub address: SocketAddr,
    /// 权重 (1-100)
    pub weight: u32,
    /// 优先级 (数字越小优先级越高)
    pub priority: u32,
    /// 支持的域名分类
    pub categories: Vec<DomainCategory>,
    /// 健康状态
    pub health_status: HealthStatus,
    /// 平均响应时间
    pub avg_response_time: Duration,
    /// 成功查询次数
    pub success_count: u64,
    /// 失败查询次数
    pub failure_count: u64,
    /// 最后健康检查时间
    pub last_health_check: Option<chrono::DateTime<chrono::Utc>>,
}

impl UpstreamDnsServer {
    /// 创建新的上游DNS服务器
    pub fn new(name: String, address: SocketAddr) -> Self {
        Self {
            name,
            address,
            weight: 50,
            priority: 100,
            categories: vec![DomainCategory::Default],
            health_status: HealthStatus::Unknown,
            avg_response_time: Duration::from_millis(100),
            success_count: 0,
            failure_count: 0,
            last_health_check: None,
        }
    }
    
    /// 设置权重
    pub fn with_weight(mut self, weight: u32) -> Self {
        self.weight = weight.clamp(1, 100);
        self
    }
    
    /// 设置优先级
    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
    }
    
    /// 设置支持的域名分类
    pub fn with_categories(mut self, categories: Vec<DomainCategory>) -> Self {
        self.categories = categories;
        self
    }
    
    /// 检查是否支持指定的域名分类
    pub fn supports_category(&self, category: &DomainCategory) -> bool {
        self.categories.contains(category) || self.categories.contains(&DomainCategory::Default)
    }
    
    /// 检查是否健康
    pub fn is_healthy(&self) -> bool {
        self.health_status == HealthStatus::Healthy
    }
    
    /// 获取成功率
    pub fn success_rate(&self) -> f64 {
        let total = self.success_count + self.failure_count;
        if total == 0 {
            0.0
        } else {
            self.success_count as f64 / total as f64
        }
    }
    
    /// 更新统计信息
    pub fn update_stats(&mut self, success: bool, response_time: Duration) {
        if success {
            self.success_count += 1;
        } else {
            self.failure_count += 1;
        }
        
        // 更新平均响应时间 (简单移动平均)
        let total_queries = self.success_count + self.failure_count;
        if total_queries > 0 {
            let current_avg_ms = self.avg_response_time.as_millis() as f64;
            let new_response_ms = response_time.as_millis() as f64;
            let new_avg_ms = (current_avg_ms * (total_queries - 1) as f64 + new_response_ms) / total_queries as f64;
            self.avg_response_time = Duration::from_millis(new_avg_ms as u64);
        }
        
        // 更新健康状态
        let success_rate = self.success_rate();
        self.health_status = if success_rate >= 0.8 {
            HealthStatus::Healthy
        } else if success_rate >= 0.5 {
            HealthStatus::Unknown
        } else {
            HealthStatus::Unhealthy
        };
    }
}

/// 查询结果
#[derive(Debug, Clone)]
pub struct QueryResult {
    /// DNS响应
    pub response: DnsResponse,
    /// 使用的服务器
    pub server: String,
    /// 查询策略
    pub strategy: QueryStrategy,
}

/// 上游DNS管理器统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamStats {
    /// 总查询次数
    pub total_queries: u64,
    /// 成功查询次数
    pub successful_queries: u64,
    /// 失败查询次数
    pub failed_queries: u64,
    /// 平均响应时间
    pub avg_response_time: Duration,
    /// 各服务器统计
    pub server_stats: HashMap<String, ServerStats>,
}

/// 服务器统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStats {
    /// 查询次数
    pub query_count: u64,
    /// 成功次数
    pub success_count: u64,
    /// 平均响应时间
    pub avg_response_time: Duration,
    /// 健康状态
    pub health_status: HealthStatus,
}

/// 上游DNS管理器
pub struct UpstreamDnsManager {
    /// DNS解析器
    resolver: DnsResolver,
    /// 上游DNS服务器列表
    servers: Arc<RwLock<Vec<UpstreamDnsServer>>>,
    /// 默认查询策略
    default_strategy: QueryStrategy,
    /// 健康检查间隔
    health_check_interval: Duration,
    /// 统计信息
    stats: Arc<RwLock<UpstreamStats>>,
    /// 轮询计数器
    round_robin_counter: Arc<RwLock<usize>>,
}

impl UpstreamDnsManager {
    /// 创建新的上游DNS管理器
    pub fn new() -> Self {
        info!("🌐 初始化上游DNS管理器...");
        
        let manager = Self {
            resolver: DnsResolver::new(),
            servers: Arc::new(RwLock::new(Vec::new())),
            default_strategy: QueryStrategy::FastestResponse,
            health_check_interval: Duration::from_secs(30),
            stats: Arc::new(RwLock::new(UpstreamStats {
                total_queries: 0,
                successful_queries: 0,
                failed_queries: 0,
                avg_response_time: Duration::from_millis(0),
                server_stats: HashMap::new(),
            })),
            round_robin_counter: Arc::new(RwLock::new(0)),
        };
        
        info!("✅ 上游DNS管理器初始化完成");
        manager
    }
    
    /// 设置默认查询策略
    pub fn with_strategy(mut self, strategy: QueryStrategy) -> Self {
        self.default_strategy = strategy;
        self
    }
    
    /// 设置健康检查间隔
    pub fn with_health_check_interval(mut self, interval: Duration) -> Self {
        self.health_check_interval = interval;
        self
    }
    
    /// 添加上游DNS服务器
    pub async fn add_server(&self, server: UpstreamDnsServer) {
        info!("➕ 添加上游DNS服务器: {} ({})", server.name, server.address);
        
        let mut servers = self.servers.write().await;
        servers.push(server.clone());
        
        // 按优先级排序
        servers.sort_by_key(|s| s.priority);
        
        // 初始化服务器统计
        let mut stats = self.stats.write().await;
        stats.server_stats.insert(server.name.clone(), ServerStats {
            query_count: 0,
            success_count: 0,
            avg_response_time: Duration::from_millis(0),
            health_status: HealthStatus::Unknown,
        });
    }
    
    /// 移除上游DNS服务器
    pub async fn remove_server(&self, name: &str) {
        info!("➖ 移除上游DNS服务器: {}", name);
        
        let mut servers = self.servers.write().await;
        servers.retain(|s| s.name != name);
        
        let mut stats = self.stats.write().await;
        stats.server_stats.remove(name);
    }
    
    /// 获取所有服务器
    pub async fn get_servers(&self) -> Vec<UpstreamDnsServer> {
        self.servers.read().await.clone()
    }
    
    /// 加载默认DNS服务器
    pub async fn load_default_servers(&self) -> Result<()> {
        info!("📋 加载默认上游DNS服务器...");
        
        // 国内DNS服务器
        let china_servers = vec![
            UpstreamDnsServer::new("阿里DNS".to_string(), "223.5.5.5:53".parse()?)
                .with_priority(10)
                .with_weight(80)
                .with_categories(vec![DomainCategory::Direct]),
            UpstreamDnsServer::new("腾讯DNS".to_string(), "119.29.29.29:53".parse()?)
                .with_priority(20)
                .with_weight(70)
                .with_categories(vec![DomainCategory::Direct]),
        ];
        
        // 国外DNS服务器
        let foreign_servers = vec![
            UpstreamDnsServer::new("Google DNS".to_string(), "8.8.8.8:53".parse()?)
                .with_priority(10)
                .with_weight(90)
                .with_categories(vec![DomainCategory::Proxy]),
            UpstreamDnsServer::new("Cloudflare DNS".to_string(), "1.1.1.1:53".parse()?)
                .with_priority(20)
                .with_weight(85)
                .with_categories(vec![DomainCategory::Proxy]),
        ];
        
        // 通用DNS服务器（移除本地DNS避免循环引用）
        let default_servers = vec![
            // 注意：不使用127.0.0.1:53避免循环引用
            // 使用备用的公共DNS服务器
            UpstreamDnsServer::new("备用DNS".to_string(), "114.114.114.114:53".parse()?)
                .with_priority(100)
                .with_weight(50)
                .with_categories(vec![DomainCategory::Default]),
        ];
        
        // 添加所有服务器
        for server in china_servers.into_iter()
            .chain(foreign_servers.into_iter())
            .chain(default_servers.into_iter()) {
            self.add_server(server).await;
        }
        
        info!("✅ 已加载 {} 个默认DNS服务器", self.get_servers().await.len());
        Ok(())
    }

    /// 执行DNS查询（用于DNS处理器）
    pub async fn query(
        &self,
        domain: &str,
        query_type: RecordType,
        strategy: QueryStrategy,
    ) -> Result<Message> {
        debug!("🔍 DNS查询: {} {} (策略: {:?})", domain, query_type, strategy);

        // 根据域名分类选择合适的DNS服务器
        let category = self.determine_category_from_domain(domain);

        // 创建DnsQuery
        let dns_query = match query_type {
            RecordType::A => DnsQuery::a(domain.to_string()),
            RecordType::AAAA => DnsQuery::aaaa(domain.to_string()),
            RecordType::CNAME => DnsQuery::new(domain.to_string(), super::resolver::QueryType::CNAME),
            RecordType::MX => DnsQuery::new(domain.to_string(), super::resolver::QueryType::MX),
            RecordType::TXT => DnsQuery::new(domain.to_string(), super::resolver::QueryType::TXT),
            _ => DnsQuery::a(domain.to_string()), // 默认使用A记录查询
        };

        // 执行查询
        match self.query_with_strategy(&dns_query, &category, &strategy).await {
            Ok(query_result) => {
                // 将DnsResponse转换为trust_dns_proto::Message
                self.convert_to_message(&query_result.response, domain, query_type)
            }
            Err(e) => {
                warn!("DNS查询失败: {} {} - {}", domain, query_type, e);

                // 创建SERVFAIL响应
                let mut response = Message::new();
                response.set_id(12345);
                response.set_response_code(ResponseCode::ServFail);

                // 添加查询部分
                let name = Name::from_ascii(domain)?;
                let query = trust_dns_proto::op::Query::query(name, query_type);
                response.add_query(query);

                Ok(response)
            }
        }
    }

    /// 执行DNS查询（原有方法）
    pub async fn query_legacy(
        &self,
        query: &DnsQuery,
        category: &DomainCategory,
    ) -> Result<QueryResult> {
        self.query_with_strategy(query, category, &self.default_strategy).await
    }

    /// 使用指定策略执行DNS查询
    pub async fn query_with_strategy(
        &self,
        query: &DnsQuery,
        category: &DomainCategory,
        strategy: &QueryStrategy,
    ) -> Result<QueryResult> {
        debug!("🔍 DNS查询: {} ({:?}) 使用策略 {:?}", query.domain, category, strategy);

        let start_time = Instant::now();
        let servers = self.get_suitable_servers(category).await;

        if servers.is_empty() {
            return Err(anyhow::anyhow!("没有可用的DNS服务器"));
        }

        let result = match strategy {
            QueryStrategy::FastestResponse => self.query_fastest(&servers, query).await,
            QueryStrategy::Concurrent => self.query_concurrent(&servers, query).await,
            QueryStrategy::RoundRobin => self.query_round_robin(&servers, query).await,
            QueryStrategy::Weighted => self.query_weighted(&servers, query).await,
            QueryStrategy::Failover => self.query_failover(&servers, query).await,
        };

        // 更新统计信息
        let elapsed = start_time.elapsed();
        self.update_stats(&result, elapsed).await;

        result
    }

    /// 获取适合指定分类的服务器
    async fn get_suitable_servers(&self, category: &DomainCategory) -> Vec<UpstreamDnsServer> {
        let servers = self.servers.read().await;
        let suitable_servers: Vec<_> = servers
            .iter()
            .filter(|s| s.supports_category(category))
            .cloned()
            .collect();

        // 如果没有健康的服务器，返回所有支持该分类的服务器（允许尝试）
        let healthy_servers: Vec<_> = suitable_servers
            .iter()
            .filter(|s| s.is_healthy())
            .cloned()
            .collect();

        if healthy_servers.is_empty() {
            debug!("没有健康的服务器，使用所有支持分类 {:?} 的服务器", category);
            suitable_servers
        } else {
            healthy_servers
        }
    }

    /// 最快响应策略
    async fn query_fastest(
        &self,
        servers: &[UpstreamDnsServer],
        query: &DnsQuery,
    ) -> Result<QueryResult> {
        debug!("⚡ 使用最快响应策略查询 {} 个服务器", servers.len());

        let futures: Vec<_> = servers
            .iter()
            .map(|server| async {
                let result = self.resolver.query(query, server.address).await;
                (server.name.clone(), result)
            })
            .collect();

        // 等待第一个成功的响应
        let results = futures::future::join_all(futures).await;

        for (server_name, result) in results {
            if let Ok(response) = result {
                return Ok(QueryResult {
                    response,
                    server: server_name,
                    strategy: QueryStrategy::FastestResponse,
                });
            }
        }

        Err(anyhow::anyhow!("所有DNS服务器查询失败"))
    }

    /// 并发查询策略
    async fn query_concurrent(
        &self,
        servers: &[UpstreamDnsServer],
        query: &DnsQuery,
    ) -> Result<QueryResult> {
        debug!("🔄 使用并发查询策略查询 {} 个服务器", servers.len());

        let futures: Vec<_> = servers
            .iter()
            .map(|server| async {
                let result = self.resolver.query(query, server.address).await;
                (server.clone(), result)
            })
            .collect();

        let results = futures::future::join_all(futures).await;

        // 选择最佳响应（优先级：成功 > 响应时间 > 权重）
        let mut best_result: Option<(UpstreamDnsServer, DnsResponse)> = None;

        for (server, result) in results {
            if let Ok(response) = result {
                match &best_result {
                    None => best_result = Some((server, response)),
                    Some((best_server, best_response)) => {
                        // 比较响应质量
                        if self.is_better_response(&server, &response, best_server, best_response) {
                            best_result = Some((server, response));
                        }
                    }
                }
            }
        }

        match best_result {
            Some((server, response)) => Ok(QueryResult {
                response,
                server: server.name,
                strategy: QueryStrategy::Concurrent,
            }),
            None => Err(anyhow::anyhow!("所有DNS服务器查询失败")),
        }
    }

    /// 轮询策略
    async fn query_round_robin(
        &self,
        servers: &[UpstreamDnsServer],
        query: &DnsQuery,
    ) -> Result<QueryResult> {
        debug!("🔄 使用轮询策略查询");

        let mut counter = self.round_robin_counter.write().await;
        let server_index = *counter % servers.len();
        *counter = (*counter + 1) % servers.len();
        drop(counter);

        let server = &servers[server_index];
        let response = self.resolver.query(query, server.address).await?;

        Ok(QueryResult {
            response,
            server: server.name.clone(),
            strategy: QueryStrategy::RoundRobin,
        })
    }

    /// 权重策略
    async fn query_weighted(
        &self,
        servers: &[UpstreamDnsServer],
        query: &DnsQuery,
    ) -> Result<QueryResult> {
        debug!("⚖️ 使用权重策略查询");

        // 计算总权重
        let total_weight: u32 = servers.iter().map(|s| s.weight).sum();
        if total_weight == 0 {
            return Err(anyhow::anyhow!("所有服务器权重为0"));
        }

        // 随机选择
        let random_weight = rand::random::<u32>() % total_weight;
        let mut current_weight = 0;

        for server in servers {
            current_weight += server.weight;
            if random_weight < current_weight {
                let response = self.resolver.query(query, server.address).await?;
                return Ok(QueryResult {
                    response,
                    server: server.name.clone(),
                    strategy: QueryStrategy::Weighted,
                });
            }
        }

        Err(anyhow::anyhow!("权重选择失败"))
    }

    /// 故障转移策略
    async fn query_failover(
        &self,
        servers: &[UpstreamDnsServer],
        query: &DnsQuery,
    ) -> Result<QueryResult> {
        debug!("🔄 使用故障转移策略查询");

        // 按优先级排序的服务器
        let mut sorted_servers = servers.to_vec();
        sorted_servers.sort_by_key(|s| s.priority);

        for server in sorted_servers {
            match self.resolver.query(query, server.address).await {
                Ok(response) => {
                    return Ok(QueryResult {
                        response,
                        server: server.name,
                        strategy: QueryStrategy::Failover,
                    });
                }
                Err(e) => {
                    warn!("DNS服务器 {} 查询失败: {}", server.name, e);
                    continue;
                }
            }
        }

        Err(anyhow::anyhow!("所有DNS服务器故障转移失败"))
    }

    /// 比较响应质量
    fn is_better_response(
        &self,
        server: &UpstreamDnsServer,
        response: &DnsResponse,
        best_server: &UpstreamDnsServer,
        best_response: &DnsResponse,
    ) -> bool {
        // 优先级：权威响应 > 响应时间 > 服务器权重
        if response.authoritative && !best_response.authoritative {
            return true;
        }

        if response.response_time < best_response.response_time {
            return true;
        }

        if response.response_time == best_response.response_time && server.weight > best_server.weight {
            return true;
        }

        false
    }

    /// 更新统计信息
    async fn update_stats(&self, result: &Result<QueryResult>, elapsed: Duration) {
        let mut stats = self.stats.write().await;
        stats.total_queries += 1;

        match result {
            Ok(query_result) => {
                stats.successful_queries += 1;

                // 更新服务器统计
                if let Some(server_stats) = stats.server_stats.get_mut(&query_result.server) {
                    server_stats.query_count += 1;
                    server_stats.success_count += 1;

                    // 更新平均响应时间
                    let current_avg = server_stats.avg_response_time.as_millis() as f64;
                    let new_response = query_result.response.response_time.as_millis() as f64;
                    let new_avg = (current_avg * (server_stats.query_count - 1) as f64 + new_response) / server_stats.query_count as f64;
                    server_stats.avg_response_time = Duration::from_millis(new_avg as u64);
                }
            }
            Err(_) => {
                stats.failed_queries += 1;
            }
        }

        // 更新总体平均响应时间
        let current_avg = stats.avg_response_time.as_millis() as f64;
        let new_response = elapsed.as_millis() as f64;
        let new_avg = (current_avg * (stats.total_queries - 1) as f64 + new_response) / stats.total_queries as f64;
        stats.avg_response_time = Duration::from_millis(new_avg as u64);
    }

    /// 获取统计信息
    pub async fn get_stats(&self) -> UpstreamStats {
        self.stats.read().await.clone()
    }

    /// 重置统计信息
    pub async fn reset_stats(&self) {
        let mut stats = self.stats.write().await;
        stats.total_queries = 0;
        stats.successful_queries = 0;
        stats.failed_queries = 0;
        stats.avg_response_time = Duration::from_millis(0);
        stats.server_stats.clear();
    }

    /// 根据域名确定分类（简单实现）
    fn determine_category_from_domain(&self, domain: &str) -> DomainCategory {
        // 简单的域名分类逻辑
        let domain_lower = domain.to_lowercase();

        // 中国域名
        if domain_lower.ends_with(".cn") ||
           domain_lower.contains("baidu") ||
           domain_lower.contains("qq.com") ||
           domain_lower.contains("taobao") ||
           domain_lower.contains("alipay") {
            return DomainCategory::Direct;
        }

        // 国外域名
        if domain_lower.contains("google") ||
           domain_lower.contains("facebook") ||
           domain_lower.contains("twitter") ||
           domain_lower.contains("github") ||
           domain_lower.contains("youtube") {
            return DomainCategory::Proxy;
        }

        // 默认分类
        DomainCategory::Default
    }

    /// 将DnsResponse转换为trust_dns_proto::Message
    fn convert_to_message(&self, dns_response: &DnsResponse, domain: &str, query_type: RecordType) -> Result<Message> {
        use trust_dns_proto::rr::{Record, RData};
        use std::net::{Ipv4Addr, Ipv6Addr};

        let mut message = Message::new();
        message.set_id(12345); // 临时ID
        message.set_response_code(ResponseCode::NoError);
        message.set_recursion_available(true);

        // 添加查询部分
        let name = Name::from_ascii(domain)?;
        let query = trust_dns_proto::op::Query::query(name.clone(), query_type);
        message.add_query(query);

        // 添加答案记录
        for record in &dns_response.records {
            match query_type {
                RecordType::A => {
                    if let Ok(ipv4) = record.value.parse::<Ipv4Addr>() {
                        let rdata = RData::A(trust_dns_proto::rr::rdata::A(ipv4));
                        let dns_record = Record::from_rdata(name.clone(), 300, rdata);
                        message.add_answer(dns_record);
                    }
                }
                RecordType::AAAA => {
                    if let Ok(ipv6) = record.value.parse::<Ipv6Addr>() {
                        let rdata = RData::AAAA(trust_dns_proto::rr::rdata::AAAA(ipv6));
                        let dns_record = Record::from_rdata(name.clone(), 300, rdata);
                        message.add_answer(dns_record);
                    }
                }
                RecordType::CNAME => {
                    if let Ok(cname) = Name::from_ascii(&record.value) {
                        let rdata = RData::CNAME(trust_dns_proto::rr::rdata::CNAME(cname));
                        let dns_record = Record::from_rdata(name.clone(), 300, rdata);
                        message.add_answer(dns_record);
                    }
                }
                _ => {
                    // 对于其他类型，尝试解析为A记录
                    if let Ok(ipv4) = record.value.parse::<Ipv4Addr>() {
                        let rdata = RData::A(trust_dns_proto::rr::rdata::A(ipv4));
                        let dns_record = Record::from_rdata(name.clone(), 300, rdata);
                        message.add_answer(dns_record);
                    }
                }
            }
        }

        debug!("转换DNS响应: {} -> {} 条记录", domain, message.answers().len());
        Ok(message)
    }
}

impl Default for UpstreamDnsManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upstream::resolver::QueryType;

    #[tokio::test]
    async fn test_manager_creation() {
        let manager = UpstreamDnsManager::new();
        let servers = manager.get_servers().await;
        assert_eq!(servers.len(), 0);

        let stats = manager.get_stats().await;
        assert_eq!(stats.total_queries, 0);
        assert_eq!(stats.successful_queries, 0);
    }

    #[tokio::test]
    async fn test_add_remove_servers() {
        let manager = UpstreamDnsManager::new();

        // 添加服务器
        let server = UpstreamDnsServer::new("Test DNS".to_string(), "8.8.8.8:53".parse().unwrap())
            .with_weight(80)
            .with_priority(10);

        manager.add_server(server).await;

        let servers = manager.get_servers().await;
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "Test DNS");
        assert_eq!(servers[0].weight, 80);

        // 移除服务器
        manager.remove_server("Test DNS").await;
        let servers = manager.get_servers().await;
        assert_eq!(servers.len(), 0);
    }

    #[tokio::test]
    async fn test_load_default_servers() {
        let manager = UpstreamDnsManager::new();
        manager.load_default_servers().await.unwrap();

        let servers = manager.get_servers().await;
        assert!(servers.len() > 0);

        // 检查是否有中国DNS服务器
        let china_servers: Vec<_> = servers.iter()
            .filter(|s| s.supports_category(&DomainCategory::Direct))
            .collect();
        assert!(china_servers.len() > 0);

        // 检查是否有国外DNS服务器
        let foreign_servers: Vec<_> = servers.iter()
            .filter(|s| s.supports_category(&DomainCategory::Proxy))
            .collect();
        assert!(foreign_servers.len() > 0);

        info!("加载了 {} 个默认DNS服务器", servers.len());
    }

    #[tokio::test]
    async fn test_server_category_support() {
        let server = UpstreamDnsServer::new("Test DNS".to_string(), "8.8.8.8:53".parse().unwrap())
            .with_categories(vec![DomainCategory::Direct, DomainCategory::Proxy]);

        assert!(server.supports_category(&DomainCategory::Direct));
        assert!(server.supports_category(&DomainCategory::Proxy));
        assert!(!server.supports_category(&DomainCategory::Block));

        // 测试默认分类支持
        let default_server = UpstreamDnsServer::new("Default DNS".to_string(), "1.1.1.1:53".parse().unwrap())
            .with_categories(vec![DomainCategory::Default]);

        assert!(default_server.supports_category(&DomainCategory::Direct)); // Default支持所有分类
    }

    #[tokio::test]
    async fn test_server_stats_update() {
        let mut server = UpstreamDnsServer::new("Test DNS".to_string(), "8.8.8.8:53".parse().unwrap());

        // 初始状态
        assert_eq!(server.success_count, 0);
        assert_eq!(server.failure_count, 0);
        assert_eq!(server.success_rate(), 0.0);
        assert_eq!(server.health_status, HealthStatus::Unknown);

        // 更新成功统计
        server.update_stats(true, Duration::from_millis(50));
        assert_eq!(server.success_count, 1);
        assert_eq!(server.success_rate(), 1.0);
        assert_eq!(server.health_status, HealthStatus::Healthy);

        // 更新失败统计
        server.update_stats(false, Duration::from_millis(100));
        assert_eq!(server.failure_count, 1);
        assert_eq!(server.success_rate(), 0.5);
        assert_eq!(server.health_status, HealthStatus::Unknown);
    }

    #[tokio::test]
    async fn test_dns_query_strategies() {
        let manager = UpstreamDnsManager::new();
        manager.load_default_servers().await.unwrap();

        let query = DnsQuery::a("test.example.com".to_string());

        // 测试不同的查询策略
        let strategies = vec![
            QueryStrategy::FastestResponse,
            QueryStrategy::Concurrent,
            QueryStrategy::RoundRobin,
            QueryStrategy::Weighted,
            QueryStrategy::Failover,
        ];

        for strategy in strategies {
            let result = manager.query_with_strategy(&query, &DomainCategory::Default, &strategy).await;

            match result {
                Ok(query_result) => {
                    info!("策略 {:?} 查询成功: {} -> {}",
                          strategy, query_result.server, query_result.response.records.len());
                    assert!(!query_result.server.is_empty());
                    assert_eq!(query_result.strategy, strategy);
                }
                Err(e) => {
                    warn!("策略 {:?} 查询失败: {}", strategy, e);
                }
            }
        }
    }

    #[tokio::test]
    async fn test_query_with_category() {
        let manager = UpstreamDnsManager::new();
        manager.load_default_servers().await.unwrap();

        // 测试直连域名查询
        let direct_query = DnsQuery::a("baidu.com".to_string());
        let result = manager.query(&direct_query, &DomainCategory::Direct).await;

        if let Ok(query_result) = result {
            info!("直连域名查询成功: {} -> {} 记录",
                  query_result.server, query_result.response.records.len());
            assert!(query_result.response.has_records());
        }

        // 测试代理域名查询
        let proxy_query = DnsQuery::a("google.com".to_string());
        let result = manager.query(&proxy_query, &DomainCategory::Proxy).await;

        if let Ok(query_result) = result {
            info!("代理域名查询成功: {} -> {} 记录",
                  query_result.server, query_result.response.records.len());
            assert!(query_result.response.has_records());
        }
    }

    #[tokio::test]
    async fn test_manager_stats() {
        let manager = UpstreamDnsManager::new();
        manager.load_default_servers().await.unwrap();

        let query = DnsQuery::a("test.example.com".to_string());

        // 执行一些查询
        let result1 = manager.query(&query, &DomainCategory::Default).await;
        let result2 = manager.query(&query, &DomainCategory::Default).await;

        info!("查询结果1: {:?}", result1.is_ok());
        info!("查询结果2: {:?}", result2.is_ok());

        let stats = manager.get_stats().await;
        info!("管理器统计: {} 次查询, {} 次成功",
              stats.total_queries, stats.successful_queries);

        // 至少应该有查询记录（无论成功还是失败）
        assert!(stats.total_queries >= 2);

        // 重置统计
        manager.reset_stats().await;
        let reset_stats = manager.get_stats().await;
        assert_eq!(reset_stats.total_queries, 0);
    }
}
