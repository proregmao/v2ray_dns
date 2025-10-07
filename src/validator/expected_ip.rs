//! 期望IP验证器实现
//! 
//! 根据域名分类验证DNS响应的IP地址是否符合预期

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use tracing::{debug, info, warn};

use crate::classifier::DomainCategory;
use super::geoip::{GeoIpDatabase, IpLocation, CountryCode};

/// 验证配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// 是否启用验证
    pub enabled: bool,
    /// 验证超时时间（毫秒）
    pub timeout_ms: u64,
    /// 最小置信度阈值
    pub min_confidence: f64,
    /// 是否允许未知IP
    pub allow_unknown_ip: bool,
    /// 期望IP规则
    pub expected_rules: HashMap<DomainCategory, Vec<CountryCode>>,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        let mut expected_rules = HashMap::new();
        
        // 直连域名期望中国IP
        expected_rules.insert(
            DomainCategory::Direct,
            vec![CountryCode::CN, CountryCode::HK, CountryCode::TW, CountryCode::MO]
        );
        
        // 代理域名期望国外IP
        expected_rules.insert(
            DomainCategory::Proxy,
            vec![CountryCode::US, CountryCode::JP, CountryCode::KR, CountryCode::SG]
        );
        
        Self {
            enabled: true,
            timeout_ms: 1000,
            min_confidence: 0.7,
            allow_unknown_ip: false,
            expected_rules,
        }
    }
}

/// 验证结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    /// 域名
    pub domain: String,
    /// IP地址
    pub ip: IpAddr,
    /// 域名分类
    pub category: DomainCategory,
    /// 实际IP位置
    pub actual_location: Option<IpLocation>,
    /// 期望的国家代码
    pub expected_countries: Vec<CountryCode>,
    /// 是否验证通过
    pub is_valid: bool,
    /// 验证置信度
    pub confidence: f64,
    /// 验证原因
    pub reason: String,
    /// 验证时间戳
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl ValidationResult {
    /// 创建验证通过的结果
    pub fn valid(
        domain: String,
        ip: IpAddr,
        category: DomainCategory,
        location: IpLocation,
        expected_countries: Vec<CountryCode>,
    ) -> Self {
        Self {
            domain,
            ip,
            category,
            actual_location: Some(location.clone()),
            expected_countries,
            is_valid: true,
            confidence: location.confidence,
            reason: format!("IP位置 {} 符合预期", location.country),
            timestamp: chrono::Utc::now(),
        }
    }
    
    /// 创建验证失败的结果
    pub fn invalid(
        domain: String,
        ip: IpAddr,
        category: DomainCategory,
        location: Option<IpLocation>,
        expected_countries: Vec<CountryCode>,
        reason: String,
    ) -> Self {
        let confidence = location.as_ref().map(|l| l.confidence).unwrap_or(0.0);
        
        Self {
            domain,
            ip,
            category,
            actual_location: location,
            expected_countries,
            is_valid: false,
            confidence,
            reason,
            timestamp: chrono::Utc::now(),
        }
    }
    
    /// 是否为高置信度结果
    pub fn is_high_confidence(&self) -> bool {
        self.confidence >= 0.8
    }
    
    /// 是否为中国IP
    pub fn is_china_ip(&self) -> bool {
        self.actual_location
            .as_ref()
            .map(|l| l.country.is_china_region())
            .unwrap_or(false)
    }
    
    /// 是否为国外IP
    pub fn is_foreign_ip(&self) -> bool {
        self.actual_location
            .as_ref()
            .map(|l| !l.country.is_china_region())
            .unwrap_or(false)
    }
}

/// 验证统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationStats {
    /// 总验证次数
    pub total_validations: u64,
    /// 验证通过次数
    pub valid_count: u64,
    /// 验证失败次数
    pub invalid_count: u64,
    /// 未知IP次数
    pub unknown_ip_count: u64,
    /// 平均置信度
    pub average_confidence: f64,
    /// 各分类验证统计
    pub category_stats: HashMap<DomainCategory, CategoryValidationStats>,
}

