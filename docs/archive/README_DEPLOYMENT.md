# Smart DNS Server 部署指南

本文档详细介绍如何在Ubuntu系统上部署Smart DNS Server，包括打包、安装和配置为开机自启动服务。

## 🚀 快速部署

### 方法一：一键部署（推荐）

```bash
# 本地部署
sudo ./deploy.sh

# 远程部署
./deploy.sh remote 192.168.1.100

# Docker部署
./deploy.sh docker
```

### 方法二：手动部署

```bash
# 1. 打包项目
./package.sh

# 2. 安装到本地
sudo ./install.sh
```

## 📦 打包说明

### 打包脚本功能

`package.sh` 脚本会自动完成以下操作：

1. **环境检查**：验证Rust环境和项目文件
2. **项目构建**：编译所有二进制文件
3. **文件打包**：创建完整的分发包
4. **文档生成**：包含安装指南和版本信息
5. **校验和创建**：生成SHA256校验文件

### 打包内容

```
smart-dns-server-1.0.0-x86_64.tar.gz
├── bin/                          # 二进制文件
│   ├── reliable-dns-server       # 可靠版本（推荐）
│   ├── smart-dns-server          # 标准版本
│   ├── optimized-dns-server      # 优化版本
│   ├── simple-dns-server         # 简化版本
│   └── simple-optimized-dns-server
├── config/                       # 配置文件
│   ├── smart-dns.yaml            # 主配置文件
│   ├── dns-takeover.yaml         # DNS接管配置
│   └── test-config.yaml          # 测试配置
├── scripts/                      # 管理脚本
│   ├── network_rollback.sh       # 网络回滚
│   ├── dns_takeover_method1.sh   # DNS接管方法1
│   ├── dns_takeover_method2.sh   # DNS接管方法2
│   ├── dns_test_suite.sh         # 测试套件
│   └── test_reliable_dns.sh      # 可靠性测试
├── docs/                         # 文档文件
│   ├── README.md                 # 项目说明
│   ├── v2rayN-DNS算法技术规范.md  # 技术规范
│   ├── 开发清单.md               # 开发清单
│   └── DNS_测试报告.md           # 测试报告
├── systemd/                      # systemd服务文件
│   └── smart-dns-server.service  # 服务定义
├── install.sh                    # 自动安装脚本
├── INSTALL.md                    # 安装说明
├── VERSION                       # 版本信息
└── SHA256SUMS                    # 校验和文件
```

## 🛠️ 安装说明

### 自动安装

`install.sh` 脚本提供完全自动化的安装过程：

#### 安装步骤

1. **系统检查**：检测操作系统版本和兼容性
2. **依赖安装**：自动安装必要的系统依赖
3. **用户创建**：创建专用的系统用户和组
4. **目录创建**：建立标准的目录结构
5. **文件安装**：复制二进制文件和配置文件
6. **服务创建**：创建systemd服务文件
7. **权限设置**：配置适当的文件权限
8. **防火墙配置**：自动配置防火墙规则
9. **日志轮转**：设置日志轮转策略
10. **服务启动**：启动服务并设置开机自启动

#### 安装位置

```
/opt/smart-dns-server/           # 主安装目录
├── bin/                         # 二进制文件
├── config/                      # 配置文件备份
├── scripts/                     # 管理脚本
└── logs/                        # 日志文件

/etc/smart-dns-server/           # 配置目录
├── smart-dns.yaml               # 主配置文件
└── ...                          # 其他配置文件

/var/log/smart-dns-server/       # 日志目录
├── smart-dns.log                # 主日志文件
└── ...                          # 其他日志文件

/etc/systemd/system/             # systemd服务
└── smart-dns-server.service     # 服务文件
```

#### 创建的用户和组

- **用户**：`smart-dns` (系统用户，无登录权限)
- **组**：`smart-dns`
- **主目录**：`/opt/smart-dns-server`
- **Shell**：`/bin/false` (安全考虑)

### 手动安装

如果需要自定义安装，可以参考以下步骤：

