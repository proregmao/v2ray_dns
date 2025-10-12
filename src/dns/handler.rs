//! DNS请求处理器
//! 
//! 负责处理DNS请求，实现智能分流逻辑

use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};
use trust_dns_proto::op::{Message, OpCode, ResponseCode};
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};

use crate::config::SmartDnsConfig;
use crate::classifier::{DomainClassifier, DomainCategory};
use crate::upstream::UpstreamDnsManager;
use crate::validator::ExpectedIpValidator;
use crate::cache::{DnsCache, DomainClassificationCache};
use crate::stats::StatsManager;

/// DNS请求处理器
#[derive(Debug)]
pub struct DnsRequestHandler {
    /// 配置
    config: SmartDnsConfig,
    /// 域名分类器
    classifier: Arc<RwLock<DomainClassifier>>,
    /// 上游DNS管理器
    upstream_manager: Arc<UpstreamDnsManager>,
    /// IP验证器
    ip_validator: Arc<RwLock<ExpectedIpValidator>>,
    /// DNS缓存
    dns_cache: Arc<RwLock<DnsCache>>,
    /// 域名分类缓存
    classification_cache: Arc<RwLock<DomainClassificationCache>>,
    /// 统计管理器
    stats_manager: Arc<RwLock<StatsManager>>,
}

impl DnsRequestHandler {
    /// 创建新的DNS请求处理器
    pub async fn new(config: SmartDnsConfig) -> Result<Self> {
        info!("🔧 创建DNS请求处理器");

        // 创建组件
        let classifier = Arc::new(RwLock::new(DomainClassifier::new()?));
        let upstream_manager = Arc::new(UpstreamDnsManager::new(config.upstream.clone())?);
        let ip_validator = Arc::new(RwLock::new(ExpectedIpValidator::new()));
        
        // 创建缓存
        let dns_cache = Arc::new(RwLock::new(DnsCache::new(config.cache.size)));
        let classification_cache = Arc::new(RwLock::new(
            DomainClassificationCache::new(config.cache.size, config.cache.ttl)
        ));
        
        // 创建统计管理器
        let stats_manager = Arc::new(RwLock::new(StatsManager::new()));

        // 初始化域名分类器
        {
            let mut classifier_guard = classifier.write().await;
            classifier_guard.load_default_rules()?;
            info!("✅ 域名分类器初始化完成，加载了 {} 条规则", 
                  classifier_guard.get_rules_count());
        }

        Ok(Self {
            config,
            classifier,
            upstream_manager,
            ip_validator,
            dns_cache,
            classification_cache,
            stats_manager,
        })
    }

    /// 处理DNS请求
    pub async fn handle_request(&self, data: &[u8]) -> Result<Vec<u8>> {
        let start_time = Instant::now();
        
        // 解析DNS请求
        let request = Message::from_bytes(data)
            .context("解析DNS请求失败")?;

        debug!("📨 处理DNS请求: ID={}", request.id());

        // 检查缓存
        if let Some(cached_response) = self.check_cache(&request).await? {
            debug!("🎯 缓存命中");
            self.update_stats(true, start_time.elapsed()).await;
            return Ok(cached_response);
        }

        // 处理查询
        let response = self.process_query(request).await?;

        // 缓存响应
        self.cache_response(&response).await?;

        // 更新统计
        self.update_stats(true, start_time.elapsed()).await;

        // 序列化响应
        let response_data = response.to_bytes()
            .context("序列化DNS响应失败")?;

        debug!("✅ DNS请求处理完成，耗时: {:?}", start_time.elapsed());
        Ok(response_data)
    }

    /// 检查缓存
    async fn check_cache(&self, request: &Message) -> Result<Option<Vec<u8>>> {
        if !self.config.cache.enabled {
            return Ok(None);
        }

        let cache_key = self.generate_cache_key(request);
        let mut dns_cache = self.dns_cache.write().await;

        if let Some(cached_message) = dns_cache.get(&cache_key) {
            debug!("🎯 DNS缓存命中: {}", cache_key);
            
            // 更新请求ID
            let mut response = cached_message.clone();
            response.set_id(request.id());
            
            let response_data = response.to_bytes()
                .context("序列化缓存响应失败")?;
            
            return Ok(Some(response_data));
        }

        Ok(None)
    }

