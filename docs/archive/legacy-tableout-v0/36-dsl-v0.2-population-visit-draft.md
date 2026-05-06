# DSL v0.2 草案：Where / Population / Visit

## 目标

这份文档冻结 `DSL v0.2` 的第一批领域增强语句。

当前只引入两类新的 domain 级语句：

- `population`
- `visit`

同时保留：

- `where`

## 核心判断

### 1. `where` 仍然是正式语法

`where` 不是 helper。

它在 `v0.1` 就已经是正式 DSL 语句，`v0.2` 继续保留。

### 2. `population` 和 `visit` 不是替代 `where`

它们是临床领域糖衣语法。

也就是说：

- `where` 负责通用过滤
- `population` 负责分析集选择
- `visit` 负责访视选择

### 3. 语法层分开，标准化后统一

parser 层保留三种语句差异：

- `WhereStmt`
- `PopulationStmt`
- `VisitStmt`

normalize 之后统一降到：

- `filters[]`

但每条 filter 必须保留来源：

- `where`
- `population`
- `visit`

## 正式语法草案

```text
summary AGE+SEX by TRT01A
  use ADSL
  population ITTFL
  visit AVISIT = "Baseline"
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  show total
end
```

## 语法

### `population`

```text
population <flag-var>
```

例如：

```text
population ITTFL
```

### `visit`

```text
visit <visit-var> = <value>
```

例如：

```text
visit AVISIT = "Baseline"
```

### `where`

```text
where <filter-expr>
```

例如：

```text
where SAFFL == "Y"
```

## 语义

### `population`

`population ITTFL`

表示：

- 当前 summary 表限定在 `ITTFL == "Y"` 的分析集上

这是领域约定语义，而不是任意表达式。

### `visit`

`visit AVISIT = "Baseline"`

表示：

- 当前 summary 表限定在 `AVISIT == "Baseline"` 的访视子集上

### `where`

保持通用过滤语义，不做领域限定。

## normalize 规则

### 1. `population`

统一降成 filter：

```text
ITTFL == "Y"
```

并记录：

- `filter_source_kind = population`

### 2. `visit`

统一降成 filter：

```text
AVISIT == "Baseline"
```

并记录：

- `filter_source_kind = visit`

### 3. `where`

原样进入 `filters[]`，并记录：

- `filter_source_kind = where`

### 4. 输出统一形态

normalize 后，编译器与渲染器只消费一套过滤系统：

```text
filters[]
```

但每个 filter 必须带：

- 来源类型
- 来源 span
- 原始语句 kind

当前代码层已经收敛成：

- `FilterExprWithOrigin`
- `source_kind = where | population | visit`

也就是说：

- parser 保留语句差异
- normalize 后统一变成 `filters[]`
- validation / render / provenance 都只消费这一套过滤管线

## 冲突规则

### 1. `population` 与 `where` 冲突

例如：

```text
population ITTFL
where ITTFL == "N"
```

这应报冲突诊断。

### 2. `visit` 与 `where` 冲突

例如：

```text
visit AVISIT = "Baseline"
where AVISIT == "Week 4"
```

这应报冲突诊断。

### 3. 重复 `population`

第一版建议：

- 一个 block 只允许一个 `population`

### 4. 重复 `visit`

第一版建议：

- 一个 block 只允许一个 `visit`

## Validation 规则

### `population` 变量不存在

这类情况：

- 不报 warning
- 不报 error
- 只给 `notice`

因为有些数据集不是标准 ADaM，可能确实没有标准分析集变量。

### `visit` 变量不存在

同样：

- 不报 warning
- 不报 error
- 只给 `notice`

### helper 行为约束

前端 helper 不是语法本身，但必须与语法保持一致。

当前建议与实现方向是：

- population helper 优先写 `population <flag-var>`
- 如果当前用户选中的值不是 `Y`，helper 暂时回退写 `where FLAG == "value"`
- visit helper 写 `visit <visit-var> = "<value>"`
- 普通过滤 helper 继续写 `where`

这样可以保证：

- DSL 仍然是一等入口
- helper 只是 authoring 加速器
- HTML 表仍然只来自 DSL 编译结果

## 系统性绑定关系

当前需要明确区分哪些领域概念既有 metadata，又有 DSL 槽位。

### 同时具有 metadata 和 DSL 槽位

- `treatment_variable` <-> `summary ... by <var>`
- `population_variables` <-> `population <flag>` 或特例 `where <flag> == <value>`
- `visit_variable` <-> `visit <var> = <value>` 或特例 `where <var> == <value>`

### 当前只有 metadata，没有 DSL 槽位

- `grain`
- `subject_id_variable`

因此前端和 preview 都不能把这些字段混成同一种“当前分析绑定”来展示。

最佳实践应是：

- profile 区显示 metadata 候选
- DSL 区显示当前激活绑定
- preview footer 同时展示这两层，而不是只展示 metadata

### 与候选语义不匹配

如果：

- `population <var>` 里的 `<var>` 不在 `population_variables` 候选中
- `visit <var>` 里的 `<var>` 不等于当前 profile 的 `visit_variable` 候选

则：

- 给 `warning`

因为这不是“没有这个变量”，而是“变量存在，但不太像当前领域角色”。

## provenance 要求

provenance 必须保留来源差异，而不是只保留最后合并后的 subset。

也就是说，当同时存在：

```text
population ITTFL
visit AVISIT = "Baseline"
where SAFFL == "Y"
```

drawer 和 provenance payload 必须能同时展示：

- `population: ITTFL == "Y"`
- `visit: AVISIT == "Baseline"`
- `where: SAFFL == "Y"`

而不是只展示一个合并后的：

```text
ITTFL == "Y" AND AVISIT == "Baseline" AND SAFFL == "Y"
```

合并后的 subset 也可以展示，但不能丢掉来源差异。

## Parser / Normalize / Helper 实施计划

### Parser

新增：

- `PopulationStmt`
- `VisitStmt`

### Normalize

把它们统一降成：

- `filters[]`

并保留：

- `filter_source_kind`

### Validation

增加：

- 变量存在性检查
- 角色候选匹配检查
- 冲突规则检查

### Authoring Helper

前端 helper 改成：

- 优先写 `population`
- 优先写 `visit`
- 普通条件仍写 `where`

### Provenance

增加：

- `filter_source_kind`
- 分来源过滤展示
- 合并 subset 展示

## 当前不纳入 v0.2 的领域关键字

以下角色当前先不升级成一等 DSL 语句：

- `treatment`
- `site`
- `country`
- `region`
- `stratification`
- `subject_id`

原因是：

- `treatment` 已由 `by TRTxx` 覆盖
- 其余变量当前更适合作为普通变量参与 `where` / `by`

## 结论

`v0.2` 最稳的增强，不是一口气把所有领域角色都变成关键字，而是只增加：

- `population`
- `visit`

并明确：

- `where` 继续保留
- 语法层分开
- normalize 后统一
- provenance 保留来源差异
