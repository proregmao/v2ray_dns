#!/bin/bash

# DNS测试套件
# 用于详细测试DNS服务器的各种功能

set -e

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

# 获取DNS服务器端口
get_dns_port() {
    if [ -f dns_server.port ]; then
        cat dns_server.port
    else
        echo "8053"  # 默认端口
    fi
}

# 日志函数
log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[✓]${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}[⚠]${NC} $1"
}

log_error() {
    echo -e "${RED}[✗]${NC} $1"
}

log_test() {
    echo -e "${CYAN}[TEST]${NC} $1"
}

# 执行DNS查询并显示详细信息
dns_query_detailed() {
    local domain=$1
    local record_type=${2:-A}
    local port=$(get_dns_port)
    
    log_test "查询 $domain ($record_type 记录)"
    
    # 执行查询并获取详细信息
    local result=$(dig @127.0.0.1 -p $port $domain $record_type +short +time=10 2>/dev/null)
    local full_result=$(dig @127.0.0.1 -p $port $domain $record_type +time=10 2>/dev/null)
    
    if [ -n "$result" ]; then
        log_success "查询成功: $domain -> $result"
        
        # 显示查询时间
        local query_time=$(echo "$full_result" | grep "Query time:" | awk '{print $4}')
        if [ -n "$query_time" ]; then
            echo "  查询时间: ${query_time}ms"
        fi
        
        # 显示服务器信息
        local server_info=$(echo "$full_result" | grep "SERVER:" | awk '{print $2}')
        if [ -n "$server_info" ]; then
            echo "  DNS服务器: $server_info"
        fi
        
        return 0
    else
        log_error "查询失败: $domain"
        
        # 显示错误信息
        local error_info=$(dig @127.0.0.1 -p $port $domain $record_type +time=10 2>&1 | grep -E "(connection timed out|no servers could be reached|SERVFAIL)")
        if [ -n "$error_info" ]; then
            echo "  错误信息: $error_info"
        fi
        
        return 1
    fi
}

# 测试基本DNS功能
test_basic_dns() {
    log_info "=== 基本DNS功能测试 ==="
    
    local success=0
    local total=0
    
    # 测试A记录查询
    local domains=("baidu.com" "qq.com" "163.com" "sina.com.cn")
    
    for domain in "${domains[@]}"; do
        ((total++))
        if dns_query_detailed "$domain" "A"; then
            ((success++))
        fi
        echo ""
        sleep 1
    done
    
    log_info "基本DNS测试结果: $success/$total"
    return $((total - success))
}

# 测试国外域名
test_foreign_domains() {
    log_info "=== 国外域名测试 ==="
    
    local success=0
    local total=0
    
    local domains=("google.com" "github.com" "stackoverflow.com" "reddit.com")
    
    for domain in "${domains[@]}"; do
        ((total++))
        if dns_query_detailed "$domain" "A"; then
            ((success++))
        fi
        echo ""
        sleep 1
    done
    
    log_info "国外域名测试结果: $success/$total"
    return $((total - success))
}

# 测试不同记录类型
test_record_types() {
    log_info "=== 不同记录类型测试 ==="
    
    local success=0
    local total=0
    
    # 测试不同类型的DNS记录
    local test_cases=(
        "baidu.com:A"
        "baidu.com:AAAA"
        "baidu.com:MX"
        "google.com:A"
        "google.com:AAAA"
    )
    
    for test_case in "${test_cases[@]}"; do
        local domain=$(echo $test_case | cut -d: -f1)
        local record_type=$(echo $test_case | cut -d: -f2)
        
        ((total++))
        if dns_query_detailed "$domain" "$record_type"; then
            ((success++))
        fi
        echo ""
        sleep 1
    done
    
    log_info "记录类型测试结果: $success/$total"
    return $((total - success))
}

# 测试DNS缓存
test_dns_cache() {
    log_info "=== DNS缓存测试 ==="
    
    local domain="baidu.com"
    local port=$(get_dns_port)
    
    log_test "第一次查询 $domain (应该较慢)"
    local start_time=$(date +%s%N)
    local result1=$(dig @127.0.0.1 -p $port $domain A +short +time=10 2>/dev/null)
    local end_time=$(date +%s%N)
    local first_query_time=$(((end_time - start_time) / 1000000))
    
    if [ -n "$result1" ]; then
        log_success "第一次查询成功: $result1 (耗时: ${first_query_time}ms)"
    else
        log_error "第一次查询失败"
        return 1
    fi
    
    sleep 1
    
    log_test "第二次查询 $domain (应该从缓存返回，更快)"
    start_time=$(date +%s%N)
    local result2=$(dig @127.0.0.1 -p $port $domain A +short +time=10 2>/dev/null)
    end_time=$(date +%s%N)
    local second_query_time=$(((end_time - start_time) / 1000000))
    
    if [ -n "$result2" ]; then
        log_success "第二次查询成功: $result2 (耗时: ${second_query_time}ms)"
        
        if [ "$result1" = "$result2" ]; then
            log_success "缓存一致性验证通过"
        else
            log_warning "缓存结果不一致"
        fi
        
        # 比较查询时间
        if [ $second_query_time -lt $first_query_time ]; then
            log_success "缓存加速效果明显 (${first_query_time}ms -> ${second_query_time}ms)"
        else
            log_warning "缓存加速效果不明显"
        fi
        
        return 0
    else
        log_error "第二次查询失败"
        return 1
    fi
}

