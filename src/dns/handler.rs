//! DNS请求处理器
//!
//! 处理DNS查询请求，集成域名分类、缓存、上游DNS查询等功能

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use tracing::{debug, info, warn, error};
use trust_dns_proto::op::{Message, Query, ResponseCode};
use trust_dns_proto::rr::{Name, RecordType, RData, Record};
use trust_dns_server::server::RequestInfo;

use crate::cache::{DnsCache, DomainClassificationCache};
use crate::classifier::{DomainClassifier, DomainCategory, ClassificationResult};
use crate::upstream::{UpstreamDnsManager, QueryStrategy};
use crate::validator::ExpectedIpValidator;

// 临时定义RoutingStats，后续需要实现
#[derive(Debug)]
pub struct RoutingStats {
    // TODO: 实现统计字段
}

impl RoutingStats {
    pub fn new() -> Self {
        Self {}
    }
}

/// DNS请求处理器
pub struct DnsRequestHandler {
    /// 域名分类器
    domain_classifier: Arc<tokio::sync::Mutex<DomainClassifier>>,
    /// 域名分类缓存
    classification_cache: Arc<DomainClassificationCache>,
    /// DNS查询缓存
    dns_cache: Arc<DnsCache>,
    /// 上游DNS管理器
    upstream_manager: Arc<UpstreamDnsManager>,
    /// IP验证器
    ip_validator: Arc<tokio::sync::Mutex<ExpectedIpValidator>>,
    /// 路由统计
    stats: Arc<tokio::sync::Mutex<RoutingStats>>,
}

impl DnsRequestHandler {
    /// 创建新的DNS请求处理器
    pub fn new(
        domain_classifier: Arc<tokio::sync::Mutex<DomainClassifier>>,
        classification_cache: Arc<DomainClassificationCache>,
        dns_cache: Arc<DnsCache>,
        upstream_manager: Arc<UpstreamDnsManager>,
        ip_validator: Arc<tokio::sync::Mutex<ExpectedIpValidator>>,
        stats: Arc<tokio::sync::Mutex<RoutingStats>>,
    ) -> Self {
        info!("创建DNS请求处理器");
        Self {
            domain_classifier,
            classification_cache,
            dns_cache,
            upstream_manager,
            ip_validator,
            stats,
        }
    }

    /// 处理DNS查询请求
    pub async fn handle_request(
        &self,
        request: &Message,
        _request_info: &RequestInfo<'_>,
    ) -> Result<Message> {
        let start_time = Instant::now();

        // 解析查询
        let query = match request.queries().first() {
            Some(query) => query,
            None => {
                warn!("收到空查询请求");
                return self.create_error_response(request, ResponseCode::FormErr);
            }
        };

        let domain = query.name().to_string();
        let query_type = query.query_type();

        debug!("处理DNS查询: {} {}", domain, query_type);

        // 1. 检查DNS缓存
        if let Some(cached_response) = self.check_dns_cache(&domain, &query_type.to_string()).await {
            debug!("DNS缓存命中: {}", domain);
            return self.parse_cached_response(request, &cached_response);
        }

        // 2. 域名分类
        let classification = self.classify_domain(&domain).await?;
        debug!("域名分类结果: {} -> {:?}", domain, classification.category);

        // 3. 选择上游DNS策略
        let query_strategy = self.select_query_strategy(&classification);

        // 4. 查询上游DNS
        let upstream_response = self.query_upstream(&domain, query_type, query_strategy).await?;

        // 5. 验证响应IP
        if let Some(validated_response) = self.validate_response(&domain, &upstream_response, &classification).await? {
            // 6. 缓存结果
            self.cache_response(&domain, &query_type.to_string(), &validated_response).await;

            // 7. 更新统计
            self.update_stats(&domain, &classification, start_time.elapsed()).await;

            return Ok(validated_response);
        }

        // 如果验证失败，返回错误
        warn!("DNS响应验证失败: {}", domain);
        self.create_error_response(request, ResponseCode::ServFail)
    }

    /// 检查DNS缓存
    async fn check_dns_cache(&self, domain: &str, query_type: &str) -> Option<String> {
        self.dns_cache.get(domain, query_type)
    }

    /// 域名分类
    async fn classify_domain(&self, domain: &str) -> Result<ClassificationResult> {
        // 先检查分类缓存
        if let Some(cached_result) = self.classification_cache.get(domain) {
            debug!("域名分类缓存命中: {}", domain);
            return Ok(cached_result);
        }

        // 使用分类器进行分类
        let mut classifier = self.domain_classifier.lock().await;
        let result = classifier.classify(domain)?;

        // 缓存分类结果
        self.classification_cache.put(domain.to_string(), result.clone());

        Ok(result)
    }

