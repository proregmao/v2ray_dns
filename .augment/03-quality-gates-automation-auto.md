---
type: "auto"
description: "质量门禁自动化 - 由Always规则触发的自动质量控制"
trigger_condition: "模块开发|质量检查|门禁|测试"
triggered_by: ["02-modular-development-methodology-always"]
---

# 质量门禁自动化

## 🎯 自动触发条件
当检测到以下关键词时自动触发：
- "模块开发"、"质量检查"、"门禁"、"测试"
- 由 `02-modular-development-methodology-always.md` 触发

## 🎯 核心理念：自动化质量控制

**每个开发环节都有自动化质量门禁，检测到相关活动时自动执行**

## 🚪 质量门禁体系

### 门禁1：需求分析质量门禁
```bash
# 检查必需文档
required_docs=("docs/01-requirements/PRD.md" "docs/01-requirements/user-stories.md")
for doc in "${required_docs[@]}"; do
    [ ! -f "$doc" ] && { echo "❌ 缺少文档: $doc"; exit 1; }
    [ $(wc -w < "$doc") -lt 500 ] && { echo "❌ 文档内容不足"; exit 1; }
done
```

### 门禁2：系统设计质量门禁
```bash
# 检查设计文档完整性
design_docs=("docs/02-design/architecture.md" "docs/02-design/api-specification.md")
for doc in "${design_docs[@]}"; do
    [ ! -f "$doc" ] && { echo "❌ 缺少设计文档: $doc"; exit 1; }
done
```

### 门禁3：模块开发质量门禁
```bash
# 代码质量检查
npm run build || { echo "❌ 编译失败"; exit 1; }
npm run lint || { echo "❌ 代码质量检查失败"; exit 1; }
coverage=$(npm test -- --coverage --silent | grep "All files" | awk '{print $10}' | sed 's/%//')
[ "$coverage" -lt 80 ] && { echo "❌ 测试覆盖率不足"; exit 1; }
```

### 门禁4：集成测试质量门禁
```bash
# 集成测试检查
./start-all-services.sh || exit 1
sleep 30
./health-check-all-services.sh || exit 1
npx playwright test || exit 1
```

## 🤖 自动执行流程

### 1. 自动门禁执行顺序
```bash
# 自动按顺序执行所有门禁
echo "🔄 自动触发质量门禁检查..."

./gate-1-requirements.sh    # 需求分析门禁
./gate-2-design.sh          # 系统设计门禁

# 自动对每个模块执行开发门禁
for module in modules/*/; do
    module_name=$(basename "$module")
    ./gate-3-module-development.sh "$module_name"
done

./gate-4-integration.sh     # 集成测试门禁
```

### 2. 自动失败处理
```bash
# 任何门禁失败都自动停止
if ! ./gate-X-xxx.sh; then
    echo "🚫 自动质量门禁失败，停止执行！"
    echo "📋 自动生成问题报告："
    cat gate-failure-report.log
    echo "🔄 修复完成后将重新自动执行门禁"
    exit 1
fi
```

### 3. 门禁通过证明
```markdown
## 质量门禁通过证明

### 门禁1：需求分析
```bash
$ ./gate-1-requirements.sh
✅ 需求分析质量门禁通过
```

### 门禁2：系统设计
```bash
$ ./gate-2-design.sh
✅ 系统设计质量门禁通过
```

### 门禁3：模块开发
```bash
$ ./gate-3-module-development.sh user-management
✅ 模块开发质量门禁通过: user-management

$ ./gate-3-module-development.sh content-management
✅ 模块开发质量门禁通过: content-management
```

### 门禁4：集成测试
```bash
$ ./gate-4-integration.sh
✅ 集成测试质量门禁通过
```

**结论：所有质量门禁通过，项目质量达标**
```



---

**🔒 自动触发：检测到质量相关活动时立即执行门禁检查！**
