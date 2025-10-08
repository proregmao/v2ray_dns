//! 分类规则定义
//! 
//! 定义域名分类规则的数据结构和类型

use serde::{Deserialize, Serialize};
use crate::classifier::domain_classifier::DomainCategory;

/// 分类规则
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationRule {
    /// 规则模式
    pub pattern: String,
    /// 规则类型
    pub rule_type: RuleType,
    /// 分类结果
    pub category: DomainCategory,
    /// 规则优先级
    pub priority: RulePriority,
}

/// 规则类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleType {
    /// 精确匹配
    Exact,
    /// 后缀匹配
    Suffix,
    /// 关键词匹配
    Keyword,
    /// 正则表达式匹配
    Regex,
}

/// 规则优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RulePriority {
    /// 最高优先级
    Highest = 0,
    /// 高优先级
    High = 1,
    /// 中等优先级
    Medium = 2,
    /// 低优先级
    Low = 3,
    /// 最低优先级
    Lowest = 4,
}

impl ClassificationRule {
    /// 创建精确匹配规则
    pub fn exact(pattern: String, category: DomainCategory) -> Self {
        Self {
            pattern,
            rule_type: RuleType::Exact,
            category,
            priority: RulePriority::High,
        }
    }

    /// 创建后缀匹配规则
    pub fn suffix(pattern: String, category: DomainCategory) -> Self {
        Self {
            pattern,
            rule_type: RuleType::Suffix,
            category,
            priority: RulePriority::Medium,
        }
    }

    /// 创建关键词匹配规则
    pub fn keyword(pattern: String, category: DomainCategory) -> Self {
        Self {
            pattern,
            rule_type: RuleType::Keyword,
            category,
            priority: RulePriority::Low,
        }
    }

    /// 创建正则表达式匹配规则
    pub fn regex(pattern: String, category: DomainCategory) -> Self {
        Self {
            pattern,
            rule_type: RuleType::Regex,
            category,
            priority: RulePriority::Lowest,
        }
    }

    /// 设置优先级
    pub fn with_priority(mut self, priority: RulePriority) -> Self {
        self.priority = priority;
        self
    }

    /// 验证规则
    pub fn validate(&self) -> Result<(), String> {
        if self.pattern.is_empty() {
            return Err("规则模式不能为空".to_string());
        }

        // 验证正则表达式
        if self.rule_type == RuleType::Regex {
            if let Err(e) = regex::Regex::new(&self.pattern) {
                return Err(format!("无效的正则表达式: {}", e));
            }
        }

        Ok(())
    }
}

