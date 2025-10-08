---
type: "always_apply"
description: "变量命名一致性强制规则 - User Guidelines的强制补充，确保命名统一"
priority: 5
triggers: ["manual:development-optimization"]
---

# 变量命名一致性强制规则

## 🎯 作为User Guidelines的强制补充

**本规则强制执行User Guidelines中的数据字段命名统一原则**

### 触发下层规则
- 📖 **手动参考**: `development-optimization-manual.md` - 详细命名规范指导

## 🚨 核心问题：变量名前后不一致

**变量名不一致是代码维护的噩梦！必须通过强制规范和自动检查彻底解决！**

## 🎯 一致性原则

### 1. 全局命名和类型统一词典
```typescript
// naming-dictionary.ts - 全局命名和类型词典
export const NAMING_DICTIONARY = {
  USER: {
    entity: 'user',
    id: 'userId',           // 类型: string
    name: 'username',       // 类型: string
    email: 'userEmail',     // 类型: string
    status: 'userStatus',   // 类型: 'active' | 'inactive'
    createdAt: 'createdAt', // 类型: Date | string (ISO)
    updatedAt: 'updatedAt'  // 类型: Date | string (ISO)
  },
  DEVICE: {
    entity: 'device',
    id: 'deviceId',         // 类型: string
    name: 'deviceName',     // 类型: string
    type: 'deviceType',     // 类型: string
    status: 'deviceStatus', // 类型: 'online' | 'offline'
    ip: 'deviceIp',         // 类型: string
    port: 'devicePort'      // 类型: number
  }
} as const;

// 强制类型定义
export interface UserEntity {
  userId: string;
  username: string;
  userEmail: string;
  userStatus: 'active' | 'inactive';
  createdAt: string; // ISO格式
  updatedAt: string; // ISO格式
}

export interface DeviceEntity {
  deviceId: string;
  deviceName: string;
  deviceType: string;
  deviceStatus: 'online' | 'offline';
  deviceIp: string;
  devicePort: number;
}
```

### 2. 强制使用命名词典
```typescript
// ✅ 正确：使用命名词典
import { NAMING_DICTIONARY } from './naming-dictionary';

interface User {
  [NAMING_DICTIONARY.USER.id]: string;
  [NAMING_DICTIONARY.USER.name]: string;
  [NAMING_DICTIONARY.USER.email]: string;
}

// ❌ 错误：随意命名
interface User {
  id: string;        // 应该用 userId
  name: string;      // 应该用 username  
  mail: string;      // 应该用 userEmail
}
```

## 🔍 强制一致性检查机制

### 1. 跨文件字段一致性检查
```bash
#!/bin/bash
# check-field-consistency.sh

echo "🔍 检查跨文件字段名和类型一致性..."

# 检查前后端接口字段一致性
frontend_fields=$(find frontend/src -name "*.ts" -o -name "*.tsx" | xargs grep -o "userId\|username\|userEmail" | sort | uniq)
backend_fields=$(find backend/src -name "*.ts" -o -name "*.js" | xargs grep -o "userId\|username\|userEmail" | sort | uniq)

# 检查数据库字段一致性
db_fields=$(find . -name "*.sql" -o -name "*migration*" | xargs grep -o "user_id\|user_name\|user_email" | sort | uniq)

if [ -n "$db_fields" ]; then
    echo "❌ 数据库使用了下划线命名，应该统一为驼峰命名"
    echo "$db_fields"
    exit 1
fi

echo "✅ 跨文件字段一致性检查通过"
```

### 2. 类型一致性验证
```typescript
// type-consistency-check.ts
import { UserEntity, DeviceEntity } from './naming-dictionary';

// 强制类型检查函数
export const validateUserEntity = (user: any): user is UserEntity => {
  return (
    typeof user.userId === 'string' &&
    typeof user.username === 'string' &&
    typeof user.userEmail === 'string' &&
    ['active', 'inactive'].includes(user.userStatus) &&
    typeof user.createdAt === 'string' &&
    typeof user.updatedAt === 'string'
  );
};

export const validateDeviceEntity = (device: any): device is DeviceEntity => {
  return (
    typeof device.deviceId === 'string' &&
    typeof device.deviceName === 'string' &&
    typeof device.deviceType === 'string' &&
    ['online', 'offline'].includes(device.deviceStatus) &&
    typeof device.deviceIp === 'string' &&
    typeof device.devicePort === 'number'
  );
};
```

## 🎯 AI执行要求

### 1. 开发前必须执行
```bash
# AI开发任何功能前必须执行
./check-naming-consistency.sh

# 检查命名词典
cat src/naming-dictionary.ts

# 确认变量命名规范
echo "确认使用统一的变量命名规范"
```

### 2. 违规检测和修复
```bash
# AI发现命名不一致时必须执行
echo "❌ 发现变量命名不一致问题"
echo "🔧 正在修复命名不一致..."

# 自动修复常见问题
sed -i 's/user_id/userId/g' src/**/*.ts
sed -i 's/user_name/username/g' src/**/*.ts
sed -i 's/user_email/userEmail/g' src/**/*.ts

# 重新验证
./check-naming-consistency.sh
```

---

**🔒 记住：一致的命名是代码可维护性的基础！**
