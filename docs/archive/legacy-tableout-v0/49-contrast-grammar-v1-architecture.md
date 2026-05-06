# Contrast Grammar v1 合并设计稿

## 目标

这份文档把当前 `contrast` 主线、临床试验常见比较语义，以及现有 `row/column axis projection` 机制合并成一份可实施的 v1 设计稿。

本文重点回答 4 个问题：

1. `contrast` 到底承接哪些比较语义
2. `contrast` 如何复用当前 `AxisSpec / TableLayoutGraph / projection slots`
3. `contrast` 的 DSL 应怎样做到简洁、高效、可由 AI 稳定生成
4. `contrast` 的对象层、执行层、投影层应该怎样分工，才能支撑后续模型类结果

这份文档是 [Contrast DSL v0.2 草案](./48-contrast-dsl-v0.1-draft.md) 的上位合并稿，也是后续实现 `intent / compiler contract / execution / shell / authoring` 的优先参考文档。

> v0.2 更新说明：
> 默认输出语义已从“以差异列为主的瘦表”切换为“默认保留 descriptives + contrast inference”，并允许显式裁剪。

## 一句话结论

`contrast` 不应被实现成“summary 表后面多几列比较结果”。

更稳的主线应该是：

`ContrastRequest -> ContrastResultAtom -> ReportBundleSpec -> AxisSpec/Shell Projection`

也就是说：

- `ContrastRequest`
  承接“要比较什么”
- `ContrastResultAtom`
  承接“比较算出了什么”
- `ReportBundleSpec`
  承接“哪些结果要显示”
- `AxisSpec / shell`
  承接“结果在表里怎么摆”

这样：

- 两组间比较
- 与基线/前访视比较
- 多组 pairwise / all-vs-control
- 非劣 / 等效 / 优效
- responder / binary effect
- time-to-event / model-backed contrast

都可以进入同一条 grammar 主线，而不是每类结果各起一套表语义。

另外，`contrast` 的 `shell preview` 现在也应是正式后端能力，而不是空白 value cell。其原则是：

- `shell` 仍沿 `projection slot` 生成列和 cell
- 但在 `PreviewMode::Shell` 下，value cell 使用 slot 对应的规划占位
- `final` 再由 builtin provider / plugin result 替换成真实值

这样 `contrast` 和 `summary` 一样，都具备“结构先行、数值后补”的预览能力，只是占位规则改由 `contrast projection slot` 驱动。

## 一、和 Summary 的边界

## 1.1 Summary 应保留的范围

`summary` 仍保留：

- 描述统计
- 最克制的一层 simple comparison
- 无显式 `reference/comparator` 的轻量比较增强
- 基本不含 `CI / decision rule / estimand / time pairing`

例如：

- baseline / demographics
- 常规分类频数分布
- 简单连续变量组间差异

## 1.2 必须进入 Contrast 的信号

出现下面任一特征，就应切入 `contrast`：

- 明确指定 `reference` 和 `comparator`
- 明确指定 `visit_ref` 或 `visit_target`
- 明确要求 `paired / within-subject`
- 需要 `estimate + CI + p-value`
- 需要 `ratio / odds ratio / risk ratio / hazard ratio`
- 需要 `non_inferiority / equivalence / superiority`
- 需要 `margin`
- 需要同一 endpoint 下多个 contrast 并列
- 需要比较结果本身成为表的主展示对象

边界结论：

- `summary` 的主对象是“描述结果”
- `contrast` 的主对象是“比较结果”

## 二、临床研究常见 Contrast 类型

`contrast` 的顶层分类不应先按统计方法分，而应先按比较语义分。

v1 建议至少承接下面几类：

### 2.1 组间横截面比较

同一分析时点，不同组之间比较：

- 2 组比较
- 3 组及以上 pairwise
- all vs control

### 2.2 组内时间比较

同一组内的时间前后比较：

- vs baseline
- vs previous visit
- visit k vs visit j

### 2.3 组间对变化值的比较

例如：

- change from baseline
- percent change from baseline
- LS mean change difference

### 2.4 纵向 visit-specific 比较

每个 visit 都做 group contrast，常见于：

- longitudinal efficacy table
- repeated measures result shell

### 2.5 比值类比较

例如：

- risk difference
- risk ratio
- odds ratio
- hazard ratio
- rate ratio
- geometric mean ratio

### 2.6 决策型比较

例如：

- superiority
- non_inferiority
- equivalence

这类比较不仅要报告数值，还要报告：

- margin
- sidedness
- alpha / CI level
- conclusion

### 2.7 responder / binary / event 比较

例如：

- response rate difference
- risk ratio
- odds ratio
- event rate comparison

### 2.8 subgroup / interaction 比较

例如：

- 各亚组内 treatment effect
- treatment-by-subgroup interaction p-value

### 2.9 model-backed contrast

例如：

- ANCOVA adjusted contrast
- MMRM visit-specific treatment contrast
- Cox hazard ratio

这里 `model` 负责拟合，`contrast` 负责结果展示语义与表壳承接。

## 三、设计原则

## 3.1 顶层按比较语义分，不按方法名分

`ancova / logistic / cox / mmrm` 不是 grammar 顶层分类，而是执行层的方法绑定。

grammar 顶层应先描述：

- 比较对象
- 比较范围
- 时间关系
- effect scale
- decision rule
- 报告槽位

## 3.2 语义对象、执行对象、投影对象分层

必须区分三层：

1. authoring 语义对象
2. execution 结果对象
3. table projection 对象

否则：

- DSL 会越来越像渲染指令
- plugin 结果会反向控制表结构
- 不同输出格式会越来越难统一

## 3.3 结果统一成 atom，不让每个方法自定义输出键

v1 必须冻结统一的 `ContrastResultAtom` metric 集，避免：

- logistic 自己一套 key
- cox 自己一套 key
- ancova 再来一套 key

## 3.4 行列只是 projection，不是核心语义

`contrast` 的核心不是“加行还是加列”，而是：

- 比较结果有哪些 bundle
- bundle 如何投影到 axis

行列布局只是最后一步投影。

## 3.5 DSL 要短，但默认规则必须强且可审计

DSL 不应要求作者每次都写完整：

- `method`
- `effect`
- `ci level`
- `reference strategy`
- `shell`

但这些省略值必须：

- 后端可补齐
- provenance 可回看
- 用户可显式覆盖

## 四、Contrast 的对象模型

## 4.1 顶层对象总览

v1 建议冻结下面 6 个核心对象：

1. `ContrastRequest`
2. `ContrastScope`
3. `EstimandSpec`
4. `DecisionRuleSpec`
5. `ContrastResultAtom`
6. `ContrastShellSpec`

其中：

- `ContrastRequest`
  是 authoring 最小单位
- `ContrastShellSpec`
  是表格 projection 最小单位

## 4.2 ContrastRequest

`ContrastRequest` 是 `contrast grammar` 的核心对象。

建议最小字段：

```json
{
  "contrast_id": "chg_w12_druga_vs_pbo",
  "dataset": "ADLB",
  "endpoint": "Change from baseline",
  "analysis_variable": "CHG",
  "derivation_mode": "use_analysis_variable",
  "population_filter": "EFFFL == 'Y'",
  "reference_scope": "arm_placebo",
  "comparator_scope": "arm_druga",
  "time_ref_scope": "baseline",
  "time_target_scope": "week_12",
  "pairing": "unpaired",
  "estimand": "mean_difference",
  "method_family": "continuous_unpaired",
  "decision_rule": null,
  "report_bundle": "contrast_basic"
}
```

字段说明：

- `endpoint`
  表的临床展示对象
- `analysis_variable`
  真正参与计算的变量
- `derivation_mode`
  定义分析变量是直接使用，还是需要基于时间锚点现场推导
- `reference_scope / comparator_scope`
  定义比较两端
- `time_ref_scope / time_target_scope`
  定义时间锚点与结果标签语义，不单独决定是否需要再次求差
- `pairing`
  定义是否同受试者内比较
- `estimand`
  定义 effect 在统计意义上是什么
- `report_bundle`
  定义默认投影槽位

