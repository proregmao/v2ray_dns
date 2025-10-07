#!/bin/bash

# 智能DNS服务器测试脚本
# 用于启动DNS服务器并进行真实的DNS查询测试

set -e

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# 日志函数
log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# 检查是否为root用户
check_root() {
    if [[ $EUID -eq 0 ]]; then
        log_info "检测到root权限，可以使用53端口"
        return 0
    else
        log_warning "非root用户，将使用备用端口"
        return 1
    fi
}

# 检查端口是否被占用
check_port() {
    local port=$1
    if netstat -tuln | grep -q ":$port "; then
        return 1  # 端口被占用
    else
        return 0  # 端口可用
    fi
}

# 查找可用端口
find_available_port() {
    local ports=(53 5353 8053 9053 1053 2053 10053)
    
    for port in "${ports[@]}"; do
        if check_port $port; then
            echo $port
            return 0
        fi
    done
    
    log_error "没有找到可用端口"
    exit 1
}

# 启动DNS服务器
start_dns_server() {
    log_info "正在启动智能DNS服务器..."
    
    # 设置环境变量
    export RUST_LOG="smart_dns_server=info"
    export SMART_DNS_LISTEN="0.0.0.0"
    export SMART_DNS_IPTABLES="false"  # 测试时禁用iptables
    
    # 查找可用端口
    local port=$(find_available_port)
    export SMART_DNS_PORTS="$port"
    
    log_info "使用端口: $port"
    
    # 启动服务器（后台运行）
    ./target/release/smart-dns-server &
    local server_pid=$!
    
    # 等待服务器启动
    log_info "等待DNS服务器启动..."
    sleep 3
    
    # 检查服务器是否正在运行
    if kill -0 $server_pid 2>/dev/null; then
        log_success "DNS服务器启动成功 (PID: $server_pid, Port: $port)"
        echo $server_pid > dns_server.pid
        echo $port > dns_server.port
        return 0
    else
        log_error "DNS服务器启动失败"
        return 1
    fi
}

# 停止DNS服务器
stop_dns_server() {
    if [ -f dns_server.pid ]; then
        local pid=$(cat dns_server.pid)
        log_info "正在停止DNS服务器 (PID: $pid)..."
        
        if kill -0 $pid 2>/dev/null; then
            kill $pid
            sleep 2
            
            # 强制杀死如果还在运行
            if kill -0 $pid 2>/dev/null; then
                kill -9 $pid
            fi
            
            log_success "DNS服务器已停止"
        else
            log_warning "DNS服务器进程不存在"
        fi
        
        rm -f dns_server.pid dns_server.port
    else
        log_warning "没有找到DNS服务器PID文件"
    fi
}

# 测试DNS查询
test_dns_query() {
    local domain=$1
    local expected_type=$2
    local port=$(cat dns_server.port 2>/dev/null || echo "8053")
    
    log_info "测试DNS查询: $domain (期望类型: $expected_type)"
    
    # 执行DNS查询
    local result=$(dig @127.0.0.1 -p $port $domain A +short +time=5 2>/dev/null)
    
    if [ -n "$result" ]; then
        log_success "查询成功: $domain -> $result"
        return 0
    else
        log_error "查询失败: $domain"
        return 1
    fi
}

# 运行DNS测试套件
run_dns_tests() {
    log_info "开始DNS功能测试..."
    
    local port=$(cat dns_server.port 2>/dev/null || echo "8053")
    log_info "使用DNS服务器端口: $port"
    
    # 测试用例
    local test_domains=(
        "baidu.com:direct"      # 应该使用直连DNS
        "google.com:remote"     # 应该使用远程DNS
        "github.com:remote"     # 应该使用远程DNS
        "qq.com:direct"         # 应该使用直连DNS
        "example.com:default"   # 默认处理
    )
    
    local success_count=0
    local total_count=${#test_domains[@]}
    
    for test_case in "${test_domains[@]}"; do
        local domain=$(echo $test_case | cut -d: -f1)
        local expected_type=$(echo $test_case | cut -d: -f2)
        
        if test_dns_query "$domain" "$expected_type"; then
            ((success_count++))
        fi
        
        # 间隔一下避免请求过快
        sleep 1
    done
    
    log_info "测试完成: $success_count/$total_count 成功"
    
    if [ $success_count -eq $total_count ]; then
        log_success "所有DNS测试通过！"
        return 0
    else
        log_warning "部分DNS测试失败"
        return 1
    fi
}

# 显示服务器状态
show_server_status() {
    if [ -f dns_server.pid ]; then
        local pid=$(cat dns_server.pid)
        local port=$(cat dns_server.port 2>/dev/null || echo "未知")
        
        if kill -0 $pid 2>/dev/null; then
            log_success "DNS服务器正在运行"
            log_info "PID: $pid"
            log_info "端口: $port"
            log_info "监听地址: 0.0.0.0:$port"
        else
            log_error "DNS服务器进程不存在"
        fi
    else
        log_warning "DNS服务器未启动"
    fi
}

# 清理函数
cleanup() {
    log_info "正在清理..."
    stop_dns_server
}

# 设置信号处理
trap cleanup EXIT INT TERM

# 主函数
main() {
    log_info "智能DNS服务器测试脚本"
    log_info "========================"
    
    case "${1:-start}" in
        "start")
            if start_dns_server; then
                show_server_status
                log_info "DNS服务器已启动，可以使用以下命令进行测试："
                local port=$(cat dns_server.port 2>/dev/null || echo "8053")
                echo "  dig @127.0.0.1 -p $port baidu.com"
                echo "  dig @127.0.0.1 -p $port google.com"
                echo "  dig @127.0.0.1 -p $port github.com"
                echo ""
                log_info "按 Ctrl+C 停止服务器"
                
                # 保持脚本运行
                while true; do
                    sleep 1
                done
            else
                log_error "DNS服务器启动失败"
                exit 1
            fi
            ;;
        "test")
            if [ ! -f dns_server.pid ]; then
                log_error "DNS服务器未启动，请先运行: $0 start"
                exit 1
            fi
            run_dns_tests
            ;;
        "stop")
            stop_dns_server
            ;;
        "status")
            show_server_status
            ;;
        "full-test")
            log_info "运行完整测试..."
            if start_dns_server; then
                sleep 5  # 等待服务器完全启动
                run_dns_tests
                stop_dns_server
            else
                log_error "无法启动DNS服务器进行测试"
                exit 1
            fi
            ;;
        *)
            echo "用法: $0 {start|test|stop|status|full-test}"
            echo ""
            echo "命令说明:"
            echo "  start     - 启动DNS服务器"
            echo "  test      - 运行DNS测试（需要先启动服务器）"
            echo "  stop      - 停止DNS服务器"
            echo "  status    - 显示服务器状态"
            echo "  full-test - 启动服务器，运行测试，然后停止"
            exit 1
            ;;
    esac
}

# 运行主函数
main "$@"
