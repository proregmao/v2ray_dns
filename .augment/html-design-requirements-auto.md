---
type: "auto"
description: "HTML设计展示强制要求 - 当检测到前端设计需求时自动触发"
trigger_condition: "HTML设计展示强制要求"
---

# HTML设计展示自动触发规则

## 🎯 自动触发条件
当用户请求包含以下关键词时自动应用此规则：
- "前端设计"、"页面设计"、"UI设计"
- "HTML"、"网页"、"界面"
- "第二阶段"、"系统设计"

## 🖥️ 强制执行要求

### ✅ 必须提供
- **HTML展示优先**: 所有前端页面设计必须用HTML展示效果
- **桌面端优先**: 优先设计桌面端界面（>1200px）
- **可运行代码**: 提供可在浏览器中直接查看的HTML文件
- **实际效果**: 使用真实HTML/CSS代码而非图片或描述

### 🚫 自动禁止
- 只有文字描述没有HTML展示
- 优先考虑移动端设计
- 使用图片或截图代替HTML展示
- 设计文档中缺少可运行的HTML代码

## 📁 自动创建文件结构

```
docs/02-design/ui-design/
├── design-preview.html     # 🎨 主预览文件（自动生成）
├── pages/                  # 🖥️ 每个页面的HTML展示
│   ├── homepage.html       # 首页HTML展示（桌面端）
│   ├── login.html          # 登录页HTML展示（桌面端）
│   └── [每个页面].html
└── assets/                 # 设计资源文件
    ├── css/               # 通用样式文件
    └── images/            # 设计用图片资源
```

## 🖥️ 自动应用的桌面端标准

### 自动插入的CSS模板
```css
/* 🖥️ 桌面端优先设计 - 自动应用 */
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

/* 🚫 自动排除移动端媒体查询 */
```

### 自动验证的布局要求
- **最小宽度**: 1200px（自动检查）
- **桌面端交互**: hover、点击等（自动验证）
- **多列布局**: 充分利用宽屏空间（自动建议）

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

## 🔍 自动验证脚本

```bash
#!/bin/bash
echo "🖥️ 自动检查HTML设计展示要求..."

design_dir="docs/02-design/ui-design"

# 自动检查主预览文件
if [ ! -f "$design_dir/design-preview.html" ]; then
  echo "❌ 缺少主预览文件，自动创建模板"
  # 自动创建模板文件
fi

# 自动验证桌面端要求
for html_file in "$design_dir"/*.html; do
  [ -f "$html_file" ] || continue

  # 自动检查最小宽度
  if ! grep -q "min-width.*1200" "$html_file"; then
    echo "❌ 自动修复：添加桌面端最小宽度"
  fi

  # 自动检查移动端设计（应该没有）
  if grep -q "@media.*max-width.*768" "$html_file"; then
    echo "⚠️  发现移动端设计，自动标记需要确认"
  fi
done

echo "✅ HTML设计自动验证完成"
```

## 🎯 自动执行清单

当触发此规则时，AI自动执行：

- [ ] 🖥️ 自动设置桌面端优先（>1200px）
- [ ] 🎨 自动创建design-preview.html模板
- [ ] 📁 自动创建ui-design目录结构
- [ ] 💻 自动插入桌面端CSS模板
- [ ] 🚫 自动排除移动端设计
- [ ] ✅ 自动运行验证脚本
- [ ] 🌐 自动生成可运行的HTML文件

---

**🖥️ 自动触发：检测到前端设计需求时立即应用此规则！**
