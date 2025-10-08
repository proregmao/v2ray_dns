#!/bin/bash

# 测试配置文件修复效果

echo "🧪 测试配置文件硬编码修复效果"

# 1. 检查配置文件内容
echo "📋 1. 检查配置文件内容:"
echo "=== 直连DNS配置 ==="
grep -A 10 "direct_dns_simple:" config/smart-dns.yaml

echo ""
echo "=== 远程DNS配置 ==="
grep -A 10 "remote_dns_simple:" config/smart-dns.yaml

echo ""
echo "=== 接口配置 ==="
grep -A 15 "listen:" config/smart-dns.yaml

echo ""
echo "=== 协议支持配置 ==="
grep -A 20 "protocols:" config/smart-dns.yaml

# 2. 检查代码中是否还有硬编码
echo ""
echo "🔍 2. 检查代码中的硬编码情况:"

echo "=== 检查reliable_dns_server.rs ==="
if grep -n "223\.5\.5\.5\|1\.1\.1\.1" src/reliable_dns_server.rs; then
    echo "❌ 仍有硬编码DNS地址"
else
    echo "✅ 已修复硬编码DNS地址"
fi

echo ""
echo "=== 检查是否使用配置文件 ==="
if grep -n "config\.upstream" src/reliable_dns_server.rs; then
    echo "✅ 已使用配置文件中的DNS设置"
else
    echo "❌ 未使用配置文件中的DNS设置"
fi

# 3. 显示修复前后对比
echo ""
echo "📊 3. 修复前后对比:"
echo "修复前: 硬编码 223.5.5.5 和 1.1.1.1"
echo "修复后: 从配置文件读取 direct_dns_simple 和 remote_dns_simple"

# 4. 验证配置文件语法
echo ""
echo "🔧 4. 验证配置文件语法:"
if python3 -c "import yaml; yaml.safe_load(open('config/smart-dns.yaml'))" 2>/dev/null; then
    echo "✅ 配置文件语法正确"
else
    echo "❌ 配置文件语法错误"
fi

# 5. 显示新增的配置选项
echo ""
echo "🆕 5. 新增的配置选项:"
echo "   - 多接口支持: listen.interfaces"
echo "   - 协议支持: protocols (UDP/TCP/DoH/DoT)"
echo "   - 详细DNS服务器配置: direct_dns/remote_dns (带名称和优先级)"
echo "   - 负载均衡策略: load_balance_strategy"
echo "   - 健康检查间隔: health_check_interval"
echo "   - 连接池大小: pool_size"

echo ""
echo "✅ 配置文件硬编码修复测试完成！"
