//! 域名分类器
//! 
//! 基于v2rayN算法实现智能域名分类

use std::collections::HashMap;
use regex::Regex;
use tracing::{info, warn, debug, error};
use anyhow::{Result, Context};

use crate::classifier::geosite::GeoSiteDatabase;
use crate::classifier::rules::{ClassificationRule, RuleType, RulePriority};

/// 域名分类结果
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DomainCategory {
    /// 直连（国内）
    Direct,
    /// 代理（国外）
    Proxy,
}

/// 域名分类器
#[derive(Debug)]
pub struct DomainClassifier {
    /// 自定义规则
    custom_rules: Vec<ClassificationRule>,
    /// 精确域名匹配规则
    exact_domains: HashMap<String, DomainCategory>,
    /// 域名后缀规则
    suffix_rules: HashMap<String, DomainCategory>,
    /// 关键词规则
    keyword_rules: Vec<(String, DomainCategory)>,
    /// 正则表达式规则
    regex_rules: Vec<(Regex, DomainCategory)>,
    /// GeoSite数据库
    geosite_db: Option<GeoSiteDatabase>,
    /// 默认分类
    default_category: DomainCategory,
    /// 规则统计
    rules_count: usize,
}

impl DomainClassifier {
    /// 创建新的域名分类器
    pub fn new() -> Result<Self> {
        Ok(Self {
            custom_rules: Vec::new(),
            exact_domains: HashMap::new(),
            suffix_rules: HashMap::new(),
            keyword_rules: Vec::new(),
            regex_rules: Vec::new(),
            geosite_db: None,
            default_category: DomainCategory::Direct, // 默认直连（更保守的策略）
            rules_count: 0,
        })
    }

    /// 加载默认规则
    pub fn load_default_rules(&mut self) -> Result<()> {
        info!("📚 加载默认域名分类规则");

        // 加载国内域名规则
        self.load_domestic_rules()?;
        
        // 加载国外域名规则
        self.load_foreign_rules()?;

        // 尝试加载GeoSite数据库
        if let Err(e) = self.load_geosite_database() {
            warn!("加载GeoSite数据库失败: {}", e);
        }

        self.update_rules_count();
        info!("✅ 默认规则加载完成，共 {} 条规则", self.rules_count);

        Ok(())
    }

