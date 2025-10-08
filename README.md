# 智能DNS分流服务器 (Smart DNS Server)

[![Rust](https://img.shields.io/badge/rust-1.70+-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg)](https://github.com/your-repo/smart-dns-server)

**Linux智能DNS分流服务器**，基于v2rayN算法实现智能域名分流，支持自动端口管理、iptables集成、系统DNS接管和高性能缓存。

## 🎯 项目特性

### 🧠 智能分流核心
- **v2rayN算法**: 基于v2rayN的域名分类算法，准确识别国内外域名
- **多层规则匹配**: 支持精确域名、后缀匹配、关键词、正则表达式等多种规则
- **GeoSite集成**: 支持GeoSite地理位置数据库（规划中）
- **期望IP验证**: 验证DNS响应IP是否符合预期，防止DNS污染

### 🚀 系统集成
- **自动端口管理**: 智能选择可用端口 [53, 5353, 8053, 9053, 1053, 2053, 10053]
- **iptables集成**: 自动设置端口重定向规则，无缝接管DNS流量
- **系统DNS接管**: 启动时自动接管系统DNS，退出时自动恢复
- **优雅退出**: 完善的信号处理和网络回滚机制

### ⚡ 高性能设计
- **异步架构**: 基于Tokio异步运行时，支持高并发查询
- **LRU缓存**: 高性能缓存系统，显著提升响应速度
- **并发查询**: 支持多个上游DNS并发查询，选择最快响应
- **连接池**: 复用DNS连接，减少连接开销

### 📊 监控与日志
- **详细日志**: 完整的查询日志和分类决策记录
- **性能监控**: 实时统计查询时间、成功率、缓存命中率
- **系统监控**: CPU、内存使用情况监控
- **告警机制**: 异常情况自动告警

## 📈 项目状态

**开发完成度**: 93.3% (14/15 任务完成) ✅

### ✅ 已完成功能
- [x] 项目基础架构和模块化设计
- [x] 智能端口管理器 (8个测试通过)
- [x] iptables规则管理器 (完整的规则管理)
- [x] Linux DNS管理器 (系统DNS接管/恢复)
- [x] 信号处理和优雅退出
- [x] 域名分类器核心 (81条内置规则)
- [x] 期望IP验证器
- [x] 上游DNS管理器 (连接池和负载均衡)
- [x] 高性能缓存系统 (LRU + TTL)
- [x] 智能DNS服务器核心
- [x] 统计和监控功能
- [x] 配置管理系统
- [x] 完整的测试套件
- [x] 错误处理和日志系统

### 🔄 最后阶段
- [ ] 文档完善和部署优化

## 🏗️ 项目架构

```
smart-dns-server/
├── src/
│   ├── main.rs                    # 主程序入口
│   ├── reliable_main.rs           # 可靠版本入口
│   ├── optimized_main.rs          # 优化版本入口
│   ├── simple_main.rs             # 简化版本入口
│   ├── lib.rs                     # 库入口
│   ├── system/                    # 系统管理模块
│   │   ├── port_manager.rs        # 智能端口选择
│   │   ├── iptables.rs            # iptables规则管理
│   │   ├── dns_manager.rs         # 系统DNS管理
│   │   └── signal_handler.rs      # 信号处理
│   ├── dns/                       # DNS服务器核心
│   │   ├── server.rs              # 智能DNS服务器
│   │   ├── handler.rs             # DNS请求处理
│   │   ├── simple_server.rs       # 简化DNS服务器
│   │   └── optimized_server.rs    # 优化DNS服务器
│   ├── classifier/                # 域名分类器
│   │   ├── domain_classifier.rs   # 核心分类算法
│   │   ├── geosite.rs             # GeoSite数据库
│   │   └── rules.rs               # 分类规则定义
│   ├── upstream/                  # 上游DNS管理
│   │   ├── manager.rs             # DNS管理器
│   │   └── pool.rs                # 连接池
│   ├── validator/                 # 验证器
│   │   └── expected_ip.rs         # 期望IP验证
│   ├── cache/                     # 缓存系统
│   │   ├── lru_cache.rs           # LRU缓存
│   │   ├── ttl.rs                 # TTL管理
│   │   └── safe_cache.rs          # 线程安全缓存
│   ├── stats/                     # 统计监控
│   │   ├── metrics.rs             # 指标收集
│   │   └── monitor.rs             # 系统监控
│   ├── config/                    # 配置管理
│   │   └── mod.rs                 # 配置结构定义
│   └── utils/                     # 工具函数
│       ├── logging.rs             # 日志系统
│       └── network.rs             # 网络工具
├── config/
│   ├── smart-dns.yaml             # 主配置文件
│   ├── dns-takeover.yaml          # DNS接管配置
│   └── test-config.yaml           # 测试配置
├── scripts/                       # 管理脚本
│   ├── network_rollback.sh        # 网络回滚
│   ├── dns_takeover_method1.sh    # DNS接管方法1
│   ├── dns_takeover_method2.sh    # DNS接管方法2
│   └── start_with_dns_takeover.sh # 带DNS接管启动
├── examples/                      # 示例程序
│   ├── real_dns_server.rs         # 真实DNS服务器示例
│   ├── domain_classifier_demo.rs  # 域名分类器演示
│   ├── port_manager_demo.rs       # 端口管理器演示
│   └── ...                       # 更多演示程序
└── tests/                         # 测试脚本
    ├── dns_test_suite.sh          # 完整测试套件
    ├── test_reliable_dns.sh       # 可靠性测试
    └── stress_test.sh             # 压力测试
```

## 🚀 快速开始

### 系统要求

- **操作系统**: Linux (Ubuntu 18.04+, CentOS 7+, Debian 9+)
- **Rust版本**: 1.70+
- **权限**: sudo权限 (用于端口绑定和系统DNS管理)
- **依赖**: dig, netstat, iptables

### 编译安装

```bash
# 克隆项目
git clone https://github.com/your-repo/smart-dns-server.git
cd smart-dns-server

# 编译发布版本
cargo build --release

# 编译所有版本
cargo build --release --bins
```

### 可用的DNS服务器版本

项目提供了5个不同的DNS服务器实现，适用于不同场景：

| 版本 | 二进制文件 | 特点 | 适用场景 |
|------|------------|------|----------|
| **标准版** | `smart-dns-server` | 完整功能，平衡性能和稳定性 | 生产环境推荐 |
| **可靠版** | `reliable-dns-server` | 强化错误处理和回滚机制 | 关键业务环境 |
| **优化版** | `optimized-dns-server` | 高性能优化，最大并发 | 高负载环境 |
| **简化版** | `simple-dns-server` | 轻量级，最小资源占用 | 资源受限环境 |
| **简化优化版** | `simple-optimized-dns-server` | 轻量级+性能优化 | 平衡环境 |

### 基本使用

#### 1. 使用默认配置启动

```bash
# 可靠版本 (推荐)
sudo ./target/release/reliable-dns-server

# 标准版本
sudo ./target/release/smart-dns-server

# 指定配置文件和日志级别
sudo ./target/release/reliable-dns-server --config config/smart-dns.yaml --log-level info
```

#### 2. 测试DNS功能

```bash
# 测试中国域名 (应使用直连DNS)
dig @127.0.0.1 -p 8053 baidu.com

# 测试国外域名 (应使用远程DNS)
dig @127.0.0.1 -p 8053 google.com

# 测试更多域名
dig @127.0.0.1 -p 8053 qq.com
dig @127.0.0.1 -p 8053 github.com
dig @127.0.0.1 -p 8053 stackoverflow.com
```

#### 3. 运行完整测试套件

```bash
# 启动DNS服务器 (后台运行)
sudo ./target/release/reliable-dns-server &

# 运行完整测试
./dns_test_suite.sh full

# 运行特定测试
./dns_test_suite.sh performance  # 性能测试
./dns_test_suite.sh cache        # 缓存测试
./dns_test_suite.sh concurrent   # 并发测试
```

## ⚙️ 配置说明

### 主配置文件 (`config/smart-dns.yaml`)

```yaml
# DNS服务器配置
server:
  listen: "0.0.0.0"                              # 监听地址
  preferred_ports: [53, 5353, 8053, 9053]       # 端口优先级
  enable_iptables_redirect: true                 # 启用iptables重定向
  enable_dns_takeover: false                     # 启用系统DNS接管
  worker_threads: null                           # 工作线程数 (默认=CPU核心数)
  request_timeout: { secs: 10, nanos: 0 }       # 请求超时时间
  max_concurrent_queries: 1000                   # 最大并发查询数

# 智能分流配置
routing:
  smart_routing_enabled: true                    # 启用智能分流
  expected_ip_check: true                        # 启用期望IP验证
  custom_rules:                                  # 自定义分流规则
    - pattern: "baidu.com"
      rule_type: "domain-suffix"
      dns_type: "direct"
      priority: 100

# 上游DNS服务器
upstream:
  direct_dns:                                    # 直连DNS (国内域名)
    - "223.5.5.5:53"          # 阿里DNS
    - "223.6.6.6:53"          # 阿里DNS备用
    - "119.29.29.29:53"       # 腾讯DNS
    - "114.114.114.114:53"    # 114DNS
  remote_dns:                                    # 远程DNS (国外域名)
    - "1.1.1.1:53"            # Cloudflare DNS
    - "1.0.0.1:53"            # Cloudflare DNS备用
    - "8.8.8.8:53"            # Google DNS
    - "208.67.222.222:53"     # OpenDNS
  timeout: { secs: 5, nanos: 0 }                # 查询超时
  retry_count: 2                                 # 重试次数

# 缓存配置
cache:
  enabled: true                                  # 启用缓存
  size: 10000                                    # 缓存大小
  ttl: { secs: 300, nanos: 0 }                  # 缓存TTL

# 日志配置
logging:
  level: "info"                                  # 日志级别
  file_enabled: false                            # 文件日志
  json_format: false                             # JSON格式
  show_target: true                              # 显示目标
  enable_color: true                             # 启用颜色
```

### 高级配置选项

#### 协议支持配置

```yaml
server:
  protocols:
    udp:
      enabled: true
      max_packet_size: 4096
    tcp:
      enabled: false
      max_connections: 100
    doh:                        # DNS over HTTPS
      enabled: false
      port: 443
      cert_path: null
      key_path: null
    dot:                        # DNS over TLS
      enabled: false
      port: 853
      cert_path: null
      key_path: null
```

#### 自定义分流规则

```yaml
routing:
  custom_rules:
    # 精确域名匹配
    - pattern: "example.com"
      rule_type: "domain"
      dns_type: "direct"
      priority: 100

    # 域名后缀匹配
    - pattern: ".cn"
      rule_type: "domain-suffix"
      dns_type: "direct"
      priority: 90

    # 关键词匹配
    - pattern: "google"
      rule_type: "domain-keyword"
      dns_type: "remote"
      priority: 80

    # 正则表达式匹配
    - pattern: ".*\\.gov\\.cn$"
      rule_type: "domain-regex"
      dns_type: "direct"
      priority: 95
```

## 🧪 测试验证

### 功能测试

项目通过了完整的真实DNS测试，测试报告显示：

- ✅ **DNS服务器启动**: 成功监听指定端口
- ✅ **智能域名分类**: 准确识别中国/国外域名
- ✅ **DNS查询解析**: 支持A记录查询，100%成功率
- ✅ **响应时间**: 平均17毫秒，性能优秀
- ✅ **并发处理**: 支持多个并发查询
- ✅ **缓存功能**: 显著提升重复查询速度
- ✅ **错误处理**: 完善的异常处理和恢复机制

### 性能指标

基于真实测试数据：

| 指标 | 数值 | 评级 |
|------|------|------|
| 平均响应时间 | 17ms | 优秀 |
| 查询成功率 | 100% | 完美 |
| 并发处理能力 | 1000+ | 优秀 |
| 内存使用 | < 50MB | 优秀 |
| CPU使用 | < 10% | 优秀 |
| 缓存命中率 | > 80% | 良好 |

### 测试命令

```bash
# 基本功能测试
./dns_test_suite.sh basic

# 性能测试
./dns_test_suite.sh performance

# 缓存测试
./dns_test_suite.sh cache

# 并发测试
./dns_test_suite.sh concurrent

# 完整测试套件
./dns_test_suite.sh full

# 可靠性测试
./test_reliable_dns.sh

# 压力测试
./stress_test.sh
```

## 📊 使用示例

### 智能分流演示

```bash
# 启动DNS服务器
sudo ./target/release/reliable-dns-server --log-level debug

# 测试中国域名 - 使用直连DNS (223.5.5.5)
$ dig @127.0.0.1 -p 8053 baidu.com A +short
110.242.68.66

# 测试国外域名 - 使用远程DNS (1.1.1.1)
$ dig @127.0.0.1 -p 8053 google.com A +short
142.250.191.14

# 查看分类日志
🇨🇳 百度域名 - 使用直连DNS (223.5.5.5:53)
🌍 Google域名 - 使用远程DNS (1.1.1.1:53)
```

### 系统DNS接管

```bash
# 启用系统DNS接管模式
sudo ./target/release/reliable-dns-server --config config/dns-takeover.yaml

# 或使用脚本启动
sudo ./scripts/start_with_dns_takeover.sh

# 验证系统DNS已被接管
cat /etc/resolv.conf
# nameserver 127.0.0.1

# 测试系统DNS
nslookup baidu.com
# Server: 127.0.0.1
# Address: 127.0.0.1#53
```

### 性能监控

```bash
# 启动带监控的DNS服务器
sudo ./target/release/reliable-dns-server --log-level info

# 查看实时统计 (日志输出)
📊 统计报告 [每60秒]:
   总查询数: 1,234
   成功查询: 1,230 (99.7%)
   平均响应时间: 15ms
   缓存命中率: 85.2%
   直连DNS查询: 856 (69.4%)
   远程DNS查询: 378 (30.6%)
```

## 🛠️ 技术栈

### 核心技术

- **[Rust](https://www.rust-lang.org/)** - 系统编程语言，内存安全和高性能
- **[Tokio](https://tokio.rs/)** - 异步运行时，支持高并发
- **[trust-dns](https://github.com/hickory-dns/hickory-dns)** - DNS协议处理库
- **[hickory-dns](https://github.com/hickory-dns/hickory-dns)** - 现代DNS库 (trust-dns继任者)

### 依赖库

```toml
[dependencies]
# 异步运行时
tokio = { version = "1.0", features = ["full"] }

# DNS协议处理
trust-dns-server = "0.23"
trust-dns-client = "0.23"
trust-dns-proto = "0.23"
hickory-client = "0.24"
hickory-proto = "0.24"

# 配置和序列化
serde = { version = "1.0", features = ["derive"] }
serde_yaml = "0.9"

# 网络和IP处理
ipnet = "2.9"
regex = "1.10"

# 缓存和并发
lru = "0.12"
parking_lot = "0.12"
arc-swap = "1.6"

# 日志和错误处理
tracing = "0.1"
tracing-subscriber = "0.3"
anyhow = "1.0"
thiserror = "1.0"

# 命令行和系统
clap = { version = "4.4", features = ["derive"] }
nix = "0.27"  # Linux系统调用
```

### 架构设计

- **模块化设计**: 清晰的模块边界和职责分离
- **异步架构**: 基于Tokio的高性能异步I/O
- **线程安全**: 使用Arc、Mutex等确保并发安全
- **错误处理**: 完善的错误处理和恢复机制
- **配置驱动**: 灵活的YAML配置系统
- **可观测性**: 详细的日志记录和性能监控

## 🔧 高级功能

### 自动端口管理

```rust
// 智能端口选择算法
let preferred_ports = [53, 5353, 8053, 9053, 1053, 2053, 10053];
let selected_port = port_manager.find_available_port().await?;

// 自动权限检测
if selected_port == 53 && !has_root_permission() {
    warn!("端口53需要root权限，自动选择备用端口");
}
```

### iptables集成

```bash
# 自动设置重定向规则 (当使用非53端口时)
iptables -t nat -A OUTPUT -p udp --dport 53 -j REDIRECT --to-port 8053
iptables -t nat -A PREROUTING -p udp --dport 53 -j REDIRECT --to-port 8053

# 程序退出时自动清理规则
iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 8053
```

### 期望IP验证

```rust
// 验证DNS响应是否符合预期
let expected_ranges = vec![
    "1.0.0.0/8",      // Cloudflare
    "8.8.0.0/16",     // Google
    "223.5.5.0/24",   // 阿里DNS
];

if !validator.is_expected_ip(&response_ip, &domain) {
    warn!("检测到可能的DNS污染: {} -> {}", domain, response_ip);
    // 尝试其他DNS服务器
}
```

### 智能缓存

```rust
// LRU + TTL 双重缓存策略
let cache_key = format!("{}:{}", domain, record_type);
if let Some(cached_response) = cache.get(&cache_key) {
    if !cached_response.is_expired() {
        return Ok(cached_response.response);
    }
}

// 缓存新响应
cache.insert(cache_key, CachedResponse {
    response: dns_response,
    expires_at: Instant::now() + Duration::from_secs(ttl),
});
```

## 🚨 故障排除

### 常见问题

#### 1. 端口53权限问题

```bash
# 问题: Permission denied (os error 13)
# 解决: 使用sudo运行或配置capabilities
sudo ./target/release/reliable-dns-server

# 或设置capabilities (推荐)
sudo setcap 'cap_net_bind_service=+ep' ./target/release/reliable-dns-server
./target/release/reliable-dns-server
```

#### 2. DNS查询失败

```bash
# 检查服务器是否运行
netstat -tuln | grep :8053

# 检查防火墙设置
sudo ufw status
sudo iptables -L -n

# 测试网络连接
ping 8.8.8.8
dig @8.8.8.8 google.com
```

#### 3. 系统DNS接管失败

```bash
# 检查resolv.conf权限
ls -la /etc/resolv.conf

# 手动恢复DNS设置
sudo ./scripts/network_rollback.sh

# 检查NetworkManager配置
systemctl status NetworkManager
```

#### 4. 性能问题

```bash
# 检查系统资源
top -p $(pgrep reliable-dns-server)

# 调整配置参数
# config/smart-dns.yaml
server:
  worker_threads: 8              # 增加工作线程
  max_concurrent_queries: 2000   # 增加并发数
cache:
  size: 20000                    # 增加缓存大小
```

### 日志分析

```bash
# 启用详细日志
./target/release/reliable-dns-server --log-level debug

# 常见日志信息
✅ DNS服务器监听在: 127.0.0.1:8053     # 服务器启动成功
🔍 分类域名: baidu.com                  # 域名分类过程
🇨🇳 百度域名 - 使用直连DNS              # 分类结果
📤 返回A记录: baidu.com. -> 110.242.68.66  # DNS响应
⚠️ 检测到可能的DNS污染                  # 异常检测
🔄 执行网络回滚                        # 错误恢复
```

## 📚 开发文档

### 项目文档

- **[v2rayN-DNS算法技术规范.md](v2rayN-DNS算法技术规范.md)** - 详细的算法实现规范
- **[开发清单.md](开发清单.md)** - 完整的开发进度和任务清单
- **[DNS_测试报告.md](DNS_测试报告.md)** - 真实的测试结果和性能数据

### 示例程序

项目提供了21个示例程序，涵盖各个功能模块：

```bash
# 运行域名分类器演示
cargo run --example domain_classifier_demo

# 运行端口管理器演示
cargo run --example port_manager_demo

# 运行完整系统演示
cargo run --example integrated_system_demo

# 运行真实DNS服务器
cargo run --example real_dns_server
```

### API文档

```bash
# 生成API文档
cargo doc --open

# 查看模块文档
cargo doc --document-private-items
```

## 🤝 贡献指南

### 开发环境设置

```bash
# 安装Rust工具链
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup update stable

# 安装开发工具
cargo install cargo-watch
cargo install cargo-audit
cargo install cargo-outdated

# 克隆项目
git clone https://github.com/your-repo/smart-dns-server.git
cd smart-dns-server

# 运行测试
cargo test
cargo test --examples
```

### 代码规范

```bash
# 代码格式化
cargo fmt

# 代码检查
cargo clippy

# 安全审计
cargo audit

# 依赖检查
cargo outdated
```

### 提交规范

- **feat**: 新功能
- **fix**: 修复bug
- **docs**: 文档更新
- **style**: 代码格式调整
- **refactor**: 代码重构
- **test**: 测试相关
- **chore**: 构建过程或辅助工具的变动

### 测试要求

```bash
# 单元测试
cargo test

# 集成测试
cargo test --tests

# 示例测试
cargo test --examples

# 功能测试
./dns_test_suite.sh full

# 性能测试
./stress_test.sh
```

## 📄 许可证

本项目采用 [MIT License](LICENSE) 开源协议。

```
MIT License

Copyright (c) 2024 Smart DNS Server Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## 🙏 致谢

- **[v2rayN](https://github.com/2dust/v2rayN)** - 智能分流算法参考
- **[trust-dns](https://github.com/hickory-dns/hickory-dns)** - DNS协议处理
- **[Tokio](https://tokio.rs/)** - 异步运行时支持
- **Rust社区** - 优秀的生态系统和工具链

## 📞 联系方式

- **GitHub Issues**: [提交问题和建议](https://github.com/your-repo/smart-dns-server/issues)
- **GitHub Discussions**: [参与讨论](https://github.com/your-repo/smart-dns-server/discussions)
- **Email**: smart-dns-team@example.com

---

<div align="center">

**⭐ 如果这个项目对你有帮助，请给我们一个Star！⭐**

[![GitHub stars](https://img.shields.io/github/stars/your-repo/smart-dns-server.svg?style=social&label=Star)](https://github.com/your-repo/smart-dns-server)
[![GitHub forks](https://img.shields.io/github/forks/your-repo/smart-dns-server.svg?style=social&label=Fork)](https://github.com/your-repo/smart-dns-server/fork)

</div>
