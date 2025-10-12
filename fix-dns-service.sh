#!/bin/bash

# 修复DNS服务权限问题

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"

echo "🔧 修复DNS服务权限问题..."

ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
    echo "⏹️  停止服务..."
    systemctl stop smart-dns-server
    
    echo "📝 修改systemd服务配置..."
    # 备份原配置
    cp /etc/systemd/system/smart-dns-server.service /etc/systemd/system/smart-dns-server.service.backup
    
    # 修改服务配置，以root身份运行
    cat > /etc/systemd/system/smart-dns-server.service << 'SERVICE_EOF'
[Unit]
Description=Smart DNS Server v2.0 Enhanced
Documentation=https://github.com/proregmao/v2ray_dns
After=network.target
Wants=network.target

[Service]
Type=simple
User=root
Group=root
ExecStart=/usr/bin/smart-dns-server --config /etc/smart-dns-server/smart-dns.yaml
ExecReload=/bin/kill -HUP $MAINPID
Restart=always
RestartSec=5
StandardOutput=journal
StandardError=journal
SyslogIdentifier=smart-dns-server

# 资源限制
LimitNOFILE=65536
LimitNPROC=4096

[Install]
WantedBy=multi-user.target
SERVICE_EOF

    echo "🔄 重新加载systemd配置..."
    systemctl daemon-reload
    
    echo "🚀 启动服务..."
    systemctl start smart-dns-server
    
    echo "📊 检查服务状态..."
    systemctl status smart-dns-server --no-pager -l
    
    echo "🧪 测试DNS查询..."
    sleep 2
    dig @127.0.0.1 baidu.com +short +time=3
EOF

echo "✅ 修复完成！"
