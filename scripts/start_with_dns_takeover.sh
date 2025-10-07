#!/bin/bash

# 启动智能DNS分流服务器并自动接管系统DNS

set -e

SUDO_PASSWORD="$1"
if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码>"
    exit 1
fi

echo "🚀 启动智能DNS分流服务器并自动接管系统DNS"

cd /data/v2ray_dns

# 方法1：尝试使用内置的DNS接管功能
echo "📋 方法1: 使用内置DNS接管功能..."
echo "$SUDO_PASSWORD" | sudo -S SMART_DNS_TAKEOVER=true SMART_DNS_IPTABLES=true ./target/release/smart-dns-server &
SERVER_PID=$!

# 等待服务器启动
sleep 5

# 检查服务器是否还在运行
if kill -0 $SERVER_PID 2>/dev/null; then
    echo "✅ DNS服务器启动成功，PID: $SERVER_PID"
    
    # 验证DNS接管
    echo "📋 验证DNS接管..."
    echo "🔍 测试DNS解析:"
    nslookup baidu.com
    nslookup google.com
    nslookup chatgpt.com
    
    echo ""
    echo "✅ DNS接管成功！"
    echo "📋 停止服务器: kill $SERVER_PID"
    echo "📋 或者使用: ./scripts/stop_dns_server.sh $SUDO_PASSWORD"
    
    # 保存PID信息
    echo "DNS_SERVER_PID=$SERVER_PID" > /tmp/dns_server_info.txt
    echo "TAKEOVER_METHOD=builtin" >> /tmp/dns_server_info.txt
    echo "CREATED_TIME=$(date)" >> /tmp/dns_server_info.txt
    
else
    echo "❌ 内置DNS接管功能启动失败，尝试方法2..."
    
    # 方法2：使用iptables重定向
    echo "📋 方法2: 使用iptables重定向..."
    ./scripts/dns_takeover_method2.sh "$SUDO_PASSWORD"
fi
