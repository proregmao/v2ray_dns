#!/bin/bash

# 测试远程服务器的UDP socket是否正常工作

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"

echo "🧪 测试远程服务器UDP socket..."

ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
    echo "📊 当前DNS服务状态:"
    systemctl status smart-dns-server --no-pager -l | head -10
    
    echo ""
    echo "🔍 检查UDP socket绑定:"
    ss -tulpn | grep :53
    
    echo ""
    echo "📋 检查进程详情:"
    ps aux | grep smart-dns-server | grep -v grep
    
    echo ""
    echo "🧪 使用nc测试UDP端口53是否响应:"
    timeout 3 nc -u -v 127.0.0.1 53 < /dev/null || echo "连接失败"
    
    echo ""
    echo "🧪 使用nc测试UDP端口53从外部IP是否响应:"
    timeout 3 nc -u -v 192.168.110.3 53 < /dev/null || echo "连接失败"
    
    echo ""
    echo "📋 检查是否有其他进程占用53端口:"
    lsof -i :53 | head -10
    
    echo ""
    echo "🔍 检查系统日志中的DNS相关错误:"
    journalctl -u smart-dns-server --no-pager -n 5 | grep -i error || echo "无错误"
EOF

echo "✅ 测试完成"
