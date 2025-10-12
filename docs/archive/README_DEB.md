# Smart DNS Server DEB包部署指南

本文档详细介绍如何构建和使用Smart DNS Server的DEB包，实现一键安装和自动配置。

## 🎯 DEB包特性

### ✨ 一键安装
- **单文件部署**: 一个`.deb`文件包含所有组件
- **自动依赖**: 自动处理系统依赖关系
- **零配置**: 安装后自动启动并配置服务
- **开机自启**: 自动设置为系统服务

### 🔧 完整集成
- **systemd服务**: 完整的服务管理集成
- **用户管理**: 自动创建专用系统用户
- **权限配置**: 安全的文件权限设置
- **日志轮转**: 自动配置日志管理
- **防火墙**: 自动配置UFW规则

### 🛡️ 安全特性
- **系统用户**: 使用专用的`smart-dns`用户运行
- **权限隔离**: 最小权限原则
- **安全沙箱**: systemd安全配置
- **文件保护**: 适当的文件权限设置

## 🚀 快速开始

### 构建DEB包

```bash
# 1. 构建DEB包
./build-deb.sh

# 构建完成后会生成:
# smart-dns-server_1.0.0_amd64.deb
# smart-dns-server_1.0.0_amd64.deb.sha256
```

### 安装DEB包

```bash
# 方法1: 直接安装
sudo dpkg -i smart-dns-server_1.0.0_amd64.deb

# 方法2: 使用测试脚本安装
sudo ./install-deb.sh

# 如果有依赖问题，运行:
sudo apt-get install -f
```

### 验证安装

```bash
# 检查服务状态
systemctl status smart-dns-server

# 运行功能测试
smart-dns-test

# 测试DNS解析
dig @127.0.0.1 -p 8053 baidu.com
dig @127.0.0.1 -p 8053 google.com
```

## 📦 DEB包构建详解

### 构建环境要求

```bash
# Ubuntu/Debian系统
sudo apt-get update
sudo apt-get install -y \
    dpkg-dev \
    fakeroot \
    build-essential \
    lintian \
    curl

# 安装Rust (如果未安装)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

### 构建过程

`build-deb.sh` 脚本执行以下步骤：

1. **环境检查**: 验证构建工具和项目文件
2. **项目构建**: 编译所有二进制文件
3. **目录结构**: 创建标准的DEB包目录结构
4. **文件复制**: 复制程序文件、配置文件、脚本等
5. **系统集成**: 创建systemd服务、日志轮转等
6. **控制文件**: 创建DEBIAN控制文件和安装脚本
7. **包构建**: 使用dpkg-deb构建最终的DEB包
8. **包验证**: 验证包结构和质量

### 包结构

```
smart-dns-server_1.0.0_amd64.deb
├── DEBIAN/
│   ├── control          # 包信息和依赖
│   ├── preinst          # 安装前脚本
│   ├── postinst         # 安装后脚本
│   ├── prerm            # 卸载前脚本
│   └── postrm           # 卸载后脚本
├── opt/smart-dns-server/
│   ├── bin/
│   │   └── reliable-dns-server
│   └── scripts/
│       ├── start.sh
│       ├── stop.sh
│       ├── restart.sh
│       ├── status.sh
│       └── test.sh
├── etc/smart-dns-server/
│   └── smart-dns.yaml   # 配置文件
├── etc/systemd/system/
│   └── smart-dns-server.service
├── etc/logrotate.d/
│   └── smart-dns-server
├── usr/local/bin/       # 全局命令链接
│   ├── smart-dns-start
│   ├── smart-dns-stop
│   ├── smart-dns-restart
│   ├── smart-dns-status
│   └── smart-dns-test
├── usr/share/doc/smart-dns-server/
│   ├── README.md
│   ├── changelog.gz
│   └── copyright
└── usr/share/man/man1/
    └── smart-dns-server.1.gz
