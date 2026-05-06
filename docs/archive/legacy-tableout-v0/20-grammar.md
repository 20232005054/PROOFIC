# 制表 DSL 与 Grammar 总体设计

## 目标

这份文档定义 TableOut 第一版的 DSL / grammar 总体方向。

重点不是做一门大而全的新语言，而是做一门足够小、足够稳、足够临床统计化的制表语言，让下面三件事成立：

- 人可以快速写
- AI 可以稳定生成
- 后端可以稳定编译并审计

## 设计原则

### 1. 一条主句，少量配置句

DSL 应采用“一个主句表达表的核心意图，若干配置句表达规则和增强”的结构。

例如：

```text
summary AGE+SEX by TRT01A
```

这是主句。

然后再允许附加配置句：

```text
stats continuous=mean_sd median_range
stats categorical=count_pct
compare by TRT01A method=auto
population ADSL where SAFFL == "Y"
```

### 2. 先定义意图，再补规则

主句先回答“要做什么表”，配置句再回答“怎么描述”“要不要比较”“用什么策略”。

不要让用户一开始就写很长的配置块才能得到一张 summary 表。

### 3. 默认值要强，但默认值只存在后端

DSL 可以故意省略大量细节，依赖后端的领域默认值补全。

但默认规则必须：

- 文档化
- 可审计
- 可被显式覆盖

### 4. grammar 与 DSL 分层

建议区分两个概念：

- `grammar kind`：`summary` / `contrast` / `model`
- `DSL syntax`：用户实际输入的文本结构

这样未来可以扩语法，而不破坏 grammar 的主分类。

## 第一版 grammar 主线

### Summary

第一版的 DSL 设计优先围绕 `summary` 完成。

典型能力：

- 连续变量描述统计
- 分类变量频数百分比
- 按治疗组、分析集、访视分层
- 可选的组间简单比较

### Contrast

当用户明确表达比较对象、参考组、效应量、检验或决策规则时，应进入 `contrast` grammar，而不是继续膨胀 `summary`。

### Model

当用户明确表达公式、协变量、重复测量结构、估计值或模型效应时，应进入 `model` grammar。

## DSL 组成

建议第一版 DSL 文档由四类语句组成：

### 1. 主句

定义表主意图。

例如：

```text
summary AGE+SEX by TRT01A
```

### 2. 统计规则句

定义哪类变量用什么统计描述。

例如：

```text
stats continuous=mean_sd median_q1q3 min_max
stats categorical=count_pct
stats binary=count_pct
```

### 3. 比较增强句

定义是否追加组间比较，以及采用何种策略。

例如：

```text
compare by TRT01A method=auto
compare variables=AGE method=t_test
```

### 4. 作用域与策略句

定义分析集、过滤条件、缺失值策略等。

例如：

```text
population ADSL where SAFFL == "Y"
missing overall=exclude
title "Table 1 Demography and Baseline Characteristics"
```

## Summary DSL 的推荐结构

### 最小可用结构

```text
summary <variables> by <group>
```

例如：

```text
summary AGE+SEX by TRT01A
```

### 扩展结构

```text
summary <variables> by <group>
stats continuous=<metric-list>
stats categorical=<metric-list>
compare by <group> method=<method>
population <dataset> where <expr>
layout columns=<layout-mode>
title "<text>"
```

## 变量选择设计

第一版建议保持简单：

- `AGE+SEX+RACE`
- 后续可扩展变量组、通配符和宏

不建议第一版就做过强的内嵌表达式系统，否则 AI 生成和错误定位都会变差。

## 统计指标设计

建议把统计指标设计成受控词，而不是任意自由文本。

例如：

- `n`
- `count`
- `pct`
- `count_pct`
- `mean`
- `sd`
- `mean_sd`
- `median`
- `min_max`
- `median_q1q3`

原因是：

- 更适合后端做合法性校验
- 更适合 AI 生成
- 更适合后续映射到插件和导出格式

## 默认决策建议

对于 summary，后端建议提供下面的默认策略：

- 连续变量默认走 `mean_sd`
- 分类变量默认走 `count_pct`
- 二分类变量仍走 `count_pct`
- 若声明 `compare by`，则按变量类型自动选简单比较方法

这里的关键不是默认值本身，而是默认值必须能进入 provenance 和审计。

## 与领域语义的关系

DSL 本身不强制用户写出每个变量类型，但编译器必须结合变量目录判断：

- 该变量是连续型还是分类型
- 是否适合 summary
- 是否允许组间比较
- 是否需要 special formatting

因此 DSL 是“简洁输入”，不是“全部真相”。

## 推荐的内部 IR

建议 DSL 编译后至少形成下面三层对象：

### SourceAst

保留源码位置信息，用于报错和回传定位。

### NormalizedSummaryIntent

把省略值补齐，形成标准化意图对象。

### SummaryExecutionSpec

把连续变量、分类变量、比较要求、布局需求拆成执行可消费对象。

## 语法升级路径

为了兼顾主线推进和后续扩展，建议按下面顺序演进：

1. 先完成 `summary ... by ...`
2. 再完成 `stats` 规则句
3. 再完成 `compare` 规则句
4. 再完成 `population / missing / title / layout`
5. 最后扩到 `contrast` 与 `model`

## 不建议的方向

- 不建议把所有参数塞进一条超长单行
- 不建议让前端表单和 DSL 各自维护一套语义
- 不建议把统计方法名直接暴露成无限制自由输入
- 不建议在前端实现变量类型到统计规则的主判定
