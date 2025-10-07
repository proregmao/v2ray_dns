//! 分类规则定义
//!
//! 定义域名分类规则和结果结构

use serde::{Deserialize, Serialize};

use super::domain_classifier::{DomainCategory, MatchRule};

/// 分类规则
///
/// 定义如何匹配和分类域名
#[derive(Debug, Clone)]
pub struct ClassificationRule {
    /// 规则名称
    pub name: String,
    /// 匹配规则
    pub match_rule: MatchRule,
    /// 分类类别
    pub category: DomainCategory,
    /// 优先级（数值越大优先级越高）
    pub priority: u32,
    /// 置信度（0.0-1.0）
    pub confidence: f64,
}

/// 分类结果
///
/// 域名分类的结果信息
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassificationResult {
    /// 域名
    pub domain: String,
    /// 分类类别
    pub category: DomainCategory,
    /// 匹配的规则名称
    pub matched_rule: String,
    /// 置信度
    pub confidence: f64,
}

impl ClassificationRule {
    /// 创建新的分类规则
    pub fn new(
        name: String,
        match_rule: MatchRule,
        category: DomainCategory,
        priority: u32,
        confidence: f64,
    ) -> Self {
        Self {
            name,
            match_rule,
            category,
            priority,
            confidence,
        }
    }

    /// 创建域名精确匹配规则
    pub fn exact_domain(name: String, domain: String, category: DomainCategory, priority: u32) -> Self {
        Self::new(
            name,
            MatchRule::Domain(domain),
            category,
            priority,
            0.95,
        )
    }

    /// 创建域名后缀匹配规则
    pub fn domain_suffix(name: String, suffix: String, category: DomainCategory, priority: u32) -> Self {
        Self::new(
            name,
            MatchRule::DomainSuffix(suffix),
            category,
            priority,
            0.85,
        )
    }

    /// 创建域名关键词匹配规则
    pub fn domain_keyword(name: String, keyword: String, category: DomainCategory, priority: u32) -> Self {
        Self::new(
            name,
            MatchRule::DomainKeyword(keyword),
            category,
            priority,
            0.8,
        )
    }

    /// 创建GeoSite匹配规则
    pub fn geosite(name: String, geosite: String, category: DomainCategory, priority: u32) -> Self {
        Self::new(
            name,
            MatchRule::GeoSite(geosite),
            category,
            priority,
            0.9,
        )
    }
}

impl ClassificationResult {
    /// 创建新的分类结果
    pub fn new(domain: String, category: DomainCategory, matched_rule: String, confidence: f64) -> Self {
        Self {
            domain,
            category,
            matched_rule,
            confidence,
        }
    }

    /// 检查是否为高置信度结果
    pub fn is_high_confidence(&self) -> bool {
        self.confidence >= 0.8
    }

    /// 检查是否为直连域名
    pub fn is_direct(&self) -> bool {
        self.category == DomainCategory::Direct
    }

    /// 检查是否为代理域名
    pub fn is_proxy(&self) -> bool {
        self.category == DomainCategory::Proxy
    }

    /// 检查是否为阻断域名
    pub fn is_blocked(&self) -> bool {
        self.category == DomainCategory::Block
    }
}
