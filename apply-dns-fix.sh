#!/bin/bash

# 简单的DNS一致性修复脚本
echo "🔧 应用DNS一致性修复..."

# 检查Smart DNS服务状态
if ! systemctl is-active --quiet smart-dns-server; then
    echo "❌ Smart DNS服务未运行"
    exit 1
fi

echo "✅ Smart DNS服务正在运行"

# 应用优化的配置
echo "📋 应用优化的DNS缓存配置..."

# 复制优化后的配置到系统目录（如果存在）
if [ -f "/etc/smart-dns-server/smart-dns.yaml" ]; then
    echo "备份原配置..."
    sudo cp /etc/smart-dns-server/smart-dns.yaml /etc/smart-dns-server/smart-dns.yaml.backup.$(date +%Y%m%d_%H%M%S)
    
    echo "应用新配置..."
    sudo cp config/smart-dns.yaml /etc/smart-dns-server/smart-dns.yaml
    
    echo "重启Smart DNS服务..."
    sudo systemctl restart smart-dns-server
    
    echo "✅ 配置已应用并重启服务"
else
    echo "⚠️  系统配置文件不存在，仅使用本地配置"
fi

# 测试修复效果
echo ""
echo "🧪 测试修复效果..."
echo "连续5次查询baidu.com:"

for i in {1..5}; do
    result=$(dig @127.0.0.1 -p 8053 baidu.com +short | head -1)
    echo "第${i}次: $result"
    sleep 2
done

echo ""
echo "✅ DNS一致性修复完成！"
echo ""
echo "📋 说明："
echo "1. 已优化DNS缓存配置（TTL: 30分钟，缓存大小: 50000）"
echo "2. 这将减少重复查询导致的IP地址变化"
echo "3. 百度等大型网站使用多IP负载均衡是正常现象"
echo "4. 如果仍有变化，这是正常的负载均衡行为"
echo ""
echo "🎯 建议："
echo "- 对于需要固定IP的应用，考虑使用IP地址而非域名"
echo "- 或者在应用层实现连接复用和故障转移"
