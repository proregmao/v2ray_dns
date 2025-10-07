# v2rayN DNS分流算法技术规范

## 📋 概述

本文档详细描述了如何将v2rayN的DNS分流算法集成到AdGuardHome中，实现智能DNS分流功能。

## 🧠 v2rayN DNS分流算法核心原理

### 1. 算法架构概览

```
┌─────────────────┐    ┌──────────────────┐    ┌─────────────────┐
│   DNS Query     │───▶│  Domain Classifier │───▶│  Upstream DNS   │
│   (用户请求)     │    │   (域名分类器)     │    │   (上游DNS)     │
└─────────────────┘    └──────────────────┘    └─────────────────┘
                                │
                                ▼
                       ┌──────────────────┐
                       │   GeoSite DB     │
                       │   (地理位置库)    │
                       └──────────────────┘
                                │
                                ▼
                       ┌──────────────────┐
                       │ Expected IP      │
                       │ Validator        │
                       │ (期望IP验证器)    │
                       └──────────────────┘
```

### 2. 域名分类算法 (基于v2rayN源码分析)

#### 分类规则优先级 (从高到低)
1. **用户自定义规则** - 最高优先级
2. **精确域名匹配** - `domain:example.com`
3. **GeoSite地理标识** - `geosite:cn`, `geosite:geolocation-cn`
4. **域名后缀匹配** - `domain-suffix:.cn`
5. **关键词匹配** - `domain-keyword:baidu`
6. **正则表达式** - `domain-regex:.*\.cn$`
7. **默认规则** - 最低优先级

#### v2rayN分类示例 (来自实际源码)
```csharp
// V2rayDnsService.cs 中的分类逻辑
var directDomainList = new List<string>();
var directGeositeList = new List<string>();
var proxyDomainList = new List<string>();
var proxyGeositeList = new List<string>();

// 国内域名分类
directGeositeList.AddRange(new[] {
    "geosite:cn",                    // 中国大陆网站
    "geosite:geolocation-cn",        // 地理位置为中国的网站
    "geosite:tld-cn",                // .cn顶级域名
});

// 国外域名分类
proxyGeositeList.AddRange(new[] {
    "geosite:geolocation-!cn",       // 非中国地理位置
    "geosite:google",                // Google服务
    "geosite:youtube",               // YouTube服务
});
```

### 3. 期望IP验证算法 (基于v2rayN源码)

#### 验证流程
```go
// 基于v2rayN的ExpectedIP验证逻辑
type ExpectedIPValidator struct {
    expectedRanges map[string][]*net.IPNet
    geoIPDB       *geoip.Database
}

func (e *ExpectedIPValidator) ValidateResponse(domain string, ips []net.IP) ValidationResult {
    // 1. 获取域名的期望IP配置
    expectedIPs := e.getExpectedIPs(domain)
    if len(expectedIPs) == 0 {
        return ValidationResult{Valid: true, Reason: "No expected IP constraint"}
    }
    
    // 2. 验证每个返回的IP
    for _, ip := range ips {
        if e.isIPInExpectedRanges(ip, expectedIPs) {
            return ValidationResult{Valid: true, IP: ip}
        }
    }
    
    return ValidationResult{
        Valid: false, 
        Reason: "IP not in expected ranges",
        ExpectedRanges: expectedIPs,
        ActualIPs: ips,
    }
}

func (e *ExpectedIPValidator) getExpectedIPs(domain string) []string {
    // 根据域名分类获取期望IP
    if e.isDomesticDomain(domain) {
        return []string{"geoip:cn"}  // 国内域名期望中国IP
    }
    if e.isForeignDomain(domain) {
        return []string{"geoip:!cn"} // 国外域名期望非中国IP
    }
    return nil
}
```

#### 期望IP配置示例 (来自v2rayN)
```yaml
# 基于v2rayN的期望IP配置
expected_ips:
  "geosite:cn": 
    - "geoip:cn"           # 中国网站期望返回中国IP
  "geosite:geolocation-!cn": 
    - "geoip:!cn"          # 国外网站期望返回国外IP
  "geosite:google":
    - "geoip:us"           # Google服务期望美国IP
    - "geoip:!cn"          # 或非中国IP
```

### 4. 多层DNS架构 (基于sing-box核心)

#### DNS服务器层级
```go
// 基于v2rayN的SingboxDnsService.cs实现
type DNSServerTags struct {
    FinalResolver    string // "final_resolver"    - 基础域名解析
    OutboundResolver string // "outbound_resolver" - 代理服务器域名解析
    DirectDNS        string // "direct_dns"        - 直连DNS
    RemoteDNS        string // "remote_dns"        - 远程DNS
    HostsDNS         string // "hosts_dns"         - 本地hosts
    FakeDNS          string // "fake_dns"          - FakeIP DNS
}

type DNSRule struct {
    Server   string   `json:"server"`
    Domain   []string `json:"domain,omitempty"`
    GeoSite  []string `json:"geosite,omitempty"`
    GeoIP    []string `json:"geoip,omitempty"`
    Strategy string   `json:"strategy,omitempty"`
}
```

