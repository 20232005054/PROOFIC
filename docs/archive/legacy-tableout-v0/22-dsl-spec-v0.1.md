# TableOut DSL v0.1 规范

## 目标

这份文档给出当前阶段推荐采用的 `TableOut DSL v0.1`。

设计目标只有四个：

1. 人工统计人员能快速识别和书写
2. AI 能稳定生成和改写
3. 后端能低歧义解析和标准化
4. 能自然扩展到 `summary`、`contrast`、`model`

## 为什么不选 JSON / YAML / 类 SQL

### 不选 JSON / YAML

它们虽然易解析，但不适合作为主 authoring 语言：

- 太冗长
- 对人工临时编写不友好
- AI 容易生成结构对、语义不对的冗余字段
- 不符合临床统计人员“先写主意图，再补规则”的习惯

### 不直接选 SQL

SQL 很强，但它天然偏向数据查询，不偏向“统计表意图 + 规则声明 + 审计友好补全”。

如果过早做成类 SQL：

- 会鼓励用户写复杂表达式
- 会把表定义和数据筛选混在一起
- 会让 DSL 很快失控成小型编程语言

## 最优策略

当前最优策略是：

`声明式主句 + 受控配置句 + 显式块边界 + 后端默认补全`

这四点组合起来，才能同时满足极简和可扩展。

## 语法风格总原则

### 1. 一行一条语句

每行一条语句，便于：

- 人工阅读
- AI 插入、删除、重写
- 后端按行报错

### 2. 主句开块，`end` 收块

每张表定义必须是一个显式 block：

- 主句开头
- 配置句跟随
- `end` 结束

这样可以明确区分：

- 一条语句结束
- 一整张表结束
- 一份文档结束

### 3. 关键字前置

每条语句以关键字开头，例如：

- `summary`
- `use`
- `where`
- `stats`
- `compare`
- `show`
- `title`

这样比自由表达式更容易做低歧义解析。

### 4. 尽量避免括号嵌套

第一版不鼓励深层括号、块嵌套和复杂表达式。

AI 和人工都更适合处理扁平语句。

### 5. 保留少量强连接符

建议只保留少数几个有明确语义的连接符：

- `+` 表示变量并列
- `=` 表示键值绑定
- `,` 表示列表分隔

第一版尽量不要引入太多符号系统。

## 核心结构

一份 DSL 文档由一个或多个 table block 组成。

### block 结构

```text
summary AGE+SEX by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
  show total
  title "Table 1. Demography and Baseline Characteristics"
end
```

## population 的当前处理方式

当前 `v0.1` 暂不把 `population` 做成正式关键字。

原因不是它不重要，而是当前阶段更稳的做法是：

- 先让 population 通过 `where` 进入语义主链
- 再由前端 authoring helper 基于 profile 的 `population_variables` 和 `variable_previews`
  生成：

```text
where ITTFL == "Y"
```

这样做的好处是：

- DSL 不会过早扩张
- population 已经能进入 compile / render / provenance 主线
- 后续真要升级成 `population ...` 语句，也仍然有清晰迁移路径

### 主句

定义“要做什么表”。

```text
summary AGE+SEX by TRT01A
```

### 配置句

定义数据、过滤条件、统计规则、比较增强和展示约束。

```text
use ADSL
where SAFFL == "Y"
stats continuous=mean_sd,median_q1q3
stats categorical=count_pct
compare by TRT01A method=auto
show total
title "Table 1. Demography and Baseline Characteristics"
```

## 推荐的最佳最小语法

我建议第一版先采用下面这套。

### 最小可用版本

```text
summary AGE+SEX by TRT01A
end
```

这句默认表达：

- 表类型是 `summary`
- 变量为 `AGE` 和 `SEX`
- 按 `TRT01A` 分组
- 后端自动判断变量类型
- 后端自动选默认统计指标

### 推荐完整版本

```text
summary AGE+SEX by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
  show total
  title "Table 1. Demography and Baseline Characteristics"
end
```

## 这套语法为什么最合适

### 对人

- 主句极短
- 一眼能看出 block 边界
- 配置句可逐行增量补充

### 对 AI

- 模板稳定
- 行级结构固定
- block 边界明确
- 容易做局部改写

### 对后端

- 容易词法切分
- 不必先实现复杂表达式引擎
- 标准化路径清晰

