#!/bin/bash

# 网络回滚脚本 - 恢复DNS和网络设置
# 在DNS服务器出现问题时使用此脚本恢复网络

echo "🔄 开始网络回滚操作..."

# 停止所有smart-dns-server进程
echo "🛑 停止所有DNS服务器进程..."
sudo pkill -f smart-dns-server 2>/dev/null || true
sleep 2

# 移除所有相关的iptables规则
echo "🧹 清理iptables规则..."
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 9053 2>/dev/null || true
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 8053 2>/dev/null || true
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 5353 2>/dev/null || true
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 1053 2>/dev/null || true
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 2053 2>/dev/null || true
sudo iptables -t nat -D OUTPUT -p udp --dport 53 -j REDIRECT --to-port 10053 2>/dev/null || true

sudo iptables -t nat -D PREROUTING -p udp --dport 53 -j REDIRECT --to-port 9053 2>/dev/null || true
sudo iptables -t nat -D PREROUTING -p udp --dport 53 -j REDIRECT --to-port 8053 2>/dev/null || true
sudo iptables -t nat -D PREROUTING -p udp --dport 53 -j REDIRECT --to-port 5353 2>/dev/null || true

echo "✅ iptables规则清理完成"

# 恢复系统DNS设置
echo "🔧 恢复系统DNS设置..."

# 备份当前resolv.conf
if [ -f /etc/resolv.conf ]; then
    sudo cp /etc/resolv.conf /etc/resolv.conf.backup.$(date +%Y%m%d_%H%M%S)
fi

# 恢复默认DNS设置
sudo tee /etc/resolv.conf > /dev/null << EOF
# 恢复的DNS设置
nameserver 8.8.8.8
nameserver 8.8.4.4
nameserver 1.1.1.1
EOF

echo "✅ DNS设置已恢复"

# 重启网络服务
echo "🔄 重启网络服务..."
sudo systemctl restart systemd-resolved 2>/dev/null || true
sudo systemctl restart NetworkManager 2>/dev/null || true

# 测试网络连接
echo "🧪 测试网络连接..."
if ping -c 1 8.8.8.8 >/dev/null 2>&1; then
    echo "✅ 网络连接正常"
else
    echo "⚠️ 网络连接可能仍有问题，建议重启系统"
fi

# 测试DNS解析
echo "🧪 测试DNS解析..."
if nslookup google.com >/dev/null 2>&1; then
    echo "✅ DNS解析正常"
else
    echo "⚠️ DNS解析可能仍有问题"
fi

echo "🎉 网络回滚操作完成！"
echo "📋 如果网络仍有问题，请执行："
echo "   sudo reboot"