`derivation_mode` 建议至少支持：

- `use_analysis_variable`
  直接使用 `analysis_variable` 参与计算；例如 `analysis_variable = CHG` 时，默认表示数据集中已经存在 `CHG`，不再根据 `time_ref_scope/time_target_scope` 二次求差。
- `derive_from_time_scopes`
  以原始分析值变量为输入，按 `time_target_scope - time_ref_scope` 现场推导比较所需的 change。

这样可以明确区分两类常见场景：

- `endpoint = Change from baseline`
- `analysis_variable = CHG`
- `derivation_mode = use_analysis_variable`

表示 `CHG` 已经是预先构造好的分析变量，`baseline/week_12` 主要用于表达比较语义、visit 锚点和结果标签。

另一类场景：

- `endpoint = Change from baseline`
- `analysis_variable = AVAL`
- `derivation_mode = derive_from_time_scopes`

表示系统需要从原始分析值 `AVAL` 按 `week_12 - baseline` 现场推导 change。

## 4.3 ContrastScope

`ContrastScope` 负责定义“比较两端和时间锚点到底是谁”。

建议至少有下面几类 scope：

- `population_scope`
- `reference_scope`
- `comparator_scope`
- `time_ref_scope`
- `time_target_scope`
- `pairing_scope`
- `subgroup_scope`

一个 scope 应至少能表达：

- 来源变量
- 目标 level / filter
- 标签
- 顺序

例如：

```json
{
  "scope_id": "arm_placebo",
  "scope_kind": "group_level",
  "variable": "TRT01A",
  "level": "Placebo",
  "label": "Placebo"
}
```

这层的作用是让：

- reference/comparator
- visit_ref/visit_target
- subgroup

都进入统一 scope 总线，而不是散落成零碎字段。

## 4.4 EstimandSpec

`EstimandSpec` 用来定义 effect 的统计含义。

建议最小字段：

```json
{
  "effect_type": "difference",
  "scale": "raw",
  "unit": "original"
}
```

v1 可支持的 `effect_type` 建议包括：

- `difference`
- `change_difference`
- `ratio`
- `risk_difference`
- `risk_ratio`
- `odds_ratio`
- `hazard_ratio`

说明：

- `method` 决定如何估计
- `estimand` 决定结果代表什么

这两者不应混为一个字段。

## 4.5 DecisionRuleSpec

`DecisionRuleSpec` 用来定义如何下结论。

建议最小字段：

```json
{
  "family": "non_inferiority",
  "margin": -0.12,
  "direction": "lower",
  "alpha": 0.025,
  "sidedness": "one_sided"
}
```

v1 建议至少支持：

- `descriptive_only`
- `superiority`
- `non_inferiority`
- `equivalence`

对于 `equivalence`，建议允许：

- `margin_lower`
- `margin_upper`

## 五、ContrastResultAtom 统一结果协议

## 5.1 核心判断

v1 不应让每个方法各自返回专用结构，而应统一到一组标准 metric。

## 5.2 建议统一 metric

底层建议统一保留下面这些 metric：

- `estimate`
- `estimate_ref`
- `estimate_cmp`
- `difference`
- `ratio`
- `ci_lower`
- `ci_upper`
- `ci_level`
- `ci_text`
- `p_value`
- `method`
- `standard_error`
- `test_statistic`
- `degrees_of_freedom`
- `margin`
- `margin_lower`
- `margin_upper`
- `decision`
- `normality_p_value`

不是每张表都必须展示全部 metric，但结果总线尽量统一保留。

## 5.3 统一 result key 约定

建议采用：

`contrast.<contrast_id>.<metric>`

例如：

- `contrast.chg_w12_druga_vs_pbo.estimate`
- `contrast.chg_w12_druga_vs_pbo.ci_text`
- `contrast.chg_w12_druga_vs_pbo.p_value`
- `contrast.chg_w12_druga_vs_pbo.decision`

## 5.4 推荐 dimensions

建议 `ContrastResultAtom` 至少带下面这些 dimensions：

- `contrast_id`
- `endpoint_id`
- `reference_scope_id`
- `comparator_scope_id`
- `time_ref_scope_id`
- `time_target_scope_id`
- `analysis_role`

这层很重要，因为后续：

- visit grid
- subgroup table
- decision shell

都依赖这些维度做二次投影。

## 六、Report Bundle 与 Projection Slot

## 6.1 三类 bundle

`contrast` 表格里建议固定为 3 类 bundle：

1. `descriptive bundle`
2. `contrast bundle`
3. `decision bundle`

### descriptive bundle

承接各组描述信息，例如：

- `n`
- `mean_sd`
- `count_pct`
- `estimate_ref`
- `estimate_cmp`

### contrast bundle

承接比较结果，例如：

- `estimate`
- `difference`
- `ratio`
- `ci95`
- `p_value`
- `method`

### decision bundle

承接结论信息，例如：

- `margin`
- `margin_lower`
- `margin_upper`
- `alpha`
- `conclusion`

## 6.2 为什么必须分 bundle

因为不同临床表的显示需求不同：

- 有的只显示 contrast
- 有的显示 descriptives + contrast
- 有的以 decision 为主

如果不先把结果分成 bundle，后面行列投影会越来越混乱。

## 6.3 Projection Slot 设计建议

`report_bundle` 在编译后应进一步展开成稳定的 `projection slots`。

例如：

- `contrast_basic`
  -> `n_ref`, `n_cmp`, `estimate_ref`, `estimate_cmp`, `estimate`, `ci95`, `p_value`
- `contrast_with_descriptives`
  -> `contrast_basic` 的兼容旧名
- `decision_noninferiority`
  -> `n_ref`, `n_cmp`, `estimate_ref`, `estimate_cmp`, `estimate`, `ci95`, `margin`, `decision`

这里与当前 [docs/48-contrast-dsl-v0.1-draft.md](./48-contrast-dsl-v0.1-draft.md) 中的 `projection slots` 方向一致，但本文进一步把 slot 明确映射到 bundle 体系。

## 七、充分利用当前行列投影机制

## 7.1 现有机制可以直接复用什么

当前系统已经有：

- `row_axis_spec`
- `column_axis_spec`
- `TableLayoutGraph`
- planned/actual member reconciliation

因此 `contrast` 不需要另起一套“专用表格布局引擎”。

正确路线应是：

`ContrastRequest -> ReportBundleSpec -> AxisSpec -> TableLayoutGraph -> renderer`

## 7.2 Contrast 的 axis role 建议

为了复用现有行列投影机制，建议在 `contrast` 下把 axis layer 的角色明确成下面几类：

- `section`
- `endpoint`
- `parameter`
- `visit`
- `subgroup`
- `contrast_member`
- `group`
- `measure`

其中：

- `contrast_member`
  承接 `Drug A vs Placebo` 这类比较成员
- `measure`
  承接 slot/bundle 的最终显示列

## 7.3 推荐默认行列分工

默认建议：

- 行轴承接临床语义层次
- 列轴承接分组与显示槽位

典型默认模式：

- row axis
  `endpoint -> parameter -> visit -> contrast_member`
- column axis
  `group -> measure`

这比一开始就把所有复杂信息塞进列，更适合临床表扩展。

## 7.4 什么时候“加列”，什么时候“加行”

这条规则建议明确写进 grammar 设计：

### 适合加列

- 2 组比较
- 单一 visit
- 单一 primary contrast
- 单一 decision rule

典型表现：

`Placebo | Drug A | Difference | 95% CI | P-value`

### 适合加行

- 多组 pairwise
- 多 visit
- 多 subgroup
- 多个 decision family 或多种 effect 并列

典型表现：

- `Drug A vs Placebo`
- `Drug B vs Placebo`
- `Drug A vs Drug B`

作为行层的 `contrast_member`，列层不应长期只保留右侧差异列。

v0.2 起默认建议拆成两段语义：

- group descriptives
  - `n`
  - `mean / change / lsmean / rate`
  - 必要时把组内 `95% ci` 作为 `estimate_ref / estimate_cmp` 的复合显示内容
- contrast inference
  - `estimate`
  - `ci95`
  - `p_value`
  - `margin`
  - `decision`

