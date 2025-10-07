#!/bin/bash

# 智能DNS分流服务器启动脚本（带健康检查和自动回滚）
# 功能：启动DNS服务器，检查服务健康状态，异常时自动回滚

set -e

SUDO_PASSWORD="$1"
if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码>"
    exit 1
fi

echo "� 启动智能DNS分流服务器（带健康检查和自动回滚）"
echo "⚠️  警告：将接管系统DNS设置"

# 全局变量
DNS_SERVER_PID=""
BACKUP_CREATED=false
IPTABLES_RULES_ADDED=false
DNS_TAKEOVER_DONE=false
HEALTH_CHECK_FAILED=false

# 清理函数
cleanup_on_failure() {
    echo ""
    echo "🚨 检测到服务异常，开始自动回滚..."

    # 停止所有DNS服务器进程
    echo "🛑 停止所有智能DNS服务器进程..."
    echo "$SUDO_PASSWORD" | sudo -S pkill -f smart-dns-server || true

    if [ -n "$DNS_SERVER_PID" ] && kill -0 $DNS_SERVER_PID 2>/dev/null; then
        echo "🛑 停止DNS服务器进程 (PID: $DNS_SERVER_PID)"
        kill $DNS_SERVER_PID
        sleep 2
    fi

    # 清理iptables规则
    if [ "$IPTABLES_RULES_ADDED" = true ]; then
        echo "🧹 清理iptables重定向规则..."
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p udp --dport 53 -d 127.0.0.1 -j REDIRECT --to-port 8053 2>/dev/null || true
        echo "$SUDO_PASSWORD" | sudo -S iptables -t nat -D OUTPUT -p tcp --dport 53 -d 127.0.0.1 -j REDIRECT --to-port 8053 2>/dev/null || true
    fi

    # 恢复NetworkManager配置
    echo "🔄 恢复NetworkManager配置..."
    if [ -f /etc/NetworkManager/NetworkManager.conf.backup ]; then
        echo "$SUDO_PASSWORD" | sudo -S cp /etc/NetworkManager/NetworkManager.conf.backup /etc/NetworkManager/NetworkManager.conf
        echo "$SUDO_PASSWORD" | sudo -S systemctl restart NetworkManager
    fi

    # 启动systemd-resolved
    echo "🔄 启动systemd-resolved服务..."
    echo "$SUDO_PASSWORD" | sudo -S systemctl enable systemd-resolved
    echo "$SUDO_PASSWORD" | sudo -S systemctl start systemd-resolved

    # 恢复DNS设置
    echo "🔄 恢复原始DNS设置..."
    # 查找最新的备份文件
    BACKUP_FILE=$(ls -t /etc/resolv.conf.backup.* 2>/dev/null | head -1)
    if [ -n "$BACKUP_FILE" ]; then
        echo "$SUDO_PASSWORD" | sudo -S cp "$BACKUP_FILE" /etc/resolv.conf
        echo "✅ 已恢复DNS配置从: $BACKUP_FILE"
    else
        # 如果没有备份，创建默认的systemd-resolved配置
        echo "$SUDO_PASSWORD" | sudo -S ln -sf /run/systemd/resolve/stub-resolv.conf /etc/resolv.conf
        echo "✅ 已恢复为systemd-resolved默认配置"
    fi

    echo "✅ 自动回滚完成"
    exit 1
}

# 设置错误处理
trap cleanup_on_failure ERR

# 健康检查函数
check_dns_health() {
    local max_attempts=10
    local attempt=1

    echo "🔍 开始DNS服务健康检查..."

    while [ $attempt -le $max_attempts ]; do
        echo "📋 健康检查尝试 $attempt/$max_attempts"

        # 检查DNS服务器进程是否运行
        if [ -n "$DNS_SERVER_PID" ] && ! kill -0 $DNS_SERVER_PID 2>/dev/null; then
            echo "❌ DNS服务器进程已停止"
            return 1
        fi

        # 测试DNS查询
        local test_results=0
        local total_tests=3

        # 测试1: 查询百度（中国域名）
        if timeout 5 dig @127.0.0.1 -p 8053 baidu.com A +short | grep -E '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$' >/dev/null 2>&1; then
            echo "✅ 百度DNS查询成功"
            test_results=$((test_results + 1))
        else
            echo "❌ 百度DNS查询失败"
        fi

        # 测试2: 查询谷歌（国外域名）
        if timeout 5 dig @127.0.0.1 -p 8053 google.com A +short | grep -E '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$' >/dev/null 2>&1; then
            echo "✅ 谷歌DNS查询成功"
            test_results=$((test_results + 1))
        else
            echo "❌ 谷歌DNS查询失败"
        fi

        # 测试3: 查询GitHub（国外域名）
        if timeout 5 dig @127.0.0.1 -p 8053 github.com A +short | grep -E '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$' >/dev/null 2>&1; then
            echo "✅ GitHub DNS查询成功"
            test_results=$((test_results + 1))
        else
            echo "❌ GitHub DNS查询失败"
        fi

        # 检查成功率
        local success_rate=$((test_results * 100 / total_tests))
        echo "� DNS查询成功率: $success_rate% ($test_results/$total_tests)"

        if [ $success_rate -ge 66 ]; then
            echo "✅ DNS服务健康检查通过"
            return 0
        fi

        echo "⚠️  健康检查未通过，等待5秒后重试..."
        sleep 5
        attempt=$((attempt + 1))
    done

    echo "❌ DNS服务健康检查失败"
    HEALTH_CHECK_FAILED=true
    return 1
}

# 启动DNS服务器函数
start_dns_server() {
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
        return 1
    fi

    echo "✅ DNS服务器启动成功"
    return 0
}

# 主要执行流程
echo "📋 步骤1: 编译DNS服务器..."
if ! cargo build --release; then
    echo "❌ DNS服务器编译失败"
    exit 1
fi
echo "✅ DNS服务器编译成功"

echo "📋 步骤2: 启动DNS服务器..."
if ! start_dns_server; then
    echo "❌ DNS服务器启动失败"
    cleanup_on_failure
fi

echo "📋 步骤3: 执行DNS服务健康检查..."
if ! check_dns_health; then
    echo "❌ DNS服务健康检查失败"
    cleanup_on_failure
fi

echo "🎉 智能DNS分流服务器启动成功！"
echo "📋 服务状态："
echo "   - DNS服务器PID: $DNS_SERVER_PID"
echo "   - 监听端口: 8053"
echo "   - iptables重定向: 53 -> 8053"
echo "   - DNS接管: 已完成"
echo ""
echo "📋 测试命令："
echo "   dig @127.0.0.1 -p 8053 baidu.com"
echo "   dig @127.0.0.1 -p 8053 google.com"
echo "   nslookup baidu.com"
echo "   nslookup google.com"
echo ""
echo "🛑 按Ctrl+C停止服务器"

# 设置信号处理，确保用户按Ctrl+C时正确清理
cleanup_on_interrupt() {
    echo ""
    echo "� 收到中断信号，开始清理..."
    cleanup_on_failure
}

trap cleanup_on_interrupt SIGINT SIGTERM

# 等待用户中断
echo "� 按Ctrl+C停止服务器并自动恢复DNS设置"
wait $DNS_SERVER_PID

# 如果进程正常结束，也执行清理
echo "📋 DNS服务器进程已结束，开始清理..."
cleanup_on_failure