    /// 加载国内域名规则
    fn load_domestic_rules(&mut self) -> Result<()> {
        debug!("加载国内域名规则");

        // 精确域名匹配（大幅扩展）
        let domestic_domains = vec![
            // 搜索引擎
            "baidu.com", "hao123.com", "www.hao123.com", "so.com", "sogou.com", "soso.com",
            // 社交媒体
            "qq.com", "weibo.com", "sina.com.cn", "wechat.com", "tencent.com",
            // 电商平台
            "taobao.com", "tmall.com", "jd.com", "alibaba.com", "alipay.com", "1688.com",
            "suning.com", "gome.com.cn", "dangdang.com", "vip.com", "yhd.com",
            // 邮箱服务
            "163.com", "126.com", "qq.com", "sina.com", "sohu.com", "139.com", "189.cn",
            // 视频网站
            "youku.com", "iqiyi.com", "bilibili.com", "tudou.com", "56.com", "acfun.cn",
            "le.com", "pptv.com", "mgtv.com", "cntv.cn", "tv.sohu.com",
            // 新闻门户
            "sina.com.cn", "sohu.com", "163.com", "qq.com", "people.com.cn", "xinhuanet.com",
            "chinanews.com", "china.com", "cctv.com", "cnr.cn", "gmw.cn",
            // 知识社区
            "zhihu.com", "douban.com", "tieba.baidu.com", "zhidao.baidu.com", "guokr.com",
            // 工具网站
            "12306.cn", "ctrip.com", "qunar.com", "dianping.com", "meituan.com",
            "ele.me", "gaode.com", "amap.com", "weather.com.cn",
            // 游戏平台
            "4399.com", "7k7k.com", "17173.com", "duowan.com", "178.com", "nga.cn",
            // 金融服务
            "alipay.com", "icbc.com.cn", "ccb.com", "boc.cn", "abchina.com", "psbc.com",
            "cmbchina.com", "bankcomm.com", "cib.com.cn", "cmbc.com.cn",
            // 教育网站
            "edu.cn", "pku.edu.cn", "tsinghua.edu.cn", "fudan.edu.cn", "sjtu.edu.cn",
            "zju.edu.cn", "nju.edu.cn", "ustc.edu.cn", "hit.edu.cn", "bnu.edu.cn",
            // 政府网站
            "gov.cn", "beijing.gov.cn", "shanghai.gov.cn", "guangzhou.gov.cn",
            // 科技公司
            "huawei.com", "xiaomi.com", "oppo.com", "vivo.com", "meizu.com", "oneplus.com",
            "dji.com", "bytedance.com", "toutiao.com", "douyin.com",
            // 云服务
            "aliyun.com", "qcloud.com", "baidubce.com", "ucloud.cn", "qiniu.com",
        ];

        for domain in domestic_domains {
            self.exact_domains.insert(domain.to_string(), DomainCategory::Direct);
        }

        // 域名后缀规则（大幅扩展）
        let domestic_suffixes = vec![
            // 中国顶级域名
            ".cn",
            ".com.cn",
            ".net.cn",
            ".org.cn",
            ".gov.cn",
            ".edu.cn",
            ".mil.cn",
            ".ac.cn",
            ".ah.cn",
            ".bj.cn",
            ".cq.cn",
            ".fj.cn",
            ".gd.cn",
            ".gs.cn",
            ".gz.cn",
            ".gx.cn",
            ".ha.cn",
            ".hb.cn",
            ".he.cn",
            ".hi.cn",
            ".hk.cn",
            ".hl.cn",
            ".hn.cn",
            ".jl.cn",
            ".js.cn",
            ".jx.cn",
            ".ln.cn",
            ".mo.cn",
            ".nm.cn",
            ".nx.cn",
            ".qh.cn",
            ".sc.cn",
            ".sd.cn",
            ".sh.cn",
            ".sn.cn",
            ".sx.cn",
            ".tj.cn",
            ".tw.cn",
            ".xj.cn",
            ".xz.cn",
            ".yn.cn",
            ".zj.cn",
        ];

        for suffix in domestic_suffixes {
            self.suffix_rules.insert(suffix.to_string(), DomainCategory::Direct);
        }

        // 关键词规则（大幅扩展）
        let domestic_keywords = vec![
            // 主要公司品牌
            "baidu", "hao123", "tencent", "alibaba", "taobao", "tmall", "alipay",
            "wechat", "weixin", "qq", "sina", "sohu", "163", "126", "139",
            "youku", "iqiyi", "bilibili", "zhihu", "douban", "meituan", "dianping",
            "ctrip", "qunar", "jd", "suning", "gome", "dangdang", "vip",
            // 中文关键词（拼音）
            "zhongguo", "china", "beijing", "shanghai", "guangzhou", "shenzhen",
            "hangzhou", "nanjing", "wuhan", "chengdu", "xian", "tianjin",
            // 行业关键词
            "bank", "gov", "edu", "mil", "org", "net", "com",
            // 特殊标识
            "cn", "chinese", "中国", "中文", "华为", "小米", "oppo", "vivo",
            "字节", "抖音", "头条", "快手", "美团", "滴滴", "京东", "淘宝",
        ];

        for keyword in domestic_keywords {
            self.keyword_rules.push((keyword.to_string(), DomainCategory::Direct));
        }

        Ok(())
    }