/// 分类验证统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryValidationStats {
    /// 验证次数
    pub count: u64,
    /// 通过次数
    pub valid_count: u64,
    /// 通过率
    pub success_rate: f64,
}

/// 期望IP验证器
pub struct ExpectedIpValidator {
    /// GeoIP数据库
    geoip_db: GeoIpDatabase,
    /// 验证配置
    config: ValidationConfig,
    /// 验证统计
    stats: ValidationStats,
    /// 验证历史（最近的验证结果）
    recent_results: Vec<ValidationResult>,
    /// 历史记录限制
    history_limit: usize,
}

impl ExpectedIpValidator {
    /// 创建新的期望IP验证器
    pub fn new() -> Result<Self> {
        info!("🔍 初始化期望IP验证器...");
        
        let validator = Self {
            geoip_db: GeoIpDatabase::new(),
            config: ValidationConfig::default(),
            stats: ValidationStats {
                total_validations: 0,
                valid_count: 0,
                invalid_count: 0,
                unknown_ip_count: 0,
                average_confidence: 0.0,
                category_stats: HashMap::new(),
            },
            recent_results: Vec::new(),
            history_limit: 1000,
        };
        
        info!("✅ 期望IP验证器初始化完成");
        Ok(validator)
    }
    
    /// 使用自定义配置创建验证器
    pub fn with_config(config: ValidationConfig) -> Result<Self> {
        let mut validator = Self::new()?;
        validator.config = config;
        Ok(validator)
    }
    