# 测试并发查询
test_concurrent_queries() {
    log_info "=== 并发查询测试 ==="
    
    local port=$(get_dns_port)
    local domain="baidu.com"
    local concurrent_count=5
    
    log_test "启动 $concurrent_count 个并发查询"
    
    # 创建临时目录存储结果
    local temp_dir=$(mktemp -d)
    
    # 启动并发查询
    for i in $(seq 1 $concurrent_count); do
        (
            local result=$(dig @127.0.0.1 -p $port $domain A +short +time=10 2>/dev/null)
            echo "$i:$result" > "$temp_dir/result_$i"
        ) &
    done
    
    # 等待所有查询完成
    wait
    
    # 检查结果
    local success=0
    for i in $(seq 1 $concurrent_count); do
        if [ -f "$temp_dir/result_$i" ]; then
            local result=$(cat "$temp_dir/result_$i" | cut -d: -f2)
            if [ -n "$result" ]; then
                log_success "并发查询 $i: $result"
                ((success++))
            else
                log_error "并发查询 $i: 失败"
            fi
        else
            log_error "并发查询 $i: 结果文件不存在"
        fi
    done
    
    # 清理临时目录
    rm -rf "$temp_dir"
    
    log_info "并发查询结果: $success/$concurrent_count"
    return $((concurrent_count - success))
}

# 测试DNS服务器性能
test_performance() {
    log_info "=== 性能测试 ==="
    
    local port=$(get_dns_port)
    local domain="baidu.com"
    local query_count=10
    
    log_test "执行 $query_count 次查询测试性能"
    
    local total_time=0
    local success_count=0
    
    for i in $(seq 1 $query_count); do
        local start_time=$(date +%s%N)
        local result=$(dig @127.0.0.1 -p $port $domain A +short +time=10 2>/dev/null)
        local end_time=$(date +%s%N)
        local query_time=$(((end_time - start_time) / 1000000))
        
        if [ -n "$result" ]; then
            ((success_count++))
            total_time=$((total_time + query_time))
            echo "  查询 $i: ${query_time}ms"
        else
            echo "  查询 $i: 失败"
        fi
        
        sleep 0.1
    done
    
    if [ $success_count -gt 0 ]; then
        local avg_time=$((total_time / success_count))
        log_success "性能测试完成:"
        echo "  成功查询: $success_count/$query_count"
        echo "  平均响应时间: ${avg_time}ms"
        echo "  总耗时: ${total_time}ms"
        
        # 性能评估
        if [ $avg_time -lt 50 ]; then
            log_success "性能优秀 (< 50ms)"
        elif [ $avg_time -lt 100 ]; then
            log_success "性能良好 (< 100ms)"
        elif [ $avg_time -lt 200 ]; then
            log_warning "性能一般 (< 200ms)"
        else
            log_warning "性能较慢 (>= 200ms)"
        fi
        
        return 0
    else
        log_error "所有查询都失败了"
        return 1
    fi
}

# 运行完整测试套件
run_full_test_suite() {
    log_info "开始运行完整DNS测试套件"
    log_info "================================"
    
    local total_failures=0
    
    # 检查DNS服务器是否运行
    local port=$(get_dns_port)
    if ! netstat -tuln | grep -q ":$port "; then
        log_error "DNS服务器未在端口 $port 上运行"
        log_info "请先运行: ./test_dns_server.sh start"
        exit 1
    fi
    
    log_info "检测到DNS服务器运行在端口: $port"
    echo ""
    
    # 运行各项测试
    test_basic_dns || ((total_failures++))
    echo ""
    
    test_foreign_domains || ((total_failures++))
    echo ""
    
    test_record_types || ((total_failures++))
    echo ""
    
    test_dns_cache || ((total_failures++))
    echo ""
    
    test_concurrent_queries || ((total_failures++))
    echo ""
    
    test_performance || ((total_failures++))
    echo ""
    
    # 总结
    log_info "================================"
    if [ $total_failures -eq 0 ]; then
        log_success "所有测试通过！DNS服务器工作正常"
    else
        log_warning "有 $total_failures 项测试失败"
    fi
    
    return $total_failures
}

# 主函数
main() {
    case "${1:-full}" in
        "basic")
            test_basic_dns
            ;;
        "foreign")
            test_foreign_domains
            ;;
        "types")
            test_record_types
            ;;
        "cache")
            test_dns_cache
            ;;
        "concurrent")
            test_concurrent_queries
            ;;
        "performance")
            test_performance
            ;;
        "full")
            run_full_test_suite
            ;;
        *)
            echo "用法: $0 {basic|foreign|types|cache|concurrent|performance|full}"
            echo ""
            echo "测试类型:"
            echo "  basic       - 基本DNS功能测试"
            echo "  foreign     - 国外域名测试"
            echo "  types       - 不同记录类型测试"
            echo "  cache       - DNS缓存测试"
            echo "  concurrent  - 并发查询测试"
            echo "  performance - 性能测试"
            echo "  full        - 运行所有测试"
            exit 1
            ;;
    esac
}

# 运行主函数
main "$@"
