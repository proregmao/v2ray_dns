use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Duration序列化辅助模块
mod duration_serde {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use std::time::Duration;

    pub fn serialize<S>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // 序列化为简单的秒数字符串格式
        let secs = duration.as_secs();
        serializer.serialize_str(&format!("{}s", secs))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Duration, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        parse_duration(&s).map_err(D::Error::custom)
    }

    /// 解析Duration字符串
    /// 支持格式: "10s", "5m", "1h", "30ms", "500us", "1000ns"
    fn parse_duration(s: &str) -> Result<Duration, String> {
        if s.is_empty() {
            return Err("Duration string is empty".to_string());
        }

        let s = s.trim();
        
        // 尝试解析数字和单位
        let (num_str, unit) = if s.ends_with("ns") {
            (&s[..s.len()-2], "ns")
        } else if s.ends_with("us") || s.ends_with("μs") {
            (&s[..s.len()-2], "us")
        } else if s.ends_with("ms") {
            (&s[..s.len()-2], "ms")
        } else if s.ends_with('s') {
            (&s[..s.len()-1], "s")
        } else if s.ends_with('m') {
            (&s[..s.len()-1], "m")
        } else if s.ends_with('h') {
            (&s[..s.len()-1], "h")
        } else {
            // 默认为秒
            (s, "s")
        };

        let num: f64 = num_str.parse()
            .map_err(|_| format!("Invalid number in duration: {}", num_str))?;

        if num < 0.0 {
            return Err("Duration cannot be negative".to_string());
        }

        let duration = match unit {
            "ns" => Duration::from_nanos(num as u64),
            "us" => Duration::from_micros((num * 1000.0) as u64),
            "ms" => Duration::from_millis((num * 1000.0) as u64),
            "s" => Duration::from_secs_f64(num),
            "m" => Duration::from_secs_f64(num * 60.0),
            "h" => Duration::from_secs_f64(num * 3600.0),
            _ => return Err(format!("Unknown duration unit: {}", unit)),
        };

        Ok(duration)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TestConfig {
    #[serde(with = "duration_serde")]
    pub request_timeout: Duration,
    #[serde(with = "duration_serde")]
    pub timeout: Duration,
    #[serde(with = "duration_serde")]
    pub ttl: Duration,
}

fn main() {
    let yaml_content = r#"
request_timeout: 10s
timeout: 5s
ttl: 300s
"#;

    println!("🧪 测试Duration解析...");
    println!("YAML内容:\n{}", yaml_content);

    match serde_yaml::from_str::<TestConfig>(yaml_content) {
        Ok(config) => {
            println!("✅ 解析成功!");
            println!("request_timeout: {:?}", config.request_timeout);
            println!("timeout: {:?}", config.timeout);
            println!("ttl: {:?}", config.ttl);
        }
        Err(e) => {
            println!("❌ 解析失败: {}", e);
        }
    }
}
