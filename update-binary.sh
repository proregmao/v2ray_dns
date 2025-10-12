#!/bin/bash

# 更新远程服务器上的二进制文件

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"
LOCAL_BINARY="target/release/smart-dns-server"

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

echo_info() { echo -e "${BLUE}[INFO]${NC} $1"; }
echo_success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
echo_warning() { echo -e "${YELLOW}[WARNING]${NC} $1"; }
echo_error() { echo -e "${RED}[ERROR]${NC} $1"; }

echo_info "🔄 更新远程服务器上的二进制文件..."

# 检查本地二进制文件
if [ ! -f "$LOCAL_BINARY" ]; then
    echo_error "找不到本地二进制文件: $LOCAL_BINARY"
    exit 1
fi

echo_info "📦 本地二进制文件信息:"
ls -lh "$LOCAL_BINARY"

# 停止服务
echo_info "⏹️  停止远程服务..."
ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl stop smart-dns-server"

# 备份现有二进制文件
echo_info "💾 备份现有二进制文件..."
ssh "$REMOTE_USER@$REMOTE_HOST" "cp /usr/bin/smart-dns-server /usr/bin/smart-dns-server.backup.$(date +%Y%m%d_%H%M%S)"

# 上传新的二进制文件
echo_info "📤 上传新的二进制文件..."
scp "$LOCAL_BINARY" "$REMOTE_USER@$REMOTE_HOST:/usr/bin/smart-dns-server"

# 设置权限
echo_info "🔧 设置权限..."
ssh "$REMOTE_USER@$REMOTE_HOST" "chmod +x /usr/bin/smart-dns-server"

# 启动服务
echo_info "🚀 启动服务..."
ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl start smart-dns-server"

# 等待服务启动
sleep 3

# 检查服务状态
echo_info "📊 检查服务状态..."
ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl status smart-dns-server --no-pager -l"

echo_success "✅ 二进制文件更新完成！"
