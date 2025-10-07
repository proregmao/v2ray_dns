# Smart DNS Server

Linux智能DNS分流服务器，基于v2rayN算法实现智能域名分流。

## 🎯 项目特性

- **智能分流**: 基于v2rayN算法的域名分类和智能分流
- **自动端口管理**: 优先使用53端口，被占用时自动选择备用端口
- **iptables集成**: 自动设置端口重定向规则
- **系统DNS接管**: 启动时自动接管系统DNS，退出时自动恢复
- **高性能缓存**: LRU缓存机制提升响应速度
- **期望IP验证**: 验证DNS响应IP是否符合预期
- **优雅退出**: 信号处理确保资源正确清理

## 🏗️ 项目架构

```
src/
├── main.rs                 # 程序入口
├── system/                 # 系统管理模块
│   ├── dns_manager.rs      # Linux DNS管理
│   ├── port_manager.rs     # 端口检测和选择
│   ├── iptables.rs         # iptables规则管理
│   └── signal_handler.rs   # 信号处理
├── dns/                    # DNS服务器核心
│   ├── server.rs          # 智能DNS服务器
│   └── handler.rs         # DNS请求处理
├── classifier/             # 域名分类器
│   ├── domain_classifier.rs
│   ├── geosite.rs         # GeoSite数据库
│   └── rules.rs           # 分类规则
├── config/                 # 配置管理
├── cache/                  # 缓存系统
├── stats/                  # 统计监控
└── utils/                  # 工具函数
```

## 🚀 快速开始

### 编译项目

```bash
cargo build --release
```

### 运行服务器

```bash
# 需要sudo权限来修改系统DNS设置
sudo ./target/release/smart-dns-server
```

### 配置文件

默认配置文件位于 `config/smart-dns.yaml`，可以自定义分流规则和DNS服务器。

## 📋 开发状态

### ✅ 已完成
- [x] 项目基础架构搭建
- [x] Cargo.toml依赖配置
- [x] 模块框架和日志系统
- [x] 默认配置文件

### 🚧 开发中
- [ ] 端口管理器实现
- [ ] iptables规则管理器
- [ ] Linux DNS管理器
- [ ] 信号处理和优雅退出
- [ ] 域名分类器核心
- [ ] 期望IP验证器
- [ ] 上游DNS管理器
- [ ] 高性能缓存系统
- [ ] 智能DNS服务器核心
- [ ] 统计和监控功能

## 🛠️ 技术栈

- **Rust**: 高性能系统编程语言
- **Tokio**: 异步运行时
- **trust-dns**: DNS协议处理
- **serde**: 配置序列化
- **tracing**: 日志和追踪

## 📄 许可证

MIT License

## 🤝 贡献

欢迎提交Issue和Pull Request！
