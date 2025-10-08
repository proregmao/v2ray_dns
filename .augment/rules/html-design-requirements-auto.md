---
type: "auto"
description: "HTML设计展示自动触发 - 检测到HTML设计关键词时自动执行"
trigger_condition: "HTML设计|前端设计|UI设计"
triggered_by: ["User Guidelines"]
---

# HTML设计展示自动触发

## 🎯 自动触发条件
当检测到以下关键词时自动触发：
- "HTML设计"、"前端设计"、"UI设计"
- 由 User Guidelines 触发

## 🖥️ 核心原则

### ✅ 前端项目强制要求
- **完整交互演示**: 所有前端页面必须有完整的可交互演示系统
- **真实数据模拟**: 使用真实的数据结构和API响应格式
- **桌面端优先**: 优先设计桌面端界面（>1200px）
- **可运行代码**: 提供可在浏览器中直接查看和交互的HTML文件
- **统一数据字段**: 严格按照命名词典使用统一的字段名和类型
- **项目结构**: 前端文件必须放在`frontend/`目录中

### 🏗️ 前后端项目结构要求
```
项目根目录/
├── frontend/           # 前端代码目录
│   ├── src/
│   ├── public/
│   └── package.json
├── backend/            # 后端代码目录
│   ├── src/
│   ├── tests/
│   └── package.json
└── docs/              # 文档目录
    ├── 01-requirements/
    ├── 02-design/
    └── ...
```

### 🔄 前后端数据流验证规范
1. **前端验证**: 实际填写表单，检查数据收集和绑定
2. **API验证**: 发送真实HTTP请求，验证请求响应
3. **后端验证**: 添加日志输出，检查实际接收内容
4. **数据库验证**: 执行实际操作，查询验证数据存储

### 🎭 前端测试规范
- **端到端测试**: 使用Playwright等工具测试完整用户流程
- **组件测试**: 测试单个组件的功能和交互
- **集成测试**: 测试前后端数据交互

### 🚫 禁止行为
- 只有文字描述没有HTML展示
- 优先考虑移动端设计
- 使用图片或截图代替HTML展示
- 设计文档中缺少可运行的HTML代码

## 📁 完整交互演示系统结构

```
docs/02-design/ui-design/
├── index.html              # 🎨 主演示入口（包含所有页面导航）
├── pages/                  # 🖥️ 每个页面的完整交互演示
│   ├── login.html          # 登录页面（可交互表单）
│   ├── dashboard.html      # 仪表板（实时数据展示）
│   ├── user-management.html # 用户管理（CRUD操作演示）
│   └── [每个页面].html
├── assets/                 # 演示系统资源
│   ├── css/
│   │   ├── common.css      # 通用样式
│   │   └── components.css  # 组件样式
│   ├── js/
│   │   ├── mock-data.js    # 模拟数据（使用统一字段名）
│   │   ├── api-client.js   # 模拟API客户端
│   │   └── interactions.js # 交互逻辑
│   └── data/
│       ├── users.json      # 用户数据（统一字段格式）
│       └── devices.json    # 设备数据（统一字段格式）
└── README.md               # 演示系统使用说明
```

## 🖥️ 桌面端设计标准

### 强制CSS要求
每个HTML文件必须包含：

```css
/* 🖥️ 桌面端优先设计 */
body {
    min-width: 1200px; /* 强制最小宽度 */
    font-family: 'PingFang SC', 'Microsoft YaHei', sans-serif;
    margin: 0;
    padding: 0;
}

.container {
    max-width: 1400px; /* 最佳显示宽度 */
    margin: 0 auto;
    padding: 20px;
}

/* 🚫 默认不包含移动端媒体查询 */
/* 除非特别说明需要移动端 */
```

### 布局要求
- **最小宽度**: 1200px
- **最佳宽度**: 1400px - 1600px
- **多列布局**: 充分利用宽屏空间
- **固定导航**: 侧边栏和顶部导航固定
- **完整功能**: 显示所有功能和操作
- **丰富交互**: 支持hover、点击等桌面端交互

## 🎨 主预览文件模板

`design-preview.html` 文件模板：