#### DNS规则生成 (基于v2rayN算法)
```go
func GenerateDNSRules(config *DNSConfig) []DNSRule {
    var rules []DNSRule
    
    // 1. Hosts规则 (最高优先级)
    if len(config.HostsDomains) > 0 {
        rules = append(rules, DNSRule{
            Server: "hosts_dns",
            Domain: config.HostsDomains,
        })
    }
    
    // 2. 直连域名规则
    if len(config.DirectDomains) > 0 || len(config.DirectGeoSites) > 0 {
        rule := DNSRule{
            Server:   "direct_dns",
            Domain:   config.DirectDomains,
            GeoSite:  config.DirectGeoSites,
            Strategy: config.DirectStrategy,
        }
        // 添加期望IP验证
        if len(config.ExpectedIPs) > 0 {
            rule.GeoIP = config.ExpectedIPs
        }
        rules = append(rules, rule)
    }
    
    // 3. 代理域名规则
    if len(config.ProxyDomains) > 0 || len(config.ProxyGeoSites) > 0 {
        rules = append(rules, DNSRule{
            Server:   "remote_dns",
            Domain:   config.ProxyDomains,
            GeoSite:  config.ProxyGeoSites,
            Strategy: config.RemoteStrategy,
        })
    }
    
    return rules
}
```

### 5. FakeIP技术 (基于v2rayN实现)

#### FakeIP池管理
```go
// 基于v2rayN的FakeIP实现
type FakeIPPool struct {
    ipv4Range *net.IPNet // 198.18.0.0/15 (v2rayN标准)
    ipv6Range *net.IPNet // fc00::/18 (v2rayN标准)
    mapping   sync.Map   // domain -> fakeIP
    counter   uint32     // IP分配计数器
}

func NewFakeIPPool() *FakeIPPool {
    _, ipv4Range, _ := net.ParseCIDR("198.18.0.0/15")
    _, ipv6Range, _ := net.ParseCIDR("fc00::/18")
    
    return &FakeIPPool{
        ipv4Range: ipv4Range,
        ipv6Range: ipv6Range,
    }
}

func (f *FakeIPPool) GetFakeIP(domain string) net.IP {
    if ip, exists := f.mapping.Load(domain); exists {
        return ip.(net.IP)
    }
    
    // 分配新的FakeIP
    fakeIP := f.allocateNewIP()
    f.mapping.Store(domain, fakeIP)
    return fakeIP
}
```

#### FakeIP过滤列表 (来自v2rayN)
```go
// v2rayN的FakeIP过滤规则 (92个域名)
var FakeIPFilterList = []string{
    // 音乐服务
    "music.163.com",
    "*.music.163.com",
    "*.126.net",
    
    // 游戏服务
    "*.steamcontent.com",
    "*.steam-chat.com",
    
    // 本地域名
    "localhost",
    "*.local",
    "*.localhost",
    
    // 其他不适合FakeIP的域名...
}
```

## 🔧 在AdGuardHome中的集成方案

### 1. 模块扩展计划

#### dnsforward模块扩展
```go
// 在 internal/dnsforward/config.go 中添加
type SmartRoutingConfig struct {
    Enabled          bool     `yaml:"smart_routing_enabled"`
    DomesticDNS      []string `yaml:"domestic_dns"`
    ForeignDNS       []string `yaml:"foreign_dns"`
    ExpectedIPCheck  bool     `yaml:"expected_ip_check"`
    GeoSiteDataPath  string   `yaml:"geosite_data_path"`
    CustomRules      []CustomDNSRule `yaml:"custom_rules"`
    FakeIPEnabled    bool     `yaml:"fakeip_enabled"`
}

type CustomDNSRule struct {
    Pattern  string `yaml:"pattern"`
    Type     string `yaml:"type"`     // domain, geosite, regex
    DNS      string `yaml:"dns"`      // direct, remote
    Priority int    `yaml:"priority"`
}
```

