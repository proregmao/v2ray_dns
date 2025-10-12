#!/bin/bash

# DNS解析一致性修复脚本
# 解决域名解析地址不一致的问题

echo "🔧 DNS解析一致性修复工具"
echo "================================"

# 检查当前DNS配置
check_dns_config() {
    echo "📋 当前DNS配置检查..."
    
    echo "1. 系统DNS配置:"
    cat /etc/resolv.conf | grep nameserver
    
    echo ""
    echo "2. systemd-resolved状态:"
    systemctl is-active systemd-resolved
    
    echo ""
    echo "3. Smart DNS服务状态:"
    systemctl is-active smart-dns-server 2>/dev/null || echo "未运行"
    
    echo ""
    echo "4. 端口占用情况:"
    ss -tulpn | grep :53
}

# 测试DNS解析一致性
test_dns_consistency() {
    echo ""
    echo "🧪 DNS解析一致性测试..."
    
    DOMAIN="baidu.com"
    TESTS=5
    
    echo "测试域名: $DOMAIN (进行 $TESTS 次查询)"
    echo "----------------------------------------"
    
    # 使用系统DNS测试
    echo "使用系统DNS:"
    for i in $(seq 1 $TESTS); do
        result=$(dig $DOMAIN +short | head -1)
        echo "  第${i}次: $result"
        sleep 1
    done
    
    echo ""
    # 使用Smart DNS测试
    echo "使用Smart DNS (端口8053):"
    for i in $(seq 1 $TESTS); do
        result=$(dig @127.0.0.1 -p 8053 $DOMAIN +short | head -1)
        echo "  第${i}次: $result"
        sleep 1
    done
    
    echo ""
    # 使用单一DNS服务器测试
    echo "使用阿里DNS (223.5.5.5):"
    for i in $(seq 1 $TESTS); do
        result=$(dig @223.5.5.5 $DOMAIN +short | head -1)
        echo "  第${i}次: $result"
        sleep 1
    done
}

# 修复方案1: 配置Smart DNS使用单一上游服务器
fix_single_upstream() {
    echo ""
    echo "🔧 修复方案1: 配置单一上游DNS服务器"
    echo "这将减少解析结果的变化，但可能影响负载均衡效果"
    
    read -p "是否继续? (y/N): " confirm
    if [[ $confirm != [yY] ]]; then
        echo "取消操作"
        return
    fi
    
    # 备份原配置
    sudo cp /etc/smart-dns-server/smart-dns.yaml /etc/smart-dns-server/smart-dns.yaml.backup.$(date +%Y%m%d_%H%M%S)
    
    # 修改配置为单一上游DNS
    sudo tee /etc/smart-dns-server/smart-dns-single.yaml > /dev/null << 'EOF'
# Smart DNS Server 配置文件 - 单一上游DNS版本
server:
  listen: "127.0.0.1"
  preferred_ports: [8053, 5353, 9053, 1053, 2053, 10053]
  protocols:
    udp:
      enabled: true
      max_packet_size: 4096
    tcp:
      enabled: false
  enable_iptables_redirect: false
  enable_dns_takeover: false
  request_timeout: 10
  max_concurrent_queries: 1000

routing:
  smart_routing_enabled: true
  expected_ip_check: true
  custom_rules:
    - pattern: "baidu.com"
      rule_type: "domain-suffix"
      dns_type: "direct"
      priority: 100
    - pattern: "google.com"
      rule_type: "domain-suffix"
      dns_type: "remote"
      priority: 100

upstream:
  # 使用单一直连DNS服务器
  direct_dns:
    - "223.5.5.5:53"          # 只使用阿里DNS
  
  # 使用单一远程DNS服务器
  remote_dns:
    - "1.1.1.1:53"            # 只使用Cloudflare DNS
  
  timeout: 5
  retry_count: 2

cache:
  enabled: true
  size: 10000
  ttl: 600                    # 增加缓存时间到10分钟

logging:
  level: "info"
  file_enabled: false
  json_format: false
  show_target: true
  enable_color: true
EOF
    
    echo "✅ 已创建单一上游DNS配置文件: /etc/smart-dns-server/smart-dns-single.yaml"
    echo "重启Smart DNS服务以应用新配置..."
    
    sudo systemctl stop smart-dns-server
    sudo cp /etc/smart-dns-server/smart-dns-single.yaml /etc/smart-dns-server/smart-dns.yaml
    sudo systemctl start smart-dns-server
    
    echo "✅ Smart DNS服务已重启"
}

