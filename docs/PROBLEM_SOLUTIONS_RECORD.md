# Smart DNS Server 问题解决方案记录

## 🚨 遇到的问题

### 1. 端口冲突问题
**问题描述**：
- Ubuntu系统默认启用systemd-resolved服务，占用标准DNS端口53
- Smart DNS被迫使用备用端口5353
- 系统DNS配置(`/etc/resolv.conf`)指向127.0.0.1:53，但实际服务在5353端口
- 导致`nslookup`、`ping`等系统DNS查询失败

**解决方法**：
```bash
# 1. 停止并禁用systemd-resolved
sudo systemctl stop systemd-resolved
sudo systemctl disable systemd-resolved

# 2. 重新创建resolv.conf
sudo rm /etc/resolv.conf
echo "nameserver 127.0.0.1" | sudo tee /etc/resolv.conf
sudo chattr +i /etc/resolv.conf  # 防止被覆盖

# 3. 重启Smart DNS服务
sudo systemctl restart smart-dns-server
```

### 2. DNS污染问题
**问题描述**：
- 国外域名(google.com, youtube.com)解析返回被污染的IP
- youtube.com → 31.13.94.37 (Facebook IP)
- google.com → 59.24.3.174 (污染IP)
- 2001::1 (典型污染IPv6地址)

**根本原因**：
- 虽然Smart DNS正确分类了国外域名
- 但使用的上游DNS服务器(1.1.1.1:53)在网络层被拦截/污染
- 需要使用加密DNS(DoH/DoT)绕过污染

**理想解决方案**：
- 使用Cloudflare DoH: `https://1.1.1.1/dns-query`
- 使用Cloudflare DoT: `tls://1.1.1.1:853`
- 但当前代码不支持DoH/DoT协议

## 🎯 源码改进方案

### 核心思路
创建一个**智能问题检测和自动修复系统**，在程序启动时自动处理各种环境问题：

1. **端口冲突自动处理**
2. **DNS污染检测和绕过**
3. **DoH/DoT支持**
4. **网络环境自适应**

### 建议的源码结构

#### 1. 创建问题检测和修复模块
```rust
// src/system/problem_solver.rs
pub struct SystemProblemSolver {
    config: Arc<SmartDnsConfig>,
}

impl SystemProblemSolver {
    pub async fn detect_and_fix_all_problems(&self) -> Result<()> {
        // 1. 检测并修复端口冲突
        self.fix_port_conflicts().await?;
        
        // 2. 检测并修复DNS污染
        self.fix_dns_pollution().await?;
        
        // 3. 优化上游DNS配置
        self.optimize_upstream_dns().await?;
        
        Ok(())
    }
    
    async fn fix_port_conflicts(&self) -> Result<()> {
        // 自动检测systemd-resolved冲突
        // 自动禁用systemd-resolved
        // 自动修复/etc/resolv.conf
    }
    
    async fn fix_dns_pollution(&self) -> Result<()> {
        // 检测DNS污染
        // 自动切换到加密DNS
        // 验证修复效果
    }
}
```

#### 2. 添加DoH/DoT支持
```rust
// src/upstream/encrypted_dns.rs
pub enum EncryptedDnsType {
    DoH(String),  // https://1.1.1.1/dns-query
    DoT(String),  // tls://1.1.1.1:853
}

pub struct EncryptedDnsClient {
    client_type: EncryptedDnsType,
    http_client: Option<reqwest::Client>,
    tls_client: Option<TlsStream>,
}

impl EncryptedDnsClient {
    pub async fn query(&self, domain: &str, record_type: RecordType) -> Result<Vec<IpAddr>> {
        match &self.client_type {
            EncryptedDnsType::DoH(url) => self.query_doh(url, domain, record_type).await,
            EncryptedDnsType::DoT(server) => self.query_dot(server, domain, record_type).await,
        }
    }
}
```

#### 3. 智能上游DNS管理
```rust
// src/upstream/smart_manager.rs
pub struct SmartUpstreamManager {
    direct_dns: Vec<DnsServer>,
    remote_dns: Vec<Box<dyn DnsProvider>>,  // 支持普通DNS和加密DNS
}

pub trait DnsProvider: Send + Sync {
    async fn query(&self, domain: &str, record_type: RecordType) -> Result<Vec<IpAddr>>;
    fn is_encrypted(&self) -> bool;
    fn get_name(&self) -> &str;
}

// 普通DNS实现
pub struct PlainDnsProvider { /* ... */ }

// 加密DNS实现  
pub struct EncryptedDnsProvider { /* ... */ }
```

### 实现优先级

#### 第一阶段：端口冲突自动修复
1. 在程序启动时检测端口冲突
2. 自动禁用systemd-resolved
3. 自动修复系统DNS配置
4. 确保Smart DNS能绑定到53端口

#### 第二阶段：DoH/DoT支持
1. 添加reqwest依赖支持DoH
2. 添加tokio-tls支持DoT
3. 实现加密DNS客户端
4. 集成到上游DNS管理器

#### 第三阶段：智能污染检测
1. 启动时测试上游DNS是否被污染
2. 自动切换到加密DNS
3. 实时监控DNS响应质量
4. 动态调整上游DNS优先级

### 配置文件改进
```yaml
# 新的配置格式
upstream:
  # 直连DNS（国内域名）
  direct_dns:
    - type: "plain"
      server: "223.5.5.5:53"
    - type: "plain" 
      server: "119.29.29.29:53"
  
  # 远程DNS（国外域名）- 支持加密
  remote_dns:
    # 优先使用加密DNS
    - type: "doh"
      server: "https://1.1.1.1/dns-query"
      priority: 1
    - type: "dot"
      server: "tls://1.1.1.1:853"
      priority: 2
    # 备用普通DNS
    - type: "plain"
      server: "8.8.8.8:53"
      priority: 3

# 自动修复配置
auto_fix:
  enabled: true
  fix_port_conflicts: true
  fix_dns_pollution: true
  fix_system_dns: true
```

## 🎯 总结

通过源码级别的改进，我们可以：

1. **彻底解决端口冲突**：程序启动时自动处理
2. **根本解决DNS污染**：内置DoH/DoT支持
3. **提升用户体验**：无需手动配置和脚本
4. **增强稳定性**：智能检测和自动修复
5. **面向未来**：支持更多加密DNS协议

这样Smart DNS Server就能在任何环境下"开箱即用"，自动处理各种网络环境问题。
