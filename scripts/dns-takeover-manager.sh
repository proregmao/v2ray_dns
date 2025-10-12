#!/bin/bash

# Smart DNS Server - DNS接管管理脚本
# 自动管理systemd-resolved和resolv.conf

set -e

# 配置变量
SMART_DNS_IP="192.168.110.3"
BACKUP_RESOLV_CONF="/etc/resolv.conf.smart-dns-backup"
SYSTEMD_RESOLVED_BACKUP="/etc/systemd/resolved.conf.smart-dns-backup"
LOG_FILE="/var/log/smart-dns-server/dns-takeover.log"

# 日志函数
log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $1" | tee -a "$LOG_FILE"
}

# 检查是否为root用户
check_root() {
    if [[ $EUID -ne 0 ]]; then
        echo "错误: 此脚本需要root权限运行"
        exit 1
    fi
}

# 获取本机IP地址
get_local_ip() {
    # 尝试多种方法获取本机IP
    local ip=""
    
    # 方法1: 通过默认路由
    ip=$(ip route get 8.8.8.8 2>/dev/null | grep -oP 'src \K\S+' | head -1)
    
    # 方法2: 通过网络接口
    if [[ -z "$ip" ]]; then
        ip=$(hostname -I | awk '{print $1}')
    fi
    
    # 方法3: 通过ifconfig
    if [[ -z "$ip" ]]; then
        ip=$(ifconfig | grep -Eo 'inet (addr:)?([0-9]*\.){3}[0-9]*' | grep -Eo '([0-9]*\.){3}[0-9]*' | grep -v '127.0.0.1' | head -1)
    fi
    
    echo "$ip"
}

# 启用DNS接管
enable_dns_takeover() {
    log "🚀 启用Smart DNS接管模式..."
    
    # 获取本机IP
    local local_ip=$(get_local_ip)
    if [[ -z "$local_ip" ]]; then
        log "❌ 无法获取本机IP地址"
        exit 1
    fi
    
    log "📍 检测到本机IP: $local_ip"
    
    # 1. 备份当前resolv.conf
    if [[ -f "/etc/resolv.conf" ]] && [[ ! -L "/etc/resolv.conf" ]]; then
        log "💾 备份当前resolv.conf..."
        cp /etc/resolv.conf "$BACKUP_RESOLV_CONF"
    elif [[ -L "/etc/resolv.conf" ]]; then
        log "💾 备份符号链接resolv.conf..."
        readlink /etc/resolv.conf > "$BACKUP_RESOLV_CONF.link"
    fi
    
    # 2. 停用systemd-resolved
    if systemctl is-active --quiet systemd-resolved; then
        log "⏹️  停用systemd-resolved..."
        systemctl stop systemd-resolved
        systemctl disable systemd-resolved
        
        # 备份systemd-resolved配置
        if [[ -f "/etc/systemd/resolved.conf" ]]; then
            cp /etc/systemd/resolved.conf "$SYSTEMD_RESOLVED_BACKUP"
        fi
    fi
    
    # 3. 删除旧的resolv.conf（如果是符号链接）
    if [[ -L "/etc/resolv.conf" ]]; then
        log "🗑️  删除旧的resolv.conf符号链接..."
        rm -f /etc/resolv.conf
    fi
    
    # 4. 创建新的resolv.conf
    log "📝 创建新的resolv.conf..."
    cat > /etc/resolv.conf << EOF
# Smart DNS Server v2.0 Enhanced - Auto Generated
# Generated on $(date)
# Local Smart DNS Server
nameserver 127.0.0.1
nameserver $local_ip
# Fallback DNS servers
nameserver 202.103.24.68
nameserver 114.114.114.114
nameserver 8.8.8.8
search localdomain
EOF
    
    # 5. 设置文件权限和保护
    chmod 644 /etc/resolv.conf
    chattr +i /etc/resolv.conf
    
    log "✅ DNS接管启用完成"
    log "🔍 当前DNS配置:"
    cat /etc/resolv.conf | while read line; do
        log "   $line"
    done
}

