//! 域名分类器
//!
//! 基于v2rayN算法的智能域名分类器，支持多种匹配规则

use anyhow::Result;
use std::collections::HashMap;
use tracing::{debug, info, warn};
use regex::Regex;

use super::{ClassificationRule, ClassificationResult, GeoSiteDatabase};

/// 域名分类类型
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DomainCategory {
    /// 直连域名（国内）
    Direct,
    /// 代理域名（国外）
    Proxy,
    /// 阻断域名
    Block,
    /// 默认处理
    Default,
}

/// 匹配规则类型
#[derive(Debug, Clone)]
pub enum MatchRule {
    /// 精确域名匹配
    Domain(String),
    /// 域名后缀匹配
    DomainSuffix(String),
    /// 域名关键词匹配
    DomainKeyword(String),
    /// 正则表达式匹配
    DomainRegex(Regex),
    /// GeoSite地理标识
    GeoSite(String),
}

/// 域名分类器
///
/// 实现基于v2rayN算法的域名分类功能
pub struct DomainClassifier {
    /// 分类规则列表（按优先级排序）
    rules: Vec<ClassificationRule>,
    /// GeoSite数据库
    geosite_db: GeoSiteDatabase,
    /// 编译后的正则表达式缓存
    regex_cache: HashMap<String, Regex>,
    /// 分类结果缓存
    result_cache: HashMap<String, ClassificationResult>,
    /// 缓存大小限制
    cache_limit: usize,
}

impl DomainClassifier {
    /// 创建新的域名分类器
    pub fn new() -> Result<Self> {
        info!("🧠 初始化域名分类器...");

        Ok(Self {
            rules: Vec::new(),
            geosite_db: GeoSiteDatabase::new(),
            regex_cache: HashMap::new(),
            result_cache: HashMap::new(),
            cache_limit: 10000, // 默认缓存10000个结果
        })
    }

    /// 使用自定义配置创建分类器
    pub fn with_config(cache_limit: usize) -> Result<Self> {
        let mut classifier = Self::new()?;
        classifier.cache_limit = cache_limit;
        Ok(classifier)
    }

