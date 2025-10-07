//! 域名分类器模块
//! 
//! 基于v2rayN算法实现智能域名分类功能

pub mod domain_classifier;
pub mod geosite;
pub mod rules;

// 重新导出主要类型
pub use domain_classifier::{DomainClassifier, DomainCategory};
pub use geosite::GeoSiteDatabase;
pub use rules::{ClassificationRule, ClassificationResult};
