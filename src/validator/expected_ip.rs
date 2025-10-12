//! 期望IP验证器
//! 
//! 验证DNS响应IP是否符合预期的地理位置

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::collections::HashMap;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};
use trust_dns_proto::op::Message;
use trust_dns_proto::rr::{RData, RecordType};

use crate::classifier::domain_classifier::DomainCategory;

/// 期望IP验证器
#[derive(Debug)]
pub struct ExpectedIpValidator {
    /// 中国IP段缓存
    china_ip_ranges: Vec<IpRange>,
    /// IP地理位置缓存
    ip_location_cache: HashMap<IpAddr, GeoLocation>,
    /// 验证统计
    validation_stats: ValidationStats,
}

/// IP地址范围
#[derive(Debug, Clone)]
pub struct IpRange {
    /// 起始IP
    pub start: IpAddr,
    /// 结束IP
    pub end: IpAddr,
    /// 地理位置
    pub location: GeoLocation,
}

/// 地理位置
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeoLocation {
    /// 中国大陆
    China,
    /// 香港
    HongKong,
    /// 台湾
    Taiwan,
    /// 其他地区
    Other(String),
    /// 未知
    Unknown,
}

/// 验证统计信息
#[derive(Debug, Default, Clone)]
pub struct ValidationStats {
    /// 总验证次数
    pub total_validations: u64,
    /// 验证通过次数
    pub passed_validations: u64,
    /// 验证失败次数
    pub failed_validations: u64,
    /// 缓存命中次数
    pub cache_hits: u64,
}

impl ExpectedIpValidator {
    /// 创建新的期望IP验证器
    pub fn new() -> Self {
        let mut validator = Self {
            china_ip_ranges: Vec::new(),
            ip_location_cache: HashMap::new(),
            validation_stats: ValidationStats::default(),
        };

        // 加载默认的中国IP段
        validator.load_default_china_ip_ranges();
        
        validator
    }

    /// 加载默认的中国IP段
    fn load_default_china_ip_ranges(&mut self) {
        debug!("📚 加载默认中国IP段");

        // 这里添加一些常见的中国IP段
        // 实际应用中应该从更完整的IP数据库加载
        let china_ranges = vec![
            // 阿里云
            ("47.93.0.0", "47.93.255.255"),
            ("47.94.0.0", "47.94.255.255"),
            ("47.95.0.0", "47.95.255.255"),
            // 腾讯云
            ("49.232.0.0", "49.232.255.255"),
            ("49.233.0.0", "49.233.255.255"),
            // 百度IP段（扩展）
            ("39.0.0.0", "39.255.255.255"),      // 包含 39.156.70.37
            ("110.242.68.0", "110.242.68.255"),
            ("111.13.101.0", "111.13.101.255"),
            ("220.0.0.0", "220.255.255.255"),    // 包含 220.181.7.203
            // 腾讯IP段（扩展）
            ("113.0.0.0", "113.255.255.255"),    // 包含 113.108.81.189
            ("123.0.0.0", "123.255.255.255"),    // 包含 123.150.76.218
            // 一些常见的中国IP段
            ("58.0.0.0", "58.255.255.255"),
            ("59.0.0.0", "59.255.255.255"),
            ("60.0.0.0", "60.255.255.255"),
            ("61.0.0.0", "61.255.255.255"),
            ("114.0.0.0", "114.255.255.255"),
            ("115.0.0.0", "115.255.255.255"),
            ("116.0.0.0", "116.255.255.255"),
            ("117.0.0.0", "117.255.255.255"),
            ("118.0.0.0", "118.255.255.255"),
            ("119.0.0.0", "119.255.255.255"),
            ("120.0.0.0", "120.255.255.255"),
            ("121.0.0.0", "121.255.255.255"),
            ("122.0.0.0", "122.255.255.255"),
            ("123.0.0.0", "123.255.255.255"),
        ];

        for (start_str, end_str) in china_ranges {
            if let (Ok(start), Ok(end)) = (start_str.parse::<Ipv4Addr>(), end_str.parse::<Ipv4Addr>()) {
                self.china_ip_ranges.push(IpRange {
                    start: IpAddr::V4(start),
                    end: IpAddr::V4(end),
                    location: GeoLocation::China,
                });
            }
        }

        info!("✅ 加载了 {} 个中国IP段", self.china_ip_ranges.len());
    }