# 禁用DNS接管
disable_dns_takeover() {
    log "🔄 禁用Smart DNS接管模式..."
    
    # 1. 移除resolv.conf保护
    if [[ -f "/etc/resolv.conf" ]]; then
        chattr -i /etc/resolv.conf 2>/dev/null || true
        rm -f /etc/resolv.conf
    fi
    
    # 2. 恢复原始resolv.conf
    if [[ -f "$BACKUP_RESOLV_CONF" ]]; then
        log "📁 恢复原始resolv.conf..."
        cp "$BACKUP_RESOLV_CONF" /etc/resolv.conf
        rm -f "$BACKUP_RESOLV_CONF"
    elif [[ -f "$BACKUP_RESOLV_CONF.link" ]]; then
        log "🔗 恢复resolv.conf符号链接..."
        local link_target=$(cat "$BACKUP_RESOLV_CONF.link")
        ln -sf "$link_target" /etc/resolv.conf
        rm -f "$BACKUP_RESOLV_CONF.link"
    fi
    
    # 3. 恢复systemd-resolved配置
    if [[ -f "$SYSTEMD_RESOLVED_BACKUP" ]]; then
        log "⚙️  恢复systemd-resolved配置..."
        cp "$SYSTEMD_RESOLVED_BACKUP" /etc/systemd/resolved.conf
        rm -f "$SYSTEMD_RESOLVED_BACKUP"
    fi
    
    # 4. 重新启用systemd-resolved
    log "🔄 重新启用systemd-resolved..."
    systemctl enable systemd-resolved
    systemctl start systemd-resolved
    
    # 等待服务启动
    sleep 2
    
    log "✅ DNS接管禁用完成"
    log "🔍 当前DNS配置:"
    if [[ -f "/etc/resolv.conf" ]]; then
        cat /etc/resolv.conf | while read line; do
            log "   $line"
        done
    fi
}

# 检查DNS接管状态
check_status() {
    echo "🔍 Smart DNS接管状态检查:"
    echo ""
    
    # 检查systemd-resolved状态
    if systemctl is-active --quiet systemd-resolved; then
        echo "📡 systemd-resolved: ✅ 运行中"
    else
        echo "📡 systemd-resolved: ❌ 已停止"
    fi
    
    # 检查resolv.conf
    if [[ -f "/etc/resolv.conf" ]]; then
        if [[ -L "/etc/resolv.conf" ]]; then
            echo "📄 resolv.conf: 🔗 符号链接 -> $(readlink /etc/resolv.conf)"
        else
            echo "📄 resolv.conf: 📝 常规文件"
        fi
        
        echo "📋 当前DNS服务器:"
        grep "^nameserver" /etc/resolv.conf | while read line; do
            echo "   $line"
        done
    else
        echo "📄 resolv.conf: ❌ 不存在"
    fi
    
    # 检查Smart DNS服务
    if systemctl is-active --quiet smart-dns-server.service; then
        echo "🚀 Smart DNS Server: ✅ 运行中"
    else
        echo "🚀 Smart DNS Server: ❌ 已停止"
    fi
    
    # 检查备份文件
    echo ""
    echo "💾 备份文件状态:"
    if [[ -f "$BACKUP_RESOLV_CONF" ]]; then
        echo "   resolv.conf备份: ✅ 存在"
    else
        echo "   resolv.conf备份: ❌ 不存在"
    fi
    
    if [[ -f "$SYSTEMD_RESOLVED_BACKUP" ]]; then
        echo "   systemd-resolved备份: ✅ 存在"
    else
        echo "   systemd-resolved备份: ❌ 不存在"
    fi
}

# 测试DNS解析
test_dns() {
    echo "🧪 DNS解析测试:"
    echo ""
    
    local test_domains=("baidu.com" "google.com" "github.com")
    
    for domain in "${test_domains[@]}"; do
        echo -n "🔍 测试 $domain: "
        if timeout 5 nslookup "$domain" >/dev/null 2>&1; then
            echo "✅ 成功"
        else
            echo "❌ 失败"
        fi
    done
}

# 主函数
main() {
    check_root
    
    # 创建日志目录
    mkdir -p "$(dirname "$LOG_FILE")"
    
    case "${1:-}" in
        "enable")
            enable_dns_takeover
            ;;
        "disable")
            disable_dns_takeover
            ;;
        "status")
            check_status
            ;;
        "test")
            test_dns
            ;;
        *)
            echo "Smart DNS Server - DNS接管管理脚本"
            echo ""
            echo "用法: $0 {enable|disable|status|test}"
            echo ""
            echo "命令:"
            echo "  enable   - 启用DNS接管模式"
            echo "  disable  - 禁用DNS接管模式"
            echo "  status   - 检查当前状态"
            echo "  test     - 测试DNS解析"
            echo ""
            exit 1
            ;;
    esac
}

main "$@"