## 7.5 推荐的 3 个基础 shell

v1 建议先固定 3 个 `ContrastShellSpec`：

### 1. inline_contrast

适用于：

- 单 visit
- endpoint 一行或少量行
- 比较结果横向展开

默认 axis：

- row axis
  `endpoint`
- column axis
  `group -> measure`

默认阅读顺序：

1. 各 group descriptives
2. contrast 结果列

### 2. visit_contrast

适用于：

- 同一 endpoint 下多个 visit
- 每个 visit 一组 contrast

默认 axis：

- row axis
  `endpoint -> visit`
- column axis
  `group -> measure`

默认阅读顺序：

1. 每个 visit 下先看各 group descriptives
2. 再看该 visit 的组间 contrast 结果

### 3. decision_contrast

适用于：

- superiority / non_inferiority / equivalence 主结论表

默认 axis：

- row axis
  `endpoint -> contrast_member`
- column axis
  `measure`

其中 `measure` 优先展示：

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `ci95`
- `margin`
- `decision`

## 八、Contrast DSL 设计

## 8.1 DSL 设计目标

DSL 要同时满足：

- 人可以快速写
- AI 可以稳定生成
- 后端能稳定 normalize

因此不应一开始就暴露完整 axis 细节，而应采用：

- 一条主句
- 少量配置句
- 可选 shell/layout 句
- 可选 axis override 句

## 8.2 推荐主句

v1 建议继续沿用当前主句风格：

```text
contrast <response-var> by <group-var>
end
```

例如：

```text
contrast CHG by TRT01A
end
```

这个主句只回答：

- 结局变量是谁
- 默认比较轴是谁

## 8.3 推荐配置句

v1 建议正式支持下面这些配置句：

```text
contrast <response-var> by <group-var>
  use <dataset>
  where <filter-expr>
  population <population-var>
  subject <subject-id-var>
  at visit <visit-var> = "<value>"
  visit <visit-var>
  compare pairwise
  compare trend
  compare all_vs_control reference "<level>"
  compare reference "<level>" vs "<level>"[, "<level>"]
  paired <visit-var>
  paired pairwise
  paired trend
  paired all_vs_control reference "<level>"
  paired reference "<level>" vs "<level>"[, "<level>"]
  success level "<value>"
  score <score-var>
  effect <effect-kind>
  method <method-family-or-name>
  adjust <var-list>
  superiority [<higher_better|lower_better> <margin>]
  non_inferiority <higher_better|lower_better> <margin>
  equivalence <margin>
  equivalence lower <margin> upper <margin>
  alpha <number>
  sidedness <one-sided|two-sided>
  report <bundle-or-slot-list>
  layout <shell-name>
  title "<text>"
end
```

## 8.4 为什么 DSL 里保留 `layout`

因为 `layout` 是高层语法糖，不是 renderer 指令。

它的职责是：

- 选择一个成熟 shell
- 产出默认 axis
- 产出默认 report bundle

后续如果作者需要覆盖，仍可用显式 axis 句覆盖。

## 8.5 推荐最小示例

### 例 1：两组间连续型比较

```text
contrast CHG by TRT01A
  use ADLB
  population EFFFL
  at visit AVISIT = "Week 12"
  compare reference "Placebo" vs "Drug A"
  method continuous_unpaired
  report contrast_basic
end
```

### 例 2：与基线比较

```text
contrast AVAL by TRT01A
  use ADLB
  subject USUBJID
  population EFFFL
  paired AVISIT
  paired reference "Baseline" vs "Week 12"
  report contrast_basic
end
```

### 例 3：非劣性比较

```text
contrast RESPFL by TRT01A
  use ADSL
  population PPROTFL
  compare reference "Control" vs "Test"
  effect risk_difference
  success level "Y"
  non_inferiority higher_better 0.12
  report decision_noninferiority
  layout decision_contrast
end
```

当前主线对 `decision family / alpha / sidedness` 的默认解释统一为：

- `alpha`
  一律解释成 family-wise alpha
- 默认 `alpha = 0.05`
- `superiority`
  - 默认 `sidedness = two_sided`
  - operational per-tail alpha = `0.025`
- `non_inferiority`
  - 默认 `sidedness = one_sided`
  - operational one-sided alpha 仍按 `0.025` 解释
- `equivalence`
  - 默认 `sidedness = two_sided`
  - 按双单侧检验（TOST）解释，每侧 alpha = `0.025`

因此 authoring 只在偏离这些默认口径时，才建议显式写出 `alpha ...` 或 `sidedness ...`。

## 8.6 `subject` 与 `success level` 的定位

这两个语句现在都应视为正式 authoring 字段，不再只是 provider 的推断辅助信息。

- `subject <subject-id-var>`
  用于 paired / within-subject contrast，直接进入 `NormalizedContrastIntent.subject_variable`
- `success level "<value>"`
  用于 binary effect / responder contrast，直接进入 `NormalizedContrastIntent.binary_success_level`

实现原则：

- paired provider 优先消费 `subject`
- 如 DSL 未显式给出，compiler 可在 paired 语义下从 `DatasetSemanticProfile.subject_id_variable` 回填
- binary provider 优先消费 `success level`
- 只有缺省时才回退到值模式识别

## 8.6.1 decision 语法族的归一化规则

本轮开始，`contrast` 不再保留 `hypothesis / outcome / margin / margin_lower / margin_upper`
这组分散 decision 语句，而是统一改成直接可执行的 family 语句：

```text
superiority
superiority higher_better 3
superiority lower_better 3

non_inferiority higher_better 3
non_inferiority lower_better 3

equivalence 3
equivalence lower 3 upper 2
```

归一化原则如下：

- `superiority`
  不带参数时，表示默认以 `0` 为界值的优效判定
- `superiority higher_better 3`
  先取 `3` 的绝对值，再归一成 `margin = 3`
  结论规则为 `lower_ci >= margin`
- `superiority lower_better 3`
  先取 `3` 的绝对值，再归一成 `margin = -3`
  结论规则为 `upper_ci <= margin`
- `non_inferiority higher_better 3`
  先取 `3` 的绝对值，再归一成 `margin = -3`
  结论规则为 `lower_ci >= margin`
- `non_inferiority lower_better 3`
  先取 `3` 的绝对值，再归一成 `margin = 3`
  结论规则为 `upper_ci <= margin`
- `equivalence 3`
  先取 `3` 的绝对值，再归一成 `margin_lower = -3, margin_upper = 3`
- `equivalence lower 3 upper 2`
  先取绝对值，再归一成 `margin_lower = -3, margin_upper = 2`

这里故意不让正负号承担临床方向语义：

- 作者只负责声明 `higher_better / lower_better`
- authoring 层可以始终显示正幅度
- normalize 层负责补回 signed margin

这样能避免：

- `-3` 到底表示 lower better 还是 higher better
- superiority / non_inferiority 在不同 endpoint 下界值符号混乱
- renderer / executor 再次猜测方向

## 8.7 `compare` 的 authoring 与 autofill

前端 authoring 不应只让用户切一个 strategy 名字，而应把 compare 成员一起接进候选驱动。

推荐规则：

- `all_vs_control`
  只要求作者选 `reference`
- `reference_vs`
  允许作者选 `reference + 多 comparator`
- `pairwise`
  自动使用当前 group domain 的全部 level 做两两比较
- `trend`
  自动走 ordered group / score 语义，不要求显式 compare 成员

因此前端回写 DSL 时，应优先形成：

```text
compare all_vs_control reference "Placebo"
```

或：

```text
compare reference "Placebo" vs "Drug A", "Drug B"
```

如果没有显式指定 control/reference 主语义，多组比较的主线写法应直接写成：

```text
compare pairwise
```

而不是让作者长期停留在自由文本编辑状态。

进一步说，`reference/comparator` 的候选对象本身应进入正式 authoring 语义，而不是只传字符串。

前端候选至少建议包括：

- `value`
- `label`
- `recommended_control`
- `provenance`

其中：

- `label`
  用于承接 metadata/domain label，而不是只显示原始值