    /// 加载国外域名规则
    fn load_foreign_rules(&mut self) -> Result<()> {
        debug!("加载国外域名规则");

        // 精确域名匹配
        let foreign_domains = vec![
            "google.com",
            "youtube.com",
            "facebook.com",
            "twitter.com",
            "instagram.com",
            "github.com",
            "stackoverflow.com",
            "reddit.com",
            "wikipedia.org",
            "amazon.com",
            "netflix.com",
            "spotify.com",
            "discord.com",
            "telegram.org",
            "whatsapp.com",
            "zoom.us",
            "dropbox.com",
            "onedrive.com",
            "icloud.com",
        ];

        for domain in foreign_domains {
            self.exact_domains.insert(domain.to_string(), DomainCategory::Proxy);
        }

        // 关键词规则
        let foreign_keywords = vec![
            "google",
            "youtube", 
            "facebook",
            "twitter",
            "instagram",
            "github",
            "stackoverflow",
            "reddit",
            "wikipedia",
            "amazon",
            "netflix",
            "spotify",
            "discord",
            "telegram",
            "whatsapp",
            "zoom",
            "dropbox",
            "onedrive",
            "icloud",
        ];

        for keyword in foreign_keywords {
            self.keyword_rules.push((keyword.to_string(), DomainCategory::Proxy));
        }

        Ok(())
    }

    /// 加载GeoSite数据库
    fn load_geosite_database(&mut self) -> Result<()> {
        debug!("尝试加载GeoSite数据库");

        // 尝试加载内置的简化版GeoSite数据库
        match self.load_builtin_geosite_database() {
            Ok(db) => {
                self.geosite_db = Some(db);
                info!("✅ 内置GeoSite数据库加载成功");
            }
            Err(e) => {
                warn!("内置GeoSite数据库加载失败: {}", e);
                // 继续使用默认规则
            }
        }

        Ok(())
    }

    /// 加载内置的简化版GeoSite数据库
    fn load_builtin_geosite_database(&self) -> Result<GeoSiteDatabase> {
        let mut db = GeoSiteDatabase::new();

        // 基于v2rayNG的geosite:cn规则，添加大量中国域名
        let china_domains = vec![
            // 主要搜索引擎和门户
            "baidu.com", "so.com", "sogou.com", "soso.com", "hao123.com",
            "sina.com.cn", "sohu.com", "163.com", "qq.com", "people.com.cn",
            "xinhuanet.com", "chinanews.com", "china.com", "cctv.com", "cnr.cn",

            // 电商平台
            "taobao.com", "tmall.com", "jd.com", "alibaba.com", "1688.com",
            "suning.com", "gome.com.cn", "dangdang.com", "vip.com", "yhd.com",
            "pinduoduo.com", "meituan.com", "dianping.com", "ele.me",

            // 社交媒体和通讯
            "wechat.com", "weixin.qq.com", "tencent.com", "weibo.com",
            "douyin.com", "toutiao.com", "kuaishou.com",

            // 视频和娱乐
            "youku.com", "iqiyi.com", "bilibili.com", "tudou.com", "56.com",
            "acfun.cn", "le.com", "pptv.com", "mgtv.com", "tv.sohu.com",

            // 邮箱服务
            "126.com", "139.com", "189.cn", "21cn.com", "tom.com",

            // 知识和社区
            "zhihu.com", "douban.com", "tieba.baidu.com", "zhidao.baidu.com",
            "guokr.com", "csdn.net", "cnblogs.com", "oschina.net",

            // 工具和服务
            "12306.cn", "ctrip.com", "qunar.com", "gaode.com", "amap.com",
            "weather.com.cn", "ip138.com", "chinaz.com", "admin5.com",

            // 游戏平台
            "4399.com", "7k7k.com", "17173.com", "duowan.com", "178.com",
            "nga.cn", "tgbus.com", "gamersky.com",

            // 金融服务
            "alipay.com", "icbc.com.cn", "ccb.com", "boc.cn", "abchina.com",
            "psbc.com", "cmbchina.com", "bankcomm.com", "cib.com.cn",

            // 科技公司
            "huawei.com", "xiaomi.com", "oppo.com", "vivo.com", "meizu.com",
            "oneplus.com", "dji.com", "bytedance.com", "lenovo.com.cn",

            // 云服务和开发
            "aliyun.com", "qcloud.com", "baidubce.com", "ucloud.cn",
            "qiniu.com", "upyun.com", "gitee.com",

            // 新闻和媒体
            "gmw.cn", "chinadaily.com.cn", "ce.cn", "youth.cn", "cyol.com",
            "thepaper.cn", "caixin.com", "ftchinese.com",
        ];

        // 添加中国域名
        for domain in china_domains {
            db.add_domain(domain.to_string(), crate::classifier::geosite::GeoLocation::China);
        }

        // 添加中国顶级域名后缀的通用规则
        let china_tlds = vec![
            "cn", "com.cn", "net.cn", "org.cn", "gov.cn", "edu.cn",
            "mil.cn", "ac.cn", "ah.cn", "bj.cn", "cq.cn", "fj.cn",
            "gd.cn", "gs.cn", "gz.cn", "gx.cn", "ha.cn", "hb.cn",
            "he.cn", "hi.cn", "hk.cn", "hl.cn", "hn.cn", "jl.cn",
            "js.cn", "jx.cn", "ln.cn", "mo.cn", "nm.cn", "nx.cn",
            "qh.cn", "sc.cn", "sd.cn", "sh.cn", "sn.cn", "sx.cn",
            "tj.cn", "tw.cn", "xj.cn", "xz.cn", "yn.cn", "zj.cn",
        ];

        // 为每个TLD添加通配符规则（简化实现）
        for tld in china_tlds {
            db.add_domain(format!("*.{}", tld), crate::classifier::geosite::GeoLocation::China);
        }

        info!("✅ 内置GeoSite数据库构建完成，包含 {} 个域名规则", db.get_domain_count());
        Ok(db)
    }

