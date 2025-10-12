---
type: "always_apply"
description: "核心开发原则 - User Guidelines的强制补充，统一架构和规范"
priority: 4
triggers: ["manual:development-optimization"]
---

# 核心开发原则

## 🎯 作为User Guidelines的强制补充

**本规则强制执行User Guidelines中的开发架构要求**

### 触发下层规则
- 📖 **手动参考**: `development-optimization-manual.md` - 详细开发规范指导

## 🎯 开发哲学：质量优先，实用主义

**好的软件 = 清晰的需求 + 合理的架构 + 高质量的代码 + 充分的测试**

## 🚫 绝对禁止的行为

### 1. 硬编码配置
```typescript
// ❌ 绝对禁止
const API_URL = "http://localhost:3000";

// ✅ 正确做法
const API_URL = process.env.API_URL || "http://localhost:3000";
```

### 2. 破坏性修复
```bash
# ❌ 绝对禁止
rm -rf src/

# ✅ 正确做法：分析问题 → 定位错误 → 增量修复
```

### 3. 重复代码
```typescript
// ❌ 绝对禁止重复
function validateUserEmail(email: string) { /* 验证逻辑 */ }
function validateAdminEmail(email: string) { /* 相同验证逻辑 */ }

// ✅ 正确做法：提取公共函数
function validateEmail(email: string) { /* 验证逻辑 */ }
```

### 4. 项目结构混乱
```bash
# ❌ 禁止混合不清的项目结构
examples/main.rs    # 主要代码不应在examples中
lib/               # 非标准目录名

# ✅ 强制标准项目结构
src/               # 标准源码目录
├── lib.rs         # 库入口（库项目）
├── main.rs        # 二进制入口（二进制项目）
└── modules/       # 功能模块
```

## ✅ 强制执行的原则

### 1. 依赖管理规范
```bash
# 强制检查依赖冲突
./check-dependencies.sh

# Rust项目：检查重复依赖
duplicates=$(grep -E "^\s*\w+\s*=" Cargo.toml | cut -d'=' -f1 | sort | uniq -d)

# Node.js项目：检查版本冲突
npm ls --depth=0 2>&1 | grep -i "conflict\|error" && exit 1
```

### 2. 配置管理统一
```rust
// ✅ 统一配置管理结构
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub logging: LoggingConfig,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        // 统一从环境变量加载配置
    }
}
```

### 3. 错误处理统一架构
```rust
// ✅ 统一错误处理
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("配置错误: {0}")]
    Config(String),
    #[error("数据库错误: {0}")]
    Database(String),
    #[error("网络错误: {0}")]
    Network(String),
}

pub type AppResult<T> = Result<T, AppError>;
```

### 4. 代码重复强化检查
```bash
# 强制执行的深度重复检查
echo "🔍 执行深度代码重复检测..."

# 检测Main函数模式重复
detect_main_duplication() {
    find . -name "main.rs" | while read main_file; do
        patterns=$(grep -A 20 "fn main" "$main_file" | \
                  grep -E "(Args::parse|env_logger::init|Config::load|setup_signal)" | \
                  wc -l)
        if [ "$patterns" -gt 3 ]; then
            echo "❌ $main_file 包含重复启动模式"
            exit 1
        fi
    done
}

# 检测服务器启动逻辑重复
detect_server_duplication() {
    find src/ -name "*.rs" | xargs grep -l "UdpSocket::bind\|TcpListener::bind" | \
    while read server_file; do
        bind_patterns=$(grep -c "Socket::bind\|set_nonblocking\|listen" "$server_file")
        if [ "$bind_patterns" -gt 2 ]; then
            echo "❌ $server_file 包含重复绑定逻辑"
            exit 1
        fi
    done
}

# 检测大段代码重复
detect_code_block_duplication() {
    find src/ -name "*.rs" -o -name "*.ts" -o -name "*.py" | \
    while read file; do
        # 检测超过5行的相似代码块
        awk 'NR>1{print prev_line $0} {prev_line=$0 "\n"}' "$file" | \
        sort | uniq -d | \
        while read duplicate_block; do
            if [ ${#duplicate_block} -gt 100 ]; then
                echo "❌ 发现重复代码块在: $file"
                exit 1
            fi
        done
    done
}

# 执行所有检测
detect_main_duplication
detect_server_duplication
detect_code_block_duplication

echo "✅ 代码重复检测完成"
```

## 🧪 强制测试标准
```bash
# 最低覆盖率要求
Unit Tests: >= 80%
Integration Tests: >= 70%
Documentation: >= 90%
```

## 📋 强制质量门禁

### 每个功能完成后必须通过：
- [ ] 项目结构符合语言标准
- [ ] 依赖无冲突且版本合理
- [ ] 配置管理统一规范
- [ ] 错误处理架构统一
- [ ] **代码无任何重复定义**
- [ ] **通过深度重复检测**
- [ ] 测试覆盖率达标
- [ ] 编译和运行验证通过

## 🎯 AI执行强制要求

### 开发前强制检查
```bash
# AI开始任何开发前必须执行
echo "🔍 执行项目健康检查..."
./project-health-check.sh      # 综合健康检查
./validate-project-type.sh     # 验证项目类型明确
./check-architecture-consistency.sh  # 验证架构一致性
./detect-code-duplication.sh   # 深度重复检测
```

### 违规检测和修复
```bash
# AI发现问题时必须执行
echo "❌ 发现架构不一致问题"
echo "🔧 正在修复架构不一致..."

# 自动修复常见问题
./fix-project-structure.sh
./fix-dependency-conflicts.sh
./fix-code-duplication.sh

# 重新验证
./project-health-check.sh
```

---

**🔒 记住：统一的架构和规范是代码质量的基石！**