    /// 验证单个IP地址
    pub fn validate(
        &mut self,
        domain: &str,
        ip: IpAddr,
        category: DomainCategory,
    ) -> Result<ValidationResult> {
        if !self.config.enabled {
            return Ok(ValidationResult::valid(
                domain.to_string(),
                ip,
                category.clone(),
                crate::validator::geoip::IpLocation::new(CountryCode::Other("DISABLED".to_string()), 1.0),
                vec![],
            ));
        }
        
        debug!("🔍 验证IP: {} (域名: {}, 分类: {:?})", ip, domain, category);
        
        // 查询IP地理位置
        let location = self.geoip_db.lookup(&ip)?;
        
        // 获取期望的国家代码
        let expected_countries = self.config.expected_rules
            .get(&category)
            .cloned()
            .unwrap_or_default();
        
        let result = match location {
            Some(location) => {
                // 检查置信度
                if location.confidence < self.config.min_confidence {
                    let confidence = location.confidence;
                    ValidationResult::invalid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        Some(location),
                        expected_countries,
                        format!("置信度过低: {:.2}", confidence),
                    )
                } else if expected_countries.is_empty() {
                    // 没有期望规则，认为有效
                    ValidationResult::valid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        location,
                        expected_countries,
                    )
                } else if expected_countries.contains(&location.country) {
                    // IP位置符合期望
                    ValidationResult::valid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        location,
                        expected_countries,
                    )
                } else {
                    // IP位置不符合期望
                    ValidationResult::invalid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        Some(location.clone()),
                        expected_countries,
                        format!("IP位置 {} 不符合预期", location.country),
                    )
                }
            }
            None => {
                // 未知IP位置
                if self.config.allow_unknown_ip {
                    ValidationResult::valid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        crate::validator::geoip::IpLocation::new(CountryCode::Other("UNKNOWN".to_string()), 0.5),
                        expected_countries,
                    )
                } else {
                    ValidationResult::invalid(
                        domain.to_string(),
                        ip,
                        category.clone(),
                        None,
                        expected_countries,
                        "未知IP位置".to_string(),
                    )
                }
            }
        };
        
        // 更新统计信息
        self.update_stats(&result);
        
        // 记录验证历史
        self.add_to_history(result.clone());
        
        if result.is_valid {
            debug!("✅ IP验证通过: {} -> {:?}", ip, result.actual_location.as_ref().map(|l| &l.country));
        } else {
            warn!("❌ IP验证失败: {} -> {}", ip, result.reason);
        }
        
        Ok(result)
    }
    
    /// 批量验证IP地址
    pub fn validate_batch(
        &mut self,
        requests: &[(String, IpAddr, DomainCategory)],
    ) -> Result<Vec<ValidationResult>> {
        let mut results = Vec::with_capacity(requests.len());
        
        for (domain, ip, category) in requests {
            let result = self.validate(domain, *ip, category.clone())?;
            results.push(result);
        }
        
        Ok(results)
    }
    
    /// 更新统计信息
    fn update_stats(&mut self, result: &ValidationResult) {
        self.stats.total_validations += 1;
        
        if result.is_valid {
            self.stats.valid_count += 1;
        } else {
            self.stats.invalid_count += 1;
        }
        
        if result.actual_location.is_none() {
            self.stats.unknown_ip_count += 1;
        }
        
        // 更新平均置信度
        let total_confidence = self.stats.average_confidence * (self.stats.total_validations - 1) as f64 + result.confidence;
        self.stats.average_confidence = total_confidence / self.stats.total_validations as f64;
        
        // 更新分类统计
        let category_stats = self.stats.category_stats
            .entry(result.category.clone())
            .or_insert(CategoryValidationStats {
                count: 0,
                valid_count: 0,
                success_rate: 0.0,
            });
        
        category_stats.count += 1;
        if result.is_valid {
            category_stats.valid_count += 1;
        }
        category_stats.success_rate = category_stats.valid_count as f64 / category_stats.count as f64;
    }
    
    /// 添加到验证历史
    fn add_to_history(&mut self, result: ValidationResult) {
        self.recent_results.push(result);
        
        // 限制历史记录大小
        if self.recent_results.len() > self.history_limit {
            self.recent_results.remove(0);
        }
    }
    
    /// 获取验证统计信息
    pub fn get_stats(&self) -> &ValidationStats {
        &self.stats
    }
    
    /// 获取最近的验证结果
    pub fn get_recent_results(&self, limit: usize) -> &[ValidationResult] {
        let start = if self.recent_results.len() > limit {
            self.recent_results.len() - limit
        } else {
            0
        };
        &self.recent_results[start..]
    }
    
    /// 清理验证历史
    pub fn clear_history(&mut self) {
        self.recent_results.clear();
    }
    
    /// 重置统计信息
    pub fn reset_stats(&mut self) {
        self.stats = ValidationStats {
            total_validations: 0,
            valid_count: 0,
            invalid_count: 0,
            unknown_ip_count: 0,
            average_confidence: 0.0,
            category_stats: HashMap::new(),
        };
    }
    
    /// 获取配置
    pub fn get_config(&self) -> &ValidationConfig {
        &self.config
    }
    
    /// 更新配置
    pub fn update_config(&mut self, config: ValidationConfig) {
        self.config = config;
    }
    
    /// 获取GeoIP统计信息
    pub fn get_geoip_stats(&self) -> crate::validator::geoip::GeoIpStats {
        self.geoip_db.get_stats()
    }
}

