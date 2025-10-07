//! GeoSite数据库
//!
//! 地理位置域名数据库，用于域名分类

use anyhow::Result;
use std::collections::{HashMap, HashSet};
use tracing::{debug, info, warn};

/// GeoSite数据库
///
/// 存储和查询地理位置相关的域名信息
pub struct GeoSiteDatabase {
    /// 地理位置到域名集合的映射
    geosite_domains: HashMap<String, HashSet<String>>,
    /// 域名到地理位置的反向映射
    domain_geosite: HashMap<String, String>,
}

impl GeoSiteDatabase {
    /// 创建新的GeoSite数据库
    pub fn new() -> Self {
        info!("🌍 初始化GeoSite数据库...");

        let mut db = Self {
            geosite_domains: HashMap::new(),
            domain_geosite: HashMap::new(),
        };

        // 加载默认的GeoSite数据
        if let Err(e) = db.load_default_data() {
            warn!("加载默认GeoSite数据失败: {}", e);
        }

        db
    }

    /// 检查域名是否属于指定的GeoSite
    pub fn contains(&self, geosite: &str, domain: &str) -> Result<bool> {
        debug!("检查域名 {} 是否属于 geosite:{}", domain, geosite);

        // 直接查找
        if let Some(domains) = self.geosite_domains.get(geosite) {
            if domains.contains(domain) {
                return Ok(true);
            }

            // 检查域名后缀匹配
            for geosite_domain in domains {
                if geosite_domain.starts_with('.') && domain.ends_with(geosite_domain) {
                    return Ok(true);
                }
                if domain.ends_with(&format!(".{}", geosite_domain)) {
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    /// 获取域名的GeoSite标识
    pub fn get_geosite(&self, domain: &str) -> Option<&String> {
        self.domain_geosite.get(domain)
    }

    /// 添加域名到GeoSite
    pub fn add_domain(&mut self, geosite: &str, domain: &str) {
        self.geosite_domains
            .entry(geosite.to_string())
            .or_insert_with(HashSet::new)
            .insert(domain.to_string());

        self.domain_geosite.insert(domain.to_string(), geosite.to_string());
    }

    /// 批量添加域名
    pub fn add_domains(&mut self, geosite: &str, domains: &[String]) {
        for domain in domains {
            self.add_domain(geosite, domain);
        }
    }

    /// 加载默认的GeoSite数据
    fn load_default_data(&mut self) -> Result<()> {
        info!("📋 加载默认GeoSite数据...");

        // 中国大陆网站
        let cn_domains = vec![
            "baidu.com".to_string(),
            "qq.com".to_string(),
            "taobao.com".to_string(),
            "tmall.com".to_string(),
            "jd.com".to_string(),
            "weibo.com".to_string(),
            "sina.com.cn".to_string(),
            "163.com".to_string(),
            "126.com".to_string(),
            "sohu.com".to_string(),
            "youku.com".to_string(),
            "iqiyi.com".to_string(),
            "bilibili.com".to_string(),
            "zhihu.com".to_string(),
            "douban.com".to_string(),
            "alipay.com".to_string(),
            "wechat.com".to_string(),
            "tencent.com".to_string(),
            "alibaba.com".to_string(),
        ];

        self.add_domains("cn", &cn_domains);

        // Google服务
        let google_domains = vec![
            "google.com".to_string(),
            "googleapis.com".to_string(),
            "googleusercontent.com".to_string(),
            "googlevideo.com".to_string(),
            "gstatic.com".to_string(),
            "gmail.com".to_string(),
            "youtube.com".to_string(),
            "ytimg.com".to_string(),
        ];

        self.add_domains("google", &google_domains);

        // 社交媒体
        let social_domains = vec![
            "facebook.com".to_string(),
            "twitter.com".to_string(),
            "instagram.com".to_string(),
            "linkedin.com".to_string(),
            "reddit.com".to_string(),
        ];

        self.add_domains("social", &social_domains);

        info!("✅ 已加载 {} 个GeoSite分类", self.geosite_domains.len());
        Ok(())
    }

    /// 获取统计信息
    pub fn get_stats(&self) -> GeoSiteStats {
        GeoSiteStats {
            geosite_count: self.geosite_domains.len(),
            domain_count: self.domain_geosite.len(),
        }
    }
}

/// GeoSite统计信息
#[derive(Debug, Clone)]
pub struct GeoSiteStats {
    /// GeoSite分类数量
    pub geosite_count: usize,
    /// 域名总数
    pub domain_count: usize,
}

impl Default for GeoSiteDatabase {
    fn default() -> Self {
        Self::new()
    }
}
