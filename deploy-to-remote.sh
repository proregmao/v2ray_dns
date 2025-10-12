#!/bin/bash

# 部署智能DNS服务器到远程服务器
# 目标服务器: 192.168.110.3

set -e

# 配置变量
REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"  # 根据实际情况修改
PROJECT_NAME="smart-dns-server"
LOCAL_DEB_FILE="package/smart-dns-server_2.0.1_amd64.deb"
LOCAL_CONFIG_FILE="config/smart-dns.yaml"

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

echo_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

echo_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

echo_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

echo_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# 检查本地文件
check_local_files() {
    echo_info "检查本地文件..."
    
    if [ ! -f "$LOCAL_DEB_FILE" ]; then
        echo_error "找不到deb文件: $LOCAL_DEB_FILE"
        exit 1
    fi
    
    if [ ! -f "$LOCAL_CONFIG_FILE" ]; then
        echo_error "找不到配置文件: $LOCAL_CONFIG_FILE"
        exit 1
    fi
    
    echo_success "本地文件检查完成"
}

# 检查远程服务器连接
check_remote_connection() {
    echo_info "检查远程服务器连接..."
    
    if ! ssh -o ConnectTimeout=10 "$REMOTE_USER@$REMOTE_HOST" "echo 'Connection test successful'" >/dev/null 2>&1; then
        echo_error "无法连接到远程服务器 $REMOTE_HOST"
        echo_info "请确保："
        echo_info "1. 服务器IP地址正确"
        echo_info "2. SSH服务正在运行"
        echo_info "3. 已配置SSH密钥或密码认证"
        exit 1
    fi
    
    echo_success "远程服务器连接正常"
}

# 上传文件到远程服务器
upload_files() {
    echo_info "上传文件到远程服务器..."
    
    # 创建临时目录
    ssh "$REMOTE_USER@$REMOTE_HOST" "mkdir -p /tmp/smart-dns-deploy"
    
    # 上传deb文件
    echo_info "上传deb安装包..."
    scp "$LOCAL_DEB_FILE" "$REMOTE_USER@$REMOTE_HOST:/tmp/smart-dns-deploy/"
    
    # 上传配置文件
    echo_info "上传配置文件..."
    scp "$LOCAL_CONFIG_FILE" "$REMOTE_USER@$REMOTE_HOST:/tmp/smart-dns-deploy/"
    
    echo_success "文件上传完成"
}

# 在远程服务器上安装
install_on_remote() {
    echo_info "在远程服务器上安装..."
    
    ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
        set -e
        
        echo "🔍 检查系统信息..."
        lsb_release -a 2>/dev/null || cat /etc/os-release
        
        echo "📦 安装deb包..."
        cd /tmp/smart-dns-deploy
        
        # 停止可能运行的旧版本
        systemctl stop smart-dns-server 2>/dev/null || true
        
        # 安装deb包
        dpkg -i smart-dns-server_2.0.1_amd64.deb || {
            echo "修复依赖问题..."
            apt-get update
            apt-get install -f -y
            dpkg -i smart-dns-server_2.0.1_amd64.deb
        }
        
        echo "📋 复制配置文件..."
        cp smart-dns.yaml /etc/smart-dns-server/
        
        echo "🔧 设置权限..."
        chown root:root /etc/smart-dns-server/smart-dns.yaml
        chmod 644 /etc/smart-dns-server/smart-dns.yaml
        
        echo "🚀 启动服务..."
        systemctl daemon-reload
        systemctl enable smart-dns-server
        systemctl start smart-dns-server
        
        echo "✅ 安装完成"
EOF
    
    echo_success "远程安装完成"
}

# 检查服务状态
check_service_status() {
    echo_info "检查服务状态..."
    
    ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
        echo "📊 服务状态："
        systemctl status smart-dns-server --no-pager -l
        
        echo ""
        echo "🔍 监听端口："
        netstat -tulpn | grep smart-dns || ss -tulpn | grep smart-dns || echo "未找到监听端口"
        
        echo ""
        echo "📋 最近日志："
        journalctl -u smart-dns-server --no-pager -n 10
EOF
}

# 测试DNS服务
test_dns_service() {
    echo_info "测试DNS服务..."
    
    # 获取远程服务器上的监听端口
    REMOTE_PORT=$(ssh "$REMOTE_USER@$REMOTE_HOST" "netstat -tulpn | grep smart-dns | head -1 | awk '{print \$4}' | cut -d: -f2" 2>/dev/null || echo "2053")
    
    if [ -z "$REMOTE_PORT" ]; then
        REMOTE_PORT="2053"
    fi
    
    echo_info "测试DNS查询（端口: $REMOTE_PORT）..."
    
    # 测试中国域名
    echo_info "测试中国域名: baidu.com"
    dig @$REMOTE_HOST -p $REMOTE_PORT baidu.com +short +time=5 || echo_warning "baidu.com查询失败"
    
    # 测试外国域名
    echo_info "测试外国域名: google.com"
    dig @$REMOTE_HOST -p $REMOTE_PORT google.com +short +time=5 || echo_warning "google.com查询失败"
    
    echo_success "DNS服务测试完成"
}

# 显示部署信息
show_deployment_info() {
    echo_success "🎉 部署完成！"
    echo ""
    echo_info "📋 部署信息："
    echo_info "  服务器: $REMOTE_HOST"
    echo_info "  服务名: smart-dns-server"
    echo_info "  配置文件: /etc/smart-dns-server/smart-dns.yaml"
    echo_info "  日志查看: journalctl -u smart-dns-server -f"
    echo ""
    echo_info "🔧 管理命令："
    echo_info "  启动服务: systemctl start smart-dns-server"
    echo_info "  停止服务: systemctl stop smart-dns-server"
    echo_info "  重启服务: systemctl restart smart-dns-server"
    echo_info "  查看状态: systemctl status smart-dns-server"
    echo ""
    echo_info "🧪 测试命令："
    REMOTE_PORT=$(ssh "$REMOTE_USER@$REMOTE_HOST" "netstat -tulpn | grep smart-dns | head -1 | awk '{print \$4}' | cut -d: -f2" 2>/dev/null || echo "2053")
    echo_info "  dig @$REMOTE_HOST -p $REMOTE_PORT baidu.com +short"
    echo_info "  dig @$REMOTE_HOST -p $REMOTE_PORT google.com +short"
}

# 主函数
main() {
    echo_info "🚀 开始部署智能DNS服务器到 $REMOTE_HOST"
    echo ""
    
    check_local_files
    check_remote_connection
    upload_files
    install_on_remote
    check_service_status
    test_dns_service
    show_deployment_info
    
    echo ""
    echo_success "✅ 部署流程完成！"
}

# 执行主函数
main "$@"