- `recommended_control`
  用于标记 `Placebo / Control / Vehicle / Standard` 等 control-like level
- `provenance`
  用于区分当前值是：
  - DSL retained
  - compile/profile recovered
  - 仅 catalog candidate

这层 candidate 语义虽然不直接进入 `NormalizedContrastIntent`，但应进入 authoring contract，避免 UI 再回到自由拼接 compare 字符串的旧路。

### 例 4：三组试验的 all-vs-control

```text
contrast CHG by TRT01A
  use ADLB
  at visit AVISIT = "Week 12"
  compare strategy all_vs_control reference "Placebo"
  report contrast_basic
end
```

这条语句在 normalize 后应展开为多个 `ContrastRequest`。

### 例 5：pairwise 与非劣性方向

```text
contrast CHG by TRT01A
  use ADLB
  score DOSE
  compare strategy pairwise
  non_inferiority lower_better 1.5
  layout decision_contrast
end
```

这里的 `lower_better` 不是统计方法名，而是 endpoint 的临床获益方向。

它的作用是：

- 帮助系统默认选择 `upper_ci` 还是 `lower_ci`
- 帮助 normalize 先取界值绝对值，再按 family + endpoint 方向补回签名
- 让 narrative / conclusion rule 不必在 renderer 里再次猜“高优/低优”

这里的 `score DOSE` 则用于 trend / ordered contrast 一类场景：

- 若显式提供 `score`
  趋势检验优先使用该 numeric variable
- 若未提供
  系统才退回 group domain 顺序

## 九、DSL 到对象层与投影层的映射

## 9.1 DSL 到 ContrastRequest

编译器应先把 DSL 补齐为标准化 request：

- `use`
  -> `dataset`
- `population`
  -> `population scope/filter`
- `compare`
  -> `reference_scope + comparator_scope[]`
- `time ref / time target`
  -> `time_ref_scope + time_target_scope`
- `effect`
  -> `EstimandSpec`
- `superiority / non_inferiority / equivalence / alpha / sidedness`
  -> `DecisionRuleSpec`
- `report`
  -> `ReportBundleSpec`
- `layout`
  -> `ContrastShellSpec`

## 9.2 ContrastRequest 到 ReportBundleSpec

编译器或 normalize 层应根据：

- effect type
- decision family
- shell

补默认 bundle。

例如：

- `effect difference` + no decision
  -> `contrast_basic`
- `non_inferiority ...`
  -> `decision_noninferiority`

## 9.3 ReportBundleSpec 到 AxisSpec

这是与现有行列投影机制的关键对接点。

建议规则：

- shell 决定默认 row/column axis 层次
- bundle 决定 `measure` layer 下有哪些 slot
- request dimensions 决定 `visit / contrast_member / subgroup` 是否展开为 axis member

例如：

`layout inline_contrast + report contrast_basic`

可映射为：

- row axis
  `endpoint`
- column axis
  `group(TRT01A levels) -> measure(estimate, ci95, p_value)`

而：

`layout decision_contrast + report decision_noninferiority`

可映射为：

- row axis
  `endpoint -> contrast_member`
- column axis
  `measure(estimate, ci95, margin, decision)`

## 9.4 显式 axis override

当默认 shell 不够时，后续可以允许显式 axis 句覆盖：

```text
contrast CHG by TRT01A
  layout visit_contrast
  columns visit AVISIT -> measure estimate, ci95, p_value
  rows endpoint CHG -> contrast_member all_vs_control
end
```

但这类 axis 句应被视为高级覆盖能力，不应成为 v1 主 authoring 入口。

## 十、方法族与默认选择

## 10.1 为什么优先暴露 method family

前端和 DSL v1 不应直接暴露几十个具体方法名作为一级入口。

更稳的方案是：

- authoring 层先选 `method family`
- execution 层再解析具体方法

## 10.2 v1 推荐 method family

建议至少支持：

1. `continuous_unpaired`
2. `continuous_paired`
3. `categorical_unpaired`
4. `binary_effect`
5. `time_to_event`
6. `model_adjusted`

## 10.3 默认选择规则

v1 建议 rule-based，而不是黑箱自动推断：

- continuous + unpaired + 2 groups
  -> `Welch t-test`
- continuous + unpaired + >2 groups
  -> `one-way ANOVA`
- continuous + paired + normal
  -> `paired t-test`
- continuous + paired + nonnormal
  -> `Wilcoxon signed-rank`
- categorical 2x2 + sparse
  -> `Fisher exact`
- categorical RxC
  -> `chi-square`
- binary effect
  -> 由 `effect type` 决定 `RD / RR / OR`

后续模型类结果则通过 `model_adjusted` family 接入。

## 十一、前端 authoring 建议

## 11.1 不走自由文本大表单

`contrast` authoring 不应退回“全部字段手填”模式。

应该继续复用共享候选驱动机制：

- endpoint 候选
- group 候选
- visit 候选
- population 候选
- level 候选
- method family 候选

## 11.2 authoring 最小分区建议

建议分成 4 区：

1. `Comparison Setup`
2. `Effect / CI / Decision`
3. `Layout / Report`
4. `Preview / Provenance`

## 11.3 与 DSL 的关系

前端表单和 DSL 不能维护两套语义。

正确路线应是：

- 前端编辑 `ContrastRequestDraft`
- 同步生成 DSL
- 或者 DSL 反向 hydrate 成 request draft

它们都归一到同一套 normalize 对象。

## 十二、v1 最小冻结范围

为了避免范围膨胀，建议 v1 先冻结下面这些合同：

1. `ContrastRequest`
2. `ContrastScope`
3. `EstimandSpec`
4. `DecisionRuleSpec`
5. `ContrastResultAtom` metric 集
6. `ReportBundleSpec`
7. `ContrastShellSpec`
8. `contrast DSL` 最小语句集
9. `shell -> AxisSpec` 默认映射规则

这 9 项一旦冻结，后续：

- raw-data contrast executor
- plugin executor
- model-backed contrast bridge
- web authoring
- HTML/RTF/DOCX/XLSX export

都能共享同一条主线。

## 十三、NormalizedContrastIntent Rust Schema 草案

## 13.1 设计目标

`NormalizedContrastIntent` 处于：

`DSL / authoring draft -> normalize -> compiler contract`

这层的职责不是直接决定最终 plugin 输出结构，而是把作者意图补齐成稳定、可审计、可继续编译的标准化对象。

相对于当前 [normalized_contrast_intent.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/intent/normalized_contrast_intent.rs)，下一版建议从“最小比较请求”升级为“可承接 scope / estimand / decision / shell”的正式对象。

## 13.2 Rust schema 草案

