#!/bin/bash

# DNS恢复方案一：恢复systemd-resolved + 恢复原始配置

set -e

SUDO_PASSWORD="$1"
if [ -z "$SUDO_PASSWORD" ]; then
    echo "❌ 请提供sudo密码"
    echo "用法: $0 <sudo密码>"
    exit 1
fi

echo "🔄 DNS恢复方案一：恢复systemd-resolved + 恢复原始配置"

# 1. 停止我们的DNS服务器
echo "📋 步骤1: 停止智能DNS分流服务器..."
echo "$SUDO_PASSWORD" | sudo -S pkill -f smart-dns-server || true

# 2. 恢复NetworkManager配置
echo "📋 步骤2: 恢复NetworkManager配置..."
if [ -f /etc/NetworkManager/NetworkManager.conf.backup ]; then
    echo "$SUDO_PASSWORD" | sudo -S cp /etc/NetworkManager/NetworkManager.conf.backup /etc/NetworkManager/NetworkManager.conf
    echo "$SUDO_PASSWORD" | sudo -S systemctl restart NetworkManager
fi

# 3. 启动systemd-resolved
echo "📋 步骤3: 启动systemd-resolved服务..."
echo "$SUDO_PASSWORD" | sudo -S systemctl enable systemd-resolved
echo "$SUDO_PASSWORD" | sudo -S systemctl start systemd-resolved

# 4. 恢复resolv.conf
echo "📋 步骤4: 恢复原始DNS配置..."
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

# 5. 验证恢复
echo "📋 步骤5: 验证DNS恢复..."
echo "🔍 当前DNS配置:"
cat /etc/resolv.conf

echo ""
echo "🔍 systemd-resolved状态:"
systemctl status systemd-resolved --no-pager -l

echo ""
echo "🔍 测试DNS解析:"
nslookup baidu.com
nslookup google.com

echo ""
echo "✅ DNS配置已恢复到原始状态！"
