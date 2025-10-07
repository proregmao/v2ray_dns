//! GeoIP数据库实现
//! 
//! 提供IP地址到地理位置的映射功能

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use tracing::{debug, info};

/// 国家代码枚举
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CountryCode {
    /// 中国
    CN,
    /// 美国
    US,
    /// 日本
    JP,
    /// 韩国
    KR,
    /// 新加坡
    SG,
    /// 香港
    HK,
    /// 台湾
    TW,
    /// 澳门
    MO,
    /// 其他国家
    Other(String),
}

impl CountryCode {
    /// 是否为中国大陆
    pub fn is_china_mainland(&self) -> bool {
        matches!(self, CountryCode::CN)
    }
    
    /// 是否为中国地区（包括港澳台）
    pub fn is_china_region(&self) -> bool {
        matches!(self, CountryCode::CN | CountryCode::HK | CountryCode::TW | CountryCode::MO)
    }
    
    /// 是否为亚洲地区
    pub fn is_asia(&self) -> bool {
        matches!(self, CountryCode::CN | CountryCode::JP | CountryCode::KR | 
                      CountryCode::SG | CountryCode::HK | CountryCode::TW | CountryCode::MO)
    }
}

impl std::fmt::Display for CountryCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CountryCode::CN => write!(f, "CN"),
            CountryCode::US => write!(f, "US"),
            CountryCode::JP => write!(f, "JP"),
            CountryCode::KR => write!(f, "KR"),
            CountryCode::SG => write!(f, "SG"),
            CountryCode::HK => write!(f, "HK"),
            CountryCode::TW => write!(f, "TW"),
            CountryCode::MO => write!(f, "MO"),
            CountryCode::Other(code) => write!(f, "{}", code),
        }
    }
}

/// IP地理位置信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpLocation {
    /// 国家代码
    pub country: CountryCode,
    /// 城市名称
    pub city: Option<String>,
    /// 地区名称
    pub region: Option<String>,
    /// ISP信息
    pub isp: Option<String>,
    /// 置信度 (0.0-1.0)
    pub confidence: f64,
}

impl IpLocation {
    /// 创建新的IP位置信息
    pub fn new(country: CountryCode, confidence: f64) -> Self {
        Self {
            country,
            city: None,
            region: None,
            isp: None,
            confidence,
        }
    }
    
    /// 设置城市信息
    pub fn with_city(mut self, city: String) -> Self {
        self.city = Some(city);
        self
    }
    
    /// 设置地区信息
    pub fn with_region(mut self, region: String) -> Self {
        self.region = Some(region);
        self
    }
    
    /// 设置ISP信息
    pub fn with_isp(mut self, isp: String) -> Self {
        self.isp = Some(isp);
        self
    }
}

/// IP地址范围
#[derive(Debug, Clone)]
pub struct IpRange {
    /// 起始IP
    pub start: IpAddr,
    /// 结束IP
    pub end: IpAddr,
    /// 位置信息
    pub location: IpLocation,
}

impl IpRange {
    /// 检查IP是否在范围内
    pub fn contains(&self, ip: &IpAddr) -> bool {
        match (self.start, self.end, ip) {
            (IpAddr::V4(start), IpAddr::V4(end), IpAddr::V4(ip)) => {
                let start_u32 = u32::from(start);
                let end_u32 = u32::from(end);
                let ip_u32 = u32::from(*ip);
                ip_u32 >= start_u32 && ip_u32 <= end_u32
            }
            (IpAddr::V6(start), IpAddr::V6(end), IpAddr::V6(ip)) => {
                let start_u128 = u128::from(start);
                let end_u128 = u128::from(end);
                let ip_u128 = u128::from(*ip);
                ip_u128 >= start_u128 && ip_u128 <= end_u128
            }
            _ => false, // 不同IP版本不匹配
        }
    }
}

/// GeoIP数据库
pub struct GeoIpDatabase {
    /// IPv4地址范围
    ipv4_ranges: Vec<IpRange>,
    /// IPv6地址范围
    ipv6_ranges: Vec<IpRange>,
    /// 缓存查询结果
    cache: HashMap<IpAddr, IpLocation>,
    /// 缓存大小限制
    cache_limit: usize,
}

impl GeoIpDatabase {
    /// 创建新的GeoIP数据库
    pub fn new() -> Self {
        info!("🌍 初始化GeoIP数据库...");
        
        let mut db = Self {
            ipv4_ranges: Vec::new(),
            ipv6_ranges: Vec::new(),
            cache: HashMap::new(),
            cache_limit: 10000,
        };
        
        // 加载默认数据
        if let Err(e) = db.load_default_data() {
            tracing::warn!("加载默认GeoIP数据失败: {}", e);
        }
        
        info!("✅ GeoIP数据库初始化完成");
        db
    }
    