```

## 🔧 安装过程详解

### 自动安装流程

DEB包安装时会自动执行以下操作：

#### 1. 安装前检查 (preinst)
- 检查systemd支持
- 停止现有服务（如果存在）

#### 2. 文件安装
- 复制所有程序文件到指定位置
- 设置正确的文件权限

#### 3. 安装后配置 (postinst)
- 创建系统用户和组 (`smart-dns`)
- 设置文件和目录权限
- 重新加载systemd配置
- 启用服务自启动
- 配置防火墙规则 (如果UFW启用)
- 启动服务
- 显示安装成功信息

### 创建的系统资源

#### 用户和组
```bash
# 系统用户
用户名: smart-dns
组名: smart-dns
主目录: /opt/smart-dns-server
Shell: /bin/false (无登录权限)
```

#### 文件和目录
```bash
# 程序目录
/opt/smart-dns-server/          # 主安装目录
├── bin/                        # 二进制文件
└── scripts/                    # 管理脚本

# 配置目录
/etc/smart-dns-server/          # 配置文件目录
└── smart-dns.yaml              # 主配置文件

# 日志目录
/var/log/smart-dns-server/      # 日志目录

# 系统服务
/etc/systemd/system/smart-dns-server.service

# 日志轮转
/etc/logrotate.d/smart-dns-server

# 全局命令
/usr/local/bin/smart-dns-*
```

#### systemd服务
```bash
# 服务名称
smart-dns-server.service

# 服务特性
- 自动重启
- 安全沙箱
- 资源限制
- 权限控制
- 日志集成
```

## 🎮 管理命令

### 服务管理

```bash
# systemd标准命令
sudo systemctl start smart-dns-server      # 启动服务
sudo systemctl stop smart-dns-server       # 停止服务
sudo systemctl restart smart-dns-server    # 重启服务
sudo systemctl status smart-dns-server     # 查看状态
sudo systemctl enable smart-dns-server     # 启用自启动
sudo systemctl disable smart-dns-server    # 禁用自启动

# 便捷命令 (安装后可用)
smart-dns-start                            # 启动服务
smart-dns-stop                             # 停止服务
smart-dns-restart                          # 重启服务
smart-dns-status                           # 查看状态
smart-dns-test                             # 功能测试
```

### 日志查看

```bash
# 实时日志
sudo journalctl -u smart-dns-server -f

# 历史日志
sudo journalctl -u smart-dns-server --no-pager

# 错误日志
sudo journalctl -u smart-dns-server -p err

# 文件日志
sudo tail -f /var/log/smart-dns-server/smart-dns.log
```

### 配置管理

```bash
# 编辑配置文件
sudo nano /etc/smart-dns-server/smart-dns.yaml

# 重新加载配置
sudo systemctl reload smart-dns-server

# 验证配置
/opt/smart-dns-server/bin/reliable-dns-server --config /etc/smart-dns-server/smart-dns.yaml --help
```

## 🧪 测试和验证

### 使用测试脚本

```bash
# 完整安装测试
sudo ./install-deb.sh install

# 仅测试功能
sudo ./install-deb.sh test

# 显示包信息
./install-deb.sh info

# 重新安装
sudo ./install-deb.sh reinstall

# 卸载测试
sudo ./install-deb.sh uninstall
```

### 手动测试

```bash
# 1. 检查服务状态
systemctl status smart-dns-server

# 2. 检查端口监听
netstat -tuln | grep -E ":(53|5353|8053)"

# 3. 测试DNS解析
dig @127.0.0.1 -p 8053 baidu.com A +short
dig @127.0.0.1 -p 8053 google.com A +short

# 4. 测试智能分流
# 中国域名应该返回国内IP
dig @127.0.0.1 -p 8053 qq.com A +short

# 国外域名应该返回国外IP
dig @127.0.0.1 -p 8053 github.com A +short

# 5. 性能测试
time dig @127.0.0.1 -p 8053 baidu.com A +short

# 6. 并发测试
for i in {1..10}; do
    dig @127.0.0.1 -p 8053 "test$i.example.com" A +short &
