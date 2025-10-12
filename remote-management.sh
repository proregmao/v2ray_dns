#!/bin/bash

# 远程DNS服务器管理脚本
# 用于管理部署在192.168.110.3上的智能DNS服务器

REMOTE_HOST="192.168.110.3"
REMOTE_USER="root"
SERVICE_NAME="smart-dns-server"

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

# 显示帮助信息
show_help() {
    echo "智能DNS服务器远程管理工具"
    echo ""
    echo "用法: $0 [命令]"
    echo ""
    echo "可用命令:"
    echo "  status      - 查看服务状态"
    echo "  start       - 启动服务"
    echo "  stop        - 停止服务"
    echo "  restart     - 重启服务"
    echo "  logs        - 查看实时日志"
    echo "  test        - 测试DNS功能"
    echo "  config      - 查看配置文件"
    echo "  update-config - 更新配置文件"
    echo "  monitor     - 监控服务状态"
    echo "  backup      - 备份配置"
    echo "  restore     - 恢复配置"
    echo "  help        - 显示此帮助信息"
}

# 检查远程连接
check_connection() {
    if ! ssh -o ConnectTimeout=5 "$REMOTE_USER@$REMOTE_HOST" "echo 'ok'" >/dev/null 2>&1; then
        echo_error "无法连接到远程服务器 $REMOTE_HOST"
        exit 1
    fi
}

# 查看服务状态
show_status() {
    echo_info "查看服务状态..."
    ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
        echo "📊 服务状态："
        systemctl status smart-dns-server --no-pager -l
        
        echo ""
        echo "🔍 监听端口："
        netstat -tulpn | grep smart-dns || ss -tulpn | grep smart-dns || echo "未找到监听端口"
        
        echo ""
        echo "💾 内存使用："
        ps aux | grep smart-dns-server | grep -v grep || echo "进程未运行"
EOF
}

# 启动服务
start_service() {
    echo_info "启动服务..."
    ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl start $SERVICE_NAME"
    echo_success "服务启动命令已发送"
    sleep 2
    show_status
}

# 停止服务
stop_service() {
    echo_info "停止服务..."
    ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl stop $SERVICE_NAME"
    echo_success "服务停止命令已发送"
    sleep 2
    show_status
}

# 重启服务
restart_service() {
    echo_info "重启服务..."
    ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl restart $SERVICE_NAME"
    echo_success "服务重启命令已发送"
    sleep 3
    show_status
}

# 查看实时日志
show_logs() {
    echo_info "查看实时日志（按Ctrl+C退出）..."
    ssh "$REMOTE_USER@$REMOTE_HOST" "journalctl -u $SERVICE_NAME -f --no-pager"
}

# 测试DNS功能
test_dns() {
    echo_info "测试DNS功能..."
    
    # 获取监听端口
    REMOTE_PORT=$(ssh "$REMOTE_USER@$REMOTE_HOST" "netstat -tulpn | grep smart-dns | head -1 | awk '{print \$4}' | cut -d: -f2" 2>/dev/null || echo "2053")
    
    echo_info "使用端口: $REMOTE_PORT"
    
    echo ""
    echo_info "测试中国域名:"
    dig @$REMOTE_HOST -p $REMOTE_PORT baidu.com +short +time=5
    dig @$REMOTE_HOST -p $REMOTE_PORT qq.com +short +time=5
    
    echo ""
    echo_info "测试外国域名:"
    dig @$REMOTE_HOST -p $REMOTE_PORT google.com +short +time=5
    dig @$REMOTE_HOST -p $REMOTE_PORT github.com +short +time=5
    
    echo ""
    echo_success "DNS测试完成"
}

# 查看配置文件
show_config() {
    echo_info "查看配置文件..."
    ssh "$REMOTE_USER@$REMOTE_HOST" "cat /etc/smart-dns-server/smart-dns.yaml"
}

# 更新配置文件
update_config() {
    echo_info "更新配置文件..."
    
    if [ ! -f "remote-config.yaml" ]; then
        echo_error "找不到本地配置文件: remote-config.yaml"
        exit 1
    fi
    
    # 备份现有配置
    ssh "$REMOTE_USER@$REMOTE_HOST" "cp /etc/smart-dns-server/smart-dns.yaml /etc/smart-dns-server/smart-dns.yaml.backup.$(date +%Y%m%d_%H%M%S)"
    
    # 上传新配置
    scp remote-config.yaml "$REMOTE_USER@$REMOTE_HOST:/etc/smart-dns-server/smart-dns.yaml"
    
    # 重启服务
    ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl restart $SERVICE_NAME"
    
    echo_success "配置文件已更新并重启服务"
}

# 监控服务状态
monitor_service() {
    echo_info "监控服务状态（按Ctrl+C退出）..."
    
    while true; do
        clear
        echo "=== 智能DNS服务器监控 - $(date) ==="
        echo ""
        
        ssh "$REMOTE_USER@$REMOTE_HOST" << 'EOF'
            # 服务状态
            if systemctl is-active smart-dns-server >/dev/null 2>&1; then
                echo "🟢 服务状态: 运行中"
            else
                echo "🔴 服务状态: 已停止"
            fi
            
            # 监听端口
            echo "🔍 监听端口:"
            netstat -tulpn | grep smart-dns | head -3
            
            # 内存使用
            echo "💾 内存使用:"
            ps aux | grep smart-dns-server | grep -v grep | awk '{print "  PID: "$2", CPU: "$3"%, MEM: "$4"%, CMD: "$11}'
            
            # 最近错误
            echo "⚠️  最近错误:"
            journalctl -u smart-dns-server --no-pager -n 3 --since "5 minutes ago" | grep -i error || echo "  无错误"
EOF
        
        sleep 10
    done
}

# 备份配置
backup_config() {
    echo_info "备份配置文件..."
    
    BACKUP_FILE="smart-dns-config-backup-$(date +%Y%m%d_%H%M%S).yaml"
    scp "$REMOTE_USER@$REMOTE_HOST:/etc/smart-dns-server/smart-dns.yaml" "$BACKUP_FILE"
    
    echo_success "配置已备份到: $BACKUP_FILE"
}

# 恢复配置
restore_config() {
    echo_info "可用的备份文件:"
    ls -la smart-dns-config-backup-*.yaml 2>/dev/null || {
        echo_warning "未找到备份文件"
        return 1
    }
    
    echo ""
    read -p "请输入要恢复的备份文件名: " backup_file
    
    if [ ! -f "$backup_file" ]; then
        echo_error "文件不存在: $backup_file"
        return 1
    fi
    
    echo_info "恢复配置文件..."
    scp "$backup_file" "$REMOTE_USER@$REMOTE_HOST:/etc/smart-dns-server/smart-dns.yaml"
    ssh "$REMOTE_USER@$REMOTE_HOST" "systemctl restart $SERVICE_NAME"
    
    echo_success "配置已恢复并重启服务"
}

# 主函数
main() {
    case "${1:-help}" in
        "status")
            check_connection
            show_status
            ;;
        "start")
            check_connection
            start_service
            ;;
        "stop")
            check_connection
            stop_service
            ;;
        "restart")
            check_connection
            restart_service
            ;;
        "logs")
            check_connection
            show_logs
            ;;
        "test")
            test_dns
            ;;
        "config")
            check_connection
            show_config
            ;;
        "update-config")
            check_connection
            update_config
            ;;
        "monitor")
            check_connection
            monitor_service
            ;;
        "backup")
            check_connection
            backup_config
            ;;
        "restore")
            check_connection
            restore_config
            ;;
        "help"|*)
            show_help
            ;;
    esac
}

main "$@"
