# Smart DNS Server 端口冲突问题解决方案

## 🚨 问题描述

您在Ubuntu系统上安装Smart DNS Server DEB包后遇到的问题：

```bash
# 这个命令成功 - 说明Smart DNS服务正在运行
dig @127.0.0.1 -p 5353 baidu.com +short
# 返回: 39.156.70.37

# 这个命令失败 - 说明系统DNS有问题
nslookup baidu.com
# 返回: connection refused, no servers could be reached

# 系统DNS配置指向本地
cat /etc/resolv.conf
# 显示: nameserver 127.0.0.1
```

## 🔍 问题分析

### 根本原因
1. **systemd-resolved占用53端口**：Ubuntu系统默认启用systemd-resolved服务，占用了标准DNS端口53
2. **Smart DNS被迫使用备用端口**：由于53端口被占用，Smart DNS自动使用了5353端口
3. **系统DNS配置不匹配**：`/etc/resolv.conf`指向127.0.0.1:53，但实际服务在5353端口

### 端口占用情况
```bash
# systemd-resolved占用的端口
127.0.0.53:53    # systemd-resolved
127.0.0.54:53    # systemd-resolved

# Smart DNS实际监听的端口
127.0.0.1:5353   # Smart DNS Server (备用端口)
```

## 🛠️ 解决方案

### 方案1：自动修复脚本（推荐）

新版DEB包已包含自动修复脚本：

```bash
# 运行自动修复脚本
sudo /opt/smart-dns-server/scripts/fix-dns-port-conflict.sh
```

脚本提供3种修复选项：
1. **禁用systemd-resolved**（推荐）- 让Smart DNS使用标准53端口
2. **配置iptables重定向** - 将53端口流量转发到Smart DNS端口
3. **修改DNS配置** - 直接使用备用端口

### 方案2：手动禁用systemd-resolved

```bash
# 1. 停止并禁用systemd-resolved
sudo systemctl stop systemd-resolved
sudo systemctl disable systemd-resolved

# 2. 备份并重新创建resolv.conf
sudo cp /etc/resolv.conf /etc/resolv.conf.backup
sudo rm /etc/resolv.conf

# 3. 创建新的resolv.conf
sudo tee /etc/resolv.conf << EOF
nameserver 127.0.0.1
nameserver 223.5.5.5
nameserver 8.8.8.8
EOF

# 4. 防止NetworkManager覆盖
sudo chattr +i /etc/resolv.conf

# 5. 重启Smart DNS服务
sudo systemctl restart smart-dns-server
```

### 方案3：iptables重定向

```bash
# 检测Smart DNS端口
DNS_PORT=$(netstat -tulnp | grep smart-dns | grep -o ':[0-9]*' | head -1 | cut -d: -f2)

# 配置iptables重定向规则
sudo iptables -t nat -A OUTPUT -p udp --dport 53 -d 127.0.0.1 -j REDIRECT --to-port $DNS_PORT
sudo iptables -t nat -A OUTPUT -p tcp --dport 53 -d 127.0.0.1 -j REDIRECT --to-port $DNS_PORT

# 保存规则
sudo iptables-save | sudo tee /etc/iptables/rules.v4
```

## 🧪 验证修复

### 1. 检查服务状态
```bash
# 查看Smart DNS服务状态
systemctl status smart-dns-server

# 查看端口监听情况
netstat -tulnp | grep :53
```

### 2. 测试DNS解析
```bash
# 使用系统DNS测试
nslookup baidu.com
nslookup google.com

# 使用dig测试
dig baidu.com
dig google.com

# 直接测试Smart DNS
dig @127.0.0.1 -p 53 baidu.com  # 修复后应该工作
```

### 3. 使用内置测试工具
```bash
# 运行Smart DNS测试工具
smart-dns-test
```

预期输出：
```
=== Smart DNS Server 功能测试 ===
✅ 检测到DNS服务器运行在端口: 53
📋 测试中国域名 (baidu.com)...
✅ baidu.com -> 39.156.70.37
📋 测试国外域名 (google.com)...
✅ google.com -> 142.250.72.142
🎉 测试完成
```

## 🔄 新版DEB包改进

### 自动检测和提示
新版DEB包在安装时会：
1. **自动检测端口冲突**
2. **提供解决方案提示**
3. **包含修复脚本**

安装时的输出示例：
```
⚠️  检测到端口冲突问题：
   systemd-resolved占用了53端口，Smart DNS可能使用备用端口

🔧 解决方案：
   1. 运行修复脚本: sudo /opt/smart-dns-server/scripts/fix-dns-port-conflict.sh
   2. 或手动测试: dig @127.0.0.1 -p 5353 baidu.com
   3. 或手动测试: dig @127.0.0.1 -p 8053 baidu.com
```

### 改进的测试工具
新版`smart-dns-test`工具会：
1. **自动检测实际监听端口**
2. **提供端口冲突诊断**
3. **给出具体解决建议**

## 📋 常见问题

### Q: 为什么不直接在安装时自动修复？
A: 修改系统DNS配置是敏感操作，需要用户明确同意。自动修复可能影响其他依赖systemd-resolved的服务。

### Q: 修复后会影响其他网络服务吗？
A: 方案1（禁用systemd-resolved）可能影响某些依赖它的服务。方案2（iptables重定向）影响最小。

### Q: 如何恢复原始配置？
A: 
```bash
# 恢复systemd-resolved
sudo systemctl enable systemd-resolved
sudo systemctl start systemd-resolved

# 恢复resolv.conf
sudo chattr -i /etc/resolv.conf
sudo cp /etc/resolv.conf.backup /etc/resolv.conf
```

## 🎯 最佳实践

1. **生产环境**：推荐使用方案1（禁用systemd-resolved）
2. **测试环境**：可以使用方案2（iptables重定向）
3. **临时使用**：直接指定端口进行DNS查询

## 📞 获取帮助

如果问题仍然存在：
1. 查看服务日志：`journalctl -u smart-dns-server -f`
2. 运行诊断：`smart-dns-test`
3. 检查配置：`cat /etc/smart-dns-server/smart-dns.yaml`

---

**🎉 修复完成后，您的Smart DNS Server将能够正常处理系统DNS查询，实现智能分流功能！**
