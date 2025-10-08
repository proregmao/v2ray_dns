#!/bin/bash

echo "🔬 DNS服务器长期稳定性测试"
echo "=========================="

# 测试配置
TEST_DURATION=300  # 5分钟测试
QUERY_INTERVAL=2   # 每2秒查询一次
LOG_FILE="stability_test.log"

# 测试域名
domains=(
    "baidu.com"
    "google.com" 
    "github.com"
    "qq.com"
    "youtube.com"
    "zhihu.com"
    "stackoverflow.com"
    "taobao.com"
    "facebook.com"
    "weibo.com"
)

echo "📋 测试配置:"
echo "   测试时长: ${TEST_DURATION}秒 ($(($TEST_DURATION / 60))分钟)"
echo "   查询间隔: ${QUERY_INTERVAL}秒"
echo "   测试域名: ${#domains[@]}个"
echo "   日志文件: $LOG_FILE"
echo ""

# 初始化计数器
total_queries=0
success_queries=0
failed_queries=0
start_time=$(date +%s)

echo "🚀 开始长期稳定性测试..."
echo "$(date): 开始测试" > $LOG_FILE

while true; do
    current_time=$(date +%s)
    elapsed=$((current_time - start_time))
    
    # 检查是否超过测试时长
    if [ $elapsed -ge $TEST_DURATION ]; then
        break
    fi
    
    # 随机选择一个域名进行查询
    domain=${domains[$((RANDOM % ${#domains[@]}))]}
    
    echo -n "$(date '+%H:%M:%S') 查询 $domain ... "
    
    # 执行DNS查询
    result=$(dig @127.0.0.1 -p 8053 "$domain" A +short +time=5 2>/dev/null)
    
    ((total_queries++))
    
    if [ -n "$result" ]; then
        echo "✅ 成功"
        echo "$(date): SUCCESS - $domain -> $result" >> $LOG_FILE
        ((success_queries++))
    else
        echo "❌ 失败"
        echo "$(date): FAILED - $domain" >> $LOG_FILE
        ((failed_queries++))
    fi
    
    # 每10次查询显示统计
    if [ $((total_queries % 10)) -eq 0 ]; then
        success_rate=$((success_queries * 100 / total_queries))
        echo "📊 统计: 总计${total_queries}, 成功${success_queries}, 失败${failed_queries}, 成功率${success_rate}%"
    fi
    
    sleep $QUERY_INTERVAL
done

# 最终统计
end_time=$(date +%s)
actual_duration=$((end_time - start_time))
success_rate=$((success_queries * 100 / total_queries))

echo ""
echo "📊 最终测试结果:"
echo "   实际测试时长: ${actual_duration}秒"
echo "   总查询次数: $total_queries"
echo "   成功查询: $success_queries"
echo "   失败查询: $failed_queries"
echo "   成功率: ${success_rate}%"
echo "   平均QPS: $((total_queries / actual_duration))"

echo "$(date): 测试完成 - 总计:$total_queries, 成功:$success_queries, 失败:$failed_queries, 成功率:${success_rate}%" >> $LOG_FILE

if [ $failed_queries -eq 0 ]; then
    echo "🎉 长期稳定性测试通过！DNS服务器运行完全稳定"
else
    echo "⚠️ 有 $failed_queries 次查询失败，成功率 ${success_rate}%"
    if [ $success_rate -ge 95 ]; then
        echo "✅ 成功率超过95%，DNS服务器运行基本稳定"
    else
        echo "❌ 成功率低于95%，需要检查DNS服务器稳定性"
    fi
fi

echo ""
echo "📋 详细日志已保存到: $LOG_FILE"
echo "查看日志: cat $LOG_FILE"
