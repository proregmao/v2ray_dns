---
type: "auto_trigger"
description: "代码重复检测自动触发 - 检测到重复代码关键词时自动执行严格检查"
priority: 8
triggers: ["重复代码", "代码重复", "复制粘贴", "duplicate code", "copy paste", "相同逻辑", "重复函数", "重复实现"]
---

# 代码重复检测自动触发规则

## 🎯 触发条件
当检测到以下关键词时自动执行：
- "重复代码"、"代码重复"、"复制粘贴"
- "duplicate code"、"copy paste"
- "相同逻辑"、"重复函数"、"重复实现"
- "多个main.rs"、"多个服务器"
- "相同的启动逻辑"、"相同的配置加载"

## 🚨 自动执行的严格检查

### 1. 立即执行深度重复检测
```bash
#!/bin/bash
echo "🚨 检测到代码重复关键词，立即执行严格检查..."

# 执行全面的重复检测
./detect-code-duplication.sh
./detect-config-duplication.sh

# 生成重复代码报告
generate_duplication_report() {
    echo "📊 生成代码重复分析报告..."
    
    report_file="code-duplication-report-$(date +%Y%m%d-%H%M%S).md"
    
    cat > "$report_file" << EOF
# 代码重复分析报告

生成时间: $(date '+%Y-%m-%d %H:%M:%S')

## 🔍 检测结果

### Main函数重复检测
EOF
    
    # 检测Main函数重复
    find . -name "main.rs" | while read main_file; do
        echo "- 发现Main文件: $main_file" >> "$report_file"
        
        # 分析main函数的关键模式
        patterns=$(grep -A 20 "fn main" "$main_file" | \
                  grep -E "(Args::parse|env_logger::init|Config::load|setup_signal)" | \
                  wc -l)
        
        if [ "$patterns" -gt 3 ]; then
            echo "  ❌ 包含重复启动模式 ($patterns 个重复模式)" >> "$report_file"
        else
            echo "  ✅ 启动逻辑简洁" >> "$report_file"
        fi
    done
    
    # 检测服务器重复
    echo -e "\n### 服务器启动逻辑重复检测" >> "$report_file"
    
    find src/ -name "*.rs" | xargs grep -l "UdpSocket::bind\|TcpListener::bind" | \
    while read server_file; do
        echo "- 发现服务器文件: $server_file" >> "$report_file"
        
        bind_patterns=$(grep -c "Socket::bind\|set_nonblocking\|listen" "$server_file")
        if [ "$bind_patterns" -gt 2 ]; then
            echo "  ❌ 包含重复绑定逻辑 ($bind_patterns 个重复模式)" >> "$report_file"
        else
            echo "  ✅ 绑定逻辑简洁" >> "$report_file"
        fi
    done
    
    # 检测函数重复
    echo -e "\n### 函数级别重复检测" >> "$report_file"
    
    # 使用更精确的函数重复检测
    find src/ -name "*.rs" | while read rust_file; do
        # 提取函数签名和前几行内容
        awk '/^[[:space:]]*fn [^{]*{/,/^[[:space:]]*}$/ {
            if (match($0, /^[[:space:]]*fn [^{]*{/)) {
                func_name = $0
                line_count = 0
                content = ""
            }
            if (line_count < 10) {
                content = content $0 "\n"
                line_count++
            }
            if (match($0, /^[[:space:]]*}$/)) {
                if (line_count > 5) {
                    print func_name ":::" content ":::" FILENAME
                }
            }
        }' "$rust_file"
    done | sort -t':::' -k2 | uniq -f1 -D | while IFS=':::' read func_sig content file_path; do
        echo "- ❌ 发现重复函数: $func_sig 在 $file_path" >> "$report_file"
    done
    
    echo -e "\n## 🔧 修复建议" >> "$report_file"
    echo "1. 提取公共启动逻辑到 AppBootstrap" >> "$report_file"
    echo "2. 创建 ServerBootstrap trait 统一服务器启动" >> "$report_file"
    echo "3. 将重复函数提取到公共模块" >> "$report_file"
    echo "4. 使用 workspace 统一依赖管理" >> "$report_file"
    
    echo "📋 重复代码报告已生成: $report_file"
}

# 生成报告
generate_duplication_report

echo "🚫 发现代码重复问题，必须立即修复才能继续开发"
```

