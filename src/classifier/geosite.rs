//! GeoSite数据库
//! 
//! 地理位置域名数据库，用于域名地理分类

use std::collections::HashMap;
use std::path::Path;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};

use crate::classifier::domain_classifier::DomainCategory;

/// GeoSite数据库
#[derive(Debug)]
pub struct GeoSiteDatabase {
    /// 域名到地理位置的映射
    domain_map: HashMap<String, GeoLocation>,
    /// 数据库版本
    version: String,
    /// 加载时间
    loaded_at: chrono::DateTime<chrono::Utc>,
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
}

impl GeoSiteDatabase {
    /// 创建新的GeoSite数据库
    pub fn new() -> Self {
        Self {
            domain_map: HashMap::new(),
            version: "1.0.0".to_string(),
            loaded_at: chrono::Utc::now(),
        }
    }

    /// 从文件加载GeoSite数据库
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        info!("📚 从文件加载GeoSite数据库: {}", path.display());

        // 检查文件是否存在
        if !path.exists() {
            return Err(anyhow::anyhow!("GeoSite数据库文件不存在: {}", path.display()));
        }

        // 读取文件内容
        let content = std::fs::read_to_string(path)
            .context("读取GeoSite数据库文件失败")?;

        // 解析数据库
        Self::parse_database_content(&content)
    }

    /// 解析数据库内容
    fn parse_database_content(content: &str) -> Result<Self> {
        let mut database = Self::new();
        let mut line_count = 0;

        for line in content.lines() {
            line_count += 1;
            let line = line.trim();
            
            // 跳过空行和注释
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // 解析行格式: domain,location
            if let Some((domain, location)) = line.split_once(',') {
                let domain = domain.trim().to_lowercase();
                let location = Self::parse_location(location.trim())?;
                
                database.domain_map.insert(domain, location);
            } else {
                warn!("跳过无效行 {}: {}", line_count, line);
            }
        }

        info!("✅ GeoSite数据库加载完成，共 {} 个域名", database.domain_map.len());
        Ok(database)
    }

    /// 解析地理位置
    fn parse_location(location_str: &str) -> Result<GeoLocation> {
        match location_str.to_lowercase().as_str() {
            "cn" | "china" | "中国" => Ok(GeoLocation::China),
            "hk" | "hongkong" | "香港" => Ok(GeoLocation::HongKong),
            "tw" | "taiwan" | "台湾" => Ok(GeoLocation::Taiwan),
            other => Ok(GeoLocation::Other(other.to_string())),
        }
    }

    /// 分类域名
    pub fn classify_domain(&self, domain: &str) -> Result<Option<DomainCategory>> {
        let domain = domain.trim_end_matches('.').to_lowercase();

        // 1. 直接精确匹配
        if let Some(location) = self.domain_map.get(&domain) {
            return Ok(Some(self.location_to_category(location)));
        }

        // 2. 查找父域名（子域名匹配）
        if let Some(category) = self.find_parent_domain(&domain) {
            return Ok(Some(category));
        }

        // 3. 通配符匹配（支持*.cn等规则）
        if let Some(category) = self.find_wildcard_match(&domain) {
            return Ok(Some(category));
        }

        // 4. 后缀匹配（基于TLD）
        if let Some(category) = self.find_tld_match(&domain) {
            return Ok(Some(category));
        }

        Ok(None)
    }

    /// 查找父域名
    fn find_parent_domain(&self, domain: &str) -> Option<DomainCategory> {
        let parts: Vec<&str> = domain.split('.').collect();

        // 从最具体的域名开始，逐级向上查找
        for i in 0..parts.len() {
            let parent_domain = parts[i..].join(".");
            if let Some(location) = self.domain_map.get(&parent_domain) {
                return Some(self.location_to_category(location));
            }
        }

        None
    }

    /// 通配符匹配（支持*.cn等规则）
    fn find_wildcard_match(&self, domain: &str) -> Option<DomainCategory> {
        for (pattern, location) in &self.domain_map {
            if pattern.starts_with("*.") {
                let suffix = &pattern[2..]; // 去掉 "*."
                if domain.ends_with(suffix) {
                    // 确保是完整的域名后缀匹配，而不是部分匹配
                    if domain == suffix || domain.ends_with(&format!(".{}", suffix)) {
                        return Some(self.location_to_category(location));
                    }
                }
            }
        }
        None
    }

    /// TLD匹配（基于顶级域名）
    fn find_tld_match(&self, domain: &str) -> Option<DomainCategory> {
        // 提取顶级域名
        if let Some(last_dot) = domain.rfind('.') {
            let tld = &domain[last_dot + 1..];

            // 检查是否是中国的TLD
            let china_tlds = vec![
                "cn", "中国", "公司", "网络", "政务", "公益", "网址", "商标",
                "信息", "手机", "我爱你", "中文网", "世界", "网店", "企业"
            ];

            if china_tlds.contains(&tld) {
                return Some(DomainCategory::Direct);
            }
        }

        None
    }

    /// 地理位置转换为域名分类
    fn location_to_category(&self, location: &GeoLocation) -> DomainCategory {
        match location {
            GeoLocation::China | GeoLocation::HongKong | GeoLocation::Taiwan => {
                DomainCategory::Direct
            }
            GeoLocation::Other(_) => DomainCategory::Proxy,
        }
    }

    /// 添加域名映射
    pub fn add_domain(&mut self, domain: String, location: GeoLocation) {
        self.domain_map.insert(domain.to_lowercase(), location);
    }

    /// 移除域名映射
    pub fn remove_domain(&mut self, domain: &str) -> bool {
        self.domain_map.remove(&domain.to_lowercase()).is_some()
    }

    /// 获取域名数量
    pub fn get_domain_count(&self) -> usize {
        self.domain_map.len()
    }

    /// 获取版本信息
    pub fn get_version(&self) -> &str {
        &self.version
    }

    /// 获取加载时间
    pub fn get_loaded_at(&self) -> chrono::DateTime<chrono::Utc> {
        self.loaded_at
    }

    /// 获取地理位置统计
    pub fn get_location_stats(&self) -> LocationStats {
        let mut stats = LocationStats::default();
        
        for location in self.domain_map.values() {
            match location {
                GeoLocation::China => stats.china += 1,
                GeoLocation::HongKong => stats.hong_kong += 1,
                GeoLocation::Taiwan => stats.taiwan += 1,
                GeoLocation::Other(_) => stats.other += 1,
            }
        }
        
        stats.total = self.domain_map.len();
        stats
    }

    /// 搜索域名
    pub fn search_domains(&self, pattern: &str) -> Vec<String> {
        let pattern = pattern.to_lowercase();
        let mut results = Vec::new();
        
        for domain in self.domain_map.keys() {
            if domain.contains(&pattern) {
                results.push(domain.clone());
            }
        }
        
        results.sort();
        results
    }

    /// 导出到文件
    pub fn export_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let path = path.as_ref();
        info!("💾 导出GeoSite数据库到文件: {}", path.display());

        let mut content = String::new();
        content.push_str(&format!("# GeoSite Database Export\n"));
        content.push_str(&format!("# Version: {}\n", self.version));
        content.push_str(&format!("# Exported at: {}\n", chrono::Utc::now()));
        content.push_str(&format!("# Total domains: {}\n", self.domain_map.len()));
        content.push_str("#\n");
        content.push_str("# Format: domain,location\n");
        content.push_str("#\n");

        let mut domains: Vec<_> = self.domain_map.iter().collect();
        domains.sort_by_key(|(domain, _)| *domain);

        for (domain, location) in domains {
            let location_str = match location {
                GeoLocation::China => "cn",
                GeoLocation::HongKong => "hk", 
                GeoLocation::Taiwan => "tw",
                GeoLocation::Other(name) => name,
            };
            content.push_str(&format!("{},{}\n", domain, location_str));
        }

        std::fs::write(path, content)
            .context("写入GeoSite数据库文件失败")?;

        info!("✅ GeoSite数据库导出完成");
        Ok(())
    }
}

