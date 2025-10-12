#!/bin/bash

# 深度调试DNS问题

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"

echo "🔍 深度调试DNS问题..."

# 在远程服务器上执行调试
ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
    echo "=== 1. 检查DNS服务进程详情 ==="
    ps aux | grep smart-dns-server | grep -v grep
    
    echo ""
    echo "=== 2. 检查所有UDP socket ==="
    ss -tulpn | grep smart-dns
    
    echo ""
    echo "=== 3. 检查文件描述符 ==="
    PID=$(pgrep smart-dns-serve)
    if [ -n "$PID" ]; then
        echo "进程PID: $PID"
        ls -la /proc/$PID/fd/ | grep socket
    fi
    
    echo ""
    echo "=== 4. 使用strace监控DNS进程的系统调用 ==="
    echo "启动strace监控（5秒）..."
    timeout 5 strace -p $(pgrep smart-dns-serve) -e trace=recvfrom,sendto 2>&1 | head -20 &
    STRACE_PID=$!
    
    # 等待1秒让strace启动
    sleep 1
    
    echo "发送测试DNS查询..."
    dig @127.0.0.1 baidu.com +short +time=2 > /dev/null 2>&1 &
    
    # 等待strace完成
    wait $STRACE_PID
    
    echo ""
    echo "=== 5. 检查系统DNS配置 ==="
    echo "当前resolv.conf:"
    cat /etc/resolv.conf
    
    echo ""
    echo "=== 6. 测试UDP端口连通性 ==="
    echo "测试127.0.0.1:53..."
    timeout 2 bash -c 'echo "test" | nc -u 127.0.0.1 53' 2>&1 || echo "连接失败"
    
    echo ""
    echo "测试192.168.110.3:53..."
    timeout 2 bash -c 'echo "test" | nc -u 192.168.110.3 53' 2>&1 || echo "连接失败"
    
    echo ""
    echo "=== 7. 检查防火墙规则 ==="
    iptables -L INPUT | grep -E "(53|DROP|REJECT)" || echo "无相关防火墙规则"
    
    echo ""
    echo "=== 8. 检查服务日志中的接收请求 ==="
    echo "最近的DNS请求日志:"
    journalctl -u smart-dns-server --no-pager -n 10 | grep -E "(收到|请求|recv)" || echo "无接收请求日志"
    
    echo ""
    echo "=== 9. 手动发送UDP数据包测试 ==="
    echo "使用Python发送原始UDP数据包..."
    python3 -c "
import socket
import time

# 创建UDP socket
sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
sock.settimeout(2)

try:
    # 发送简单的数据到DNS端口
    sock.sendto(b'test', ('127.0.0.1', 53))
    print('数据包已发送到127.0.0.1:53')
    
    # 尝试接收响应
    try:
        data, addr = sock.recvfrom(1024)
        print(f'收到响应: {len(data)} 字节')
    except socket.timeout:
        print('未收到响应（超时）')
        
except Exception as e:
    print(f'发送失败: {e}')
finally:
    sock.close()
" 2>/dev/null || echo "Python测试失败"

EOF

echo "✅ 调试完成"
