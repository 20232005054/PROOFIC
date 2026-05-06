# Summary DSL 专项设计

## 目标

这份文档专门细化第一版 `summary DSL`，作为当前阶段最优先落地的语言合同。

如果需要查看当前推荐的正式起始语法，请以 [DSL v0.1 规范](./22-dsl-spec-v0.1.md) 为准。

## 设计目标

`summary DSL` 必须同时满足：

- 极简
- 可组合
- 临床统计场景可用
- AI 易生成
- 易做错误定位

## 核心范式

采用“主句开块 + 配置句增强 + `end` 收块”的文档结构。

### 主句

```text
summary AGE+SEX by TRT01A
end
```

主句负责声明：

- 表类型是 `summary`
- 变量集合是 `AGE+SEX`
- 主分组变量是 `TRT01A`

### 配置句

配置句逐步增强主句，但不改变主句的 grammar kind。

例如：

```text
summary AGE+SEX by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
  title "Table 1. Demography and Baseline Characteristics"
end
```

## 语法草案

### 最小文档

```text
summary <var-list> by <group-var>
end
```

### 推荐完整文档

```text
summary <var-list> by <group-var>
  use <dataset>
  where <filter-expr>
  stats continuous=<metric-list>
  stats categorical=<metric-list>
  stats binary=<metric-list>
  compare by <group-var> method=<method>
  show total
  title "<text>"
end
```

## 字段语义

### `summary`

固定关键字，表示进入 summary grammar。

### `<var-list>`

第一版用 `+` 连接变量：

```text
AGE+SEX+RACE
```

这样对人和 AI 都足够直观，解析也简单。

### `by <group-var>`

声明主列分组变量。第一版先只支持一个主分组变量。

后续如需分层，可再扩：

```text
by TRT01A within AVISIT
```

但不建议第一版就引入。

## 统计规则设计

### 规则粒度

第一版建议按变量类别声明规则，而不是按每个变量单独声明。

例如：

```text
stats continuous=mean_sd,median_q1q3
stats categorical=count_pct
```

这样更接近临床 summary 表真实习惯，也更有利于大规模自动生成。

### 变量类别

建议第一版固定支持：

- `continuous`
- `categorical`
- `binary`

### 统计指标词表

建议第一版先收敛到下面一组：

- `n`
- `count`
- `pct`
- `count_pct`
- `mean`
- `sd`
- `mean_sd`
- `median`
- `median_q1q3`
- `min_max`

## 比较增强设计

summary 可以允许轻量比较，但不能把它做成半个 contrast。

因此建议约束如下：

- `compare` 是可选增强句
- `method=auto` 是默认入口
- 允许后端按变量类型自动选方法
- 一旦出现 reference、margin、estimand-specific effect 或 decision rule，应切换到 contrast grammar

### 示例

```text
compare by TRT01A method=auto
```

或：

```text
compare variables=AGE method=t_test
```

## 默认值策略

后端建议采用以下默认值：

- 未写 `stats continuous` 时，默认 `mean_sd`
- 未写 `stats categorical` 时，默认 `count_pct`
- 未写 `stats binary` 时，默认 `count_pct`
- 未写 `compare` 时，不做组间比较

所有默认补全结果都必须进入标准化 intent，并可进入 provenance。

## 推荐的错误模型

DSL 错误建议分三类：

### 1. 语法错误

例如主句缺失 `by`。

### 2. 语义错误

例如变量不存在，或分组变量不在语义目录中。

### 3. 领域规则错误

例如要求比较的方法与变量类型不兼容。

## 推荐的后端对象

```text
SummarySourceDocument
SummaryAst
NormalizedSummaryIntent
SummaryExecutionPlan
RenderedHtmlTable
CellProvenanceIndex
```

## 输出约束

`summary DSL` 的标准执行输出，建议直接包含：

- HTML table
- cell id 映射
- provenance index
- diagnostics

这样前端就可以保持“编辑 DSL + 渲染结果”的简洁模型。

## 下一步实施建议

1. 先冻结 `summary <vars> by <group>` 的语法
2. 再冻结 `stats` 与 `compare` 两类配置句
3. 再实现标准化 intent 和默认值补全
4. 再定义 HTML 中 cell provenance 的嵌入方式
5. 最后才做前端 editor 的高级体验