    /// 分类域名
    pub fn classify_domain(&self, domain: &str) -> Result<DomainCategory> {
        let domain = domain.trim_end_matches('.');
        debug!("🔍 分类域名: {}", domain);

        // 1. 自定义规则（最高优先级）
        for rule in &self.custom_rules {
            if let Some(category) = self.match_custom_rule(rule, domain)? {
                debug!("✅ 自定义规则匹配: {} -> {:?}", domain, category);
                return Ok(category);
            }
        }

        // 2. 精确域名匹配
        if let Some(&category) = self.exact_domains.get(domain) {
            debug!("✅ 精确匹配: {} -> {:?}", domain, category);
            return Ok(category);
        }

        // 3. GeoSite地理标识（如果可用）
        if let Some(ref geosite_db) = self.geosite_db {
            if let Ok(Some(category)) = geosite_db.classify_domain(domain) {
                debug!("✅ GeoSite匹配: {} -> {:?}", domain, category);
                return Ok(category);
            }
        }

        // 4. 域名后缀匹配
        for (suffix, &category) in &self.suffix_rules {
            if domain.ends_with(suffix) {
                debug!("✅ 后缀匹配: {} -> {:?} ({})", domain, category, suffix);
                return Ok(category);
            }
        }

        // 5. 关键词匹配
        for (keyword, category) in &self.keyword_rules {
            if domain.contains(keyword) {
                debug!("✅ 关键词匹配: {} -> {:?} ({})", domain, category, keyword);
                return Ok(*category);
            }
        }

        // 6. 正则表达式匹配
        for (regex, category) in &self.regex_rules {
            if regex.is_match(domain) {
                debug!("✅ 正则匹配: {} -> {:?}", domain, category);
                return Ok(*category);
            }
        }

        // 7. 默认规则
        debug!("🔄 使用默认分类: {} -> {:?}", domain, self.default_category);
        Ok(self.default_category)
    }