    /// 选择查询策略
    fn select_query_strategy(&self, classification: &ClassificationResult) -> QueryStrategy {
        match classification.category {
            DomainCategory::Direct => {
                // 国内域名使用国内DNS
                QueryStrategy::Weighted
            }
            DomainCategory::Proxy => {
                // 国外域名使用国外DNS
                QueryStrategy::FastestResponse
            }
            DomainCategory::Block => {
                // 阻断域名使用最快响应
                QueryStrategy::FastestResponse
            }
            DomainCategory::Default => {
                // 默认使用并发查询
                QueryStrategy::Concurrent
            }
        }
    }

    /// 查询上游DNS
    async fn query_upstream(
        &self,
        domain: &str,
        query_type: RecordType,
        strategy: QueryStrategy,
    ) -> Result<Message> {
        debug!("查询上游DNS: {} {} (策略: {:?})", domain, query_type, strategy);

        // 使用上游DNS管理器进行真实查询
        match self.upstream_manager.query(domain, query_type, strategy).await {
            Ok(response) => {
                debug!("上游DNS查询成功: {} {}", domain, query_type);
                Ok(response)
            }
            Err(e) => {
                warn!("上游DNS查询失败: {} {} - {}", domain, query_type, e);

                // 如果查询失败，创建一个SERVFAIL响应
                let mut response = Message::new();
                response.set_id(12345); // 临时ID
                response.set_response_code(ResponseCode::ServFail);

                // 添加查询部分
                let name = Name::from_ascii(domain)?;
                let query = Query::query(name, query_type);
                response.add_query(query);

                Ok(response)
            }
        }
    }

    /// 验证响应IP
    async fn validate_response(
        &self,
        domain: &str,
        response: &Message,
        classification: &ClassificationResult,
    ) -> Result<Option<Message>> {
        // 提取响应中的IP地址
        let ips = self.extract_ips_from_response(response);

        if ips.is_empty() {
            debug!("响应中没有IP地址: {}", domain);
            return Ok(Some(response.clone()));
        }

        // 验证IP地址
        for ip in &ips {
            let mut validator = self.ip_validator.lock().await;
            let validation_result = validator.validate(domain, *ip, classification.category.clone())?;
            if !validation_result.is_valid {
                warn!("IP验证失败: {} -> {} ({})", domain, ip, validation_result.reason);
                return Ok(None);
            }
        }

        debug!("IP验证通过: {} -> {:?}", domain, ips);
        Ok(Some(response.clone()))
    }

    /// 从响应中提取IP地址
    fn extract_ips_from_response(&self, response: &Message) -> Vec<IpAddr> {
        let mut ips = Vec::new();

        for answer in response.answers() {
            match answer.data() {
                Some(RData::A(ipv4)) => {
                    ips.push(IpAddr::V4(ipv4.0));
                }
                Some(RData::AAAA(ipv6)) => {
                    ips.push(IpAddr::V6(ipv6.0));
                }
                _ => {}
            }
        }

        ips
    }

    /// 缓存响应
    async fn cache_response(&self, domain: &str, query_type: &str, response: &Message) {
        // 将响应序列化为字符串进行缓存
        // 这里简化处理，实际应该序列化整个响应
        let response_data = format!("cached_response_{}_{}", domain, query_type);
        self.dns_cache.put(domain.to_string(), query_type.to_string(), response_data);
        debug!("缓存DNS响应: {} {}", domain, query_type);
    }

    /// 解析缓存的响应
    fn parse_cached_response(&self, request: &Message, cached_data: &str) -> Result<Message> {
        // 这里简化处理，实际应该反序列化缓存的响应
        let mut response = Message::new();
        response.set_id(request.id());
        response.set_response_code(ResponseCode::NoError);
        response.set_recursion_desired(request.recursion_desired());
        response.set_recursion_available(true);

        debug!("返回缓存响应: {}", cached_data);
        Ok(response)
    }

    /// 更新统计信息
    async fn update_stats(
        &self,
        domain: &str,
        classification: &ClassificationResult,
        duration: std::time::Duration,
    ) {
        let mut stats = self.stats.lock().await;
        // 这里需要根据实际的RoutingStats实现进行调整
        debug!("更新统计: {} {:?} {:?}", domain, classification.category, duration);
    }

    /// 创建错误响应
    fn create_error_response(&self, request: &Message, error_code: ResponseCode) -> Result<Message> {
        let mut response = Message::new();
        response.set_id(request.id());
        response.set_response_code(error_code);
        response.set_recursion_desired(request.recursion_desired());

        // 复制查询部分
        for query in request.queries() {
            response.add_query(query.clone());
        }

        Ok(response)
    }
}
