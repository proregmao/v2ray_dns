#!/bin/bash

# DNS一致性测试和分析脚本
echo "🔍 DNS解析一致性分析工具"
echo "=========================="

# 测试函数
test_dns_server() {
    local server=$1
    local port=$2
    local name=$3
    local domain="baidu.com"
    
    echo ""
    echo "📋 测试 $name:"
    echo "服务器: $server:$port"
    echo "----------------------------------------"
    
    declare -A ip_count
    local total_queries=10
    
    for i in $(seq 1 $total_queries); do
        if [ "$port" = "53" ]; then
            result=$(dig @$server $domain +short +time=2 2>/dev/null | head -1)
        else
            result=$(dig @$server -p $port $domain +short +time=2 2>/dev/null | head -1)
        fi
        
        if [ -n "$result" ]; then
            ip_count[$result]=$((${ip_count[$result]} + 1))
            echo "第${i}次: $result"
        else
            echo "第${i}次: 查询失败"
        fi
        sleep 1
    done
    
    echo ""
    echo "📊 统计结果:"
    for ip in "${!ip_count[@]}"; do
        percentage=$((${ip_count[$ip]} * 100 / $total_queries))
        echo "  $ip: ${ip_count[$ip]}次 (${percentage}%)"
    done
    
    # 计算一致性分数
    local unique_ips=${#ip_count[@]}
    if [ $unique_ips -eq 1 ]; then
        echo "✅ 一致性: 100% (完全一致)"
    elif [ $unique_ips -eq 2 ]; then
        echo "⚠️  一致性: 中等 (2个不同IP)"
    else
        echo "❌ 一致性: 较差 (${unique_ips}个不同IP)"
    fi
}

# 分析DNS解析行为
analyze_dns_behavior() {
    echo ""
    echo "🧪 DNS解析行为分析"
    echo "=================="
    
    # 测试系统DNS
    test_dns_server "127.0.0.53" "53" "系统DNS (systemd-resolved)"
    
    # 测试Smart DNS
    test_dns_server "127.0.0.1" "8053" "Smart DNS Server"
    
    # 测试阿里DNS
    test_dns_server "223.5.5.5" "53" "阿里DNS"
    
    # 测试电信DNS
    test_dns_server "202.103.24.68" "53" "电信DNS"
    
    # 测试Cloudflare DNS
    test_dns_server "1.1.1.1" "53" "Cloudflare DNS"
}

# 检查baidu.com的所有A记录
check_all_records() {
    echo ""
    echo "🔍 baidu.com 完整DNS记录分析"
    echo "============================"
    
    echo "所有A记录:"
    dig baidu.com A +short | sort | uniq
    
    echo ""
    echo "权威DNS服务器:"
    dig baidu.com NS +short
    
    echo ""
    echo "TTL信息:"
    dig baidu.com A | grep -E "baidu.com.*IN.*A"
}

# 提供解决建议
provide_recommendations() {
    echo ""
    echo "💡 解决方案建议"
    echo "==============="
    echo ""
    echo "🎯 问题分析:"
    echo "您遇到的域名解析不一致是正常现象，原因如下："
    echo "1. 百度使用DNS负载均衡，有多个IP地址"
    echo "2. 不同DNS服务器可能返回不同的IP组合"
    echo "3. DNS轮询机制会轮流返回不同IP"
    echo ""
    echo "🛠️  解决方案:"
    echo ""
    echo "方案1: 接受负载均衡（推荐）"
    echo "- 这是正常的网络行为，有助于分散负载"
    echo "- 所有IP都是有效的，可以正常访问"
    echo ""
    echo "方案2: 使用固定DNS服务器"
    echo "- 配置应用使用单一DNS服务器"
    echo "- 可以减少但不能完全消除变化"
    echo ""
    echo "方案3: 应用层处理"
    echo "- 在应用中实现连接复用"
    echo "- 使用连接池管理多个IP"
    echo "- 实现故障转移机制"
    echo ""
    echo "方案4: 使用IP地址"
    echo "- 对于关键应用，直接使用IP地址"
    echo "- 需要定期检查IP有效性"
    echo ""
    echo "🎯 当前Smart DNS配置优化:"
    echo "- 已增加DNS缓存时间到30分钟"
    echo "- 已增加缓存大小到50000条"
    echo "- 这将减少重复查询导致的变化"
}

# 主函数
main() {
    analyze_dns_behavior
    check_all_records
    provide_recommendations
    
    echo ""
    echo "✅ 分析完成！"
    echo ""
    echo "📋 总结:"
    echo "域名解析不一致是大型网站负载均衡的正常现象"
    echo "建议根据具体应用需求选择合适的解决方案"
}

# 运行主函数
main