```html
<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>项目UI设计预览 - 桌面端优先</title>
    <style>
        /* 🖥️ 桌面端优先设计 */
        body { 
            font-family: 'PingFang SC', 'Microsoft YaHei', sans-serif; 
            margin: 0; 
            padding: 20px; 
            background: #f5f5f5; 
            min-width: 1200px; /* 强制桌面端最小宽度 */
        }
        .container { max-width: 1400px; margin: 0 auto; }
        .header { text-align: center; margin-bottom: 40px; }
        .page-section { 
            background: white; 
            margin-bottom: 30px; 
            padding: 20px; 
            border-radius: 8px; 
            box-shadow: 0 2px 8px rgba(0,0,0,0.1); 
        }
        .page-title { color: #1890ff; border-bottom: 2px solid #1890ff; padding-bottom: 10px; }
        
        /* 🎨 实际页面展示区域 */
        .page-demo { 
            border: 1px solid #d9d9d9; 
            margin: 15px 0; 
            background: white; 
            min-height: 600px; /* 桌面端标准高度 */
            position: relative;
            overflow: hidden;
        }
        
        .demo-iframe { 
            width: 100%; 
            height: 600px; 
            border: none; 
            background: white; 
        }
        
        /* 🖥️ 桌面端标识 */
        .desktop-badge {
            background: #52c41a;
            color: white;
            padding: 4px 8px;
            border-radius: 4px;
            font-size: 12px;
            margin-left: 10px;
        }
    </style>
</head>
<body>
    <div class="container">
        <div class="header">
            <h1>🖥️ 项目UI设计预览 - 桌面端优先</h1>
            <p>所有页面设计的HTML实际展示效果（最小宽度：1200px）</p>
        </div>

        <!-- 每个页面的HTML展示 -->
        <div class="page-section">
            <h2 class="page-title">
                首页设计 
                <span class="desktop-badge">桌面端</span>
            </h2>
            <div class="page-demo">
                <iframe src="./pages/homepage.html" class="demo-iframe"></iframe>
            </div>
        </div>

        <!-- 更多页面... -->
    </div>
</body>
</html>
```

## 🔍 验证检查脚本

```bash
#!/bin/bash
echo "🖥️ 检查HTML设计展示要求..."

design_dir="docs/02-design/page-designs"

# 检查主预览文件
if [ ! -f "$design_dir/design-preview.html" ]; then
  echo "❌ 缺少主预览文件: design-preview.html"
  exit 1
fi

# 检查pages目录
if [ ! -d "$design_dir/pages" ]; then
  echo "❌ 缺少HTML展示目录: pages/"
  exit 1
fi

# 检查每个HTML文件的桌面端要求
for html_file in "$design_dir/pages"/*.html; do
  [ -f "$html_file" ] || continue
  
  echo "检查: $(basename "$html_file")"
  
  # 检查最小宽度
  if ! grep -q "min-width.*1200" "$html_file"; then
    echo "❌ 缺少桌面端最小宽度要求"
  fi
  
  # 检查移动端设计（应该没有）
  if grep -q "@media.*max-width.*768" "$html_file"; then
    echo "⚠️  包含移动端设计，请确认是否必要"
  fi
  
  # 检查可运行性
  if ! grep -q "<!DOCTYPE html>" "$html_file"; then
    echo "❌ 不是有效的HTML文件"
  fi
done

echo "✅ HTML设计展示检查完成"
```

## 🎯 AI执行清单

在第二阶段系统设计时，AI必须：

- [ ] 🖥️ 优先设计桌面端界面（>1200px）
- [ ] 🎨 创建design-preview.html主预览文件
- [ ] 📁 在pages/目录下创建每个页面的独立HTML文件
- [ ] 💻 确保所有HTML文件包含桌面端设计要求
- [ ] 🚫 默认不设计移动端，除非特别说明
- [ ] ✅ 运行验证脚本确认HTML完整性
- [ ] 🌐 提供可在浏览器中直接查看的效果
- [ ] 📐 使用实际HTML/CSS代码展示布局

## 🎯 **完整交互演示要求**

### 1. 统一数据格式要求
```javascript
// assets/data/users.json - 必须使用统一字段名
[
  {
    "userId": "user_001",           // 统一字段名
    "username": "张三",             // 统一字段名
    "userEmail": "zhangsan@example.com", // 统一字段名
    "userStatus": "active",         // 统一状态值
    "createdAt": "2024-01-01T00:00:00Z", // ISO格式
    "updatedAt": "2024-01-01T00:00:00Z"  // ISO格式
  }
]
```

### 2. 可交互功能要求
```javascript
// assets/js/interactions.js - 必须实现的交互功能
const demoInteractions = {
  // 表单提交演示
  handleFormSubmit: (formData) => {
    console.log('提交数据:', formData);
    // 模拟API调用和响应
  },

  // 数据列表操作演示
  handleDataOperation: (action, data) => {
    switch(action) {
      case 'create': // 创建操作演示
      case 'update': // 更新操作演示
      case 'delete': // 删除操作演示
    }
  }
};
```

---

**🔒 记住：完整的可交互演示系统是确保前后端数据一致性的基础！**