    /// 查询IP地址的地理位置
    pub fn lookup(&mut self, ip: &IpAddr) -> Result<Option<IpLocation>> {
        // 检查缓存
        if let Some(location) = self.cache.get(ip) {
            debug!("GeoIP缓存命中: {} -> {:?}", ip, location.country);
            return Ok(Some(location.clone()));
        }
        
        // 查询IP范围
        let ranges = match ip {
            IpAddr::V4(_) => &self.ipv4_ranges,
            IpAddr::V6(_) => &self.ipv6_ranges,
        };
        
        for range in ranges {
            if range.contains(ip) {
                let location = range.location.clone();
                
                // 缓存结果
                self.cache_result(*ip, location.clone());
                
                debug!("GeoIP查询成功: {} -> {:?}", ip, location.country);
                return Ok(Some(location));
            }
        }
        
        debug!("GeoIP查询未找到: {}", ip);
        Ok(None)
    }
    
    /// 批量查询IP地址
    pub fn lookup_batch(&mut self, ips: &[IpAddr]) -> Result<Vec<Option<IpLocation>>> {
        let mut results = Vec::with_capacity(ips.len());
        
        for ip in ips {
            results.push(self.lookup(ip)?);
        }
        
        Ok(results)
    }
    
    /// 添加IP范围
    pub fn add_range(&mut self, range: IpRange) {
        match range.start {
            IpAddr::V4(_) => self.ipv4_ranges.push(range),
            IpAddr::V6(_) => self.ipv6_ranges.push(range),
        }
    }
    
    /// 缓存查询结果
    fn cache_result(&mut self, ip: IpAddr, location: IpLocation) {
        if self.cache.len() >= self.cache_limit {
            // 简单的缓存清理：移除一半的条目
            let keys_to_remove: Vec<_> = self.cache.keys().take(self.cache.len() / 2).cloned().collect();
            for key in keys_to_remove {
                self.cache.remove(&key);
            }
        }
        
        self.cache.insert(ip, location);
    }
    
    /// 加载默认GeoIP数据
    fn load_default_data(&mut self) -> Result<()> {
        info!("📋 加载默认GeoIP数据...");
        
        // 中国大陆IP范围（示例数据）
        let china_ranges = vec![
            // 1.0.0.0 - 1.255.255.255 (部分中国IP)
            ("1.0.0.0", "1.255.255.255"),
            // 14.0.0.0 - 14.255.255.255
            ("14.0.0.0", "14.255.255.255"),
            // 27.0.0.0 - 27.255.255.255
            ("27.0.0.0", "27.255.255.255"),
            // 36.0.0.0 - 36.255.255.255
            ("36.0.0.0", "36.255.255.255"),
            // 39.0.0.0 - 39.255.255.255
            ("39.0.0.0", "39.255.255.255"),
            // 42.0.0.0 - 42.255.255.255
            ("42.0.0.0", "42.255.255.255"),
            // 58.0.0.0 - 58.255.255.255
            ("58.0.0.0", "58.255.255.255"),
            // 59.0.0.0 - 59.255.255.255
            ("59.0.0.0", "59.255.255.255"),
            // 60.0.0.0 - 60.255.255.255
            ("60.0.0.0", "60.255.255.255"),
            // 61.0.0.0 - 61.255.255.255
            ("61.0.0.0", "61.255.255.255"),
        ];
        
        for (start_str, end_str) in china_ranges {
            let start: Ipv4Addr = start_str.parse()?;
            let end: Ipv4Addr = end_str.parse()?;
            
            let range = IpRange {
                start: IpAddr::V4(start),
                end: IpAddr::V4(end),
                location: IpLocation::new(CountryCode::CN, 0.8),
            };
            
            self.add_range(range);
        }
        
        // 美国IP范围（示例数据）
        let us_ranges = vec![
            // 8.8.8.0 - 8.8.8.255 (Google DNS)
            ("8.8.8.0", "8.8.8.255"),
            // 1.1.1.0 - 1.1.1.255 (Cloudflare DNS)
            ("1.1.1.0", "1.1.1.255"),
            // 4.0.0.0 - 4.255.255.255
            ("4.0.0.0", "4.255.255.255"),
            // 8.0.0.0 - 8.255.255.255
            ("8.0.0.0", "8.255.255.255"),
        ];
        
        for (start_str, end_str) in us_ranges {
            let start: Ipv4Addr = start_str.parse()?;
            let end: Ipv4Addr = end_str.parse()?;
            
            let range = IpRange {
                start: IpAddr::V4(start),
                end: IpAddr::V4(end),
                location: IpLocation::new(CountryCode::US, 0.8),
            };
            
            self.add_range(range);
        }
        
        info!("✅ 已加载 {} 个IPv4范围", self.ipv4_ranges.len());
        Ok(())
    }
    
    /// 获取统计信息
    pub fn get_stats(&self) -> GeoIpStats {
        GeoIpStats {
            ipv4_ranges_count: self.ipv4_ranges.len(),
            ipv6_ranges_count: self.ipv6_ranges.len(),
            cache_size: self.cache.len(),
            cache_limit: self.cache_limit,
        }
    }
    
    /// 清理缓存
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
}

/// GeoIP统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoIpStats {
    /// IPv4范围数量
    pub ipv4_ranges_count: usize,
    /// IPv6范围数量
    pub ipv6_ranges_count: usize,
    /// 缓存大小
    pub cache_size: usize,
    /// 缓存限制
    pub cache_limit: usize,
}

impl Default for GeoIpDatabase {
    fn default() -> Self {
        Self::new()
    }
}