```rust
use crate::dsl::ast::SourceSpan;
use crate::dsl::normalize::ValueOrigin;
use crate::intent::normalized_summary_intent::{
    AnalysisMethodNameRef, DatasetRefWithOrigin, FilterExprWithOrigin, TitleWithOrigin,
    ValueWithOrigin, VariableRef,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedContrastIntent {
    pub dataset: DatasetRefWithOrigin,
    pub endpoint_variable: VariableRef,
    pub analysis_variable: VariableRef,
    pub group_by: VariableRef,
    pub filters: Vec<FilterExprWithOrigin>,
    pub population_ref: ValueWithOrigin<Option<VariableRef>>,
    pub contrast_scope: ContrastScopeSpec,
    pub estimand: ValueWithOrigin<ContrastEstimandSpec>,
    pub method_binding: ValueWithOrigin<Option<AnalysisMethodNameRef>>,
    pub adjustment: ValueWithOrigin<Vec<VariableRef>>,
    pub decision_rule: ValueWithOrigin<Option<ContrastDecisionRuleSpec>>,
    pub report_spec: ValueWithOrigin<ContrastReportSpec>,
    pub layout: ValueWithOrigin<Option<ContrastLayoutRef>>,
    pub title: TitleWithOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastScopeSpec {
    pub comparison_family: ContrastComparisonFamily,
    pub reference: Option<ContrastMemberScopeRef>,
    pub comparators: Vec<ContrastMemberScopeRef>,
    pub time_ref: Option<ContrastTimeScopeRef>,
    pub time_target: Option<ContrastTimeScopeRef>,
    pub pairing: ContrastPairingKind,
    pub subgroup: Option<ContrastSubgroupScopeRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastMemberScopeRef {
    pub group_variable: VariableRef,
    pub level_value: String,
    pub level_label: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastTimeScopeRef {
    pub time_variable: VariableRef,
    pub level_value: String,
    pub level_label: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastSubgroupScopeRef {
    pub variable: VariableRef,
    pub level_value: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastComparisonFamily {
    BetweenGroup,
    WithinGroupTime,
    BetweenGroupChange,
    LongitudinalBetweenGroup,
    BinaryEffect,
    TimeToEvent,
    SubgroupInteraction,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastPairingKind {
    Unpaired,
    Paired,
    Auto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastEstimandSpec {
    pub effect_type: ContrastEffectType,
    pub scale: ContrastEffectScale,
    pub unit: ContrastEffectUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectType {
    Difference,
    ChangeDifference,
    Ratio,
    RiskDifference,
    RiskRatio,
    OddsRatio,
    HazardRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectScale {
    Raw,
    PercentChange,
    Log,
    Logit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectUnit {
    Original,
    Percent,
    Ratio,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastDecisionRuleSpec {
    pub family: ContrastDecisionFamily,
    pub alpha: Option<String>,
    pub sidedness: Option<ContrastSidedness>,
    pub direction: Option<ContrastDecisionDirection>,
    pub margin: Option<String>,
    pub margin_lower: Option<String>,
    pub margin_upper: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastDecisionFamily {
    DescriptiveOnly,
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastSidedness {
    OneSided,
    TwoSided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastDecisionDirection {
    Lower,
    Upper,
    TwoSided,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastReportSpec {
    pub bundle: ContrastReportBundle,
    pub extra_slots: Vec<ContrastProjectionSlotKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastReportBundle {
    ContrastBasic,
    ContrastWithDescriptives,
    DecisionSuperiority,
    DecisionNonInferiority,
    DecisionEquivalence,
    BinaryEffectBasic,
    TimeToEventBasic,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastLayoutRef {
    pub shell: ContrastShellKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastShellKind {
    InlineContrast,
    VisitContrast,
    DecisionContrast,
    SubgroupContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastProjectionSlotKind {
    NRef,
    NCmp,
    EstimateRef,
    EstimateCmp,
    Estimate,
    Difference,
    Ratio,
    Ci,
    Ci95,
    PValue,
    Method,
    StandardError,
    TestStatistic,
    DegreesOfFreedom,
    Margin,
    MarginLower,
    MarginUpper,
    Decision,
}
```

## 13.3 字段设计说明

### `endpoint_variable` 与 `analysis_variable`

建议正式拆开：

- `endpoint_variable`
  面向临床展示语义
- `analysis_variable`
  面向底层计算变量

v1 很多场景两者会相同，但后续：

- `endpoint = Change from baseline`
- `analysis_variable = CHG`

会越来越常见。

### `population_ref`

当前实现把 `population` 规约成 `filters` 中的一类来源，这在 v1 还能工作，但下一版建议把它显式保留下来，同时继续保留 `filters`，因为：

- `population` 是 authoring 中的一等概念
- 导出和 narrative 往往需要区分 population 与一般 where filter

### `contrast_scope`

这是下一版最关键的新增字段。当前 `group_by + filters` 还不够表达：

- reference / comparator
- baseline / target visit
- paired / unpaired
- subgroup

### `report_spec`

不再只是 `Vec<ReportItemRef>`，而建议升级为：

- 一个正式 `bundle`
- 再加一组 `extra_slots`

这样：

- 大部分场景只需选 bundle
- 特殊场景仍可补少量 slot

### `alpha / margin`

这里草案里先用 `String`，是为了对齐当前 DSL normalize 层“先保留源码字面值”的风格。真正进入执行层时再解析成数值对象也可以。

## 13.4 v1 先落字段与预留字段

### v1 应先正式落地

- `dataset`
- `endpoint_variable`
- `analysis_variable`
- `group_by`
- `filters`
- `contrast_scope.reference`
- `contrast_scope.comparators`
- `contrast_scope.time_ref`
- `contrast_scope.time_target`
- `contrast_scope.pairing`
- `estimand`
- `method_binding`
- `adjustment`
- `decision_rule`
- `report_spec`
- `layout`
- `title`

### v1 可先预留但不强制 parser 全支持

- `subgroup`
- `subgroup_interaction`
- `time_to_event` 特有字段
- `custom` comparison family

## 十四、CompiledContrastContract 字段清单

## 14.1 设计目标

`CompiledContrastContract` 是：

`NormalizedContrastIntent -> compiler-resolved execution/display contract`

它的职责不是替代 plugin plan，而是把执行前必须冻结的比较结构、显示槽位、默认 shell 成员都显式产出，避免：

- contrast executor 再猜一遍
- plugin executor 再猜一遍
- render/export 再猜一遍

## 14.2 Rust schema 草案

```rust
use crate::compiler::axis_member_resolver::AxisMemberResolution;
use crate::intent::normalized_contrast_intent::{
    ContrastLayoutRef, ContrastProjectionSlotKind, NormalizedContrastIntent,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastContract {
    pub intent: NormalizedContrastIntent,
    pub plugin_binding_hint: CompiledContrastPluginBindingHint,
    pub comparison_unit: CompiledContrastComparisonUnit,
    pub compare_strategy: CompiledContrastCompareStrategyBinding,
    pub scope_resolution: CompiledContrastScopeResolution,
    pub decision_binding: Option<CompiledContrastDecisionBinding>,
    pub group_members: Vec<CompiledContrastGroupMember>,
    pub report_bundle: CompiledContrastReportBundleBinding,
    pub projection_slots: Vec<CompiledContrastProjectionSlot>,
    pub shell_binding: CompiledContrastShellBinding,
    pub row_axis_resolution: AxisMemberResolution,
    pub column_axis_resolution: AxisMemberResolution,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastComparisonUnit {
    pub contrast_ids: Vec<String>,
    pub comparison_family: CompiledContrastComparisonFamily,
    pub estimand_label: String,
    pub decision_family: Option<CompiledContrastDecisionFamily>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastCompareStrategyBinding {
    pub strategy_key: String,
    pub strategy_label: String,
    pub strategy_kind: CompiledContrastCompareStrategyKind,
    pub expands_to_multiple_contracts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastScopeResolution {
    pub reference: Option<CompiledContrastScopeMember>,
    pub comparators: Vec<CompiledContrastScopeMember>,
    pub time_ref: Option<CompiledContrastScopeMember>,
    pub time_target: Option<CompiledContrastScopeMember>,
    pub subgroup: Option<CompiledContrastScopeMember>,
    pub pairing: CompiledContrastPairingKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastScopeMember {
    pub scope_id: String,
    pub scope_kind: CompiledContrastScopeKind,
    pub variable: String,
    pub value: String,
    pub label: String,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastReportBundleBinding {
    pub bundle_key: String,
    pub bundle_label: String,
    pub slot_keys: Vec<ContrastProjectionSlotKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastShellBinding {
    pub shell_key: String,
    pub shell_label: String,
    pub layout: Option<ContrastLayoutRef>,
    pub row_axis_roles: Vec<String>,
    pub column_axis_roles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastDecisionBinding {
    pub family: CompiledContrastDecisionFamily,
    pub outcome_preference: Option<CompiledContrastOutcomePreference>,
    pub alpha: Option<String>,
    pub sidedness: Option<String>,
    pub evaluation_side: String,
    pub conclusion_rule_key: String,
    pub conclusion_rule_label: String,
    pub formatter_key: String,
    pub narrative_template_key: String,
    pub positive_conclusion_text: String,
    pub negative_conclusion_text: String,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastProjectionSlot {
    pub key: String,
    pub label: String,
    pub bundle_kind: CompiledContrastBundleKind,
    pub source_report_item: String,
    pub slot_kind: ContrastProjectionSlotKind,
    pub field_keys: Vec<String>,
    pub render_mode: CompiledContrastRenderMode,
    pub default_column_role: String,
    pub sortable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastBundleKind {
    Descriptive,
    Contrast,
    Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastComparisonFamily {
    BetweenGroup,
    WithinGroupTime,
    BetweenGroupChange,
    LongitudinalBetweenGroup,
    BinaryEffect,
    TimeToEvent,
    SubgroupInteraction,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastDecisionFamily {
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastScopeKind {
    GroupLevel,
    TimeLevel,
    Population,
    Subgroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastPairingKind {
    Unpaired,
    Paired,
    Auto,
}
```