    /// 验证DNS响应
    pub async fn validate_response(
        &mut self,
        domain: &str,
        response: &Message,
        expected_category: &DomainCategory,
    ) -> Result<()> {
        debug!("🔍 验证DNS响应: {} -> {:?}", domain, expected_category);

        self.validation_stats.total_validations += 1;

        // 提取响应中的IP地址
        let ip_addresses = self.extract_ip_addresses(response)?;
        
        if ip_addresses.is_empty() {
            debug!("⚠️ DNS响应中没有IP地址");
            return Ok(()); // 没有IP地址时不进行验证
        }

        // 验证每个IP地址
        let mut validation_passed = true;
        for ip in &ip_addresses {
            let location = self.get_ip_location(*ip).await?;
            let is_valid = self.is_location_valid(&location, expected_category);
            
            debug!("📍 IP {} 位置: {:?}, 期望: {:?}, 有效: {}", 
                   ip, location, expected_category, is_valid);

            if !is_valid {
                validation_passed = false;
                warn!("❌ IP验证失败: {} 位置 {:?} 不符合期望 {:?}", 
                      ip, location, expected_category);
            }
        }

        if validation_passed {
            self.validation_stats.passed_validations += 1;
            debug!("✅ DNS响应验证通过");
            Ok(())
        } else {
            self.validation_stats.failed_validations += 1;
            Err(anyhow::anyhow!("DNS响应IP验证失败"))
        }
    }

    /// 提取DNS响应中的IP地址
    fn extract_ip_addresses(&self, response: &Message) -> Result<Vec<IpAddr>> {
        let mut ip_addresses = Vec::new();

        // 检查答案记录
        for answer in response.answers() {
            match answer.record_type() {
                RecordType::A => {
                    if let Some(RData::A(ipv4)) = answer.data() {
                        ip_addresses.push(IpAddr::V4(ipv4.0));
                    }
                }
                RecordType::AAAA => {
                    if let Some(RData::AAAA(ipv6)) = answer.data() {
                        ip_addresses.push(IpAddr::V6(ipv6.0));
                    }
                }
                _ => {} // 忽略其他记录类型
            }
        }

        Ok(ip_addresses)
    }

    /// 获取IP地址的地理位置
    async fn get_ip_location(&mut self, ip: IpAddr) -> Result<GeoLocation> {
        // 检查缓存
        if let Some(location) = self.ip_location_cache.get(&ip) {
            self.validation_stats.cache_hits += 1;
            return Ok(location.clone());
        }

        // 查找IP地理位置
        let location = self.lookup_ip_location(ip)?;
        
        // 缓存结果
        self.ip_location_cache.insert(ip, location.clone());
        
        Ok(location)
    }

    /// 查找IP地理位置
    fn lookup_ip_location(&self, ip: IpAddr) -> Result<GeoLocation> {
        // 检查是否在中国IP段内
        for range in &self.china_ip_ranges {
            if self.is_ip_in_range(ip, range) {
                return Ok(range.location.clone());
            }
        }

        // 检查特殊IP段
        match ip {
            IpAddr::V4(ipv4) => {
                let octets = ipv4.octets();
                
                // 私有IP地址
                if self.is_private_ipv4(ipv4) {
                    return Ok(GeoLocation::Unknown);
                }
                
                // 一些已知的国外IP段
                if octets[0] == 8 && octets[1] == 8 {
                    return Ok(GeoLocation::Other("US".to_string())); // Google DNS
                }
                
                if octets[0] == 1 && octets[1] == 1 {
                    return Ok(GeoLocation::Other("US".to_string())); // Cloudflare DNS
                }
            }
            IpAddr::V6(_) => {
                // IPv6地址处理
                return Ok(GeoLocation::Unknown);
            }
        }

        // 默认认为是国外IP
        Ok(GeoLocation::Other("Unknown".to_string()))
    }

    /// 检查IP是否在指定范围内
    fn is_ip_in_range(&self, ip: IpAddr, range: &IpRange) -> bool {
        match (ip, range.start, range.end) {
            (IpAddr::V4(ip), IpAddr::V4(start), IpAddr::V4(end)) => {
                let ip_num = u32::from(ip);
                let start_num = u32::from(start);
                let end_num = u32::from(end);
                ip_num >= start_num && ip_num <= end_num
            }
            (IpAddr::V6(ip), IpAddr::V6(start), IpAddr::V6(end)) => {
                let ip_num = u128::from(ip);
                let start_num = u128::from(start);
                let end_num = u128::from(end);
                ip_num >= start_num && ip_num <= end_num
            }
            _ => false, // 不同IP版本
        }
    }

    /// 检查是否为私有IPv4地址
    fn is_private_ipv4(&self, ip: Ipv4Addr) -> bool {
        ip.is_private() || ip.is_loopback() || ip.is_link_local()
    }

    /// 检查地理位置是否有效
    fn is_location_valid(&self, location: &GeoLocation, expected_category: &DomainCategory) -> bool {
        match (location, expected_category) {
            // 直连域名应该解析到中国IP
            (GeoLocation::China | GeoLocation::HongKong | GeoLocation::Taiwan, DomainCategory::Direct) => true,
            // 代理域名应该解析到国外IP
            (GeoLocation::Other(_), DomainCategory::Proxy) => true,
            // 未知位置暂时认为有效
            (GeoLocation::Unknown, _) => true,
            // 其他情况认为无效
            _ => false,
        }
    }

    /// 添加IP范围
    pub fn add_ip_range(&mut self, range: IpRange) {
        self.ip_location_cache.clear(); // 清除缓存
        self.china_ip_ranges.push(range);
    }

