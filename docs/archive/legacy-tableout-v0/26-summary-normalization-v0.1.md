# Summary 标准化规则 v0.1 冻结

## 目标

这份文档冻结 `summary DSL v0.1` 的标准化规则。

标准化阶段负责把“可省略的 DSL”变成“不可省略、可执行、可审计的对象”。

## 设计原则

### 1. AST 允许缺省，标准化对象不允许

标准化后的对象必须足够完整，能直接进入 compiler 和 execution。

### 2. 每个补全值都必须标记来源

来源至少区分：

- `explicit`
- `defaulted`
- `derived`

### 3. 标准化不做统计计算

标准化只做：

- 补全
- 校验
- 归一
- 冲突裁决

不做实际统计求值。

## 推荐标准化对象

```text
NormalizedSummaryIntent {
  dataset: DatasetRefWithOrigin,
  variables: Vec<VariableRef>,
  group_by: VariableRef,
  filters: Vec<FilterExprWithOrigin>,
  stats_policy: SummaryStatsPolicy,
  compare_policy: SummaryComparePolicy,
  show_policy: SummaryShowPolicy,
  title: TitleWithOrigin,
  span: SourceSpan
}
```

## 字段补全规则

### 1. `dataset`

#### 可否省略

可以。

#### 补全规则

- 若存在 `use`，则为 `explicit`
- 若不存在 `use`，由后端按 grammar、变量目录、默认数据集策略推断
- 推断后标记为 `defaulted` 或 `derived`

#### v0.1 建议默认

- `summary` 默认优先 `ADSL`

如果变量不属于 `ADSL`，则进入语义错误，而不是静默切换数据集。

### 2. `variables`

#### 可否省略

不可以。

#### 来源

- 全部来自 `summary` 主句

#### 校验

- 变量必须存在于变量目录
- 变量不能重复
- 变量不能等于保留关键字

### 3. `group_by`

#### 可否省略

不可以。

#### 来源

- 来自 `summary ... by ...`

#### 校验

- 必须存在于变量目录
- 不允许与 `variables` 冲突成不合理结构时静默通过

### 4. `filters`

#### 可否省略

可以。

#### 补全规则

- 若无 `where`，标准化为 `[]`
- 若有多个 `where`，第一版建议直接视为错误，不做隐式合并

### 5. `stats_policy`

#### 可否省略

可以部分省略。

#### 规则

- 若有 `stats continuous=...`，则为 `explicit`
- 否则默认补 `continuous -> [mean_sd]`
- 若有 `stats categorical=...`，则为 `explicit`
- 否则默认补 `categorical -> [count_pct]`
- 若有 `stats binary=...`，则为 `explicit`
- 否则默认补 `binary -> [count_pct]`

#### 额外规则

- 同一 `VariableKind` 不能出现多个 `stats` 语句
- 若重复出现，第一版建议直接报错，不做后写覆盖前写

### 6. `compare_policy`

#### 可否省略

可以。

#### 规则

- 若无 `compare`，标准化为 `enabled = false`
- 若有 `compare by X method=Y`，标准化为 `enabled = true`
- `method=auto` 可保留到后续策略分发阶段

#### 校验

- `compare by` 的变量应与主句 `by` 一致
- 第一版若不一致，建议直接报错，不做自动替换

### 7. `show_policy`

#### 可否省略

可以。

#### 规则

- 若无 `show`，默认补 `show = [total]`
- 若有 `show`，则为 `explicit`

#### 校验

- 同一 `show item` 不应重复

### 8. `title`

#### 可否省略

可以。

#### 规则

- 若有 `title`，则为 `explicit`
- 若无 `title`，可先标准化为 `None`
- 第一版不建议自动生成复杂标题文本

## 归一化规则

### 1. 标识符大小写

建议保留源大小写，不在标准化阶段自动大写化或小写化。

原因是变量目录通常已包含权威命名。

### 2. 统计指标顺序

保留用户声明顺序。

原因是展示顺序可能具有业务意义。

### 3. 配置语句顺序

标准化对象不必保留原始语句顺序作为运行语义，但应保留 source span 以便审计和报错。

## 来源标记建议

建议所有可补全字段都带 origin：

```text
ValueOrigin
  = Explicit
  | Defaulted
  | Derived
```

例如：

```text
DatasetRefWithOrigin {
  value: "ADSL",
  origin: Defaulted
}
```

## 标准化错误

标准化阶段建议负责下面几类错误：

- 变量不存在
- 数据集与变量不匹配
- 重复 `stats` 冲突
- 重复 `use`
- 多个 `where`
- `compare by` 与主句分组不一致
- 不支持的统计指标

## 最小补全示例

输入 DSL：

```text
summary AGE+SEX by TRT01A
end
```

建议标准化结果：

```text
dataset      = ADSL            (defaulted)
variables    = [AGE, SEX]      (explicit)
group_by     = TRT01A          (explicit)
filters      = []              (defaulted)
continuous   = [mean_sd]       (defaulted)
categorical  = [count_pct]     (defaulted)
binary       = [count_pct]     (defaulted)
compare      = disabled        (defaulted)
show         = [total]         (defaulted)
title        = None            (defaulted)
```

## 完整示例

输入 DSL：

```text
summary AGE+SEX by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
  show total,n
  title "Table 1. Demography and Baseline Characteristics"
end
```

建议标准化结果：

```text
dataset      = ADSL                            (explicit)
variables    = [AGE, SEX]                      (explicit)
group_by     = TRT01A                          (explicit)
filters      = [SAFFL == "Y"]                  (explicit)
continuous   = [mean_sd, median_q1q3]          (explicit)
categorical  = [count_pct]                     (explicit)
binary       = [count_pct]                     (defaulted)
compare      = enabled(method=auto)            (explicit)
show         = [total, n]                      (explicit)
title        = "Table 1..."                    (explicit)
```

## 当前冻结结论

标准化阶段当前必须固定三件事：

- 哪些字段可省略
- 省略后如何补
- 每个值来自显式声明还是默认补全
