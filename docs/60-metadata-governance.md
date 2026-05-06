# 元数据与术语治理

## 目标

这份文档定义 TableOut 的元数据治理规则，解决“数据是什么、变量是什么、术语怎么统一、默认值怎么推断”的问题。

## 核心对象

- StoredProfile
- DatasetProfile
- VariableCatalog
- DatasetSemanticProfile
- VariableSemanticHint
- Controlled Terminology Map
- Derivation Metadata
- Analysis Set Metadata

## 要治理的内容

### 1. 变量名与标签

- 变量名
- 中文/英文标签
- 显示顺序
- 类别水平顺序

### 2. 语义角色

- subject
- treatment
- visit
- endpoint
- covariate
- population
- denominator
- derived variable

### 3. 统计学分析类型

- continuous
- categorical
- binary
- ordinal
- date/time
- id-like
- flag-like

`count` 建议不作为 profiling 默认主类型，而作为后续分析方法提示或人工指定结果。

### 4. 控制术语

- 分类取值映射
- 缺失值编码
- 分析集标记
- 分组水平标准名

这里需要明确一条新治理口径：

- metadata 不只服务展示标签
- metadata 还要进入 `StoredProfile.resolved_profile.variable_domains`

尤其是：

- treatment codelist
- visit codelist
- population flag 正向值约定

这些都不应继续只停留在 UI 提示或零散 helper 中，而应成为正式 profile 合同的一部分。

### 5. 派生规则

- 派生来源
- 计算方式
- 依赖字段
- 版本号

## 为什么重要

语义理解层和 authoring 默认值都依赖这些元数据。

没有统一治理，就会出现：

- 同一变量在不同页面解释不一致
- 变量顺序和水平顺序不稳定
- 审计无法说明默认值为什么成立

## 新增治理要求

元数据治理不能只覆盖“变量标签”，还必须覆盖“首轮 profiling 产生的统计学类型和领域用途提示”。

建议每个变量至少保留三层属性：

1. 技术表示层
2. 统计学分析层
3. 领域用途层

## 新增对象治理原则

`StoredProfile` 应被视为正式治理对象。

它应满足：

- 可持久化
- 可版本化
- 可人工覆盖
- 可审计
- 可被 DSL 直接引用

## 对 `variable_domains` 的治理要求

`variable_domains` 现在应被视为正式治理对象，而不是 profiling 的附带预览。

至少要满足：

1. 可区分 observed levels 与 metadata levels
2. 可表达最终 resolved merged levels
3. 可记录 level 顺序来源
4. 可记录正向值选择依据
5. 可优先覆盖关键轴：
   - treatment
   - visit
   - population

如果缺少这层治理：

- compile 阶段会重复做 merge
- shell / final 的成员顺序不稳定
- AI 与人工修正无法对准同一份 domain 合同
