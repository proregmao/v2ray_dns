---
type: "always_apply"
description: "模块化开发方法论 - User Guidelines的强制补充，解决大项目复杂度"
priority: 2
triggers: ["auto:quality-gates-automation", "manual:development-optimization"]
---

# 模块化开发方法论

## 🎯 作为User Guidelines的强制补充

**本规则强制执行User Guidelines中的模块化设计原则**

### 触发下层规则
- 🔄 **自动触发**: `quality-gates-automation-auto.md` - 质量门禁自动化
- 📖 **手动参考**: `development-optimization-manual.md` - 详细开发指导

## 🎯 核心理念：分而治之，渐进集成

**大项目 = 多个小项目 + 统一架构 + 渐进集成**

## 📋 四层开发流程

### 第一层：整体架构设计（统一框架）
```
阶段1: 需求分析 → PRD、用户故事、项目计划
阶段2: 系统设计 → 架构设计、API规范、UI设计、模块划分方案
```

**输出物**：
- `docs/01-requirements/` - 完整需求文档
- `docs/02-design/` - 统一架构和设计
- `docs/02-design/module-split-plan.md` - 模块拆分方案

### 第二层：智能模块拆分（降低复杂度）

#### 拆分原则
```typescript
// 模块拆分标准
interface ModuleStandard {
  codeLines: 500-2000;        // 代码行数控制
  developmentTime: 1-3;       // 开发天数
  dependencies: "minimal";    // 最小化依赖
  testability: "complete";    // 可完整测试
  deployability: "independent"; // 可独立部署
}
```

#### 拆分策略
```
# 按业务领域拆分
modules/
├── user-management/         # 用户管理
├── content-management/      # 内容管理
├── payment-processing/      # 支付处理
└── notification-service/    # 通知服务
```

### 第三层：模块独立开发（质量保证）

#### 每个模块完整执行
```bash
# 模块开发流程
cd modules/user-management/

# 阶段3: 迭代开发
./develop-module.sh

# 阶段4: 全面测试
./test-module.sh

# 质量门禁检查
./quality-gate-check.sh
```

#### 模块质量标准
```bash
# 模块质量检查
npm run build || exit 1
npm test -- --coverage || exit 1
npm run lint || exit 1
npm audit --audit-level high || exit 1
```

### 第四层：渐进式集成（风险控制）

#### 集成顺序
```bash
# 1. 基础设施模块优先
./integrate-module.sh infrastructure-base
./validate-integration.sh

# 2. 核心业务模块
./integrate-module.sh user-management
./validate-integration.sh

./integrate-module.sh content-management
./validate-integration.sh

# 3. 辅助功能模块
./integrate-module.sh notification-service
./validate-integration.sh

# 4. UI界面模块
./integrate-module.sh frontend-ui
./validate-integration.sh
```

#### 集成验证脚本
```bash
# 集成验证流程
./test-api-contracts.sh || exit 1
./test-data-consistency.sh || exit 1
npx playwright test || exit 1
```



## 🎯 强制执行要求

### 1. 大项目开发前强制执行：
```bash
# 强制执行整体设计
./execute-phase-1-2.sh

# 强制生成模块拆分方案
./generate-module-split-plan.sh

# 强制验证拆分方案合理性
./validate-split-plan.sh

# 🔄 自动触发质量门禁规则
echo "触发 quality-gates-automation-auto.md"
```

### 2. 每个模块开发时强制执行：
```bash
# 强制独立开发
cd modules/current-module/

# 强制通过质量门禁
./quality-gate-check.sh

# 强制提供完整文档
./generate-module-docs.sh

# 📖 可参考详细开发指导
echo "可参考 development-optimization-manual.md"
```

### 3. 集成时强制执行：
```bash
# 强制渐进式集成
./progressive-integration.sh

# 强制每次集成后验证
./validate-integration.sh

# 强制记录集成结果
./log-integration-results.sh
```

---

**🔒 记住：作为User Guidelines的强制补充，模块化开发必须严格执行！**
