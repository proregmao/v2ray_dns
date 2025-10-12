---
type: "always_apply"
description: "代码重复防止强制规则 - 彻底杜绝复制粘贴编程"
priority: 3
triggers: ["auto:code-duplication-detection"]
---

# 代码重复防止强制规则

## 🎯 作为User Guidelines的强制补充

**本规则强制执行User Guidelines中的DRY原则，彻底杜绝代码重复**

### 触发下层规则
- 🔄 **自动触发**: `code-duplication-detection-auto.md` - 检测到重复代码时自动执行严格检查

## 🚨 核心问题：严重的代码重复导致维护噩梦

**问题描述**: 复制粘贴编程导致：
- 多个Main文件包含相同的命令行解析、日志初始化、配置加载逻辑
- 多个服务器实现包含相同的端口管理、地址绑定、启动逻辑
- 测试文件大量重复
- 维护成本指数级增长

## 🚫 **绝对禁止的重复模式**

### 1. 禁止Main函数逻辑重复
```rust
// ❌ 绝对禁止：6个main.rs文件都包含相同逻辑
fn main() {
    // 命令行参数解析 - 重复代码
    let args = Args::parse();
    
    // 日志系统初始化 - 重复代码
    env_logger::init();
    
    // 配置文件加载 - 重复代码
    let config = Config::load(&args.config).unwrap();
    
    // 信号处理 - 重复代码
    setup_signal_handlers();
}

// ✅ 正确做法：提取公共启动逻辑
pub struct AppBootstrap;

impl AppBootstrap {
    pub fn new() -> Self { Self }
    
    pub fn with_args(self) -> Result<(Args, Config), BootstrapError> {
        let args = Args::parse();
        let config = Config::load(&args.config)?;
        Ok((args, config))
    }
    
    pub fn with_logging(self) -> Self {
        env_logger::init();
        self
    }
    
    pub fn with_signals(self) -> Self {
        setup_signal_handlers();
        self
    }
}

// 各个main.rs只需要：
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (args, config) = AppBootstrap::new()
        .with_logging()
        .with_signals()
        .with_args()?;
    
    // 各自特定的启动逻辑
    start_specific_service(args, config)?;
    Ok(())
}
```

### 2. 禁止服务器启动逻辑重复
```rust
// ❌ 绝对禁止：多个服务器文件包含相同启动逻辑
impl DnsServer {
    pub fn start(&self) -> Result<(), ServerError> {
        // 端口管理逻辑 - 重复代码
        let socket = UdpSocket::bind(&self.addr)?;
        
        // 地址绑定逻辑 - 重复代码
        socket.set_nonblocking(true)?;
        
        // 启动循环逻辑 - 重复代码
        loop {
            // 处理请求...
        }
    }
}

// ✅ 正确做法：提取公共服务器基础设施
pub trait ServerBootstrap {
    type Config;
    type Error;
    
    fn bind_socket(&self, config: &Self::Config) -> Result<UdpSocket, Self::Error>;
    fn configure_socket(&self, socket: &UdpSocket) -> Result<(), Self::Error>;
    fn run_server_loop(&self, socket: UdpSocket) -> Result<(), Self::Error>;
    
    fn start(&self, config: Self::Config) -> Result<(), Self::Error> {
        let socket = self.bind_socket(&config)?;
        self.configure_socket(&socket)?;
        self.run_server_loop(socket)
    }
}

// 各个服务器只需要实现特定逻辑
impl ServerBootstrap for DnsServer {
    type Config = DnsConfig;
    type Error = DnsError;
    
    fn run_server_loop(&self, socket: UdpSocket) -> Result<(), Self::Error> {
        // 只实现DNS特定的处理逻辑
    }
}
```

### 3. 禁止测试代码重复
```rust
// ❌ 绝对禁止：测试文件包含重复的设置逻辑
#[cfg(test)]
mod tests {
    // 重复的测试设置代码
    fn setup_test_env() { /* 相同逻辑 */ }
    fn create_test_config() { /* 相同逻辑 */ }
    fn cleanup_test_data() { /* 相同逻辑 */ }
}

// ✅ 正确做法：提取公共测试工具
// tests/common/mod.rs
pub struct TestEnvironment {
    pub config: TestConfig,
    pub temp_dir: TempDir,
}

impl TestEnvironment {
    pub fn new() -> Self {
        // 统一的测试环境设置
    }
    
    pub fn with_config(mut self, config: TestConfig) -> Self {
        self.config = config;
        self
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        // 统一的清理逻辑
    }
}

// 各个测试文件只需要：
#[cfg(test)]
mod tests {
    use super::*;
    use tests_common::TestEnvironment;
    
    #[test]
    fn test_specific_functionality() {
        let env = TestEnvironment::new();
        // 只写特定的测试逻辑
    }
}
```