    /// 清除缓存
    pub fn clear_cache(&mut self) {
        self.ip_location_cache.clear();
        info!("🧹 IP位置缓存已清除");
    }

    /// 获取验证统计信息
    pub fn get_validation_stats(&self) -> ValidationStats {
        self.validation_stats.clone()
    }

    /// 重置统计信息
    pub fn reset_stats(&mut self) {
        self.validation_stats = ValidationStats::default();
    }

    /// 获取缓存大小
    pub fn get_cache_size(&self) -> usize {
        self.ip_location_cache.len()
    }

    /// 获取IP范围数量
    pub fn get_ip_range_count(&self) -> usize {
        self.china_ip_ranges.len()
    }
}

impl Default for ExpectedIpValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_dns_proto::rr::{Name, Record, RData};
    use std::str::FromStr;

    #[tokio::test]
    async fn test_validator_creation() {
        let validator = ExpectedIpValidator::new();
        assert!(validator.get_ip_range_count() > 0);
        assert_eq!(validator.get_cache_size(), 0);
    }

    #[tokio::test]
    async fn test_ip_location_lookup() {
        let mut validator = ExpectedIpValidator::new();
        
        // 测试中国IP
        let china_ip = IpAddr::V4(Ipv4Addr::new(114, 114, 114, 114));
        let location = validator.get_ip_location(china_ip).await.unwrap();
        assert_eq!(location, GeoLocation::China);
        
        // 测试Google DNS
        let google_ip = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
        let location = validator.get_ip_location(google_ip).await.unwrap();
        assert_eq!(location, GeoLocation::Other("US".to_string()));
    }

    #[test]
    fn test_ip_range_check() {
        let validator = ExpectedIpValidator::new();
        
        let range = IpRange {
            start: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)),
            end: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 255)),
            location: GeoLocation::China,
        };
        
        let ip_in_range = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100));
        let ip_out_range = IpAddr::V4(Ipv4Addr::new(192, 168, 2, 100));
        
        assert!(validator.is_ip_in_range(ip_in_range, &range));
        assert!(!validator.is_ip_in_range(ip_out_range, &range));
    }

    #[test]
    fn test_location_validation() {
        let validator = ExpectedIpValidator::new();
        
        // 中国IP + 直连域名 = 有效
        assert!(validator.is_location_valid(&GeoLocation::China, &DomainCategory::Direct));
        
        // 国外IP + 代理域名 = 有效
        assert!(validator.is_location_valid(&GeoLocation::Other("US".to_string()), &DomainCategory::Proxy));
        
        // 中国IP + 代理域名 = 无效
        assert!(!validator.is_location_valid(&GeoLocation::China, &DomainCategory::Proxy));
        
        // 国外IP + 直连域名 = 无效
        assert!(!validator.is_location_valid(&GeoLocation::Other("US".to_string()), &DomainCategory::Direct));
    }

    #[test]
    fn test_private_ip_detection() {
        let validator = ExpectedIpValidator::new();
        
        assert!(validator.is_private_ipv4(Ipv4Addr::new(192, 168, 1, 1)));
        assert!(validator.is_private_ipv4(Ipv4Addr::new(10, 0, 0, 1)));
        assert!(validator.is_private_ipv4(Ipv4Addr::new(172, 16, 0, 1)));
        assert!(validator.is_private_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        
        assert!(!validator.is_private_ipv4(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!validator.is_private_ipv4(Ipv4Addr::new(114, 114, 114, 114)));
    }

    #[tokio::test]
    async fn test_dns_response_validation() {
        let mut validator = ExpectedIpValidator::new();
        
        // 创建包含中国IP的DNS响应
        let mut response = Message::new();
        let name = Name::from_str("baidu.com").unwrap();
        let china_ip = Ipv4Addr::new(114, 114, 114, 114);
        let record = Record::from_rdata(name, 300, RData::A(china_ip.into()));
        response.add_answer(record);
        
        // 验证直连域名
        let result = validator.validate_response("baidu.com", &response, &DomainCategory::Direct).await;
        assert!(result.is_ok());
        
        // 验证代理域名（应该失败）
        let result = validator.validate_response("baidu.com", &response, &DomainCategory::Proxy).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_statistics() {
        let mut validator = ExpectedIpValidator::new();
        
        let stats = validator.get_validation_stats();
        assert_eq!(stats.total_validations, 0);
        assert_eq!(stats.passed_validations, 0);
        assert_eq!(stats.failed_validations, 0);
        
        validator.validation_stats.total_validations = 10;
        validator.validation_stats.passed_validations = 8;
        validator.validation_stats.failed_validations = 2;
        
        let stats = validator.get_validation_stats();
        assert_eq!(stats.total_validations, 10);
        assert_eq!(stats.passed_validations, 8);
        assert_eq!(stats.failed_validations, 2);
        
        validator.reset_stats();
        let stats = validator.get_validation_stats();
        assert_eq!(stats.total_validations, 0);
    }
}