## 14.3 字段分工说明

### `plugin_binding_hint`

继续保留当前方向，用来告诉执行层：

- 默认方法名
- plugin key
- method family

这块与当前 [dsl_compiler.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/compiler/dsl_compiler.rs) 已有设计兼容。

### `comparison_unit`

这是新增重点，用来回答：

- 当前 contract 是单个 contrast，还是展开后的多 contrast 集
- 属于什么 comparison family
- 默认 decision family 是什么

例如：

- `Placebo vs Drug A`
- `Placebo vs Drug B`

可以属于同一个 compiled contract，也可以拆成多个 contract。v1 更建议：

- normalize 可展开多 request
- compiled contract 一次只承接一个 comparison unit

但保留 `contrast_ids` 可为后续聚合 shell 留位。

### `scope_resolution`

这是最重要的执行前冻结结构之一。它把：

- reference/comparator
- baseline/target visit
- subgroup
- pairing

都解析成稳定 label/value/order，避免 render/export 再回查源数据。

### `report_bundle`

这层显式记录当前使用了哪一种 bundle，以及 bundle 默认包含哪些 slot。

### `projection_slots`

这是当前实现已存在的字段，但建议增强：

- 加上 `bundle_kind`
- 加上 `slot_kind`
- 加上 `default_column_role`

这样行列投影和 export 都不需要再猜这个 slot 属于哪个 bundle。

### `shell_binding`

这层用于固定当前 contract 默认投影到哪个 shell。

它不是 renderer 指令，而是：

- shell preset 选择结果
- 对应 row/column axis role 默认顺序

### `row_axis_resolution / column_axis_resolution`

这两项是充分复用现有行列投影机制的关键。

summary 现在已经有 `axis_resolution`，contrast 下一版建议同步显式产出：

- 行轴成员解析结果
- 列轴成员解析结果

这样：

- HTML 绑定
- shape reconciliation
- RTF/DOCX/XLSX export

都能共用一条 resolved member 主线。

## 14.4 v1 最小必需字段

如果要控制范围，`CompiledContrastContract` v1 最少也应补到下面这些字段：

- `intent`
- `plugin_binding_hint`
- `scope_resolution`
- `group_members`
- `report_bundle`
- `projection_slots`
- `shell_binding`
- `row_axis_resolution`
- `column_axis_resolution`

相对于当前实现，最值得先补的是：

- `scope_resolution`
- `report_bundle`
- `shell_binding`
- `row/column axis resolution`

## 十五、report bundle -> projection slots -> shell 枚举设计

## 15.1 设计目标

这一层是 `contrast` 能否真正接入现有投影机制的关键。

建议固定三层：

1. `report bundle`
2. `projection slot`
3. `shell`

它们的关系是：

- bundle 决定要显示哪些语义块
- slot 决定每个语义块拆成哪些具体显示单元
- shell 决定这些单元怎样映射到 row/column axis

## 15.2 bundle 枚举建议

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastReportBundle {
    ContrastBasic,
    ContrastWithDescriptives,
    DecisionSuperiority,
    DecisionNonInferiority,
    DecisionEquivalence,
    BinaryEffectBasic,
    TimeToEventBasic,
    Custom,
}
```

推荐语义如下：

### `contrast_basic`

v0.2 起改为默认主线 bundle，不再只表示“最小比较结果”。

默认包含：

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`

- `estimate`
- `ci95`
- `p_value`

其中：

- 对连续型 / ANCOVA / MMRM，`estimate_ref / estimate_cmp` 应优先显示 `mean`、`change` 或 `lsmean`
- 如需要组内区间，优先作为复合 cell 与 `estimate_ref / estimate_cmp` 同列显示，例如 `LS mean (95% CI)`
- 对二分类，`estimate_ref / estimate_cmp` 应优先显示 `rate` 或 `count (%)`
- 样本量默认保留，不应默认省略

### `contrast_with_descriptives`

保留为兼容旧名。

v0.2 起不建议再把它理解成相对于 `contrast_basic` 的“额外厚表”；
新的默认心智应是：

- `contrast_basic` 本身已默认带 descriptives
- 用户如需极简结果，应通过显式 report / projection 配置裁剪

### `decision_superiority`

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `ci95`
- `p_value`
- `decision`

### `decision_non_inferiority`

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `ci95`
- `margin`
- `decision`

### `decision_equivalence`

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `ci95`
- `margin_lower`
- `margin_upper`
- `decision`

### `binary_effect_basic`

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `ci95`
- `p_value`

其中 `estimate_ref / estimate_cmp` 默认建议显示：

- `count (%)`
- 或 `rate (95% CI)`

### `time_to_event_basic`

- `estimate`
- `ci95`
- `p_value`
- `method`

## 15.3 projection slot 枚举建议

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastProjectionSlotKind {
    NRef,
    NCmp,
    EstimateRef,
    EstimateCmp,
    Estimate,
    Difference,
    Ratio,
    Ci,
    Ci95,
    PValue,
    Method,
    StandardError,
    TestStatistic,
    DegreesOfFreedom,
    Margin,
    MarginLower,
    MarginUpper,
    Decision,
}
```

建议每个 slot 再绑定下面这些元信息：

- `bundle_kind`
- `label`
- `field_keys`
- `render_mode`
- `default_column_role`

推荐映射如下：

| slot | bundle | field_keys | render_mode | default_column_role |
|---|---|---|---|---|
| `n_ref` | descriptive | `n_ref` | single_value_cell | `measure` |
| `n_cmp` | descriptive | `n_cmp` | single_value_cell | `measure` |
| `estimate_ref` | descriptive | `estimate_ref` | single_value_cell | `measure` |
| `estimate_cmp` | descriptive | `estimate_cmp` | single_value_cell | `measure` |
| `estimate` | contrast | `estimate` | single_value_cell | `measure` |
| `difference` | contrast | `difference` | single_value_cell | `measure` |
| `ratio` | contrast | `ratio` | single_value_cell | `measure` |
| `ci` | contrast | `ci_lower, ci_upper` | composite_text_cell | `measure` |
| `ci95` | contrast | `ci_lower, ci_upper` | composite_text_cell | `measure` |
| `p_value` | contrast | `p_value` | single_value_cell | `measure` |
| `method` | contrast | `method` | single_value_cell | `measure` |
| `standard_error` | contrast | `standard_error` | single_value_cell | `measure` |
| `test_statistic` | contrast | `test_statistic` | single_value_cell | `measure` |
| `degrees_of_freedom` | contrast | `degrees_of_freedom` | single_value_cell | `measure` |
| `margin` | decision | `margin` | single_value_cell | `measure` |
| `margin_lower` | decision | `margin_lower` | single_value_cell | `measure` |
| `margin_upper` | decision | `margin_upper` | single_value_cell | `measure` |
| `decision` | decision | `decision` | single_value_cell | `measure` |

## 15.4 shell 枚举建议

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastShellKind {
    InlineContrast,
    VisitContrast,
    DecisionContrast,
    SubgroupContrast,
}
```

每个 shell 至少应绑定：

- `shell_key`
- `shell_label`
- `default_row_axis_roles`
- `default_column_axis_roles`
- `supported_bundles`

推荐默认映射如下：

### `inline_contrast`

适用：

- 单 visit
- 少量 contrast
- 基本两组比较

默认 axis：

- row axis
  - 单 comparison：`endpoint`
  - 多 comparison：`contrast_member`
- column axis
  `section -> measure`

推荐 bundle：

- `contrast_basic`
- `binary_effect_basic`

### `visit_contrast`

适用：

