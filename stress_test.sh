#!/bin/bash

echo "🧪 DNS服务器压力测试"
echo "===================="

# 测试域名列表
domains=(
    "baidu.com"
    "google.com"
    "github.com"
    "qq.com"
    "stackoverflow.com"
    "zhihu.com"
    "youtube.com"
    "taobao.com"
    "facebook.com"
    "weibo.com"
)

echo "📋 测试配置:"
echo "   测试域名: ${#domains[@]} 个"
echo "   每个域名查询: 5 次"
echo "   总查询数: $((${#domains[@]} * 5))"
echo ""

success_count=0
fail_count=0
total_queries=$((${#domains[@]} * 5))

echo "🚀 开始压力测试..."

for domain in "${domains[@]}"; do
    echo "测试域名: $domain"
    
    for i in {1..5}; do
        result=$(dig @127.0.0.1 -p 8053 "$domain" A +short +time=5 2>/dev/null)
        
        if [ -n "$result" ]; then
            echo "  ✅ 查询 $i: 成功 ($result)"
            ((success_count++))
        else
            echo "  ❌ 查询 $i: 失败"
            ((fail_count++))
        fi
        
        # 短暂延迟避免过快查询
        sleep 0.1
    done
    echo ""
done

echo "📊 测试结果统计:"
echo "   总查询数: $total_queries"
echo "   成功查询: $success_count"
echo "   失败查询: $fail_count"
echo "   成功率: $(( success_count * 100 / total_queries ))%"

if [ $fail_count -eq 0 ]; then
    echo "🎉 压力测试通过！DNS服务器运行稳定"
else
    echo "⚠️ 有 $fail_count 次查询失败，需要检查"
fi