## 🔍 **强制重复检测机制**

### 1. 大段代码逻辑重复检测
```bash
#!/bin/bash
# detect-code-duplication.sh

echo "🔍 执行深度代码重复检测..."

# 检测函数级别重复（超过5行的函数）
detect_function_duplication() {
    echo "📋 检测函数重复..."
    
    # 提取所有函数体（超过5行）
    find src/ -name "*.rs" | while read file; do
        awk '/^[[:space:]]*fn [^{]*{/,/^[[:space:]]*}$/ {
            if (NF > 0) lines[NR] = $0
        } 
        /^[[:space:]]*}$/ {
            if (NR - start > 5) {
                for (i = start; i <= NR; i++) {
                    if (lines[i]) print lines[i]
                }
                print "---FUNCTION_END---"
            }
            delete lines
            start = NR + 1
        }' "$file" > "/tmp/functions_$(basename $file)"
    done
    
    # 检查重复的函数体
    find /tmp -name "functions_*" -exec cat {} \; | \
    awk 'BEGIN{RS="---FUNCTION_END---"} {
        content = $0
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", content)
        if (length(content) > 100) {
            hash = content
            if (seen[hash]++) {
                print "❌ 发现重复函数体:"
                print content
                print "重复次数:", seen[hash]
                exit 1
            }
        }
    }'
}

# 检测Main函数模式重复
detect_main_pattern_duplication() {
    echo "📋 检测Main函数模式重复..."
    
    main_patterns=()
    find . -name "main.rs" | while read main_file; do
        # 提取main函数的关键模式
        pattern=$(grep -A 20 "fn main" "$main_file" | \
                 grep -E "(Args::parse|env_logger::init|Config::load|setup_signal)" | \
                 sort | tr '\n' '|')
        
        if [ -n "$pattern" ]; then
            echo "$main_file: $pattern" >> /tmp/main_patterns.txt
        fi
    done
    
    # 检查重复模式
    if [ -f /tmp/main_patterns.txt ]; then
        duplicates=$(cut -d':' -f2 /tmp/main_patterns.txt | sort | uniq -d)
        if [ -n "$duplicates" ]; then
            echo "❌ 发现Main函数重复模式:"
            echo "$duplicates"
            echo "🚫 必须提取公共启动逻辑到AppBootstrap"
            exit 1
        fi
    fi
}

# 检测服务器启动逻辑重复
detect_server_pattern_duplication() {
    echo "📋 检测服务器启动逻辑重复..."
    
    find src/ -name "*.rs" | xargs grep -l "UdpSocket::bind\|TcpListener::bind" | \
    while read server_file; do
        pattern=$(grep -A 10 -B 2 "Socket::bind" "$server_file" | \
                 grep -E "(bind|set_nonblocking|listen|accept)" | \
                 sort | tr '\n' '|')
        
        if [ -n "$pattern" ]; then
            echo "$server_file: $pattern" >> /tmp/server_patterns.txt
        fi
    done
    
    if [ -f /tmp/server_patterns.txt ]; then
        duplicates=$(cut -d':' -f2 /tmp/server_patterns.txt | sort | uniq -d)
        if [ -n "$duplicates" ]; then
            echo "❌ 发现服务器启动逻辑重复:"
            echo "$duplicates"
            echo "🚫 必须提取公共ServerBootstrap trait"
            exit 1
        fi
    fi
}

# 执行所有检测
detect_function_duplication
detect_main_pattern_duplication  
detect_server_pattern_duplication

echo "✅ 代码重复检测完成"
```

### 2. 配置和依赖重复检测
```bash
#!/bin/bash
# detect-config-duplication.sh

echo "🔍 检测配置和依赖重复..."

# 检测Cargo.toml重复依赖
check_cargo_duplication() {
    if [ -f "Cargo.toml" ]; then
        echo "📋 检查Cargo.toml重复依赖..."
        
        # 检查是否有多个相同的依赖声明
        duplicates=$(grep -E "^\s*\w+\s*=" Cargo.toml | \
                    cut -d'=' -f1 | \
                    sed 's/^[[:space:]]*//' | \
                    sort | uniq -d)
        
        if [ -n "$duplicates" ]; then
            echo "❌ 发现重复依赖声明:"
            echo "$duplicates"
            exit 1
        fi
    fi
    
    # 检查workspace中的重复依赖
    find . -name "Cargo.toml" -not -path "./target/*" | \
    while read cargo_file; do
        echo "检查: $cargo_file"
        deps=$(grep -E "^\s*\w+\s*=" "$cargo_file" | cut -d'=' -f1 | sed 's/^[[:space:]]*//')
        echo "$cargo_file: $deps" >> /tmp/all_deps.txt
    done
    
    # 分析跨文件重复依赖
    if [ -f /tmp/all_deps.txt ]; then
        common_deps=$(cut -d':' -f2 /tmp/all_deps.txt | tr ' ' '\n' | sort | uniq -c | awk '$1 > 2 {print $2}')
        if [ -n "$common_deps" ]; then
            echo "⚠️  发现跨项目重复依赖，建议使用workspace统一管理:"
            echo "$common_deps"
        fi
    fi
}

check_cargo_duplication
echo "✅ 配置重复检测完成"
```