    /// 添加分类规则
    pub fn add_rule(&mut self, rule: ClassificationRule) {
        debug!("添加分类规则: {:?}", rule);
        self.rules.push(rule);
        // 按优先级排序（优先级高的在前）
        self.rules.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    /// 批量添加规则
    pub fn add_rules(&mut self, rules: Vec<ClassificationRule>) {
        for rule in rules {
            self.add_rule(rule);
        }
    }

    /// 分类域名
    ///
    /// 根据配置的规则对域名进行分类
    pub fn classify(&mut self, domain: &str) -> Result<ClassificationResult> {
        // 标准化域名（转小写，去除前导点）
        let normalized_domain = self.normalize_domain(domain);

        // 检查缓存
        if let Some(cached_result) = self.result_cache.get(&normalized_domain) {
            debug!("域名分类缓存命中: {} -> {:?}", domain, cached_result.category);
            return Ok(cached_result.clone());
        }

        debug!("开始分类域名: {}", domain);

        // 按优先级遍历规则
        for i in 0..self.rules.len() {
            let rule = &self.rules[i];
            if let Some(result) = self.match_rule(&normalized_domain, rule)? {
                info!("域名 {} 匹配规则: {} -> {:?}", domain, rule.name, result.category);

                // 缓存结果
                self.cache_result(normalized_domain.clone(), result.clone());

                return Ok(result);
            }
        }

        // 没有匹配的规则，返回默认分类
        let default_result = ClassificationResult {
            domain: normalized_domain.clone(),
            category: DomainCategory::Default,
            matched_rule: "default".to_string(),
            confidence: 0.5,
        };

        info!("域名 {} 使用默认分类: {:?}", domain, default_result.category);
        self.cache_result(normalized_domain, default_result.clone());

        Ok(default_result)
    }

    /// 标准化域名
    fn normalize_domain(&self, domain: &str) -> String {
        domain.to_lowercase().trim_start_matches('.').to_string()
    }

    /// 匹配单个规则
    fn match_rule(&self, domain: &str, rule: &ClassificationRule) -> Result<Option<ClassificationResult>> {
        debug!("测试规则: {} 对域名: {}", rule.name, domain);

        let matched = match &rule.match_rule {
            MatchRule::Domain(target) => {
                // 精确域名匹配
                domain == target
            }
            MatchRule::DomainSuffix(suffix) => {
                // 域名后缀匹配
                domain.ends_with(suffix) || domain == suffix.trim_start_matches('.')
            }
            MatchRule::DomainKeyword(keyword) => {
                // 域名关键词匹配
                domain.contains(keyword)
            }
            MatchRule::DomainRegex(regex) => {
                // 正则表达式匹配
                regex.is_match(domain)
            }
            MatchRule::GeoSite(geosite) => {
                // GeoSite地理标识匹配
                self.geosite_db.contains(geosite, domain)?
            }
        };

        if matched {
            debug!("规则匹配成功: {} -> {}", rule.name, domain);
            Ok(Some(ClassificationResult {
                domain: domain.to_string(),
                category: rule.category.clone(),
                matched_rule: rule.name.clone(),
                confidence: rule.confidence,
            }))
        } else {
            Ok(None)
        }
    }

    /// 缓存分类结果
    fn cache_result(&mut self, domain: String, result: ClassificationResult) {
        // 如果缓存已满，清理一半的缓存
        if self.result_cache.len() >= self.cache_limit {
            let keys_to_remove: Vec<String> = self.result_cache
                .keys()
                .take(self.cache_limit / 2)
                .cloned()
                .collect();

            for key in keys_to_remove {
                self.result_cache.remove(&key);
            }

            debug!("清理域名分类缓存，当前大小: {}", self.result_cache.len());
        }

        self.result_cache.insert(domain, result);
    }

    /// 加载默认的v2rayN规则
    pub fn load_default_rules(&mut self) -> Result<()> {
        info!("🔧 加载默认v2rayN分类规则...");

        // 国内域名规则（直连）
        let domestic_rules = vec![
            // 中国顶级域名
            ClassificationRule {
                name: "cn-tld".to_string(),
                match_rule: MatchRule::DomainSuffix(".cn".to_string()),
                category: DomainCategory::Direct,
                priority: 100,
                confidence: 0.9,
            },
            // 常见国内网站
            ClassificationRule {
                name: "baidu".to_string(),
                match_rule: MatchRule::DomainKeyword("baidu".to_string()),
                category: DomainCategory::Direct,
                priority: 90,
                confidence: 0.95,
            },
            ClassificationRule {
                name: "taobao".to_string(),
                match_rule: MatchRule::DomainKeyword("taobao".to_string()),
                category: DomainCategory::Direct,
                priority: 90,
                confidence: 0.95,
            },
            ClassificationRule {
                name: "qq".to_string(),
                match_rule: MatchRule::DomainKeyword("qq".to_string()),
                category: DomainCategory::Direct,
                priority: 90,
                confidence: 0.9,
            },
            // GeoSite规则
            ClassificationRule {
                name: "geosite-cn".to_string(),
                match_rule: MatchRule::GeoSite("cn".to_string()),
                category: DomainCategory::Direct,
                priority: 80,
                confidence: 0.85,
            },
        ];

        // 国外域名规则（代理）
        let foreign_rules = vec![
            // Google服务
            ClassificationRule {
                name: "google".to_string(),
                match_rule: MatchRule::DomainKeyword("google".to_string()),
                category: DomainCategory::Proxy,
                priority: 95,
                confidence: 0.95,
            },
            ClassificationRule {
                name: "youtube".to_string(),
                match_rule: MatchRule::DomainKeyword("youtube".to_string()),
                category: DomainCategory::Proxy,
                priority: 95,
                confidence: 0.95,
            },
            // 社交媒体
            ClassificationRule {
                name: "facebook".to_string(),
                match_rule: MatchRule::DomainKeyword("facebook".to_string()),
                category: DomainCategory::Proxy,
                priority: 95,
                confidence: 0.95,
            },
            ClassificationRule {
                name: "twitter".to_string(),
                match_rule: MatchRule::DomainKeyword("twitter".to_string()),
                category: DomainCategory::Proxy,
                priority: 95,
                confidence: 0.95,
            },
        ];

        // 添加所有规则
        self.add_rules(domestic_rules);
        self.add_rules(foreign_rules);

        info!("✅ 已加载 {} 条默认分类规则", self.rules.len());
        Ok(())
    }

    /// 清理缓存
    pub fn clear_cache(&mut self) {
        self.result_cache.clear();
        self.regex_cache.clear();
        info!("🧹 域名分类缓存已清理");
    }

    /// 获取缓存统计信息
    pub fn get_cache_stats(&self) -> CacheStats {
        CacheStats {
            result_cache_size: self.result_cache.len(),
            regex_cache_size: self.regex_cache.len(),
            cache_limit: self.cache_limit,
            cache_hit_rate: 0.0, // TODO: 实现命中率统计
        }
    }

    /// 获取规则数量
    pub fn get_rules_count(&self) -> usize {
        self.rules.len()
    }

    /// 批量分类域名
    pub fn classify_batch(&mut self, domains: &[String]) -> Result<Vec<ClassificationResult>> {
        let mut results = Vec::with_capacity(domains.len());

        for domain in domains {
            results.push(self.classify(domain)?);
        }

        Ok(results)
    }

    /// 检查域名是否为直连类型
    pub fn is_direct_domain(&mut self, domain: &str) -> Result<bool> {
        let result = self.classify(domain)?;
        Ok(result.category == DomainCategory::Direct)
    }

    /// 检查域名是否为代理类型
    pub fn is_proxy_domain(&mut self, domain: &str) -> Result<bool> {
        let result = self.classify(domain)?;
        Ok(result.category == DomainCategory::Proxy)
    }
}

/// 缓存统计信息
#[derive(Debug, Clone)]
pub struct CacheStats {
    /// 结果缓存大小
    pub result_cache_size: usize,
    /// 正则表达式缓存大小
    pub regex_cache_size: usize,
    /// 缓存限制
    pub cache_limit: usize,
    /// 缓存命中率
    pub cache_hit_rate: f64,
}

impl Default for DomainClassifier {
    fn default() -> Self {
        Self::new().expect("Failed to create default DomainClassifier")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use regex::Regex;

    #[tokio::test]
    async fn test_domain_classifier_creation() {
        let classifier = DomainClassifier::new().unwrap();
        assert_eq!(classifier.get_rules_count(), 0);

        let stats = classifier.get_cache_stats();
        assert_eq!(stats.result_cache_size, 0);
        assert_eq!(stats.cache_limit, 10000);
    }

    #[tokio::test]
    async fn test_load_default_rules() {
        let mut classifier = DomainClassifier::new().unwrap();
        classifier.load_default_rules().unwrap();

        assert!(classifier.get_rules_count() > 0);
        info!("加载了 {} 条默认规则", classifier.get_rules_count());
    }

    #[tokio::test]
    async fn test_domain_classification() {
        let mut classifier = DomainClassifier::new().unwrap();
        classifier.load_default_rules().unwrap();

        // 测试国内域名
        let result = classifier.classify("www.baidu.com").unwrap();
        assert_eq!(result.category, DomainCategory::Direct);
        assert!(result.confidence > 0.8);

        // 测试国外域名
        let result = classifier.classify("www.google.com").unwrap();
        assert_eq!(result.category, DomainCategory::Proxy);
        assert!(result.confidence > 0.8);

        // 测试.cn域名
        let result = classifier.classify("example.cn").unwrap();
        assert_eq!(result.category, DomainCategory::Direct);
    }

    #[tokio::test]
    async fn test_domain_normalization() {
        let classifier = DomainClassifier::new().unwrap();

        assert_eq!(classifier.normalize_domain("Example.COM"), "example.com");
        assert_eq!(classifier.normalize_domain(".example.com"), "example.com");
        assert_eq!(classifier.normalize_domain("BAIDU.COM"), "baidu.com");
    }

    #[tokio::test]
    async fn test_cache_functionality() {
        let mut classifier = DomainClassifier::new().unwrap();
        classifier.load_default_rules().unwrap();

        // 第一次分类
        let result1 = classifier.classify("test.baidu.com").unwrap();
        let stats1 = classifier.get_cache_stats();

        // 第二次分类（应该命中缓存）
        let result2 = classifier.classify("test.baidu.com").unwrap();
        let stats2 = classifier.get_cache_stats();

        assert_eq!(result1.domain, result2.domain);
        assert_eq!(result1.category, result2.category);
        assert_eq!(stats2.result_cache_size, stats1.result_cache_size);
    }

    #[tokio::test]
    async fn test_batch_classification() {
        let mut classifier = DomainClassifier::new().unwrap();
        classifier.load_default_rules().unwrap();

        let domains = vec![
            "www.baidu.com".to_string(),
            "www.google.com".to_string(),
            "example.cn".to_string(),
            "facebook.com".to_string(),
        ];

        let results = classifier.classify_batch(&domains).unwrap();
        assert_eq!(results.len(), 4);

        // 验证分类结果
        assert_eq!(results[0].category, DomainCategory::Direct);  // baidu
        assert_eq!(results[1].category, DomainCategory::Proxy);   // google
        assert_eq!(results[2].category, DomainCategory::Direct);  // .cn
        assert_eq!(results[3].category, DomainCategory::Proxy);   // facebook
    }

    #[tokio::test]
    async fn test_custom_rules() {
        let mut classifier = DomainClassifier::new().unwrap();

        // 添加自定义规则
        let custom_rule = ClassificationRule::new(
            "test-rule".to_string(),
            MatchRule::DomainKeyword("test".to_string()),
            DomainCategory::Block,
            100,
            0.9,
        );

        classifier.add_rule(custom_rule);

        let result = classifier.classify("test.example.com").unwrap();
        assert_eq!(result.category, DomainCategory::Block);
        assert_eq!(result.matched_rule, "test-rule");
    }
}