impl Default for ExpectedIpValidator {
    fn default() -> Self {
        Self::new().expect("Failed to create default ExpectedIpValidator")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[tokio::test]
    async fn test_validator_creation() {
        let validator = ExpectedIpValidator::new().unwrap();
        let stats = validator.get_stats();

        assert_eq!(stats.total_validations, 0);
        assert_eq!(stats.valid_count, 0);
        assert_eq!(stats.invalid_count, 0);
        assert!(validator.get_config().enabled);
    }

    #[tokio::test]
    async fn test_china_ip_validation() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 测试中国IP (1.1.1.1 在我们的测试数据中是中国IP)
        let china_ip = IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1));
        let result = validator.validate("baidu.com", china_ip, DomainCategory::Direct).unwrap();

        assert!(result.is_valid);
        assert_eq!(result.category, DomainCategory::Direct);
        assert!(result.is_china_ip());

        info!("中国IP验证结果: {:?}", result);
    }

    #[tokio::test]
    async fn test_foreign_ip_validation() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 测试美国IP (8.8.8.8 Google DNS)
        let us_ip = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
        let result = validator.validate("google.com", us_ip, DomainCategory::Proxy).unwrap();

        assert!(result.is_valid);
        assert_eq!(result.category, DomainCategory::Proxy);
        assert!(result.is_foreign_ip());

        info!("国外IP验证结果: {:?}", result);
    }

    #[tokio::test]
    async fn test_ip_mismatch_validation() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 测试IP不匹配：国内域名返回国外IP
        let us_ip = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
        let result = validator.validate("baidu.com", us_ip, DomainCategory::Direct).unwrap();

        assert!(!result.is_valid);
        assert!(result.reason.contains("不符合预期"));

        info!("IP不匹配验证结果: {:?}", result);
    }

    #[tokio::test]
    async fn test_unknown_ip_validation() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 测试未知IP
        let unknown_ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1));
        let result = validator.validate("example.com", unknown_ip, DomainCategory::Default).unwrap();

        // 默认配置不允许未知IP
        assert!(!result.is_valid);
        assert!(result.reason.contains("未知IP位置"));

        info!("未知IP验证结果: {:?}", result);
    }

    #[tokio::test]
    async fn test_batch_validation() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        let requests = vec![
            ("baidu.com".to_string(), IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), DomainCategory::Direct),
            ("google.com".to_string(), IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), DomainCategory::Proxy),
            ("unknown.com".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)), DomainCategory::Default),
        ];

        let results = validator.validate_batch(&requests).unwrap();

        assert_eq!(results.len(), 3);
        assert!(results[0].is_valid);  // 中国域名 -> 中国IP
        assert!(results[1].is_valid);  // 国外域名 -> 国外IP
        assert!(!results[2].is_valid); // 未知IP

        info!("批量验证结果: {} 个结果", results.len());
    }

    #[tokio::test]
    async fn test_validation_stats() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 执行一些验证
        let _ = validator.validate("baidu.com", IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), DomainCategory::Direct);
        let _ = validator.validate("google.com", IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), DomainCategory::Proxy);
        let _ = validator.validate("baidu.com", IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), DomainCategory::Direct);

        let stats = validator.get_stats();

        assert_eq!(stats.total_validations, 3);
        assert_eq!(stats.valid_count, 2);
        assert_eq!(stats.invalid_count, 1);
        assert!(stats.average_confidence > 0.0);

        info!("验证统计: {:?}", stats);
    }

    #[tokio::test]
    async fn test_custom_config() {
        let mut config = ValidationConfig::default();
        config.allow_unknown_ip = true;
        config.min_confidence = 0.5;

        let mut validator = ExpectedIpValidator::with_config(config).unwrap();

        // 测试未知IP（现在应该允许）
        let unknown_ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1));
        let result = validator.validate("example.com", unknown_ip, DomainCategory::Default).unwrap();

        assert!(result.is_valid);
        assert!(result.reason.contains("UNKNOWN") || result.confidence >= 0.5);

        info!("自定义配置验证结果: {:?}", result);
    }

    #[tokio::test]
    async fn test_validation_history() {
        let mut validator = ExpectedIpValidator::new().unwrap();

        // 执行一些验证
        let _ = validator.validate("baidu.com", IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), DomainCategory::Direct);
        let _ = validator.validate("google.com", IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), DomainCategory::Proxy);

        let recent_results = validator.get_recent_results(10);
        assert_eq!(recent_results.len(), 2);

        // 清理历史
        validator.clear_history();
        let recent_results = validator.get_recent_results(10);
        assert_eq!(recent_results.len(), 0);

        info!("验证历史测试完成");
    }
}
