#!/bin/bash

# DNS恢复方案二：清除iptables重定向规则

set -e

SUDO_PASSWORD="$1"
if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码>"
    exit 1
fi

echo "🔄 DNS恢复方案二：清除iptables重定向规则"

# 1. 读取重定向信息
if [ -f /tmp/dns_redirect_info.txt ]; then
    source /tmp/dns_redirect_info.txt
    echo "📋 找到重定向信息: DNS端口=$DNS_PORT, PID=$DNS_SERVER_PID"
else
    echo "⚠️  未找到重定向信息文件，将尝试清理所有相关规则"
    DNS_PORT="8053"
    DNS_SERVER_PID=""
fi

# 2. 停止DNS服务器
echo "📋 步骤1: 停止智能DNS分流服务器..."
if [ -n "$DNS_SERVER_PID" ] && kill -0 $DNS_SERVER_PID 2>/dev/null; then
    kill $DNS_SERVER_PID
    echo "✅ 已停止DNS服务器 (PID: $DNS_SERVER_PID)"
else
    # 如果PID无效，尝试通过进程名停止
    pkill -f smart-dns-server || true
    echo "✅ 已尝试停止所有smart-dns-server进程"
fi

# 3. 清除iptables重定向规则
echo "📋 步骤2: 清除iptables重定向规则..."

# 清除OUTPUT链的重定向规则
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port $DNS_PORT 2>/dev/null || true
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p tcp --dport 53 -j REDIRECT --to-port $DNS_PORT 2>/dev/null || true

# 清除PREROUTING链的重定向规则
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D PREROUTING -p udp --dport 53 -j REDIRECT --to-port $DNS_PORT 2>/dev/null || true
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D PREROUTING -p tcp --dport 53 -j REDIRECT --to-port $DNS_PORT 2>/dev/null || true

# 如果有其他端口的规则，也尝试清除
for port in 8053 9053 1053 2053; do
    if [ "$port" != "$DNS_PORT" ]; then
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port $port 2>/dev/null || true
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p tcp --dport 53 -j REDIRECT --to-port $port 2>/dev/null || true
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D PREROUTING -p udp --dport 53 -j REDIRECT --to-port $port 2>/dev/null || true
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D PREROUTING -p tcp --dport 53 -j REDIRECT --to-port $port 2>/dev/null || true
    fi
done

echo "✅ iptables重定向规则已清除"

# 4. 验证恢复
echo "📋 步骤3: 验证DNS恢复..."
echo "🔍 当前iptables NAT规则:"
echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -L -n --line-numbers

echo ""
echo "🔍 端口监听状态:"
echo "$SUDO_PASSWORD" | sudo -S netstat -tuln | grep :53

echo ""
echo "🔍 测试DNS解析（应该恢复到系统默认）:"
nslookup baidu.com
nslookup google.com

# 5. 清理临时文件
echo "📋 步骤4: 清理临时文件..."
rm -f /tmp/dns_redirect_info.txt

echo ""
echo "✅ DNS重定向已清除，系统恢复到原始DNS配置！"
