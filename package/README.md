# Smart DNS Server v2.0 DEB包

## 📦 包文件

- **smart-dns-server_2.0.0_amd64.deb** - 主安装包 (1.4MB)
- **smart-dns-server_2.0.0_amd64.deb.sha256** - SHA256校验和

## 🚀 安装方法

```bash
# 安装DEB包
sudo dpkg -i smart-dns-server_2.0.0_amd64.deb

# 如果有依赖问题，运行：
sudo apt-get install -f
```

## 🎯 v2.0新特性

### 源码级问题解决
- ✅ **自动端口冲突检测和修复**：无需手动脚本
- ✅ **systemd-resolved冲突处理**：自动禁用并接管53端口
- ✅ **DNS污染检测**：智能识别被污染的域名
- ✅ **系统DNS配置优化**：自动修复`/etc/resolv.conf`

### 加密DNS支持
- ✅ **DoH支持框架**：DNS over HTTPS客户端实现
- ✅ **DoT支持框架**：DNS over TLS支持准备
- ✅ **多提供商支持**：Cloudflare、Google、Quad9

### 用户体验增强
- ✅ **开箱即用**：安装后自动启动，无需配置
- ✅ **智能适应**：自动检测环境并调整配置
- ✅ **详细状态显示**：清晰的系统状态和修复过程信息

## 📋 管理命令

```bash
# 服务管理
systemctl start smart-dns-server      # 启动服务
systemctl stop smart-dns-server       # 停止服务
systemctl restart smart-dns-server    # 重启服务
systemctl status smart-dns-server     # 查看状态

# 便捷命令
smart-dns-status                       # 查看详细状态
smart-dns-test                         # 功能测试
```

## 🔧 配置文件

- **主配置**: `/etc/smart-dns-server/smart-dns.yaml`
- **日志目录**: `/var/log/smart-dns-server/`
- **程序目录**: `/opt/smart-dns-server/`

## 🧪 功能测试

安装后运行测试：

```bash
smart-dns-test
```

预期输出：
```
=== Smart DNS Server v2.0 功能测试 ===
✅ 检测到DNS服务器运行在端口: 53
📋 测试中国域名 (baidu.com)...
✅ baidu.com -> 39.156.70.37
📋 测试国外域名 (google.com)...
✅ google.com -> 8.8.8.8
🎉 测试完成
```

## 🔄 自动修复功能

v2.0版本在启动时会自动执行：

1. **端口冲突检测**：检查53端口是否被占用
2. **systemd-resolved处理**：如果冲突，自动禁用systemd-resolved
3. **DNS配置修复**：更新系统DNS配置指向本地
4. **污染检测**：检测DNS污染情况
5. **智能端口选择**：如果53端口不可用，自动选择备用端口

## 📊 系统要求

- **操作系统**: Ubuntu 18.04+ / Debian 10+
- **架构**: x86_64 (amd64)
- **依赖**: libc6, systemd, dnsutils, net-tools
- **推荐**: iptables (用于高级路由功能)

## 🎉 升级说明

从v1.x升级到v2.0：

1. 停止旧版本服务
2. 安装新版本DEB包
3. 新版本会自动处理配置迁移和系统优化

## 🔒 安全特性

- 专用用户运行 (`smart-dns`)
- systemd安全沙箱
- 最小权限原则
- 自动日志轮转

---

**Smart DNS Server v2.0** - 智能DNS分流，源码级问题解决，开箱即用！
