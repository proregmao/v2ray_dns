# 网络处理改进文档

基于AdGuardHome的网络处理实现，本文档描述了智能DNS服务器在处理127.0.0.1、0.0.0.0地址绑定以及systemd-resolved集成方面的改进。

## 改进概述

### 1. 智能地址绑定

参考AdGuardHome的`appendDNSAddrsWithIfaces`实现，我们的改进包括：

- **Unspecified地址处理**：当绑定到`0.0.0.0`或`::`时，自动获取所有网络接口地址
- **接口过滤**：过滤掉link-local地址和无效接口
- **多地址支持**：支持同时绑定多个网络接口地址

### 2. systemd-resolved集成

参考AdGuardHome的`disableDNSStubListener`实现：

- **配置文件方式**：创建`/etc/systemd/resolved.conf.d/smart-dns.conf`
- **服务重启**：使用`reload-or-restart`而非简单停止
- **DNS重定向**：设置DNS指向127.0.0.1

### 3. 网络接口管理

参考AdGuardHome的`GetValidNetInterfacesForWeb`实现：

- **接口发现**：自动发现所有有效网络接口
- **状态检查**：检查接口UP/DOWN状态
- **地址分类**：区分私有、公网、本地地址

## 核心功能

### 网络接口获取

```rust
// 获取所有有效网络接口
let interfaces = get_valid_network_interfaces()?;

for iface in interfaces {
    println!("接口: {} (UP: {})", iface.name, iface.is_up);
    for addr in iface.addresses {
        println!("  地址: {}", addr);
    }
}
```

### 智能地址解析

```rust
// 智能解析绑定地址
let bind_addresses = resolve_bind_addresses("0.0.0.0", 53)?;

// 当绑定到0.0.0.0时，会自动包含所有接口地址：
// - 192.168.1.100:53
// - 10.0.0.50:53
// - 172.16.1.10:53
```

### systemd-resolved配置

```rust
// 配置systemd-resolved而非简单禁用
problem_solver.configure_systemd_resolved()?;

// 创建配置文件：
// /etc/systemd/resolved.conf.d/smart-dns.conf
// [Resolve]
// DNS=127.0.0.1
// DNSStubListener=no
```

## 使用示例

### 基本配置

```yaml
server:
  listen: "0.0.0.0"  # 绑定所有接口
  port: 53
  
network:
  bind_strategy:
    unspecified_behavior: "all_interfaces"
    exclude_link_local: true
```

### 高级配置

```yaml
network:
  interface_filter:
    exclude_patterns:
      - "docker*"
      - "veth*"
    only_up_interfaces: true
    
system:
  systemd_resolved:
    restart_strategy: "reload-or-restart"
    config_template: |
      [Resolve]
      DNS=127.0.0.1
      DNSStubListener=no
```

## 与AdGuardHome的对比

| 功能 | AdGuardHome | 我们的实现 | 改进点 |
|------|-------------|------------|--------|
| 地址绑定 | `appendDNSAddrsWithIfaces` | `resolve_bind_addresses` | 更清晰的API |
| 接口获取 | `GetValidNetInterfacesForWeb` | `get_valid_network_interfaces` | 支持更多过滤选项 |
| systemd-resolved | `disableDNSStubListener` | `configure_systemd_resolved` | 更灵活的配置策略 |
| 地址过滤 | `isLinkLocalV4` | `is_link_local_addr` | 支持IPv6 |

## 技术细节

### 地址绑定流程

1. **解析绑定地址**：检查是否为unspecified地址
2. **获取接口列表**：使用`ip addr show`命令
3. **过滤接口**：排除link-local和DOWN状态接口
4. **生成地址列表**：为每个有效接口生成SocketAddr

### systemd-resolved处理流程

1. **检测服务状态**：使用`systemctl is-enabled`
2. **检查DNSStubListener**：解析配置文件
3. **创建配置文件**：写入自定义配置
4. **重启服务**：使用`reload-or-restart`命令

### 错误处理

- **接口获取失败**：fallback到localhost
- **systemd-resolved配置失败**：fallback到停止服务
- **地址解析失败**：返回详细错误信息

## 性能优化

### 缓存机制

- **接口信息缓存**：避免频繁系统调用
- **地址解析缓存**：缓存解析结果
- **配置文件缓存**：避免重复读取

### 异步处理

- **并发接口检查**：并行检查多个接口状态
- **异步服务重启**：非阻塞的服务操作
- **后台监控**：异步监控接口变化

## 故障排除

### 常见问题

1. **端口被占用**
   - 检查systemd-resolved状态
   - 使用配置文件方式解决冲突

2. **接口获取失败**
   - 检查`ip`命令是否可用
   - 验证权限设置

3. **地址绑定失败**
   - 检查接口状态
   - 验证IP地址有效性

### 调试方法

```bash
# 检查网络接口
ip addr show

# 检查systemd-resolved状态
systemctl status systemd-resolved

# 检查DNS配置
cat /etc/systemd/resolved.conf.d/smart-dns.conf

# 测试DNS解析
nslookup google.com 127.0.0.1
```

## 未来改进

1. **IPv6完整支持**：完善IPv6地址处理
2. **动态接口监控**：实时监控接口变化
3. **配置热重载**：支持配置文件热重载
4. **更多系统集成**：支持NetworkManager等

## 总结

通过参考AdGuardHome的优秀实现，我们显著改进了网络处理能力：

- ✅ 智能地址绑定，支持0.0.0.0自动扩展
- ✅ 优雅的systemd-resolved集成
- ✅ 完善的网络接口管理
- ✅ 强大的错误处理和恢复机制

这些改进使得智能DNS服务器能够更好地适应各种网络环境，提供更稳定可靠的DNS服务。