## 🔧 **强制重构要求**

### 发现重复代码时的强制修复流程
```bash
#!/bin/bash
# fix-code-duplication.sh

echo "🔧 开始修复代码重复..."

fix_main_duplication() {
    echo "修复Main函数重复..."
    
    # 创建公共启动模块
    mkdir -p src/common
    cat > src/common/bootstrap.rs << 'EOF'
use clap::Args;
use std::error::Error;

pub struct AppBootstrap;

impl AppBootstrap {
    pub fn new() -> Self { Self }
    
    pub fn with_logging(self) -> Self {
        env_logger::init();
        self
    }
    
    pub fn with_signals(self) -> Self {
        setup_signal_handlers();
        self
    }
    
    pub fn parse_args_and_config<T: Args>() -> Result<(T, Config), Box<dyn Error>> {
        let args = T::parse();
        let config = Config::load(&args.config)?;
        Ok((args, config))
    }
}
EOF
    
    echo "✅ 创建了公共启动模块 src/common/bootstrap.rs"
    echo "📋 请将各个main.rs重构为使用AppBootstrap"
}

fix_server_duplication() {
    echo "修复服务器启动逻辑重复..."
    
    cat > src/common/server_bootstrap.rs << 'EOF'
use std::net::{UdpSocket, TcpListener};
use std::error::Error;

pub trait ServerBootstrap {
    type Config;
    type Error: Error;
    
    fn bind_socket(&self, config: &Self::Config) -> Result<UdpSocket, Self::Error>;
    fn configure_socket(&self, socket: &UdpSocket) -> Result<(), Self::Error>;
    fn run_server_loop(&self, socket: UdpSocket) -> Result<(), Self::Error>;
    
    fn start(&self, config: Self::Config) -> Result<(), Self::Error> {
        let socket = self.bind_socket(&config)?;
        self.configure_socket(&socket)?;
        self.run_server_loop(socket)
    }
}
EOF
    
    echo "✅ 创建了公共服务器启动trait src/common/server_bootstrap.rs"
    echo "📋 请将各个服务器重构为实现ServerBootstrap trait"
}

# 执行修复
fix_main_duplication
fix_server_duplication

echo "🎯 重复代码修复完成，请按照提示进行重构"
```

## 🎯 **AI执行强制要求**

### 开发前强制检查
```bash
# AI开始任何开发前必须执行
echo "🔍 执行代码重复检测..."
./detect-code-duplication.sh
./detect-config-duplication.sh

# 如果发现重复，强制修复
if [ $? -ne 0 ]; then
    echo "🚫 发现代码重复，禁止继续开发"
    echo "🔧 开始自动修复..."
    ./fix-code-duplication.sh
    exit 1
fi
```

### 每个文件创建后强制检查
```bash
# 每创建一个新文件后必须执行
check_new_file_duplication() {
    file_path=$1
    echo "🔍 检查新文件是否引入重复: $file_path"
    
    # 检查是否与现有文件有重复逻辑
    if [[ "$file_path" == *"main.rs" ]]; then
        echo "⚠️  检测到新的main.rs文件"
        echo "📋 确保使用AppBootstrap而不是重复启动逻辑"
        
        # 检查是否使用了AppBootstrap
        if ! grep -q "AppBootstrap" "$file_path"; then
            echo "❌ 新的main.rs未使用AppBootstrap"
            echo "🚫 禁止创建重复的启动逻辑"
            exit 1
        fi
    fi
    
    # 检查服务器文件
    if grep -q "UdpSocket::bind\|TcpListener::bind" "$file_path"; then
        echo "⚠️  检测到新的服务器文件"
        if ! grep -q "ServerBootstrap" "$file_path"; then
            echo "❌ 新的服务器文件未使用ServerBootstrap trait"
            echo "🚫 禁止创建重复的服务器启动逻辑"
            exit 1
        fi
    fi
    
    echo "✅ 新文件重复检查通过: $file_path"
}
```

---

**🔒 记住：代码重复是技术债务的根源，必须在源头彻底杜绝！**
