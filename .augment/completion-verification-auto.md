---
type: "auto"
description: "完成度验证自动触发规则 - 当AI声明功能完成时自动触发"
trigger_condition: "开发完成|功能实现|测试通过|没有问题|一切正常"
---

# 完成度验证自动触发规则

## 🎯 自动触发条件
当AI声明以下内容时自动触发验证：
- "开发完成"、"功能实现"、"测试通过"
- "没有问题"、"一切正常"、"可以使用"
- "已经完成"、"实现了"、"搞定了"

## 🚫 自动阻止幻觉声明
立即阻止以下幻觉行为：
- ❌ "根据代码分析，功能应该正常"
- ❌ "理论上应该能工作"
- ❌ "看起来没有问题"
- ❌ 跳过实际验证步骤

## ✅ 自动执行验证流程

### 1. 自动编译验证
```bash
# 自动检测项目类型并执行编译
echo "🔍 自动验证编译状态..."
if [ -f "Cargo.toml" ]; then
    cargo check && echo "✅ Rust编译通过" || echo "❌ Rust编译失败"
elif [ -f "package.json" ]; then
    npm run build && echo "✅ Node.js构建通过" || echo "❌ Node.js构建失败"
fi
```

### 2. 自动功能验证
```bash
# 自动执行测试套件
echo "🔍 自动验证功能状态..."
if [ -f "Cargo.toml" ]; then
    cargo test && echo "✅ Rust测试通过" || echo "❌ Rust测试失败"
elif [ -f "package.json" ]; then
    npm test && echo "✅ Node.js测试通过" || echo "❌ Node.js测试失败"
fi
```

### 3. 自动服务验证
```bash
# 自动检查服务状态
echo "🔍 自动验证服务状态..."
# 检查常见端口的服务
for port in 3000 8080 8000; do
    if curl -f "http://localhost:$port/health" 2>/dev/null; then
        echo "✅ 端口$port服务正常"
        break
    fi
done
```

## 📋 自动验证清单

触发时自动检查：
- [ ] 代码编译通过（自动检测项目类型）
- [ ] 单元测试通过（自动运行测试）
- [ ] 服务成功启动（自动检查端口）
- [ ] 健康检查通过（自动调用接口）
- [ ] 控制台无错误（自动检查日志）

## 🎯 自动失败处理

如果任何验证失败，自动执行：
1. **立即停止** 后续开发流程
2. **自动收集** 错误信息和日志
3. **强制要求** 修复所有问题
4. **重新触发** 验证直到全部通过

## 🔍 自动源码一致性检查

### 自动检查脚本
```bash
#!/bin/bash
echo "🔍 自动执行源码与文档一致性检查..."

# 自动提取文档中的API接口
if [ -f "docs/02-design/API接口规范.md" ]; then
    grep -E "GET|POST|PUT|DELETE.*(/api/[^[:space:]]+)" docs/02-design/API接口规范.md | while read api_line; do
        if [[ $api_line =~ (GET|POST|PUT|DELETE).*(/api/[^[:space:]]+) ]]; then
            method="${BASH_REMATCH[1]}"
            path="${BASH_REMATCH[2]}"

            # 在源码中搜索对应的路由实现
            if ! grep -r "$path" src/ >/dev/null 2>&1; then
                echo "❌ 未找到 $method $path 的实现"
                exit 1
            fi
        fi
    done
fi

echo "✅ 源码与文档一致性检查通过"
```

## 🚫 自动硬编码检查

### 自动检查常见硬编码问题
```bash
#!/bin/bash
echo "🔍 自动检查硬编码问题..."

# 检查端口号硬编码
if grep -r ":[0-9]\{4,5\}" src/ 2>/dev/null | grep -v "process.env"; then
    echo "❌ 发现端口号硬编码"
    exit 1
fi

# 检查IP地址硬编码
if grep -r "[0-9]\{1,3\}\.[0-9]\{1,3\}\.[0-9]\{1,3\}\.[0-9]\{1,3\}" src/ 2>/dev/null | grep -v "process.env"; then
    echo "❌ 发现IP地址硬编码"
    exit 1
fi

# 检查数据库连接硬编码
if grep -r "mysql://\|postgresql://\|mongodb://" src/ 2>/dev/null | grep -v "process.env"; then
    echo "❌ 发现数据库连接硬编码"
    exit 1
fi

echo "✅ 硬编码检查通过"
```

---

**🔒 自动触发：检测到完成声明时立即执行验证！**



