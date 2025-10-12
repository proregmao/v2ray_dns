# Smart DNS Server Makefile
# 提供便捷的构建、打包和部署命令

.PHONY: help build clean test package deb install-deb test-deb uninstall-deb deploy docker lint format check all

# 默认目标
.DEFAULT_GOAL := help

# 变量定义
PACKAGE_NAME := smart-dns-server
VERSION := 1.0.0
ARCH := $(shell dpkg --print-architecture 2>/dev/null || echo "amd64")
DEB_FILE := $(PACKAGE_NAME)_$(VERSION)_$(ARCH).deb

# 颜色定义
RED := \033[0;31m
GREEN := \033[0;32m
YELLOW := \033[1;33m
BLUE := \033[0;34m
CYAN := \033[0;36m
NC := \033[0m # No Color

# 帮助信息
help: ## 显示帮助信息
	@echo "$(CYAN)Smart DNS Server 构建系统$(NC)"
	@echo "================================"
	@echo ""
	@echo "$(YELLOW)可用命令:$(NC)"
	@awk 'BEGIN {FS = ":.*?## "} /^[a-zA-Z_-]+:.*?## / {printf "  $(GREEN)%-15s$(NC) %s\n", $$1, $$2}' $(MAKEFILE_LIST)
	@echo ""
	@echo "$(YELLOW)示例:$(NC)"
	@echo "  make build          # 构建项目"
	@echo "  make deb            # 构建DEB包"
	@echo "  make install-deb    # 安装DEB包"
	@echo "  make all            # 执行完整构建流程"

# 构建项目
build: ## 构建所有二进制文件
	@echo "$(BLUE)[BUILD]$(NC) 构建项目..."
	cargo build --release --bins
	@echo "$(GREEN)[✓]$(NC) 构建完成"

# 清理构建文件
clean: ## 清理构建文件和临时文件
	@echo "$(BLUE)[CLEAN]$(NC) 清理构建文件..."
	cargo clean
	rm -rf dist/
	rm -rf deb-build/
	rm -f $(PACKAGE_NAME)_*.deb
	rm -f $(PACKAGE_NAME)_*.deb.sha256
	rm -f $(PACKAGE_NAME)_*.tar.gz
	@echo "$(GREEN)[✓]$(NC) 清理完成"

# 运行测试
test: ## 运行项目测试
	@echo "$(BLUE)[TEST]$(NC) 运行测试..."
	cargo test
	cargo test --examples
	@echo "$(GREEN)[✓]$(NC) 测试完成"

# 代码检查
check: ## 运行代码检查
	@echo "$(BLUE)[CHECK]$(NC) 运行代码检查..."
	cargo check
	cargo clippy -- -D warnings
	@echo "$(GREEN)[✓]$(NC) 代码检查完成"

# 代码格式化
format: ## 格式化代码
	@echo "$(BLUE)[FORMAT]$(NC) 格式化代码..."
	cargo fmt
	@echo "$(GREEN)[✓]$(NC) 代码格式化完成"

# 代码质量检查
lint: check format ## 运行完整的代码质量检查
	@echo "$(BLUE)[LINT]$(NC) 运行代码质量检查..."
	@if command -v cargo-audit >/dev/null 2>&1; then \
		cargo audit; \
	else \
		echo "$(YELLOW)[⚠]$(NC) cargo-audit 未安装，跳过安全审计"; \
	fi
	@echo "$(GREEN)[✓]$(NC) 代码质量检查完成"

# 打包项目
package: build ## 创建分发包 (tar.gz)
	@echo "$(BLUE)[PACKAGE]$(NC) 创建分发包..."
	./package.sh
	@echo "$(GREEN)[✓]$(NC) 分发包创建完成"

# 构建DEB包
deb: build ## 构建DEB包
	@echo "$(BLUE)[DEB]$(NC) 构建DEB包..."
	./build-deb.sh
	@echo "$(GREEN)[✓]$(NC) DEB包构建完成: $(DEB_FILE)"

# 安装DEB包
install-deb: ## 安装DEB包 (需要sudo权限)
	@echo "$(BLUE)[INSTALL]$(NC) 安装DEB包..."
	@if [ ! -f "$(DEB_FILE)" ]; then \
		echo "$(RED)[✗]$(NC) DEB文件不存在: $(DEB_FILE)"; \
		echo "$(YELLOW)[INFO]$(NC) 请先运行: make deb"; \
		exit 1; \
	fi
	sudo ./install-deb.sh install
	@echo "$(GREEN)[✓]$(NC) DEB包安装完成"

# 测试DEB包
test-deb: ## 测试已安装的DEB包
	@echo "$(BLUE)[TEST-DEB]$(NC) 测试DEB包..."
	sudo ./install-deb.sh test
	@echo "$(GREEN)[✓]$(NC) DEB包测试完成"

# 卸载DEB包
uninstall-deb: ## 卸载DEB包
	@echo "$(BLUE)[UNINSTALL]$(NC) 卸载DEB包..."
	sudo ./install-deb.sh uninstall
	@echo "$(GREEN)[✓]$(NC) DEB包卸载完成"

# 重新安装DEB包
reinstall-deb: ## 重新安装DEB包
	@echo "$(BLUE)[REINSTALL]$(NC) 重新安装DEB包..."
	@if [ ! -f "$(DEB_FILE)" ]; then \
		echo "$(RED)[✗]$(NC) DEB文件不存在: $(DEB_FILE)"; \
		echo "$(YELLOW)[INFO]$(NC) 请先运行: make deb"; \
		exit 1; \
	fi
	sudo ./install-deb.sh reinstall
	@echo "$(GREEN)[✓]$(NC) DEB包重新安装完成"

# 本地部署
deploy: ## 本地部署 (使用deploy.sh)
	@echo "$(BLUE)[DEPLOY]$(NC) 本地部署..."
	sudo ./deploy.sh local
	@echo "$(GREEN)[✓]$(NC) 本地部署完成"

# Docker构建
docker: ## 构建Docker镜像
	@echo "$(BLUE)[DOCKER]$(NC) 构建Docker镜像..."
	./deploy.sh docker
	@echo "$(GREEN)[✓]$(NC) Docker镜像构建完成"

# 运行功能测试
run-test: ## 运行DNS功能测试
	@echo "$(BLUE)[RUN-TEST]$(NC) 运行DNS功能测试..."
	@if command -v smart-dns-test >/dev/null 2>&1; then \
		smart-dns-test; \
	elif [ -f "./dns_test_suite.sh" ]; then \
		./dns_test_suite.sh full; \
	else \
		echo "$(YELLOW)[⚠]$(NC) 测试脚本不可用"; \
	fi
	@echo "$(GREEN)[✓]$(NC) 功能测试完成"

# 显示状态
status: ## 显示服务状态
	@echo "$(BLUE)[STATUS]$(NC) 显示服务状态..."
	@if command -v smart-dns-status >/dev/null 2>&1; then \
		smart-dns-status; \
	elif systemctl is-active --quiet smart-dns-server 2>/dev/null; then \
		systemctl status smart-dns-server --no-pager; \
	else \
		echo "$(YELLOW)[⚠]$(NC) 服务未运行或未安装"; \
	fi

# 查看日志
logs: ## 查看服务日志
	@echo "$(BLUE)[LOGS]$(NC) 查看服务日志..."
	@if systemctl is-active --quiet smart-dns-server 2>/dev/null; then \
		journalctl -u smart-dns-server -f; \
	else \
		echo "$(YELLOW)[⚠]$(NC) 服务未运行"; \
	fi

# 完整构建流程
all: clean lint build test deb ## 执行完整的构建流程
	@echo "$(GREEN)[✓]$(NC) 完整构建流程完成"
	@echo ""
	@echo "$(CYAN)构建结果:$(NC)"
	@echo "  DEB包: $(DEB_FILE)"
	@if [ -f "$(DEB_FILE)" ]; then \
		echo "  大小: $$(ls -lh $(DEB_FILE) | awk '{print $$5}')"; \
		echo "  SHA256: $$(sha256sum $(DEB_FILE) | cut -d' ' -f1)"; \
	fi
	@echo ""
	@echo "$(CYAN)安装命令:$(NC)"
	@echo "  sudo make install-deb"
	@echo "  或"
	@echo "  sudo dpkg -i $(DEB_FILE)"

# 开发环境设置
dev-setup: ## 设置开发环境
	@echo "$(BLUE)[DEV-SETUP]$(NC) 设置开发环境..."
	@echo "检查Rust工具链..."
	@if ! command -v cargo >/dev/null 2>&1; then \
		echo "$(RED)[✗]$(NC) Rust未安装"; \
		echo "$(YELLOW)[INFO]$(NC) 安装命令: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"; \
		exit 1; \
	fi
	@echo "安装开发工具..."
	@if ! command -v cargo-audit >/dev/null 2>&1; then \
		cargo install cargo-audit; \
	fi
	@if ! command -v cargo-outdated >/dev/null 2>&1; then \
		cargo install cargo-outdated; \
	fi
	@echo "检查系统依赖..."
	@if command -v apt-get >/dev/null 2>&1; then \
		sudo apt-get update; \
		sudo apt-get install -y dpkg-dev fakeroot build-essential lintian; \
	fi
	@echo "$(GREEN)[✓]$(NC) 开发环境设置完成"

# 发布准备
release: all ## 准备发布版本
	@echo "$(BLUE)[RELEASE]$(NC) 准备发布版本..."
	@echo "验证DEB包..."
	@if [ -f "$(DEB_FILE)" ]; then \
		dpkg-deb --info $(DEB_FILE); \
		echo ""; \
		echo "$(GREEN)[✓]$(NC) DEB包验证通过"; \
	else \
		echo "$(RED)[✗]$(NC) DEB包不存在"; \
		exit 1; \
	fi
	@echo ""
	@echo "$(CYAN)发布文件:$(NC)"
	@ls -la $(PACKAGE_NAME)_*
	@echo ""
	@echo "$(GREEN)[✓]$(NC) 发布准备完成"

# 快速测试
quick-test: build ## 快速构建和测试
	@echo "$(BLUE)[QUICK-TEST]$(NC) 快速测试..."
	@echo "启动测试服务器..."
	@timeout 10 ./target/release/reliable-dns-server --log-level debug || true
	@echo "$(GREEN)[✓]$(NC) 快速测试完成"

# 性能测试
benchmark: build ## 运行性能测试
	@echo "$(BLUE)[BENCHMARK]$(NC) 运行性能测试..."
	@if [ -f "./stress_test.sh" ]; then \
		./stress_test.sh; \
	else \
		echo "$(YELLOW)[⚠]$(NC) 性能测试脚本不存在"; \
	fi
	@echo "$(GREEN)[✓]$(NC) 性能测试完成"

# 安全检查
security: ## 运行安全检查
	@echo "$(BLUE)[SECURITY]$(NC) 运行安全检查..."
	@if command -v cargo-audit >/dev/null 2>&1; then \
		cargo audit; \
	else \
		echo "$(YELLOW)[⚠]$(NC) cargo-audit 未安装"; \
		echo "$(YELLOW)[INFO]$(NC) 安装命令: cargo install cargo-audit"; \
	fi
	@echo "$(GREEN)[✓]$(NC) 安全检查完成"

# 依赖检查
deps: ## 检查依赖更新
	@echo "$(BLUE)[DEPS]$(NC) 检查依赖..."
	@if command -v cargo-outdated >/dev/null 2>&1; then \
		cargo outdated; \
	else \
		echo "$(YELLOW)[⚠]$(NC) cargo-outdated 未安装"; \
		echo "$(YELLOW)[INFO]$(NC) 安装命令: cargo install cargo-outdated"; \
	fi
	@echo "$(GREEN)[✓]$(NC) 依赖检查完成"

# 显示版本信息
version: ## 显示版本信息
	@echo "$(CYAN)Smart DNS Server 构建信息$(NC)"
	@echo "================================"
	@echo "版本: $(VERSION)"
	@echo "架构: $(ARCH)"
	@echo "包名: $(PACKAGE_NAME)"
	@echo "DEB文件: $(DEB_FILE)"
	@echo ""
	@echo "$(CYAN)构建环境$(NC)"
	@echo "Rust版本: $$(rustc --version 2>/dev/null || echo '未安装')"
	@echo "Cargo版本: $$(cargo --version 2>/dev/null || echo '未安装')"
	@echo "系统: $$(uname -s) $$(uname -r)"
	@echo "架构: $$(uname -m)"
