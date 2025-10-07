#!/bin/bash

# DNS接管方案二：iptables重定向（推荐）
# 保持systemd-resolved运行，使用iptables透明重定向DNS流量

set -e

SUDO_PASSWORD="$1"
DNS_PORT="${2:-8053}"

if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码> [DNS端口，默认8053]"
    exit 1
fi

echo "🔧 DNS接管方案二：iptables重定向（推荐）"
echo "📋 DNS服务器端口: $DNS_PORT"
echo "✅ 优点：不影响systemd-resolved，透明重定向"

# 1. 启动我们的DNS服务器
echo "📋 步骤1: 启动智能DNS分流服务器（端口$DNS_PORT）..."
cd /data/v2ray_dns

# 启动DNS服务器在指定端口
SMART_DNS_TAKEOVER=false SMART_DNS_IPTABLES=false SMART_DNS_PORTS="$DNS_PORT" ./target/release/smart-dns-server &
DNS_SERVER_PID=$!

# 等待服务器启动
sleep 3

# 检查服务器是否启动成功
if ! kill -0 $DNS_SERVER_PID 2>/dev/null; then
    echo "❌ DNS服务器启动失败"
    exit 1
fi

echo "✅ DNS服务器已启动，PID: $DNS_SERVER_PID"

# 2. 设置iptables重定向规则
echo "📋 步骤2: 设置iptables重定向规则..."

# 备份当前iptables规则
echo "$SUDO_PASSWORD" | sudo -S iptables-save > /tmp/iptables.backup.$(date +%Y%m%d_%H%M%S)

# 添加DNS重定向规则
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -A OUTPUT -p udp --dport 53 -j REDIRECT --to-port $DNS_PORT
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -A OUTPUT -p tcp --dport 53 -j REDIRECT --to-port $DNS_PORT

# 如果需要重定向其他进程的DNS查询
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -A PREROUTING -p udp --dport 53 -j REDIRECT --to-port $DNS_PORT
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -A PREROUTING -p tcp --dport 53 -j REDIRECT --to-port $DNS_PORT

echo "✅ iptables重定向规则已设置"

# 3. 验证重定向
echo "📋 步骤3: 验证DNS重定向..."
echo "🔍 当前iptables NAT规则:"
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -L -n --line-numbers

echo ""
echo "🔍 端口监听状态:"
echo "$SUDO_PASSWORD" | sudo -S netstat -tuln | grep -E ":53|:$DNS_PORT"

echo ""
echo "🔍 测试DNS解析（应该通过我们的服务器）:"
nslookup baidu.com
nslookup google.com
nslookup chatgpt.com

# 4. 保存重定向信息
echo "📋 步骤4: 保存重定向信息..."
cat > /tmp/dns_redirect_info.txt << EOF
DNS_SERVER_PID=$DNS_SERVER_PID
DNS_PORT=$DNS_PORT
REDIRECT_ACTIVE=true
CREATED_TIME=$(date)
EOF

echo ""
echo "✅ DNS重定向接管完成！"
echo "📋 所有DNS查询现在都会重定向到端口$DNS_PORT的智能DNS分流服务器"
echo "📋 恢复命令: ./scripts/dns_restore_method2.sh $SUDO_PASSWORD"
echo "📋 DNS服务器PID: $DNS_SERVER_PID"