### 2. 强制修复流程
```bash
#!/bin/bash
echo "🔧 启动强制修复流程..."

# 创建修复任务清单
create_fix_checklist() {
    checklist_file="duplication-fix-checklist.md"
    
    cat > "$checklist_file" << EOF
# 代码重复修复任务清单

## 🎯 必须完成的修复任务

### Main函数重复修复
- [ ] 创建 src/common/bootstrap.rs 公共启动模块
- [ ] 实现 AppBootstrap 结构体
- [ ] 重构所有 main.rs 使用 AppBootstrap
- [ ] 验证所有启动逻辑统一

### 服务器启动逻辑修复  
- [ ] 创建 src/common/server_bootstrap.rs
- [ ] 定义 ServerBootstrap trait
- [ ] 重构所有服务器实现 ServerBootstrap
- [ ] 验证服务器启动逻辑统一

### 函数重复修复
- [ ] 识别所有重复函数
- [ ] 提取公共函数到适当模块
- [ ] 更新所有调用点
- [ ] 验证功能正确性

### 测试重复修复
- [ ] 创建 tests/common/mod.rs 公共测试工具
- [ ] 提取重复的测试设置逻辑
- [ ] 重构所有测试文件
- [ ] 验证测试仍然通过

### 配置重复修复
- [ ] 统一 Cargo.toml 依赖管理
- [ ] 使用 workspace 管理多项目
- [ ] 消除重复依赖声明
- [ ] 验证编译正常

## 🔍 修复验证
- [ ] 运行 ./detect-code-duplication.sh 无错误
- [ ] 运行 ./detect-config-duplication.sh 无错误  
- [ ] 所有测试通过
- [ ] 编译无警告
- [ ] 功能验证正常

## ⏰ 修复时间限制
**必须在开始开发前完成所有修复任务，否则禁止继续开发**
EOF
    
    echo "📋 修复任务清单已创建: $checklist_file"
    echo "🚫 必须完成所有任务才能继续开发"
}

create_fix_checklist

# 提供自动修复脚本
echo "🤖 提供自动修复脚本..."

cat > auto-fix-duplication.sh << 'EOF'
#!/bin/bash
echo "🤖 开始自动修复代码重复..."

# 1. 创建公共启动模块
mkdir -p src/common
cat > src/common/bootstrap.rs << 'BOOTSTRAP_EOF'
//! 公共应用启动模块
//! 统一处理命令行参数、日志初始化、配置加载等

use clap::Parser;
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum BootstrapError {
    ConfigError(String),
    LogError(String),
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            BootstrapError::ConfigError(msg) => write!(f, "配置错误: {}", msg),
            BootstrapError::LogError(msg) => write!(f, "日志错误: {}", msg),
        }
    }
}

impl Error for BootstrapError {}

/// 应用启动器 - 统一处理所有应用的启动逻辑
pub struct AppBootstrap;

impl AppBootstrap {
    pub fn new() -> Self {
        Self
    }
    
    /// 初始化日志系统
    pub fn init_logging(&self) -> Result<(), BootstrapError> {
        env_logger::init();
        log::info!("日志系统初始化完成");
        Ok(())
    }
    
    /// 设置信号处理
    pub fn setup_signals(&self) -> Result<(), BootstrapError> {
        // 统一的信号处理逻辑
        log::info!("信号处理设置完成");
        Ok(())
    }
    
    /// 解析命令行参数并加载配置
    pub fn parse_args_and_config<T, C>(&self) -> Result<(T, C), BootstrapError> 
    where 
        T: Parser,
        C: Default, // 简化示例，实际应该有配置加载trait
    {
        let args = T::parse();
        let config = C::default(); // 实际应该根据args加载配置
        
        log::info!("参数解析和配置加载完成");
        Ok((args, config))
    }
    
    /// 完整的启动流程
    pub fn bootstrap<T, C>(&self) -> Result<(T, C), BootstrapError>
    where 
        T: Parser,
        C: Default,
    {
        self.init_logging()?;
        self.setup_signals()?;
        self.parse_args_and_config()
    }
}

impl Default for AppBootstrap {
    fn default() -> Self {
        Self::new()
    }
}
BOOTSTRAP_EOF

# 2. 创建公共服务器启动trait
cat > src/common/server_bootstrap.rs << 'SERVER_EOF'
//! 公共服务器启动模块
//! 统一处理服务器的绑定、配置、启动逻辑

use std::net::{UdpSocket, TcpListener, SocketAddr};
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum ServerError {
    BindError(String),
    ConfigError(String),
    RuntimeError(String),
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ServerError::BindError(msg) => write!(f, "绑定错误: {}", msg),
            ServerError::ConfigError(msg) => write!(f, "配置错误: {}", msg),
            ServerError::RuntimeError(msg) => write!(f, "运行时错误: {}", msg),
        }
    }
}

impl Error for ServerError {}

/// 服务器启动统一接口
pub trait ServerBootstrap {
    type Config;
    
    /// 绑定socket
    fn bind_socket(&self, config: &Self::Config) -> Result<UdpSocket, ServerError>;
    
    /// 配置socket选项
    fn configure_socket(&self, socket: &UdpSocket) -> Result<(), ServerError> {
        socket.set_nonblocking(true)
            .map_err(|e| ServerError::ConfigError(e.to_string()))?;
        Ok(())
    }
    
    /// 运行服务器主循环
    fn run_server_loop(&self, socket: UdpSocket) -> Result<(), ServerError>;
    
    /// 统一的启动流程
    fn start(&self, config: Self::Config) -> Result<(), ServerError> {
        log::info!("开始启动服务器...");
        
        let socket = self.bind_socket(&config)?;
        log::info!("Socket绑定成功");
        
        self.configure_socket(&socket)?;
        log::info!("Socket配置完成");
        
        self.run_server_loop(socket)?;
        Ok(())
    }
}

/// UDP服务器启动辅助函数
pub fn bind_udp_socket(addr: &SocketAddr) -> Result<UdpSocket, ServerError> {
    UdpSocket::bind(addr)
        .map_err(|e| ServerError::BindError(format!("无法绑定UDP socket到 {}: {}", addr, e)))
}

/// TCP服务器启动辅助函数  
pub fn bind_tcp_listener(addr: &SocketAddr) -> Result<TcpListener, ServerError> {
    TcpListener::bind(addr)
        .map_err(|e| ServerError::BindError(format!("无法绑定TCP listener到 {}: {}", addr, e)))
}
SERVER_EOF

# 3. 创建公共测试工具
mkdir -p tests/common
cat > tests/common/mod.rs << 'TEST_EOF'
//! 公共测试工具模块
//! 统一处理测试环境设置、数据准备、清理等

use std::path::PathBuf;
use tempfile::TempDir;

/// 测试环境配置
#[derive(Debug, Clone)]
pub struct TestConfig {
    pub temp_dir: PathBuf,
    pub log_level: String,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            temp_dir: std::env::temp_dir(),
            log_level: "debug".to_string(),
        }
    }
}

/// 测试环境管理器
pub struct TestEnvironment {
    pub config: TestConfig,
    pub temp_dir: TempDir,
}

impl TestEnvironment {
    /// 创建新的测试环境
    pub fn new() -> Self {
        let temp_dir = TempDir::new().expect("无法创建临时目录");
        let mut config = TestConfig::default();
        config.temp_dir = temp_dir.path().to_path_buf();
        
        // 初始化测试日志
        let _ = env_logger::builder()
            .filter_level(log::LevelFilter::Debug)
            .is_test(true)
            .try_init();
        
        Self { config, temp_dir }
    }
    
    /// 使用自定义配置
    pub fn with_config(mut self, config: TestConfig) -> Self {
        self.config = config;
        self
    }
    
    /// 获取临时文件路径
    pub fn temp_file(&self, name: &str) -> PathBuf {
        self.temp_dir.path().join(name)
    }
    
    /// 创建测试配置文件
    pub fn create_test_config_file(&self, content: &str) -> PathBuf {
        let config_path = self.temp_file("test_config.toml");
        std::fs::write(&config_path, content).expect("无法写入测试配置文件");
        config_path
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        // 自动清理，TempDir会自动删除
        log::debug!("测试环境清理完成");
    }
}

/// 测试工具函数
pub mod utils {
    use super::*;
    
    /// 等待条件满足
    pub fn wait_for_condition<F>(mut condition: F, timeout_ms: u64) -> bool 
    where 
        F: FnMut() -> bool,
    {
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < timeout_ms as u128 {
            if condition() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }
    
    /// 创建测试用的socket地址
    pub fn get_test_socket_addr() -> std::net::SocketAddr {
        "127.0.0.1:0".parse().expect("无效的测试地址")
    }
}
TEST_EOF

echo "✅ 自动修复完成！"
echo "📋 请检查生成的公共模块并更新现有代码"
EOF

chmod +x auto-fix-duplication.sh

echo "✅ 自动修复脚本已创建: auto-fix-duplication.sh"
echo "🚫 必须运行修复脚本并完成重构才能继续开发"
```