/// 地理位置统计
#[derive(Debug, Default, Clone)]
pub struct LocationStats {
    pub china: usize,
    pub hong_kong: usize,
    pub taiwan: usize,
    pub other: usize,
    pub total: usize,
}

impl Default for GeoSiteDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[test]
    fn test_geosite_database_creation() {
        let db = GeoSiteDatabase::new();
        assert_eq!(db.get_domain_count(), 0);
        assert_eq!(db.get_version(), "1.0.0");
    }

    #[test]
    fn test_add_and_classify_domain() {
        let mut db = GeoSiteDatabase::new();
        
        db.add_domain("baidu.com".to_string(), GeoLocation::China);
        db.add_domain("google.com".to_string(), GeoLocation::Other("us".to_string()));
        
        assert_eq!(db.get_domain_count(), 2);
        
        let result = db.classify_domain("baidu.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some(DomainCategory::Direct));
        
        let result = db.classify_domain("google.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some(DomainCategory::Proxy));
    }

    #[test]
    fn test_parent_domain_lookup() {
        let mut db = GeoSiteDatabase::new();
        
        db.add_domain("example.com".to_string(), GeoLocation::China);
        
        // 子域名应该匹配父域名的分类
        let result = db.classify_domain("www.example.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some(DomainCategory::Direct));
    }

    #[test]
    fn test_location_parsing() {
        let result = GeoSiteDatabase::parse_location("cn");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), GeoLocation::China);
        
        let result = GeoSiteDatabase::parse_location("hk");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), GeoLocation::HongKong);
        
        let result = GeoSiteDatabase::parse_location("us");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), GeoLocation::Other("us".to_string()));
    }

    #[test]
    fn test_file_operations() {
        // 创建临时文件
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "# Test GeoSite Database").unwrap();
        writeln!(temp_file, "baidu.com,cn").unwrap();
        writeln!(temp_file, "google.com,us").unwrap();
        writeln!(temp_file, "github.com,us").unwrap();
        temp_file.flush().unwrap();

        // 从文件加载
        let result = GeoSiteDatabase::from_file(temp_file.path());
        assert!(result.is_ok());
        
        let db = result.unwrap();
        assert_eq!(db.get_domain_count(), 3);
        
        // 测试分类
        let result = db.classify_domain("baidu.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some(DomainCategory::Direct));
    }

    #[test]
    fn test_search_domains() {
        let mut db = GeoSiteDatabase::new();
        
        db.add_domain("baidu.com".to_string(), GeoLocation::China);
        db.add_domain("google.com".to_string(), GeoLocation::Other("us".to_string()));
        db.add_domain("github.com".to_string(), GeoLocation::Other("us".to_string()));
        
        let results = db.search_domains("com");
        assert_eq!(results.len(), 3);
        
        let results = db.search_domains("baidu");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], "baidu.com");
    }

    #[test]
    fn test_location_stats() {
        let mut db = GeoSiteDatabase::new();
        
        db.add_domain("baidu.com".to_string(), GeoLocation::China);
        db.add_domain("qq.com".to_string(), GeoLocation::China);
        db.add_domain("google.com".to_string(), GeoLocation::Other("us".to_string()));
        
        let stats = db.get_location_stats();
        assert_eq!(stats.china, 2);
        assert_eq!(stats.other, 1);
        assert_eq!(stats.total, 3);
    }
}