# 修复方案2: 启用DNS缓存并增加TTL
fix_dns_cache() {
    echo ""
    echo "🔧 修复方案2: 优化DNS缓存配置"
    echo "增加缓存时间，减少重复查询导致的不一致"
    
    read -p "是否继续? (y/N): " confirm
    if [[ $confirm != [yY] ]]; then
        echo "取消操作"
        return
    fi
    
    # 修改Smart DNS配置中的缓存设置
    sudo sed -i 's/ttl: 300/ttl: 1800/' /etc/smart-dns-server/smart-dns.yaml
    sudo sed -i 's/size: 10000/size: 50000/' /etc/smart-dns-server/smart-dns.yaml
    
    # 重启服务
    sudo systemctl restart smart-dns-server
    
    echo "✅ 已优化DNS缓存配置 (TTL: 30分钟, 缓存大小: 50000)"
}

# 修复方案3: 完全接管系统DNS
fix_dns_takeover() {
    echo ""
    echo "🔧 修复方案3: Smart DNS完全接管系统DNS"
    echo "⚠️  这将停用systemd-resolved并让Smart DNS监听53端口"
    echo "⚠️  需要sudo权限，可能影响系统稳定性"
    
    read -p "是否继续? (y/N): " confirm
    if [[ $confirm != [yY] ]]; then
        echo "取消操作"
        return
    fi
    
    echo "停用systemd-resolved..."
    sudo systemctl stop systemd-resolved
    sudo systemctl disable systemd-resolved
    
    echo "备份并修改resolv.conf..."
    sudo cp /etc/resolv.conf /etc/resolv.conf.backup.$(date +%Y%m%d_%H%M%S)
    sudo rm -f /etc/resolv.conf
    echo "nameserver 127.0.0.1" | sudo tee /etc/resolv.conf
    sudo chattr +i /etc/resolv.conf
    
    echo "修改Smart DNS配置监听53端口..."
    sudo sed -i 's/preferred_ports: \[.*\]/preferred_ports: [53, 5353, 8053]/' /etc/smart-dns-server/smart-dns.yaml
    sudo sed -i 's/listen: "127.0.0.1"/listen: "0.0.0.0"/' /etc/smart-dns-server/smart-dns.yaml
    
    echo "重启Smart DNS服务..."
    sudo systemctl restart smart-dns-server
    
    echo "✅ Smart DNS已接管系统DNS (监听53端口)"
    echo "📋 测试命令: dig baidu.com"
}

# 恢复原始配置
restore_config() {
    echo ""
    echo "🔄 恢复原始配置"
    
    # 查找备份文件
    backup_files=$(ls /etc/smart-dns-server/smart-dns.yaml.backup.* 2>/dev/null | head -5)
    
    if [ -z "$backup_files" ]; then
        echo "❌ 未找到备份文件"
        return
    fi
    
    echo "找到以下备份文件:"
    echo "$backup_files" | nl
    
    read -p "选择要恢复的备份文件编号 (1-5): " choice
    
    backup_file=$(echo "$backup_files" | sed -n "${choice}p")
    
    if [ -n "$backup_file" ] && [ -f "$backup_file" ]; then
        sudo cp "$backup_file" /etc/smart-dns-server/smart-dns.yaml
        sudo systemctl restart smart-dns-server
        echo "✅ 已恢复配置: $backup_file"
    else
        echo "❌ 无效选择"
    fi
}

# 主菜单
main_menu() {
    while true; do
        echo ""
        echo "🎯 DNS解析一致性修复工具"
        echo "=========================="
        echo "1. 检查当前DNS配置"
        echo "2. 测试DNS解析一致性"
        echo "3. 修复方案1: 配置单一上游DNS"
        echo "4. 修复方案2: 优化DNS缓存"
        echo "5. 修复方案3: Smart DNS接管系统DNS"
        echo "6. 恢复原始配置"
        echo "0. 退出"
        echo ""
        
        read -p "请选择操作 (0-6): " choice
        
        case $choice in
            1) check_dns_config ;;
            2) test_dns_consistency ;;
            3) fix_single_upstream ;;
            4) fix_dns_cache ;;
            5) fix_dns_takeover ;;
            6) restore_config ;;
            0) echo "退出程序"; exit 0 ;;
            *) echo "❌ 无效选择，请重新输入" ;;
        esac
    done
}

# 如果直接运行脚本，显示主菜单
if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    main_menu
fi