    /// 匹配自定义规则
    fn match_custom_rule(&self, rule: &ClassificationRule, domain: &str) -> Result<Option<DomainCategory>> {
        match rule.rule_type {
            RuleType::Exact => {
                if domain == rule.pattern {
                    return Ok(Some(rule.category));
                }
            }
            RuleType::Suffix => {
                if domain.ends_with(&rule.pattern) {
                    return Ok(Some(rule.category));
                }
            }
            RuleType::Keyword => {
                if domain.contains(&rule.pattern) {
                    return Ok(Some(rule.category));
                }
            }
            RuleType::Regex => {
                let regex = Regex::new(&rule.pattern)
                    .context("编译正则表达式失败")?;
                if regex.is_match(domain) {
                    return Ok(Some(rule.category));
                }
            }
        }
        
        Ok(None)
    }

    /// 添加自定义规则
    pub fn add_custom_rule(&mut self, rule: ClassificationRule) {
        self.custom_rules.push(rule);
        self.custom_rules.sort_by_key(|r| r.priority as i32);
        self.update_rules_count();
    }

    /// 移除自定义规则
    pub fn remove_custom_rule(&mut self, pattern: &str) -> bool {
        let original_len = self.custom_rules.len();
        self.custom_rules.retain(|rule| rule.pattern != pattern);
        let removed = self.custom_rules.len() != original_len;
        
        if removed {
            self.update_rules_count();
        }
        
        removed
    }

    /// 设置默认分类
    pub fn set_default_category(&mut self, category: DomainCategory) {
        self.default_category = category;
    }

    /// 获取规则数量
    pub fn get_rules_count(&self) -> usize {
        self.rules_count
    }

    /// 更新规则统计
    fn update_rules_count(&mut self) {
        self.rules_count = self.custom_rules.len() 
            + self.exact_domains.len()
            + self.suffix_rules.len()
            + self.keyword_rules.len()
            + self.regex_rules.len();
    }

    /// 获取分类统计
    pub fn get_classification_stats(&self) -> ClassificationStats {
        ClassificationStats {
            custom_rules: self.custom_rules.len(),
            exact_domains: self.exact_domains.len(),
            suffix_rules: self.suffix_rules.len(),
            keyword_rules: self.keyword_rules.len(),
            regex_rules: self.regex_rules.len(),
            total_rules: self.rules_count,
            has_geosite: self.geosite_db.is_some(),
            default_category: self.default_category,
        }
    }
}

/// 分类统计信息
#[derive(Debug, Clone)]
pub struct ClassificationStats {
    pub custom_rules: usize,
    pub exact_domains: usize,
    pub suffix_rules: usize,
    pub keyword_rules: usize,
    pub regex_rules: usize,
    pub total_rules: usize,
    pub has_geosite: bool,
    pub default_category: DomainCategory,
}

impl Default for DomainClassifier {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classifier_creation() {
        let classifier = DomainClassifier::new();
        assert!(classifier.is_ok());
        
        let classifier = classifier.unwrap();
        assert_eq!(classifier.get_rules_count(), 0);
    }

    #[test]
    fn test_load_default_rules() {
        let mut classifier = DomainClassifier::new().unwrap();
        let result = classifier.load_default_rules();
        assert!(result.is_ok());
        assert!(classifier.get_rules_count() > 0);
    }

    #[test]
    fn test_domain_classification() {
        let mut classifier = DomainClassifier::new().unwrap();
        classifier.load_default_rules().unwrap();

        // 测试国内域名
        let result = classifier.classify_domain("baidu.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), DomainCategory::Direct);

        // 测试国外域名
        let result = classifier.classify_domain("google.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), DomainCategory::Proxy);

        // 测试后缀匹配
        let result = classifier.classify_domain("example.com.cn");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), DomainCategory::Direct);
    }

    #[test]
    fn test_custom_rules() {
        let mut classifier = DomainClassifier::new().unwrap();
        
        let rule = ClassificationRule {
            pattern: "test.example.com".to_string(),
            rule_type: RuleType::Exact,
            category: DomainCategory::Direct,
            priority: RulePriority::High,
        };
        
        classifier.add_custom_rule(rule);
        assert_eq!(classifier.get_rules_count(), 1);

        let result = classifier.classify_domain("test.example.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), DomainCategory::Direct);
    }
}