- 同一 endpoint 多个 visit
- visit-specific 比较

默认 axis：

- row axis
  `visit -> contrast_member`
- column axis
  `section -> measure`

推荐 bundle：

- `contrast_basic`

### `decision_contrast`

适用：

- superiority / NI / equivalence
- primary endpoint decision table

默认 axis：

- row axis
  `endpoint -> contrast_member`
- column axis
  `measure`

推荐 bundle：

- `decision_superiority`
- `decision_non_inferiority`
- `decision_equivalence`

### `subgroup_contrast`

适用：

- subgroup effect
- interaction table

默认 axis：

- row axis
  `endpoint -> subgroup -> contrast_member`
- column axis
  `measure`

推荐 bundle：

- `contrast_basic`
- `decision_superiority`

## 15.5 bundle 到 shell 的默认选择规则

建议编译器先用下面这组简单、可审计的规则：

1. 若显式写了 `layout`
   -> 直接使用对应 shell
2. 若 `decision_rule.family` 为 `non_inferiority` 或 `equivalence`
   -> 默认 `decision_contrast`
3. 若存在 `time_target`，且 intent 展开为多个 visit
   -> 默认 `visit_contrast`
4. 若存在 `subgroup`
   -> 默认 `subgroup_contrast`
5. 其他情况
   -> 默认 `inline_contrast`

## 15.6 bundle 到 slot 的默认展开规则

建议编译器把 bundle 先展开成固定 slot：

```rust
fn default_slots_for_bundle(bundle: ContrastReportBundle) -> Vec<ContrastProjectionSlotKind> {
    match bundle {
        ContrastReportBundle::ContrastBasic => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::ContrastWithDescriptives => vec![
            // v0.2 起保留为兼容旧名，语义等同于 ContrastBasic。
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::DecisionSuperiority => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::DecisionNonInferiority => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::Margin,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::DecisionEquivalence => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::MarginLower,
            ContrastProjectionSlotKind::MarginUpper,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::BinaryEffectBasic => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::TimeToEventBasic => vec![
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
            ContrastProjectionSlotKind::Method,
        ],
        ContrastReportBundle::Custom => Vec::new(),
    }
}
```

如果 DSL 显式给了 `extra_slots`，则在 bundle 默认 slot 后附加，但不允许破坏 bundle 基本顺序。

## 十六、建议的实施顺序

## Phase 1：冻结对象层和编译合同

先补：

- `NormalizedContrastIntent`
- `CompiledContrastContract`
- `ContrastScope` / `DecisionRuleSpec`
- `report bundle -> projection slots`

## Phase 2：打通最小执行主线

先支持：

- 两组 unpaired continuous
- paired visit continuous
- binary effect
- `estimate / ci / p / decision`

## Phase 3：打通 3 个基础 shell

先实现：

- `inline_contrast`
- `visit_contrast`
- `decision_contrast`

并全部复用现有 `AxisSpec / TableLayoutGraph`。

## Phase 4：接通 authoring 与候选回填

重点是：

- request editor
- compare/reference/time 候选
- effect / decision 自动补全

## Phase 5：接通 model-backed contrast

让：

- ANCOVA
- MMRM
- logistic
- Cox

都输出同一套 `ContrastResultAtom`，再交给 `contrast shell` 投影。

## 十七、当前结论

`contrast grammar` 的正确主线，不是把“比较”做成 `summary` 的附属列，也不是让每个统计方法直接决定表长什么样。

更稳的路线是：

- 用 `ContrastRequest` 表达比较语义
- 用 `ContrastResultAtom` 统一结果协议
- 用 `ReportBundleSpec` 表达显示槽位
- 用 `ContrastShellSpec + AxisSpec` 复用现有行列投影机制
- 用短 DSL 作为 authoring 入口

这样才能在保持 DSL 简洁的同时，承接临床研究里最常见的比较语义，并为后续更复杂的模型和决策表留出稳定扩展位。

## 十八、本轮实现落点

截至本轮实现，核心主线已经从文档进入代码骨架，当前已落地的部分包括：

### 18.1 DSL / parser 已接入的新语句

当前 `contrast` block 已支持下面这些语句进入 parser 和 normalize：

- `compare reference "<level>" vs "<level>"[, "<level>"]`
- `compare pairwise`
- `compare trend`
- `compare all_vs_control reference "<level>"`
- `paired <visit-var>`
- `paired pairwise`
- `paired trend`
- `paired all_vs_control reference "<level>"`
- `paired reference "<level>" vs "<level>"`
- `effect <effect-kind>`
- `superiority [<higher_better|lower_better> <margin>]`
- `non_inferiority <higher_better|lower_better> <margin>`
- `equivalence <margin>`
- `equivalence lower <margin> upper <margin>`
- `alpha <number>`
- `sidedness <one_sided|two_sided>`
- `layout <shell-name>`

当前实现里：

- `compare`
  若使用 `reference ... vs ...`，会写入 `contrast_scope.reference / comparators`
- `compare pairwise / trend / all_vs_control`
  会写入 `contrast_scope.compare_strategy`
  `all_vs_control / pairwise` 会在 compiler 阶段 fan-out
- `paired`
  会写入 `contrast_scope.paired_variable`
- `paired pairwise / paired trend / paired all_vs_control / paired reference`
  会写入 `contrast_scope.paired_reference / paired_comparators / paired_compare_strategy`
  并由 compiler 在每个 `by` 组内展开纵向比较单元
- `effect`
  会写入 `estimand.effect_type`
- `superiority / non_inferiority / equivalence`
  会直接写入 `decision_rule.family / outcome_preference / direction / margin*`
  不再依赖旧的 `hypothesis / outcome / margin*` 分拆组装
  并参与 `lower_ci / upper_ci / two_sided_ci` 结论规则选择
- `margin / alpha / sidedness`
  会继续补充到 `decision_rule`
- `margin_lower / margin_upper`
  会进入等效性 decision rule 的双界值字段
- `layout`
  会写入 `layout / shell binding`

### 18.2 shell builder 已进入正式 contract 主线

本轮已不再使用“空 axis forest + 临时 grid”心智。

当前 contrast builder 已开始显式消费：

- `shell_binding`
- `row_axis_resolution`
- `column_axis_resolution`

并把它们写入：

- `TableLayoutGraph.axes`
- `TableLayoutGraph.grid`
- export 计划中的 planned row/column members

同时，本轮还把 contrast 的列轴从“单层 projection slot”推进到了更正式的：

`group -> measure`

当前行为是：

- `inline_contrast / visit_contrast`
  生成多层列头
- 顶层列头为 `group`
- 叶子列头为 `measure`
- 叶子列成员为 `group x projection slot`

这意味着当前 contract 已经不再只知道“有几个 slot”，而是开始知道“这些 slot 在哪个 group 下展开”。

### 18.2.1 compare fan-out 已进入 compiler 主线

本轮开始，下面这种语句：

```text
compare reference "Placebo" vs "Drug A", "Drug B"
```

不再只在一个 request 内保留多个 comparator scope，而是会在 compiler 阶段正式展开为多个对比单元：

- `Drug A vs Placebo`
- `Drug B vs Placebo`

当前实现行为是：

- `CompileDslResponse.normalized_contrasts`
  会产出多个展开后的 `NormalizedContrastIntent`
- `CompileDslResponse.contrast_contracts`
  会产出多个 `CompiledContrastContract`
- 每个 contract 有独立的：
  - `comparison_unit.contrast_id`
  - `comparison_unit.comparison_label`
  - `scope_resolution.reference/comparator`

在 render / execute / shell 路径里，如果同一 block 产出多个 contrast contract，系统会优先把它们合并成一张 contrast 表，而不是只消费第一条 contract。

### 18.2.2 compare strategy 已进入正式合同

当前 `compare strategy` 已不再只是 DSL 语法糖，而是进入了：

- `NormalizedContrastIntent.contrast_scope.compare_strategy`
- `CompiledContrastContract.compare_strategy`

当前已正式支持：

- `reference_vs`
- `all_vs_control`
- `pairwise`
- `trend`

其中：