```bash
# 1. 创建用户和组
sudo groupadd --system smart-dns
sudo useradd --system --gid smart-dns --home-dir /opt/smart-dns-server smart-dns

# 2. 创建目录
sudo mkdir -p /opt/smart-dns-server/{bin,config,scripts}
sudo mkdir -p /etc/smart-dns-server
sudo mkdir -p /var/log/smart-dns-server

# 3. 复制文件
sudo cp bin/reliable-dns-server /opt/smart-dns-server/bin/
sudo cp config/* /etc/smart-dns-server/
sudo cp scripts/* /opt/smart-dns-server/scripts/

# 4. 设置权限
sudo chown -R smart-dns:smart-dns /opt/smart-dns-server
sudo chown -R smart-dns:smart-dns /etc/smart-dns-server
sudo chown -R smart-dns:smart-dns /var/log/smart-dns-server

# 5. 安装systemd服务
sudo cp systemd/smart-dns-server.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable smart-dns-server
sudo systemctl start smart-dns-server
```

## ⚙️ 服务配置

### systemd服务特性

创建的systemd服务具有以下特性：

- **自动重启**：服务异常退出时自动重启
- **安全隔离**：使用多种安全机制隔离服务
- **资源限制**：限制文件描述符和进程数
- **权限控制**：仅授予必要的网络权限
- **日志记录**：集成systemd日志系统

### 服务管理命令

```bash
# 启动服务
sudo systemctl start smart-dns-server
# 或使用快捷命令
smart-dns-start

# 停止服务
sudo systemctl stop smart-dns-server
# 或使用快捷命令
smart-dns-stop

# 重启服务
sudo systemctl restart smart-dns-server
# 或使用快捷命令
smart-dns-restart

# 查看状态
sudo systemctl status smart-dns-server
# 或使用快捷命令
smart-dns-status

# 查看日志
sudo journalctl -u smart-dns-server -f

# 启用开机自启动
sudo systemctl enable smart-dns-server

# 禁用开机自启动
sudo systemctl disable smart-dns-server
```

### 配置文件说明

主配置文件位于 `/etc/smart-dns-server/smart-dns.yaml`：

```yaml
# 服务器配置
server:
  listen: "0.0.0.0"                    # 监听地址
  preferred_ports: [53, 5353, 8053]    # 端口优先级
  enable_iptables_redirect: true       # 启用iptables重定向
  enable_dns_takeover: false           # 启用系统DNS接管
  worker_threads: null                 # 工作线程数
  request_timeout: { secs: 10 }        # 请求超时
  max_concurrent_queries: 1000         # 最大并发查询

# 智能分流配置
routing:
  smart_routing_enabled: true          # 启用智能分流
  expected_ip_check: true              # 启用期望IP验证
  custom_rules: []                     # 自定义规则

# 上游DNS配置
upstream:
  direct_dns:                          # 直连DNS（国内）
    - "223.5.5.5:53"
    - "223.6.6.6:53"
  remote_dns:                          # 远程DNS（国外）
    - "1.1.1.1:53"
    - "1.0.0.1:53"
  timeout: { secs: 5 }                 # 查询超时
  retry_count: 2                       # 重试次数

# 缓存配置
cache:
  enabled: true                        # 启用缓存
  size: 10000                          # 缓存大小
  ttl: { secs: 300 }                   # 缓存TTL

# 日志配置
logging:
  level: "info"                        # 日志级别
  file_enabled: true                   # 启用文件日志
  file_path: "/var/log/smart-dns-server/smart-dns.log"
  json_format: false                   # JSON格式
  show_target: true                    # 显示目标
  enable_color: false                  # 启用颜色（服务模式建议关闭）
```

## 🧪 验证安装

### 自动测试

```bash
# 运行内置测试
smart-dns-test

# 运行完整测试套件
/opt/smart-dns-server/scripts/dns_test_suite.sh full
```

### 手动测试

```bash
# 检查服务状态
systemctl status smart-dns-server

# 检查端口监听
netstat -tuln | grep -E ":(53|5353|8053)"

# 测试DNS解析
dig @127.0.0.1 -p 8053 baidu.com      # 测试中国域名
dig @127.0.0.1 -p 8053 google.com     # 测试国外域名

# 查看实时日志
journalctl -u smart-dns-server -f
```

### 性能测试

