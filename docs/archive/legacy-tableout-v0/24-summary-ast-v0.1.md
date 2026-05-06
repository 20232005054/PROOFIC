# Summary AST v0.1 冻结

## 目标

这份文档冻结 `summary DSL v0.1` 的 AST 结构。

重点固定三件事：

- block 如何建模
- config stmt 如何建模
- source span 如何保留

## AST 设计原则

### 1. AST 只表达源码结构

AST 保留用户写出来的结构，不负责补默认值。

### 2. AST 与标准化对象分离

AST 允许缺省，normalized intent 不允许缺省。

### 3. 每个节点都可定位源码

所有语句和关键字段都要保留 `source span`，便于：

- 语法报错
- 语义报错
- provenance 回溯到 DSL

## 顶层对象

### `DslDocument`

建议结构：

```text
DslDocument {
  blocks: Vec<TableBlock>,
  span: SourceSpan
}
```

### `TableBlock`

第一版只有一种：

```text
TableBlock::Summary(SummaryBlock)
```

## SummaryBlock

建议结构：

```text
SummaryBlock {
  head: SummaryHead,
  configs: Vec<SummaryConfigStmt>,
  span: SourceSpan,
  end_span: SourceSpan
}
```

说明：

- `head` 是主句
- `configs` 是配置句列表
- `span` 覆盖整个 block
- `end_span` 单独记录 `end`

## SummaryHead

建议结构：

```text
SummaryHead {
  variables: Vec<Identifier>,
  group_by: Identifier,
  span: SourceSpan
}
```

对应源码：

```text
summary AGE+SEX+RACE by TRT01A
```

## SummaryConfigStmt

建议定义为枚举：

```text
SummaryConfigStmt
  = Use(UseStmt)
  | Where(WhereStmt)
  | Stats(StatsStmt)
  | Compare(CompareStmt)
  | Show(ShowStmt)
  | Title(TitleStmt)
```

## 各配置语句

### `UseStmt`

```text
UseStmt {
  dataset: Identifier,
  span: SourceSpan
}
```

### `WhereStmt`

```text
WhereStmt {
  expr: FilterExpr,
  span: SourceSpan
}
```

### `StatsStmt`

```text
StatsStmt {
  kind: VariableKind,
  metrics: Vec<MetricName>,
  span: SourceSpan
}
```

### `CompareStmt`

```text
CompareStmt {
  group_by: Identifier,
  method: CompareMethodName,
  span: SourceSpan
}
```

### `ShowStmt`

```text
ShowStmt {
  items: Vec<ShowItem>,
  span: SourceSpan
}
```

### `TitleStmt`

```text
TitleStmt {
  value: StringLiteral,
  span: SourceSpan
}
```

## 基础枚举

### `VariableKind`

```text
VariableKind
  = Continuous
  | Categorical
  | Binary
```

### `ShowItem`

```text
ShowItem
  = Total
  | N
  | Missing
```

## SourceSpan

建议结构：

```text
SourceSpan {
  start_line: usize,
  start_col: usize,
  end_line: usize,
  end_col: usize
}
```

## SourceSpan 使用规则

### block 级

`SummaryBlock.span` 覆盖从 `summary` 到 `end`。

### 语句级

每条 `config stmt` 单独记录自身 span。

### 字段级

如实现成本可接受，建议主字段也保留 span：

- `variables`
- `group_by`
- `dataset`
- `method`
- `title`

## AST 不做的事

下面这些不应在 AST 层处理：

- 默认数据集补全
- 默认统计指标补全
- 变量类型推断
- 比较方法自动选择
- 规则冲突裁决

这些应留给 normalized intent。

## AST 层错误

AST 层主要负责：

- 缺 `end`
- block 头不合法
- 不认识的关键字
- 语句位置错误
- token 序列不合法

## 示例 AST

源码：

```text
summary AGE+SEX by TRT01A
  use ADSL
  stats continuous=mean_sd
  stats categorical=count_pct
end
```

对应 AST：

```text
DslDocument
  blocks:
    SummaryBlock
      head:
        variables: [AGE, SEX]
        group_by: TRT01A
      configs:
        Use(dataset=ADSL)
        Stats(kind=Continuous, metrics=[mean_sd])
        Stats(kind=Categorical, metrics=[count_pct])
```

## 当前冻结结论

AST 只保留：

- summary block 结构
- config stmt 枚举
- source span

默认值、语义补全、领域判断全部后置到 normalized intent。