done
wait
```

### 验证安装完整性

```bash
# 检查文件完整性
dpkg -V smart-dns-server

# 检查包信息
dpkg -l | grep smart-dns-server

# 检查包内容
dpkg -L smart-dns-server

# 检查依赖
apt-cache depends smart-dns-server
```

## 🗑️ 卸载

### 保留配置文件卸载

```bash
# 卸载程序但保留配置文件
sudo apt-get remove smart-dns-server

# 或使用dpkg
sudo dpkg -r smart-dns-server
```

### 完全卸载

```bash
# 完全删除包括配置文件
sudo apt-get purge smart-dns-server

# 或使用dpkg
sudo dpkg -P smart-dns-server
```

### 卸载后清理

卸载时会自动执行以下清理操作：

1. **停止服务**: 停止并禁用systemd服务
2. **删除用户**: 删除`smart-dns`用户和组
3. **清理文件**: 删除程序文件和日志文件
4. **清理配置**: 删除systemd服务文件和日志轮转配置
5. **重新加载**: 重新加载systemd配置

## 🔧 故障排除

### 安装问题

#### 依赖问题
```bash
# 问题: 依赖包缺失
# 解决: 修复依赖
sudo apt-get update
sudo apt-get install -f
```

#### 权限问题
```bash
# 问题: 权限不足
# 解决: 使用sudo安装
sudo dpkg -i smart-dns-server_1.0.0_amd64.deb
```

#### 端口冲突
```bash
# 问题: 端口53被占用
# 解决: 检查占用进程
sudo netstat -tuln | grep :53
sudo lsof -i :53

# 停止冲突服务
sudo systemctl stop systemd-resolved
sudo systemctl disable systemd-resolved
```

### 运行问题

#### 服务启动失败
```bash
# 查看详细错误
sudo journalctl -u smart-dns-server --no-pager

# 检查配置文件
sudo /opt/smart-dns-server/bin/reliable-dns-server --config /etc/smart-dns-server/smart-dns.yaml --help

# 检查权限
ls -la /opt/smart-dns-server/bin/reliable-dns-server
ls -la /etc/smart-dns-server/smart-dns.yaml
```

#### DNS解析失败
```bash
# 检查网络连接
ping 8.8.8.8

# 检查上游DNS
dig @223.5.5.5 baidu.com
dig @1.1.1.1 google.com

# 检查服务日志
sudo journalctl -u smart-dns-server -f
```

### 包问题

#### 包损坏
```bash
# 验证包完整性
sha256sum -c smart-dns-server_1.0.0_amd64.deb.sha256

# 重新下载或构建包
./build-deb.sh
```

#### 包冲突
```bash
# 检查冲突包
dpkg -l | grep dns

# 卸载冲突包
sudo apt-get remove conflicting-package
```

## 📋 最佳实践

### 生产环境部署

1. **测试环境验证**: 先在测试环境验证DEB包
2. **备份配置**: 部署前备份现有DNS配置
3. **监控设置**: 配置服务监控和告警
4. **日志管理**: 确保日志轮转正常工作
5. **防火墙配置**: 确认防火墙规则正确

### 维护建议

1. **定期更新**: 定期更新到新版本
2. **日志监控**: 定期检查服务日志
3. **性能监控**: 监控DNS查询性能
4. **配置备份**: 定期备份配置文件
5. **测试验证**: 定期运行功能测试

### 安全建议

1. **最小权限**: 使用专用用户运行服务
2. **防火墙**: 仅开放必要端口
3. **日志审计**: 定期审计访问日志
4. **更新及时**: 及时应用安全更新
5. **配置加固**: 根据需要调整安全配置

---

通过DEB包部署，您可以实现Smart DNS Server的一键安装和自动配置，大大简化了部署过程。DEB包提供了完整的系统集成，包括服务管理、用户管理、权限配置等，确保服务能够安全、稳定地运行。
