#!/bin/bash

# 调试127.0.0.1连接问题

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"

echo "🔍 调试127.0.0.1连接问题..."

# 在远程服务器上执行调试
ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
    echo "=== 1. 检查网络接口状态 ==="
    ip addr show lo
    
    echo ""
    echo "=== 2. 检查路由表 ==="
    ip route show table local | grep 127.0.0.1
    
    echo ""
    echo "=== 3. 测试本地回环连通性 ==="
    ping -c 2 127.0.0.1
    
    echo ""
    echo "=== 4. 使用tcpdump监控53端口流量 ==="
    echo "启动tcpdump监控（10秒）..."
    timeout 10 tcpdump -i lo -n port 53 &
    TCPDUMP_PID=$!
    
    # 等待tcpdump启动
    sleep 1
    
    echo "发送DNS查询到127.0.0.1..."
    dig @127.0.0.1 baidu.com +short +time=2 > /dev/null 2>&1 &
    
    # 等待tcpdump完成
    wait $TCPDUMP_PID
    
    echo ""
    echo "=== 5. 检查是否有其他进程监听53端口 ==="
    lsof -i :53
    
    echo ""
    echo "=== 6. 检查socket统计 ==="
    ss -tulpn | grep :53
    
    echo ""
    echo "=== 7. 测试UDP socket连接 ==="
    echo "使用nc测试UDP连接..."
    echo "test" | timeout 3 nc -u 127.0.0.1 53 2>&1 || echo "nc连接失败"
    
    echo ""
    echo "=== 8. 检查内核参数 ==="
    echo "net.ipv4.ip_local_port_range = $(cat /proc/sys/net/ipv4/ip_local_port_range)"
    echo "net.core.rmem_default = $(cat /proc/sys/net/core/rmem_default)"
    echo "net.core.rmem_max = $(cat /proc/sys/net/core/rmem_max)"
    
    echo ""
    echo "=== 9. 使用strace监控DNS进程 ==="
    echo "监控DNS进程的系统调用（5秒）..."
    PID=$(pgrep smart-dns-serve)
    if [ -n "$PID" ]; then
        timeout 5 strace -p $PID -e trace=recvfrom,sendto 2>&1 | head -10 &
        STRACE_PID=$!
        
        sleep 1
        echo "发送测试请求..."
        dig @127.0.0.1 baidu.com +short +time=2 > /dev/null 2>&1 &
        
        wait $STRACE_PID
    else
        echo "未找到DNS进程"
    fi
    
EOF

echo "✅ 调试完成"