```bash
# 响应时间测试
time dig @127.0.0.1 -p 8053 baidu.com

# 并发测试
for i in {1..10}; do
    dig @127.0.0.1 -p 8053 "test$i.example.com" &
done
wait

# 压力测试
/opt/smart-dns-server/scripts/stress_test.sh
```

## 🔧 故障排除

### 常见问题

#### 1. 服务启动失败

```bash
# 查看详细错误
journalctl -u smart-dns-server --no-pager

# 检查配置文件
/opt/smart-dns-server/bin/reliable-dns-server --config /etc/smart-dns-server/smart-dns.yaml --help

# 检查权限
ls -la /opt/smart-dns-server/bin/reliable-dns-server
ls -la /etc/smart-dns-server/smart-dns.yaml
```

#### 2. 端口被占用

```bash
# 检查端口占用
sudo netstat -tuln | grep :53
sudo lsof -i :53

# 修改配置文件端口
sudo nano /etc/smart-dns-server/smart-dns.yaml

# 重启服务
sudo systemctl restart smart-dns-server
```

#### 3. DNS解析失败

```bash
# 检查网络连接
ping 8.8.8.8

# 检查上游DNS
dig @223.5.5.5 baidu.com
dig @1.1.1.1 google.com

# 检查防火墙
sudo ufw status
sudo iptables -L -n
```

#### 4. 权限问题

```bash
# 重新设置权限
sudo chown -R smart-dns:smart-dns /opt/smart-dns-server
sudo chown -R smart-dns:smart-dns /etc/smart-dns-server
sudo chown -R smart-dns:smart-dns /var/log/smart-dns-server

# 检查capabilities
getcap /opt/smart-dns-server/bin/reliable-dns-server

# 设置capabilities（如果需要）
sudo setcap 'cap_net_bind_service=+ep' /opt/smart-dns-server/bin/reliable-dns-server
```

### 日志分析

```bash
# 查看启动日志
journalctl -u smart-dns-server --since "10 minutes ago"

# 查看错误日志
journalctl -u smart-dns-server -p err

# 查看实时日志
tail -f /var/log/smart-dns-server/smart-dns.log

# 搜索特定错误
grep -i "error\|fail" /var/log/smart-dns-server/smart-dns.log
```

## 🗑️ 卸载

### 自动卸载

```bash
# 运行卸载脚本
sudo /opt/smart-dns-server/scripts/uninstall.sh
```

### 手动卸载

```bash
# 停止并禁用服务
sudo systemctl stop smart-dns-server
sudo systemctl disable smart-dns-server

# 删除服务文件
sudo rm -f /etc/systemd/system/smart-dns-server.service
sudo systemctl daemon-reload

# 删除文件和目录
sudo rm -rf /opt/smart-dns-server
sudo rm -rf /etc/smart-dns-server
sudo rm -rf /var/log/smart-dns-server

# 删除用户和组
sudo userdel smart-dns
sudo groupdel smart-dns

# 删除全局命令链接
sudo rm -f /usr/local/bin/smart-dns-*
sudo rm -f /usr/local/bin/smart-dns-server

# 删除日志轮转配置
sudo rm -f /etc/logrotate.d/smart-dns-server
```

## 📋 部署检查清单

### 部署前检查

- [ ] 系统版本兼容 (Ubuntu 18.04+, Debian 9+, CentOS 7+)
- [ ] 具有root权限
- [ ] 网络连接正常
- [ ] 端口53可用或可配置其他端口
- [ ] 磁盘空间充足 (至少100MB)

### 部署后验证

- [ ] 服务启动成功
- [ ] 端口正常监听
- [ ] DNS解析功能正常
- [ ] 智能分流工作正常
- [ ] 日志记录正常
- [ ] 开机自启动已启用
- [ ] 防火墙规则已配置
- [ ] 性能测试通过

### 生产环境建议

- [ ] 配置监控告警
- [ ] 设置日志轮转
- [ ] 定期备份配置
- [ ] 制定故障恢复计划
- [ ] 文档化部署过程
- [ ] 培训运维人员

---

通过以上步骤，您可以在Ubuntu系统上成功部署Smart DNS Server，并将其配置为开机自启动的系统服务。如有问题，请参考故障排除部分或查看项目文档。