## v0.1 关键字集合

建议第一版只开放这几个：

- `summary`
- `use`
- `where`
- `stats`
- `compare`
- `show`
- `title`
- `end`

这组已经足够支撑第一张正式 summary 表。

## v0.1 正式语法草案

下面是建议的近似 EBNF。

```ebnf
document        = { block, { newline } } ;
block           = summary_block ;

summary_block   = summary_stmt, newline,
                  { config_stmt, newline },
                  end_stmt ;

summary_stmt    = "summary", ws, var_list, ws, "by", ws, ident ;
config_stmt     = use_stmt
                | where_stmt
                | stats_stmt
                | compare_stmt
                | show_stmt
                | title_stmt ;
end_stmt        = "end" ;

use_stmt        = "use", ws, ident ;
where_stmt      = "where", ws, expr ;
stats_stmt      = "stats", ws, var_kind, "=", metric_list ;
compare_stmt    = "compare", ws, "by", ws, ident, ws, "method", "=", ident ;
show_stmt       = "show", ws, show_item, { ",", show_item } ;
title_stmt      = "title", ws, string ;

var_list        = ident, { "+", ident } ;
metric_list     = ident, { ",", ident } ;
var_kind        = "continuous" | "categorical" | "binary" ;
show_item       = "total" | "n" | "missing" ;
ident           = letter, { letter | digit | "_" } ;
```

## 结束规则

### 语句结束

单行结束即单条语句结束。

### block 结束

`end` 表示当前表定义结束。

### 文档结束

文件结束表示整个 DSL 文档结束。

### 多表文档

一份文档可以包含多个 block：

```text
summary AGE+SEX by TRT01A
  stats continuous=mean_sd
  stats categorical=count_pct
end

summary ALT+AST by TRT01A
  use ADLB
  stats continuous=mean_sd,median_q1q3
end
```

## 规则说明

### `summary`

作为 block 头：

```text
summary <var-list> by <group-var>
  ...
end
```

说明：

- `<var-list>` 用 `+` 连接
- `by` 后只允许一个主分组变量
- 第一版不支持一条主句里多层分组

### `use`

作为 block 内语句：

```text
use <dataset>
```

说明：

- 声明主要数据集
- 如果省略，可由后端按 grammar 和变量目录推断默认数据集
- 推断结果必须进入 provenance

### `where`

作为 block 内语句：

```text
where <filter-expr>
```

说明：

- 过滤表达式先只支持简单布尔表达式
- 第一版建议不要开放函数调用
- 表达式语法可单独定义，不和主语句混写

### `stats`

作为 block 内语句：

```text
stats <kind>=<metric-list>
```

例如：

```text
stats continuous=mean_sd,median_q1q3
stats categorical=count_pct
```

说明：

- 一个 `stats` 语句只定义一种变量类别
- 指标列表用逗号分隔
- 不允许自由文本统计描述

### `compare`

作为 block 内语句：

```text
compare by <group-var> method=<method>
```

例如：

```text
compare by TRT01A method=auto
```

说明：

- 第一版只支持轻量比较增强
- `method=auto` 由后端按变量类型分发
- 如果出现更复杂比较需求，应切换到 `contrast`

### `show`

作为 block 内语句：

```text
show total
show total,n,missing
```

说明：

- `show` 只影响展示，不影响统计定义
- 第一版建议先收敛到少量受控项

### `title`

作为 block 内语句：

```text
title "..."
```

说明：

- 只负责展示标题
- 不应承载业务规则

## 受控词表建议

### 统计指标

- `count_pct`
- `mean_sd`
- `median_q1q3`
- `min_max`
- `n`

第一版不要放太多同义词，否则 AI 很快会开始漂移。

### 比较方法

- `auto`
- `t_test`
- `wilcoxon`
- `chi_square`
- `fisher`

但对外推荐主入口始终是 `auto`。

## 默认值策略

如果用户只写：

```text
summary AGE+SEX by TRT01A
end
```

建议后端默认补全为：

```text
use ADSL
stats continuous=mean_sd
stats categorical=count_pct
stats binary=count_pct
show total
```

这个补全过程必须进入标准化对象与 provenance。

## 变量级覆盖是否进入 v0.1

我建议：

不进入。

例如这类语法先不要上：