#### 域名分类器实现
```go
// 新增 internal/dnsforward/classifier.go
type DomainClassifier struct {
    geoSiteDB    *geosite.Database
    customRules  []CustomDNSRule
    cache        *cache.Cache
}

func (d *DomainClassifier) ClassifyDomain(domain string) ClassificationResult {
    // 1. 检查缓存
    if result, exists := d.cache.Get(domain); exists {
        return result.(ClassificationResult)
    }
    
    // 2. 应用自定义规则 (最高优先级)
    if result := d.applyCustomRules(domain); result.Matched {
        d.cache.Set(domain, result, time.Hour)
        return result
    }
    
    // 3. 应用GeoSite规则
    if result := d.applyGeoSiteRules(domain); result.Matched {
        d.cache.Set(domain, result, time.Hour)
        return result
    }
    
    // 4. 默认规则
    return ClassificationResult{
        Domain:     domain,
        Type:       "default",
        DNSType:    "remote",
        Matched:    true,
    }
}
```

### 2. DNS处理流程集成

#### 扩展现有DNS处理流程
```go
// 在 internal/dnsforward/process.go 中扩展
func (s *Server) processSmartRouting(dctx *dnsContext) resultCode {
    if !s.conf.SmartRouting.Enabled {
        return resultCodeSuccess // 跳过智能分流
    }
    
    domain := dctx.proxyCtx.Req.Question[0].Name
    
    // 1. 域名分类
    classification := s.domainClassifier.ClassifyDomain(domain)
    
    // 2. 选择上游DNS
    upstreams := s.selectUpstreamsByClassification(classification)
    
    // 3. 并发查询
    responses := s.queryMultipleUpstreams(dctx, upstreams)
    
    // 4. 期望IP验证
    if s.conf.SmartRouting.ExpectedIPCheck {
        validResponse := s.validateExpectedIP(domain, responses, classification)
        if validResponse != nil {
            dctx.proxyCtx.Res = validResponse
            return resultCodeFinish
        }
    }
    
    // 5. 选择最佳响应
    bestResponse := s.selectBestResponse(responses)
    dctx.proxyCtx.Res = bestResponse
    
    // 6. 记录分流决策
    s.logRoutingDecision(domain, classification, bestResponse)
    
    return resultCodeFinish
}
```

### 3. 统计和日志扩展

#### 扩展统计模块
```go
// 在 internal/stats/stats.go 中添加
type RoutingStats struct {
    DomesticQueries  uint64 `json:"domestic_queries"`
    ForeignQueries   uint64 `json:"foreign_queries"`
    IPValidationPass uint64 `json:"ip_validation_pass"`
    IPValidationFail uint64 `json:"ip_validation_fail"`
    AvgResponseTime  struct {
        Domestic float64 `json:"domestic"`
        Foreign  float64 `json:"foreign"`
    } `json:"avg_response_time"`
}
```

#### 扩展查询日志
```go
// 在 internal/querylog/entry.go 中添加
type RoutingInfo struct {
    Classification string `json:"classification"`  // domestic, foreign, custom
    DNSServer      string `json:"dns_server"`      // 使用的DNS服务器
    IPValidation   struct {
        Enabled  bool   `json:"enabled"`
        Passed   bool   `json:"passed"`
        Expected string `json:"expected"`
        Actual   string `json:"actual"`
    } `json:"ip_validation"`
    ResponseTime time.Duration `json:"response_time"`
}
```

## 📊 性能和准确率目标

### 性能指标
- **DNS查询响应时间**: < 50ms (与原版AdGuardHome相当)
- **分流决策时间**: < 5ms (域名分类和规则匹配)
- **内存使用增量**: < 50MB (GeoSite数据库和缓存)
- **CPU使用增量**: < 10% (智能分流处理开销)

### 准确率指标
- **域名分类准确率**: ≥ 95% (与v2rayN相当)
- **期望IP验证准确率**: ≥ 98% (减少误判)
- **DNS污染检测率**: ≥ 90% (有效识别污染响应)

### 兼容性指标
- **配置兼容性**: 100% (完全兼容现有AdGuardHome配置)
- **API兼容性**: 100% (现有API接口不变)
- **功能兼容性**: 100% (现有功能不受影响)

## 🚀 实施路线图

### 阶段1: 核心算法集成 (2周)
- [ ] 研究v2rayN源码，理解DNS分流算法
- [ ] 实现域名分类器 (DomainClassifier)
- [ ] 集成GeoSite数据库
- [ ] 实现基础的智能分流功能

### 阶段2: 高级功能实现 (2周)
- [ ] 实现期望IP验证机制
- [ ] 实现多层DNS架构
- [ ] 添加FakeIP支持 (可选)
- [ ] 性能优化和缓存机制

### 阶段3: 界面和集成 (1周)
- [ ] 扩展Web管理界面
- [ ] 集成统计和日志功能
- [ ] API接口扩展
- [ ] 文档和测试完善

这个技术规范确保了v2rayN的DNS分流算法能够完整、准确地集成到AdGuardHome中，同时保持高性能和完全的向后兼容性。