### 3. 修复验证检查
```bash
#!/bin/bash
echo "🔍 验证重复代码修复结果..."

verify_fix_completion() {
    echo "📋 检查修复完成情况..."
    
    # 检查是否创建了公共模块
    if [ ! -f "src/common/bootstrap.rs" ]; then
        echo "❌ 缺少公共启动模块 src/common/bootstrap.rs"
        return 1
    fi
    
    if [ ! -f "src/common/server_bootstrap.rs" ]; then
        echo "❌ 缺少公共服务器模块 src/common/server_bootstrap.rs"
        return 1
    fi
    
    # 检查main.rs文件是否使用了AppBootstrap
    main_files_fixed=0
    find . -name "main.rs" | while read main_file; do
        if grep -q "AppBootstrap" "$main_file"; then
            echo "✅ $main_file 已使用AppBootstrap"
            main_files_fixed=$((main_files_fixed + 1))
        else
            echo "❌ $main_file 仍包含重复启动逻辑"
            return 1
        fi
    done
    
    # 检查服务器文件是否使用了ServerBootstrap
    find src/ -name "*.rs" | xargs grep -l "UdpSocket::bind\|TcpListener::bind" | \
    while read server_file; do
        if grep -q "ServerBootstrap" "$server_file"; then
            echo "✅ $server_file 已使用ServerBootstrap"
        else
            echo "❌ $server_file 仍包含重复服务器逻辑"
            return 1
        fi
    done
    
    echo "✅ 重复代码修复验证通过"
    return 0
}

# 执行验证
if verify_fix_completion; then
    echo "🎉 代码重复修复完成，可以继续开发"
else
    echo "🚫 代码重复修复未完成，禁止继续开发"
    exit 1
fi
```

## 🎯 执行要求

**当检测到代码重复关键词时，AI必须：**

1. **立即停止当前开发活动**
2. **执行深度重复检测**
3. **生成详细的重复分析报告**
4. **提供自动修复脚本**
5. **创建修复任务清单**
6. **要求用户确认修复完成后才能继续**

---

**🔒 记住：代码重复是代码质量的头号敌人，必须零容忍！**
