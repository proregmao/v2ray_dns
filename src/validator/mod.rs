//! IP验证器模块
//! 
//! 实现期望IP验证功能，根据域名分类验证DNS响应的IP地址是否符合预期

pub mod expected_ip;
pub mod geoip;

pub use expected_ip::{ExpectedIpValidator, ValidationResult, ValidationConfig};
pub use geoip::{GeoIpDatabase, IpLocation, CountryCode};