/// 规则集合
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleSet {
    /// 规则名称
    pub name: String,
    /// 规则描述
    pub description: String,
    /// 规则列表
    pub rules: Vec<ClassificationRule>,
    /// 版本
    pub version: String,
    /// 创建时间
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 更新时间
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl RuleSet {
    /// 创建新的规则集合
    pub fn new(name: String, description: String) -> Self {
        let now = chrono::Utc::now();
        Self {
            name,
            description,
            rules: Vec::new(),
            version: "1.0.0".to_string(),
            created_at: now,
            updated_at: now,
        }
    }

    /// 添加规则
    pub fn add_rule(&mut self, rule: ClassificationRule) -> Result<(), String> {
        rule.validate()?;
        self.rules.push(rule);
        self.sort_rules();
        self.updated_at = chrono::Utc::now();
        Ok(())
    }

    /// 移除规则
    pub fn remove_rule(&mut self, pattern: &str) -> bool {
        let original_len = self.rules.len();
        self.rules.retain(|rule| rule.pattern != pattern);
        let removed = self.rules.len() != original_len;
        
        if removed {
            self.updated_at = chrono::Utc::now();
        }
        
        removed
    }

    /// 按优先级排序规则
    pub fn sort_rules(&mut self) {
        self.rules.sort_by_key(|rule| rule.priority as i32);
    }

    /// 获取规则数量
    pub fn get_rule_count(&self) -> usize {
        self.rules.len()
    }

    /// 按类型获取规则统计
    pub fn get_rule_stats(&self) -> RuleStats {
        let mut stats = RuleStats::default();
        
        for rule in &self.rules {
            match rule.rule_type {
                RuleType::Exact => stats.exact += 1,
                RuleType::Suffix => stats.suffix += 1,
                RuleType::Keyword => stats.keyword += 1,
                RuleType::Regex => stats.regex += 1,
            }
            
            match rule.category {
                DomainCategory::Direct => stats.direct += 1,
                DomainCategory::Proxy => stats.proxy += 1,
            }
        }
        
        stats.total = self.rules.len();
        stats
    }

    /// 从JSON文件加载规则集合
    pub fn from_json_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let rule_set: Self = serde_json::from_str(&content)?;
        Ok(rule_set)
    }

    /// 保存规则集合到JSON文件
    pub fn save_to_json_file(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// 从YAML文件加载规则集合
    pub fn from_yaml_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let rule_set: Self = serde_yaml::from_str(&content)?;
        Ok(rule_set)
    }

    /// 保存规则集合到YAML文件
    pub fn save_to_yaml_file(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let content = serde_yaml::to_string(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

/// 规则统计信息
#[derive(Debug, Default, Clone)]
pub struct RuleStats {
    pub exact: usize,
    pub suffix: usize,
    pub keyword: usize,
    pub regex: usize,
    pub direct: usize,
    pub proxy: usize,
    pub total: usize,
}

impl Default for RuleSet {
    fn default() -> Self {
        Self::new("Default".to_string(), "Default rule set".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_classification_rule_creation() {
        let rule = ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct);
        assert_eq!(rule.pattern, "example.com");
        assert_eq!(rule.rule_type, RuleType::Exact);
        assert_eq!(rule.category, DomainCategory::Direct);
        assert_eq!(rule.priority, RulePriority::High);
    }

    #[test]
    fn test_rule_validation() {
        // 有效规则
        let rule = ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct);
        assert!(rule.validate().is_ok());

        // 空模式
        let rule = ClassificationRule::exact("".to_string(), DomainCategory::Direct);
        assert!(rule.validate().is_err());

        // 有效正则表达式
        let rule = ClassificationRule::regex(r".*\.com$".to_string(), DomainCategory::Direct);
        assert!(rule.validate().is_ok());

        // 无效正则表达式
        let rule = ClassificationRule::regex("[".to_string(), DomainCategory::Direct);
        assert!(rule.validate().is_err());
    }

    #[test]
    fn test_rule_set_operations() {
        let mut rule_set = RuleSet::new("Test".to_string(), "Test rule set".to_string());
        
        let rule1 = ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct);
        let rule2 = ClassificationRule::suffix(".cn".to_string(), DomainCategory::Direct);
        
        assert!(rule_set.add_rule(rule1).is_ok());
        assert!(rule_set.add_rule(rule2).is_ok());
        assert_eq!(rule_set.get_rule_count(), 2);

        // 移除规则
        assert!(rule_set.remove_rule("example.com"));
        assert_eq!(rule_set.get_rule_count(), 1);
        
        // 移除不存在的规则
        assert!(!rule_set.remove_rule("nonexistent.com"));
    }

    #[test]
    fn test_rule_stats() {
        let mut rule_set = RuleSet::new("Test".to_string(), "Test rule set".to_string());
        
        rule_set.add_rule(ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct)).unwrap();
        rule_set.add_rule(ClassificationRule::suffix(".cn".to_string(), DomainCategory::Direct)).unwrap();
        rule_set.add_rule(ClassificationRule::keyword("google".to_string(), DomainCategory::Proxy)).unwrap();
        
        let stats = rule_set.get_rule_stats();
        assert_eq!(stats.exact, 1);
        assert_eq!(stats.suffix, 1);
        assert_eq!(stats.keyword, 1);
        assert_eq!(stats.direct, 2);
        assert_eq!(stats.proxy, 1);
        assert_eq!(stats.total, 3);
    }

    #[test]
    fn test_rule_priority_ordering() {
        let mut rule_set = RuleSet::new("Test".to_string(), "Test rule set".to_string());
        
        // 添加不同优先级的规则
        rule_set.add_rule(
            ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct)
                .with_priority(RulePriority::Low)
        ).unwrap();
        
        rule_set.add_rule(
            ClassificationRule::exact("test.com".to_string(), DomainCategory::Direct)
                .with_priority(RulePriority::Highest)
        ).unwrap();
        
        // 规则应该按优先级排序
        assert_eq!(rule_set.rules[0].priority, RulePriority::Highest);
        assert_eq!(rule_set.rules[1].priority, RulePriority::Low);
    }

    #[test]
    fn test_json_serialization() {
        let mut rule_set = RuleSet::new("Test".to_string(), "Test rule set".to_string());
        rule_set.add_rule(ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct)).unwrap();

        // 序列化到JSON
        let json = serde_json::to_string(&rule_set).unwrap();
        assert!(json.contains("example.com"));

        // 从JSON反序列化
        let deserialized: RuleSet = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, rule_set.name);
        assert_eq!(deserialized.get_rule_count(), 1);
    }

    #[test]
    fn test_file_operations() {
        let mut rule_set = RuleSet::new("Test".to_string(), "Test rule set".to_string());
        rule_set.add_rule(ClassificationRule::exact("example.com".to_string(), DomainCategory::Direct)).unwrap();

        // 测试JSON文件操作
        let temp_file = NamedTempFile::new().unwrap();
        let json_path = temp_file.path().to_str().unwrap();
        
        assert!(rule_set.save_to_json_file(json_path).is_ok());
        let loaded_rule_set = RuleSet::from_json_file(json_path).unwrap();
        assert_eq!(loaded_rule_set.get_rule_count(), 1);

        // 测试YAML文件操作
        let temp_file = NamedTempFile::new().unwrap();
        let yaml_path = temp_file.path().to_str().unwrap();
        
        assert!(rule_set.save_to_yaml_file(yaml_path).is_ok());
        let loaded_rule_set = RuleSet::from_yaml_file(yaml_path).unwrap();
        assert_eq!(loaded_rule_set.get_rule_count(), 1);
    }
}