```text
stats AGE=median_q1q3
```

原因：

- 会显著增加复杂度
- 会让 AI 更容易生成不一致规则
- 当前阶段先把“变量类别级规则”做好更重要

变量级覆盖建议放到 v0.2。

## v0.1 的边界

### 支持

- summary 主句
- 单数据集
- 单主分组变量
- 变量类别级统计规则
- 轻量比较增强
- 简单展示控制
- 多个 table block

### 不支持

- 多层嵌套分组
- 复杂变量级规则覆盖
- 复杂 join
- 内嵌函数式表达式
- 模型公式
- contrast 的完整效应定义

## 精简 DSL 设计的主要坑

下面这些坑如果不先压住，DSL 很快会变重。

### 1. 让一个关键字同时承担两层语义

例如既让 `show` 控制展示，又偷偷影响统计结果。

建议：

- `show` 只负责展示
- `stats` 只负责统计规则
- `compare` 只负责比较增强

### 2. 过早支持变量级特例

一旦允许每个变量单独覆写规则，DSL 会迅速膨胀。

建议：

- `v0.1` 只支持变量类别级规则
- 变量级覆盖后置到 `v0.2`

### 3. 过早支持自由表达式

如果 `where`、`stats`、`compare` 都允许复杂内嵌表达式，DSL 很快就会变成小语言。

建议：

- `where` 先收敛到简单布尔表达式
- 其他语句只允许受控词表

### 4. 让 DSL 和后端默认值边界不清

如果用户不知道哪些是显式声明，哪些是默认补全，审计会混乱。

建议：

- 标准化对象必须区分 `explicit` 和 `defaulted`
- provenance 必须记录补全过程

### 5. 让 summary 偷偷长成 contrast

如果 `summary` 支持 reference、margin、effect、decision rule，它就不再是 summary。

建议：

- `summary` 只允许轻量比较
- 一旦进入效应定义，必须切换 grammar

### 6. 允许太多同义词

例如 `count_pct`、`n_pct`、`freq_pct` 都表示同一件事。

这会让 AI 输出漂移。

建议：

- 每个统计概念只保留一个首选词
- 解析层可以兼容别名，但文档层不鼓励

### 7. 让块边界依赖空行

空行对人看起来方便，但对 AI 和解析器都不稳。

建议：

- block 必须显式 `end`
- 空行只作为视觉分隔

### 8. 过早把布局做成核心语法

如果一开始就把分页、跨页、复杂页轴写进主 DSL，会严重稀释主线。

建议：

- 第一版先只做轻量 `show` 和 `title`
- 复杂 layout 后置

### 9. 在 DSL 中暴露过多统计方法细节

如果用户必须直接写大量底层方法名，DSL 会失去简洁性。

建议：

- 对外主入口优先 `method=auto`
- 底层方法由后端策略层映射

### 10. 错误定位不回到源码行

如果错误只在标准化后对象里报，authoring 体验会很差。

建议：

- 每条语句保留 source span
- 所有诊断回到 DSL 行号

## 推荐示例

### 示例 1：最小表

```text
summary AGE+SEX by TRT01A
end
```

### 示例 2：较完整人口学表

```text
summary AGE+SEX+RACE by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3,min_max
  stats categorical=count_pct
  compare by TRT01A method=auto
  show total,n
  title "Table 1. Demography and Baseline Characteristics"
end
```

### 示例 3：不做比较

```text
summary AGE+SEX+WEIGHTBL by TRT01A
  use ADSL
  stats continuous=mean_sd
  stats categorical=count_pct
  show total
  title "Baseline Characteristics"
end
```

## 后续升级路径

建议按下面顺序演进：

1. `v0.1` 先稳定 summary block 和配置句
2. `v0.2` 再引入变量级覆盖
3. `v0.3` 再引入分层和分页语法
4. `v0.4` 再扩 contrast
5. `v0.5` 再扩 model

## 当前建议结论

如果只选一套最精简且灵活的起始语法，我建议就用这一套：

```text
summary AGE+SEX by TRT01A
  use ADSL
  where SAFFL == "Y"
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
  show total
  title "Table 1. Demography and Baseline Characteristics"
end
```

核心判断是：

- 主句短
- 配置句少
- block 边界明确
- 受控词表明确
- AI 和人工都容易维护
- 后端标准化路径清晰
