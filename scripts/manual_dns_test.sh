#!/bin/bash

# 手动DNS测试脚本 - 避免自动化，便于调试
# 用法: ./scripts/manual_dns_test.sh <sudo密码>

set -e

SUDO_PASSWORD="$1"
if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码>"
    exit 1
fi

echo "🔍 手动DNS测试和诊断"
echo "===================="

# 1. 检查当前DNS状态
echo "📋 步骤1: 检查当前DNS状态"
echo "🔍 当前DNS配置:"
cat /etc/resolv.conf

echo ""
echo "🔍 systemd-resolved状态:"
systemctl status systemd-resolved --no-pager -l | head -10

echo ""
echo "🔍 端口53监听状态:"
netstat -tuln | grep :53

echo ""
echo "🔍 DNS进程:"
ps aux | grep -E "(systemd-resolved|smart-dns-server)" | grep -v grep

# 2. 编译DNS服务器
echo ""
echo "📋 步骤2: 编译DNS服务器"
if ! cargo build --release; then
    echo "❌ DNS服务器编译失败"
    exit 1
fi
echo "✅ DNS服务器编译成功"

# 3. 启动DNS服务器（8053端口）
echo ""
echo "📋 步骤3: 启动DNS服务器（8053端口）"
echo "🚀 启动智能DNS分流服务器..."

# 在后台启动DNS服务器
echo "$SUDO_PASSWORD" | sudo -S ./target/release/smart-dns-server &
DNS_SERVER_PID=$!

echo "📋 DNS服务器已启动 (PID: $DNS_SERVER_PID)"

# 等待服务器启动
echo "⏳ 等待DNS服务器启动..."
sleep 10

# 检查进程是否还在运行
if ! kill -0 $DNS_SERVER_PID 2>/dev/null; then
    echo "❌ DNS服务器启动失败"
    exit 1
fi

echo "✅ DNS服务器启动成功"

# 4. 测试DNS查询
echo ""
echo "📋 步骤4: 测试DNS查询（8053端口）"

echo "🔍 测试百度DNS查询:"
if timeout 5 dig @127.0.0.1 -p 8053 baidu.com A +short; then
    echo "✅ 百度DNS查询成功"
else
    echo "❌ 百度DNS查询失败"
fi

echo ""
echo "🔍 测试谷歌DNS查询:"
if timeout 5 dig @127.0.0.1 -p 8053 google.com A +short; then
    echo "✅ 谷歌DNS查询成功"
else
    echo "❌ 谷歌DNS查询失败"
fi

# 5. 手动清理提示
echo ""
echo "📋 步骤5: 手动清理说明"
echo "🛑 要停止DNS服务器，请执行:"
echo "   kill $DNS_SERVER_PID"
echo ""
echo "🔍 要检查服务器状态，请执行:"
echo "   kill -0 $DNS_SERVER_PID && echo '服务器运行中' || echo '服务器已停止'"
echo ""
echo "📋 DNS服务器PID: $DNS_SERVER_PID"
echo "🛑 按任意键停止服务器..."

read -n 1

# 停止DNS服务器
echo ""
echo "🛑 停止DNS服务器..."
if kill -0 $DNS_SERVER_PID 2>/dev/null; then
    kill $DNS_SERVER_PID
    echo "✅ DNS服务器已停止"
else
    echo "⚠️  DNS服务器已经停止"
fi

echo ""
echo "✅ 手动测试完成"