- `all_vs_control`
  会根据 `reference` 自动从 group domain 推出其余 comparators
- `pairwise`
  会根据 group domain 两两展开
- `trend`
  当前先作为单一 strategy contract 进入统一对象层，执行层后续再补趋势检验方法

这意味着 compare 语义终于不再只依赖 `reference ... vs ...` 一种 authoring 句型。

### 18.3 当前已实现的 shell 驱动行为

当前默认行为为：

- `inline_contrast`
  - 单 comparison：默认把 `endpoint` 放到 row axis
  - 多 comparison：默认把 `comparison` 放到 row axis
- `visit_contrast`
  默认把 `visit -> comparison` 放到 row axis
- `decision_contrast`
  默认把 `contrast_member` 放到 row axis

当前列轴则已经进入两种模式：

- `inline_contrast / visit_contrast`
  默认走 `Reference / Comparator / Contrast` 复合表头
- `decision_contrast`
  默认走 `Reference / Comparator / Contrast` 复合表头，contrast 段再补 decision measures

这里需要特别说明：

- descriptives 默认保留
- 但默认不把多 comparison 展成超宽列壳
- 普通 fan-out comparison 应优先回到行轴
- visit-aware comparison 也应优先使用 `visit -> comparison` 两层行轴

因此 v0.2 当前实现的默认规则应调整为：

- `inline_contrast`
  - 单 comparison：行轴承接 `endpoint`
  - 多 comparison：行轴承接 `contrast_member`
  - 列轴承接 `Reference / Comparator / Contrast`
- `visit_contrast`
  - 行轴承接 `visit -> contrast_member`
  - 列轴承接 `Reference / Comparator / Contrast`
- `decision_contrast`
  - 行轴承接 `contrast_member`
  - 列轴承接 `Reference / Comparator / Contrast + decision slots`

这里的关键不是让 `contrast` 退化成 `summary`，而是承认临床 contrast 表的默认阅读顺序通常就是：

1. 先看各组样本量与组内结果
2. 再看组间差异、区间与 P 值
3. 如有需要，再看 margin / decision

因此默认保留 descriptives 应视为主线能力，而不是附加增强。

同时还应补一条 shell 选择原则：

- 如果 DSL 进入明显的 visit-aware 语义
  - 例如显式写了 `visit <visit-var>` 作为 visit 维度声明
  - 默认应自然切到 `visit_contrast`
  - 而不是因为有多个 comparator 就优先切到宽表或 decision 表

这里也需要固定 `visit` / `paired` 语句的分工：

- `visit <visit-var> = "<value>"`
  - 这是过滤句
  - provider 只在该 visit level 内执行横向组间比较
- `visit <visit-var>`
  - 这是 visit-aware 轴声明句
  - compiler 应按该变量的值域自动 fan-out 成多个 contract
  - 默认 shell 为 `visit_contrast`
  - 默认主表行为 `visit -> comparison`
- `paired <visit-var>`
  - 这是组内纵向比较的维度声明句
  - 语义是“在 `by` 的每个组内，沿 `paired` 变量做纵向比较”
  - 默认缺省等同 `paired strategy pairwise`
- `paired strategy pairwise`
  - 表示每个组内的 visit level 两两比较
- `paired strategy all_vs_control reference "<level>"`
  - 表示每个组内所有 level 与指定 reference level 比较
- `paired reference "<level>" vs "<level>"`
  - 表示每个组内显式指定纵向比较对

旧语法：

- `time ref <visit-var> = "<value>"`
- `time target <visit-var> = "<value>"`
- `pairing paired|unpaired|auto`

应从 DSL 主线、authoring 与 renderer 语义中移除。之所以拆成 `visit` 与 `paired` 两组写法，是为了避免把：

- “过滤到单个 visit”
- “声明按 visit 展开主表”
- “在每个组内做纵向配对比较”

混成一个动作。

此外，本轮对 `decision_contrast` 额外补齐了：

- `equivalence`
- `margin_lower`
- `margin_upper`

因此当 decision family 为 `equivalence` 时，默认 bundle 会切换到：

- `decision_equivalence`

默认 projection slots 会包含：

- `estimate`
- `ci95`
- `margin_lower`
- `margin_upper`
- `decision`

### 18.3.1 decision binding 已接入统一 contract

当前 compiler 已开始为 decision family 产出 `decision_binding`，统一承接：

- `formatter_key`
- `narrative_template_key`
- `conclusion_rule_key`
- `conclusion_rule_label`
- `evaluation_side`
- `positive_conclusion_text`
- `negative_conclusion_text`
- `diagnostics`

当前规则方向包括：

- `superiority`
  无界值时默认走 `Lower CI > 0`
- `superiority + higher_better + margin`
  默认走 `lower_ci >= margin`
- `superiority + lower_better + margin`
  默认走 `upper_ci <= margin`
- `non_inferiority + higher_better`
  默认走 `lower_ci >= margin`
- `non_inferiority + lower_better`
  默认走 `upper_ci <= margin`
- `equivalence`
  默认走 `CI within [margin_lower, margin_upper]`

同时，若系统发现下面情况，会把提醒写入 `decision_binding.diagnostics`：

- `equivalence` 的 `margin_lower >= margin_upper`
- `alpha` 未能解析成数值
- 显式 `sidedness` 与 family 默认统计口径不一致

### 18.3.2 narrative 已开始消费结果字段

本轮开始，decision narrative 不再只是 compiler 冻结一条静态说明，而是进入执行层的结果投影逻辑。

当前执行链路会先形成统一的 result field map，再由 narrative formatter 使用其中字段生成最终结论文本，例如：

- `ci_lower`
- `ci_upper`
- `margin`
- `margin_lower`
- `margin_upper`

这意味着：

- `decision` 单元格不再只回显 `Decision established`
- narrative 可以显式带出 `lower CI / upper CI / bounds`
- 后续接入真实 raw-data 或 plugin result 时，只需替换 result field map 的值，不必再改 narrative contract

当前示例输出形态为：

- `Non-inferiority established: lower CI -0.108 vs margin -0.12.`
- `Equivalence established: CI [-0.105, 0.035] vs bounds [-0.10, 0.10].`

### 18.3.3 trend strategy 已接入 plugin executor 主线

本轮把 `trend` 从“只有 compare strategy 对象”推进到了正式 plugin/executor 主线。

当前行为：

- 若 `compare strategy trend` 且未显式指定方法
  默认 method route 会落到 `trend_test`
- `trend_test` 已有独立 capability 与 plugin execution plan
- 默认 report bundle 会切到 `trend_basic`

`trend_basic` 当前默认 projection slots 为：

- `estimate`
- `test_statistic`
- `p_value`
- `method`

当前 trend plan 仍依赖 group domain 的 level 顺序作为有序组基础。后续若需要更强控制，可继续补：

- dose score
- order variable
- ordered contrast coefficient

### 18.4 当前仍属于下一步推进的部分

本轮只是把最小主线打通，下面这些仍建议继续推进：

- `shell -> AxisSpec` 的独立 builder 模块化
- `visit_contrast` 下多 visit 批量展开，而不只是单个 target visit
- visit-aware 组内纵向比较的第二类表
  - 默认不与组间比较主表主体混排
  - 后续可单独支持 `group -> visit comparison` 行轴
- `trend` strategy 的执行器与真实统计方法接入
- `decision rule narrative` 的最终文本生成与真实结果值绑定

## 十九、下一步开发建议

沿当前主线，下一步最顺的推进顺序建议是：

1. 先把 `NormalizedContrastIntent / CompiledContrastContract` 补齐到本文对象层
2. 再把 `report bundle -> projection slots -> AxisSpec` 这条映射链正式落地
3. 随后实现 `inline_contrast` 和 `decision_contrast` 两个最小 shell
4. 最后再补 visit-aware shell 与 model-backed contrast bridge

原因是：

- 对象层和投影层一旦稳定，后面的执行器与前端 authoring 才不会反复返工
- 当前系统已经具备行列投影骨架，优先复用这条主线性价比最高
- 先收口 DSL 与 projection，可同时兼顾下一步序贯推进和长期开发主线
