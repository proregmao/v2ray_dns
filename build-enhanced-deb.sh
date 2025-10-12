#!/bin/bash

# Smart DNS Server v2.0 Enhanced DEB Package Builder
# 包含DoH/DoT支持和系统问题自动修复功能

set -e

echo "🚀 构建Smart DNS Server v2.0 Enhanced DEB包..."

# 版本信息
VERSION="2.0.1"
PACKAGE_NAME="smart-dns-server"
ARCH="amd64"
DEB_FILE="${PACKAGE_NAME}_${VERSION}_${ARCH}.deb"

# 清理旧文件
echo "🧹 清理旧文件..."
rm -rf debian-package
rm -f package/*.deb
rm -f package/*.sha256

# 创建包目录结构
echo "📁 创建包目录结构..."
mkdir -p debian-package/DEBIAN
mkdir -p debian-package/usr/bin
mkdir -p debian-package/etc/smart-dns-server
mkdir -p debian-package/etc/systemd/system
mkdir -p debian-package/etc/logrotate.d
mkdir -p debian-package/var/log/smart-dns-server
mkdir -p debian-package/opt/smart-dns-server/scripts
mkdir -p debian-package/usr/share/doc/smart-dns-server

# 编译项目
echo "🔨 编译项目..."
cargo build --release --bin reliable-dns-server

# 复制二进制文件
echo "📦 复制二进制文件..."
cp target/release/reliable-dns-server debian-package/usr/bin/smart-dns-server
chmod +x debian-package/usr/bin/smart-dns-server

# 创建配置文件
echo "⚙️ 创建配置文件..."
cat > debian-package/etc/smart-dns-server/smart-dns.yaml << 'EOF'
# Smart DNS Server v2.0 Enhanced Configuration
# 支持DoH/DoT加密DNS和系统问题自动修复

# 服务器配置
server:
  listen: "127.0.0.1"
  preferred_ports: [53, 5353, 8053]
  enable_iptables_redirect: false
  enable_dns_takeover: true
  request_timeout: 10s

# 路由配置
routing:
  smart_routing_enabled: true
  expected_ip_check: true
  custom_rules: []

# 上游DNS配置 (支持DoH/DoT)
upstream:
  # 国内直连DNS (支持普通DNS和DoH)
  direct_dns:
    - "223.5.5.5:53"          # 阿里DNS
    - "114.114.114.114:53"    # 114DNS
    # - "https://223.5.5.5/dns-query"  # 阿里DoH (可选)

  # 国外代理DNS (支持DoH/DoT)
  remote_dns:
    - "https://1.1.1.1/dns-query"     # Cloudflare DoH
    - "https://8.8.8.8/dns-query"     # Google DoH
    - "1.1.1.1:53"                    # Cloudflare DNS (备用)
    # - "tls://1.1.1.1:853"           # Cloudflare DoT (可选)

  timeout: 5s
  retry_count: 2
  health_check_interval: 30s

# 缓存配置
cache:
  enabled: true
  size: 10000
  ttl: 300s

# 日志配置
logging:
  level: "info"
  file_enabled: true
  file_path: "/var/log/smart-dns-server/smart-dns.log"
  max_size: "10MB"
  max_files: 5
  enable_color: false
EOF

# 创建systemd服务文件
echo "🔧 创建systemd服务文件..."
cat > debian-package/etc/systemd/system/smart-dns-server.service << 'EOF'
[Unit]
Description=Smart DNS Server v2.0 Enhanced
Documentation=https://github.com/proregmao/v2ray_dns
After=network.target
Wants=network.target

[Service]
Type=simple
User=smart-dns
Group=smart-dns
ExecStart=/usr/bin/smart-dns-server --config /etc/smart-dns-server/smart-dns.yaml
ExecReload=/bin/kill -HUP $MAINPID
Restart=always
RestartSec=5
StandardOutput=journal
StandardError=journal
SyslogIdentifier=smart-dns-server

# 安全设置
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/log/smart-dns-server /etc/resolv.conf
CapabilityBoundingSet=CAP_NET_BIND_SERVICE CAP_NET_RAW
AmbientCapabilities=CAP_NET_BIND_SERVICE CAP_NET_RAW

# 资源限制
LimitNOFILE=65536
LimitNPROC=4096

[Install]
WantedBy=multi-user.target
EOF

# 创建日志轮转配置
echo "📝 创建日志轮转配置..."
cat > debian-package/etc/logrotate.d/smart-dns-server << 'EOF'
/var/log/smart-dns-server/*.log {
    daily
    missingok
    rotate 7
    compress
    delaycompress
    notifempty
    create 644 smart-dns smart-dns
    postrotate
        systemctl reload smart-dns-server.service > /dev/null 2>&1 || true
    endscript
}
EOF

# 创建便捷命令脚本
echo "🛠️ 创建便捷命令脚本..."

# smart-dns-status 命令
cat > debian-package/usr/bin/smart-dns-status << 'EOF'
#!/bin/bash
echo "🔍 Smart DNS Server v2.0 Enhanced Status"
echo "========================================"
echo
echo "📊 Service Status:"
systemctl status smart-dns-server.service --no-pager -l
echo
echo "🌐 Network Status:"
echo "Port 53 binding: $(ss -tulpn | grep :53 || echo 'Not bound')"
echo
echo "📈 Recent Logs:"
journalctl -u smart-dns-server.service --no-pager -n 10
EOF
chmod +x debian-package/usr/bin/smart-dns-status

# smart-dns-test 命令
cat > debian-package/usr/bin/smart-dns-test << 'EOF'
#!/bin/bash
echo "🧪 Smart DNS Server v2.0 Enhanced Test"
echo "======================================"
echo

# 检测DNS服务器端口
DNS_PORT=$(ss -tulpn | grep :53 | head -1 | awk '{print $5}' | cut -d: -f2)
if [ -n "$DNS_PORT" ]; then
    echo "✅ 检测到DNS服务器运行在端口: $DNS_PORT"
else
    echo "❌ 未检测到DNS服务器"
    exit 1
fi

echo
echo "🔍 DNS解析测试:"

# 测试中国域名
echo -n "baidu.com -> "
BAIDU_IP=$(dig @127.0.0.1 baidu.com +short | head -1)
if [ -n "$BAIDU_IP" ]; then
    echo "$BAIDU_IP (中国域名)"
else
    echo "解析失败"
fi

# 测试国外域名
echo -n "google.com -> "
GOOGLE_IP=$(dig @127.0.0.1 google.com +short | head -1)
if [ -n "$GOOGLE_IP" ]; then
    echo "$GOOGLE_IP (国外域名)"
else
    echo "解析失败"
fi

echo
echo "🔒 DoH/DoT支持测试:"
if journalctl -u smart-dns-server.service --no-pager -n 50 | grep -q "DoH\|DoT"; then
    echo "✅ 检测到DoH/DoT查询日志"
else
    echo "ℹ️  未检测到DoH/DoT查询（可能使用普通DNS）"
fi

echo
echo "🛠️ 系统问题检测:"
if journalctl -u smart-dns-server.service --no-pager -n 50 | grep -q "系统环境检测"; then
    echo "✅ 系统问题自动检测功能正常"
else
    echo "ℹ️  系统问题检测功能未触发"
fi

echo
echo "✅ 测试完成"
EOF
chmod +x debian-package/usr/bin/smart-dns-test

# 创建DEBIAN控制文件
echo "📋 创建DEBIAN控制文件..."
cat > debian-package/DEBIAN/control << EOF
Package: smart-dns-server
Version: $VERSION
Section: net
Priority: optional
Architecture: $ARCH
Depends: systemd, dnsutils, curl
Maintainer: Smart DNS Team <admin@smartdns.com>
Description: Smart DNS Server v2.0 Enhanced with DoH/DoT Support
 Smart DNS Server v2.0 Enhanced是一个智能DNS服务器，支持：
 .
 核心功能：
 - 基于v2rayN算法的智能域名分流
 - 中国域名直连，国外域名代理
 - DNS over HTTPS (DoH) 支持
 - DNS over TLS (DoT) 支持框架
 - 系统问题自动检测和修复
 .
 增强特性：
 - 自动端口冲突检测和修复
 - DNS污染检测和处理
 - systemd-resolved冲突自动处理
 - 企业级系统集成
 - 开箱即用的用户体验
 .
 技术特点：
 - 高性能异步架构
 - 智能缓存机制
 - 详细的监控和日志
 - 安全的权限控制
Homepage: https://github.com/proregmao/v2ray_dns
EOF

# 创建安装前脚本
cat > debian-package/DEBIAN/preinst << 'EOF'
#!/bin/bash
set -e

# 创建用户和组
if ! getent group smart-dns >/dev/null; then
    groupadd --system smart-dns
fi

if ! getent passwd smart-dns >/dev/null; then
    useradd --system --gid smart-dns --home-dir /var/lib/smart-dns \
            --shell /usr/sbin/nologin --comment "Smart DNS Server" smart-dns
fi

# 创建必要目录
mkdir -p /var/lib/smart-dns
mkdir -p /var/log/smart-dns-server
chown smart-dns:smart-dns /var/lib/smart-dns
chown smart-dns:smart-dns /var/log/smart-dns-server

exit 0
EOF
chmod +x debian-package/DEBIAN/preinst

# 创建安装后脚本
cat > debian-package/DEBIAN/postinst << 'EOF'
#!/bin/bash
set -e

case "$1" in
    configure)
        # 设置权限
        chown smart-dns:smart-dns /var/log/smart-dns-server
        chmod 755 /var/log/smart-dns-server
        
        # 重新加载systemd
        systemctl daemon-reload
        
        # 启用并启动服务
        systemctl enable smart-dns-server.service
        systemctl start smart-dns-server.service
        
        echo "✅ Smart DNS Server v2.0 Enhanced 安装完成"
        echo "🚀 服务已启动并设置为开机自启动"
        echo "📊 使用 'smart-dns-status' 查看状态"
        echo "🧪 使用 'smart-dns-test' 测试功能"
        ;;
esac

exit 0
EOF
chmod +x debian-package/DEBIAN/postinst

# 创建卸载前脚本
cat > debian-package/DEBIAN/prerm << 'EOF'
#!/bin/bash
set -e

case "$1" in
    remove|upgrade|deconfigure)
        # 停止服务
        systemctl stop smart-dns-server.service || true
        systemctl disable smart-dns-server.service || true
        ;;
esac

exit 0
EOF
chmod +x debian-package/DEBIAN/prerm

# 创建卸载后脚本
cat > debian-package/DEBIAN/postrm << 'EOF'
#!/bin/bash
set -e

case "$1" in
    purge)
        # 删除用户和组
        userdel smart-dns 2>/dev/null || true
        groupdel smart-dns 2>/dev/null || true
        
        # 删除日志文件
        rm -rf /var/log/smart-dns-server
        rm -rf /var/lib/smart-dns
        
        # 重新加载systemd
        systemctl daemon-reload || true
        ;;
esac

exit 0
EOF
chmod +x debian-package/DEBIAN/postrm

# 构建DEB包
echo "📦 构建DEB包..."
fakeroot dpkg-deb --build debian-package

# 移动到package目录
mkdir -p package
mv debian-package.deb "package/$DEB_FILE"

# 生成校验和
echo "🔐 生成校验和..."
cd package
sha256sum "$DEB_FILE" > "${DEB_FILE}.sha256"
cd ..

# 清理临时文件
rm -rf debian-package

# 显示结果
echo
echo "🎉 Smart DNS Server v2.0 Enhanced DEB包构建完成！"
echo "📦 包文件: package/$DEB_FILE"
echo "🔐 校验和: package/${DEB_FILE}.sha256"
echo
echo "📊 包信息:"
dpkg-deb --info "package/$DEB_FILE"
echo
echo "📁 包内容:"
dpkg-deb --contents "package/$DEB_FILE" | head -20
echo
echo "✅ 构建完成！可以使用以下命令安装："
echo "sudo dpkg -i package/$DEB_FILE"