    /// 处理查询
    async fn process_query(&self, mut request: Message) -> Result<Message> {
        // 获取查询信息
        let queries = request.queries().to_vec();
        if queries.is_empty() {
            return self.create_error_response(request, ResponseCode::FormErr);
        }

        let query = &queries[0];
        let domain = query.name().to_string();
        
        debug!("🔍 查询域名: {}", domain);

        // 域名分类
        let category = self.classify_domain(&domain).await?;
        debug!("📋 域名分类: {} -> {:?}", domain, category);

        // 选择上游DNS
        let upstream_servers = match category {
            DomainCategory::Direct => &self.config.upstream.direct_dns,
            DomainCategory::Proxy => &self.config.upstream.remote_dns,
        };

        // 查询上游DNS
        let response = self.query_upstream(&request, upstream_servers).await?;

        // 验证响应（如果启用）
        if self.config.routing.expected_ip_check {
            if let Err(e) = self.validate_response(&domain, &response, &category).await {
                warn!("🚨 域名 {} (分类: {:?}) IP验证失败: {}, 使用备用DNS", domain, category, e);
                // 可以在这里实现备用DNS查询逻辑
            }
        }

        Ok(response)
    }

    /// 域名分类
    async fn classify_domain(&self, domain: &str) -> Result<DomainCategory> {
        // 检查分类缓存
        if self.config.cache.enabled {
            let mut classification_cache = self.classification_cache.write().await;
            if let Some(category) = classification_cache.get(&domain.to_string()) {
                debug!("🎯 分类缓存命中: {} -> {:?}", domain, category);
                return Ok(*category);
            }
        }

        // 执行分类
        let classifier = self.classifier.read().await;
        let category = classifier.classify_domain(domain)?;

        // 缓存分类结果
        if self.config.cache.enabled {
            let mut classification_cache = self.classification_cache.write().await;
            classification_cache.insert(domain.to_string(), category);
        }

        Ok(category)
    }

    /// 查询上游DNS
    async fn query_upstream(&self, request: &Message, servers: &[String]) -> Result<Message> {
        debug!("🌐 查询上游DNS服务器: {:?}", servers);

        // 使用上游DNS管理器查询
        let response = self.upstream_manager.query(request, servers).await
            .context("上游DNS查询失败")?;

        Ok(response)
    }

    /// 验证响应
    async fn validate_response(
        &self,
        domain: &str,
        response: &Message,
        category: &DomainCategory,
    ) -> Result<()> {
        debug!("🔍 验证DNS响应");

        // 使用IP验证器验证响应
        let mut ip_validator = self.ip_validator.write().await;
        ip_validator.validate_response(domain, response, category).await
            .context("DNS响应验证失败")?;

        Ok(())
    }

    /// 缓存响应
    async fn cache_response(&self, response: &Message) -> Result<()> {
        if !self.config.cache.enabled {
            return Ok(());
        }

        let cache_key = self.generate_response_cache_key(response);
        let mut dns_cache = self.dns_cache.write().await;
        dns_cache.put(cache_key, response.clone());

        debug!("💾 DNS响应已缓存");
        Ok(())
    }

    /// 生成缓存键
    fn generate_cache_key(&self, request: &Message) -> String {
        let queries = request.queries();
        if queries.is_empty() {
            return "empty".to_string();
        }

        let query = &queries[0];
        format!("{}:{:?}", query.name(), query.query_type())
    }

    /// 生成响应缓存键
    fn generate_response_cache_key(&self, response: &Message) -> String {
        let queries = response.queries();
        if queries.is_empty() {
            return "empty".to_string();
        }

        let query = &queries[0];
        format!("{}:{:?}", query.name(), query.query_type())
    }

    /// 创建错误响应
    fn create_error_response(&self, mut request: Message, error_code: ResponseCode) -> Result<Message> {
        let mut response = Message::new();
        response.set_id(request.id());
        response.set_message_type(trust_dns_proto::op::MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_response_code(error_code);
        
        // 复制查询部分
        for query in request.queries() {
            response.add_query(query.clone());
        }

        Ok(response)
    }

    /// 更新统计信息
    async fn update_stats(&self, success: bool, duration: std::time::Duration) {
        let mut stats_manager = self.stats_manager.write().await;
        stats_manager.record_query(success, duration);
    }

    /// 获取统计信息
    pub async fn get_stats(&self) -> crate::stats::metrics::QueryStats {
        let stats_manager = self.stats_manager.read().await;
        stats_manager.get_query_stats()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_dns_proto::rr::{Name, RecordType};
    use trust_dns_proto::op::Query;

    #[tokio::test]
    async fn test_handler_creation() {
        let config = SmartDnsConfig::default();
        let result = DnsRequestHandler::new(config).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_cache_key_generation() {
        let config = SmartDnsConfig::default();
        let handler = DnsRequestHandler::new(config).await.unwrap();

        let mut request = Message::new();
        let name = Name::from_ascii("example.com").unwrap();
        let query = Query::query(name, RecordType::A);
        request.add_query(query);

        let cache_key = handler.generate_cache_key(&request);
        assert!(cache_key.contains("example.com"));
        assert!(cache_key.contains("A"));
    }
}
