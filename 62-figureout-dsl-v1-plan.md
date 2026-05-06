# FigureOut DSL v1 草案：临床研究图形语法与 Pattern 规划

## 目标

FigureOut 是 TableOut 的 sibling engine，面向医药临床研究和临床试验中的正式图形输出。它不应只是 TableOut 的一个子语法，也不应完整复刻 ggplot2 / Vega-Lite / matplotlib。

本文回答：

1. 临床研究最常用的图有哪些
2. FigureOut DSL 如何兼顾极简、AI 可写、人工可审和图形灵活度
3. 如何借鉴 ggplot2 的 layer 思想，但不让 DSL 变成通用绘图库脚本
4. 如何支持默认数据集和 layer 级数据集覆盖
5. FigureOut 如何接入 Markdown-first report source

## 一句话结论

FigureOut DSL v1 推荐采用：

```text
主语句 figure-first
+ pattern 作为主语句内的第一层语义属性
+ 全局默认数据集和默认映射
+ 受控 ggplot-like layer
+ layer 级 data/mapping/stat 覆盖
+ 后端统一生成 CanonicalFigure IR
```

用户侧主要写：

````markdown
```{figureout #fig-primary-profile}
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
  title "Mean Change from Baseline Over Time"
end
```
````

## 1. FigureOut 与 TableOut 的关系

FigureOut 和 TableOut 共享：

- project metadata
- dataset registry
- variable semantics
- `population / visit / where`
- `pattern` registry 思路
- provenance / audit 协议
- Markdown fenced block 接入方式

但不共享：

- 表的 row / column / cell 语义
- 图的 mark / encoding / scale / layer 语义
- block 内部核心 DSL

推荐关系：

```text
Markdown Report Source
  -> {tableout} fenced block -> TableOut engine -> CanonicalTable
  -> {figureout} fenced block -> FigureOut engine -> CanonicalFigure
```

## 2. 临床研究最常用图型

第一批图型应围绕真实 TFL / CSR / submission / medical review 需求，而不是通用图库功能。

## 2.1 受试者流转与研究过程

常见图：

- `disposition_flow`
- `enrollment_over_time`
- `visit_completion_plot`
- `subject_timeline`
- `swimmer_plot_time_ready`
- `swimmer_plot`

用途：

- 入组、随机、完成、退出的流转展示
- 按时间查看入组速度
- 查看受试者访视、暴露、事件时间线

优先级：

- `swimmer_plot_time_ready` P1
- `swimmer_plot` P2
- `enrollment_over_time` P2
- `disposition_flow` P2

## 2.2 基线与分布

常见图：

- `boxplot_by_group`
- `violin_plot`
- `histogram_by_group`
- `density_plot`
- `scatter_matrix`

用途：

- 连续变量分布
- 组间基线差异
- 数据探索和医学审查

优先级：

- `boxplot_by_group` P0
- `histogram_by_group` P1
- `density_plot` P2

## 2.3 疗效纵向趋势

常见图：

- `mean_profile_plot`
- `change_from_baseline_profile`
- `spaghetti_plot`
- `individual_profile_plot`
- `dose_response_curve`

用途：

- 展示均值随访视变化
- 展示 change from baseline
- 展示个体轨迹和离群
- 展示剂量反应趋势

优先级：

- `mean_profile_plot` P0
- `change_from_baseline_profile` P0
- `spaghetti_plot` P1
- `dose_response_curve` P2

## 2.4 治疗效应与亚组

常见图：

- `forest_plot_from_table`
- `forest_plot_from_model`
- `forest_plot_with_lm`
- `forest_plot_with_logistic`
- `subgroup_forest_plot`
- `effect_profile_plot`
- `interaction_plot`

用途：

- 展示 treatment effect
- 展示亚组一致性
- 展示估计值、CI、p-value 或 interaction

优先级：

- `forest_plot_from_table` P0
- `forest_plot_from_model` P0
- `forest_plot_with_lm` P0
- `forest_plot_with_logistic` P0
- `subgroup_forest_plot` P0
- `interaction_plot` P1

## 2.5 生存与事件时间

常见图：

- `km_curve`
- `cumulative_incidence_curve`
- `event_rate_over_time`
- `hazard_plot`

用途：

- time-to-event endpoint
- 生存率、无进展生存、事件累积发生
- censoring 和 risk table 展示

优先级：

- `km_curve` P0
- `cumulative_incidence_curve` P1
- `event_rate_over_time` P2

## 2.6 二分类、应答和瀑布图

常见图：

- `responder_bar`
- `stacked_response_bar`
- `waterfall_plot`
- `best_percent_change_plot`

用途：

- ORR / responder rate
- 最佳百分比变化
- 肿瘤疗效、biomarker response

优先级：

- `waterfall_plot` P0
- `responder_bar` P1
- `stacked_response_bar` P1

## 2.7 安全性

常见图：

- `ae_incidence_bar`
- `ae_forest_plot`
- `exposure_adjusted_event_rate_plot`
- `lab_shift_heatmap`
- `lab_value_profile`
- `vital_sign_profile`

用途：

- AE 发生率比较
- 特定 AE / AESI 展示
- 暴露校正事件率
- 实验室 shift 和纵向指标

优先级：

- `ae_incidence_bar` P0
- `lab_value_profile` P0
- `lab_shift_heatmap` P1
- `ae_forest_plot` P2

## 2.8 PK / PD 和生物标志物

常见图：

- `concentration_time_profile`
- `pk_boxplot_by_time`
- `exposure_response_plot`
- `biomarker_profile`
- `correlation_scatter`

用途：

- 药物浓度随时间变化
- 暴露-反应关系
- biomarker 变化

优先级：

- `concentration_time_profile` P1
- `exposure_response_plot` P2
- `correlation_scatter` P1

## 3. FigureOut DSL 设计原则

## 3.1 Primary Statement First, Pattern Inside

大多数临床图不应从 `layer` 开始写，也不应把 `pattern / use / title` 漂在主语句外面。

推荐从 `figure` 主语句开始，因为它定义这段 DSL 的主对象；随后在主语句内部马上声明 `pattern`。

```tdsl
figure CHG by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
end
```

这样 AI 和人工先表达“这是什么图”，再表达“采用什么临床图型”，系统再补默认 layer、scale、legend、annotation。

## 3.2 默认数据集优先

每个 figure block 应有一个默认数据集：

```tdsl
use ADEFF
```

所有 layer 默认继承该数据集。只有需要叠加其他来源时，才在 layer 上覆盖：

```tdsl
layer hline from THRESHOLDS y=ULN
```

## 3.3 Layer 是受控扩展点

FigureOut 借鉴 ggplot2 的 layer 思想：

- 一个图由多个 layer 叠加
- 每个 layer 可以有自己的 mark、data、mapping、stat、style

但 v1 不直接复刻 ggplot2 的完整语法。

原因：

- ggplot2 很强，但太偏通用绘图脚本
- 临床交付需要可审计、低歧义、默认规则强
- AI 写完整 ggplot 代码容易夹带无关 theme / scale / transform

## 3.4 一行一语句

继续沿用 TableOut DSL 的风格：

- 每行一条 statement
- block 以 `figure` 开头，以 `end` 结束
- 不做深层嵌套
- layer v1 先用单行受控 key-value

## 3.5 Pattern capability matrix

不是所有语句都应对所有 pattern 默认有效。

推荐做法是：每个 figure pattern 在 registry 中声明自己的能力矩阵。

例如：

```text
pattern mean_profile_plot
  supports: series, facet, stat, layer ribbon/line/point, scale, axis
  rejects: risk_table, censor, survival_time

pattern km_curve
  supports: series, stat km_survival, layer step/censor/risk_table, scale, axis
  rejects: ribbon ci95, boxplot, waterfall_sort

pattern subgroup_forest_plot
  supports: effect estimate/ci, data_table_panel, layer point/errorbar/vline/text
  rejects: facet, ribbon, risk_table
```

编译器行为：

- pattern 支持的语句正常编译
- pattern 不支持但有明确替代的语句给 diagnostic suggestion
- pattern 不支持且无合理解释的语句报错
- 未声明 pattern 时走 generic figure mode，只允许少量通用语句

这样比“默认所有语法都能用，再靠例外禁止”更稳。

## 3.6 Generic figure mode

`pattern` 是强烈推荐，但不应是绝对必需。

没有 `pattern` 时，FigureOut 可进入 generic figure mode：

```tdsl
figure AVAL by AVISIT
  use ADEFF
  series TRT01A
  layer line
  layer point
end
```

默认规则：

- 有 `layer` 时按显式 layer 编译
- 无 `layer` 时根据 x/y 类型给一个最小默认
- 连续 y + 离散/有序 x：默认 `line + point`
- 连续 y + 连续 x：默认 `point`
- 分类 y 或 count 场景：建议用户显式写 `pattern` 或 `stat`

generic mode 只解决探索和快速草图，不应承接临床交付图的完整默认规则。

## 4. FigureOut DSL v1 基本结构

## 4.1 最小结构

```tdsl
figure <y-variable> by <x-variable>
  pattern <figure-pattern>
  use <dataset>
end
```

例子：

```tdsl
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
end
```

## 4.2 推荐完整结构

```tdsl
figure CHG by AVISIT
  pattern change_from_baseline_profile
  use ADEFF
  population EFFFL
  where PARAMCD == "FEV1"
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
  facet PARAM
  title "Change from Baseline by Visit"
end
```

## 4.3 Markdown fenced block 形态

推荐：

````markdown
```{figureout #fig-change-profile cache=true}
figure CHG by AVISIT
  pattern change_from_baseline_profile
  use ADEFF
  population EFFFL
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
  title "Change from Baseline by Visit"
end
```
````

fenced header 只承接：

- block id
- cache
- run policy
- output placement
- review status

不要把 `pattern / use / population / title` 放进 fenced header。

## 5. 关键语句定义

## 5.1 `figure`

```tdsl
figure <y> by <x>
```

含义：

- 定义默认 y / x 映射
- 后续 layer 默认继承这组映射

例子：

```tdsl
figure AVAL by AVISIT
```

对于无传统 y/x 的图型，可用 pattern 专属 head。第一版可以先支持常规 `figure y by x`，TTE 专项 head 后续再加。

## 5.2 `pattern`

```tdsl
pattern <figure-pattern-key>
```

选择临床图型。pattern 决定默认 layer、stat、scale、annotation、legend 和 export hint。

## 5.3 `use`

```tdsl
use <dataset>
```

定义默认数据集。所有语句默认消费该数据集，除非 layer 明确 `from <dataset>`。

## 5.4 `population`

```tdsl
population <flag-var>
```

和 TableOut 一致，默认解释为：

```text
FLAG == preferred_positive_value
```

preferred value 来自 project metadata / profile。

## 5.5 `where`

```tdsl
where <filter-expr>
```

通用过滤。

## 5.6 `visit`

```tdsl
visit <visit-var>
visit <visit-var> = "<value>"
```

两种模式：

- 无值：作为 visit dimension
- 有值：作为 visit filter

## 5.7 `series`

```tdsl
series <variable>
```

`series` 定义图形的语义分组和几何连接单元。

它不只是视觉映射。对折线图而言，`series` 决定哪些点连成同一条线；对 bar / boxplot 而言，`series` 决定分组统计和并列展示；对 KM 曲线而言，`series` 决定分组生存曲线。

```tdsl
series TRT01A
```

含义：

- 语义分组变量是 `TRT01A`
- line / ribbon / point 按 `TRT01A` 分成不同 series
- 默认 color 通常使用 `TRT01A`
- legend 使用 `TRT01A`
- linetype 是否也使用 `TRT01A` 由 pattern / layout 决定

没有 `series` 时：

- line layer 会把所有点视为一个 series
- 如果这会造成跨治疗组、跨 subject、跨 subgroup 错连，编译器应给 warning
- pattern 可根据 treatment / subgroup 型 metadata 自动建议 `series TRT01A`

## 5.8 视觉通道映射

视觉通道建议用直接语句，而不是 `encode`。

推荐：

```tdsl
color TRT01A
linetype REGION
shape SEX
alpha DOSE
```

这些语句只表达视觉映射，不定义几何分组。

常见简写：

```tdsl
series TRT01A
color TRT01A
linetype REGION
```

如果只写：

```tdsl
series TRT01A
```

则 pattern / layout 决定默认视觉映射，通常是 `color TRT01A`。

layer 内也允许局部覆盖：

```tdsl
layer line color=TRT01A linetype=REGION
layer point color=TRT01A shape=SEX
```

不推荐 v1 使用：

```tdsl
group color linetype=REGION
```

这类省略式语法不够清楚，AI 生成时也容易歧义。

推荐规则：

- `series` 管统计和几何分组
- `color / linetype / shape / alpha` 管视觉通道
- 没有视觉通道语句时，pattern 决定如何把 series 投影到 color / linetype / legend

## 5.9 `facet`

```tdsl
facet <variable>
facet row=<var> column=<var>
```

第一版可先支持单变量：

```tdsl
facet PARAM
```

## 5.10 `stat`

```tdsl
stat <stat-key>
```

常见 stat：

- `identity`
- `count`
- `count_pct`
- `mean`
- `mean_se`
- `mean_ci`
- `median_q1q3`
- `km_survival`
- `hazard_ratio`
- `odds_ratio`
- `risk_difference`

## 5.11 `layer`

基础语法：

```tdsl
layer <mark>
layer <mark> <stat-or-role>
layer <mark> from <dataset> <mapping/option-list>
```

例子：

```tdsl
layer line
layer point
layer ribbon ci95
layer hline y=0
layer hline from THRESHOLDS y=ULN
layer text from ANNOTATIONS x=AVISIT y=AVAL label=NOTE
```

layer 默认继承：

- block-level `use`
- block-level `where`
- block-level `population`
- block-level `figure y by x`
- block-level `series`
- block-level `stat`

layer 可以覆盖：

- dataset
- y / x
- series
- stat
- style
- filter

### hline / vline 的数据语义

```tdsl
layer hline y=0
```

表示画一条常量水平线。

```tdsl
layer hline from LAB_LIMITS y=ULN
```

表示从 `LAB_LIMITS` 数据集中读取 `ULN` 列。默认行为不是“无脑每行画一条线”，而是由 layer role 决定：

- 如果 `LAB_LIMITS` 在当前 figure scope 下解析为 1 行，画 1 条线
- 如果存在 `by` 或 `match` 规则，则按匹配后的每个 panel / facet / series 画对应参考线
- 如果解析为多行且没有匹配规则，编译器应报错，要求用户显式写 `match`

例如：

```tdsl
layer hline from LAB_LIMITS y=ULN match PARAMCD
```

含义：

- 当前主图按 `PARAMCD` 或当前 filter 确定实验室指标
- 参考线从 `LAB_LIMITS` 中匹配同一 `PARAMCD`
- 每个 facet / panel 使用对应 ULN

这是临床图很重要的规则，否则 lab reference line 会很容易画错。

## 5.12 `layout`

```tdsl
layout <layout-key>
```

layout 是 projection / style preset，不是底层 theme 脚本。

例子：

- `line_with_errorbar`
- `line_with_ci_band`
- `forest_standard`
- `km_with_risk_table`
- `waterfall_standard`
- `boxplot_with_jitter`

## 5.13 `scale`

scale 应进入 v1，因为临床图常见算术尺度、对数尺度、百分数和手工 tick。

推荐语法：

```tdsl
scale y linear
scale y log
scale y percent
scale y range=0..100
scale y ticks=0,25,50,75,100
scale y range=0..100 ticks=0,20,40,60,80,100
scale x discrete order=metadata
```

说明：

- `linear` 是默认算术尺度
- `log` 常用于 PK、浓度、HR/OR forest plot
- `percent` 是显示格式，不一定改变原始值
- `range` 控制显示范围
- `ticks` 控制刻度
- `order=metadata` 表示使用项目 metadata / profile 中的 level 顺序

## 5.14 `axis`

axis 负责标签和轴显示，不负责计算。

推荐语法：

```tdsl
axis y label="Mean change from baseline"
axis x label="Visit"
axis y label="Survival probability (%)"
axis x rotate=45
```

axis 和 scale 分工：

- `scale` 管尺度、范围、刻度、格式
- `axis` 管标签、旋转、显示样式

## 5.15 `title`

```tdsl
title "Mean Profile Over Time"
```

定义 block 内标题。报告层编号和 caption 仍由 Markdown report composition 管理。

## 6. Layer 设计细节

## 6.1 Layer Mark 清单

v1 推荐支持：

- `point`
- `line`
- `bar`
- `stacked_bar`
- `boxplot`
- `ribbon`
- `errorbar`
- `hline`
- `vline`
- `text`
- `area`
- `step`
- `risk_table`
- `rug`
- `tile`
- `segment`
- `censor`
- `smooth`
- `flow`

## 6.2 Layer 继承模型

```tdsl
figure CHG by AVISIT
  use ADEFF
  population EFFFL
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
end
```

含义：

- 三个 layer 都使用 `ADEFF`
- 三个 layer 都使用 `EFFFL`
- 三个 layer 都使用 `x=AVISIT, y=CHG`
- 三个 layer 都按 `TRT01A` 分成不同 series
- ribbon 使用 CI 区间

## 6.3 Layer 级数据集覆盖

```tdsl
figure AVAL by ADY
  use ADLB
  population SAFFL
  series TRT01A
  layer line
  layer hline from LAB_LIMITS y=ULN label="ULN"
  layer hline from LAB_LIMITS y=LLN label="LLN"
end
```

含义：

- 主线来自 `ADLB`
- 参考线来自 `LAB_LIMITS`
- 两个数据集都进入 provenance

## 6.4 Layer 顺序

layer 顺序就是绘制顺序。

```tdsl
layer ribbon ci95
layer line
layer point
```

先画 ribbon，再画 line，再画 point。

## 6.5 Stat 自动计算与 layer shorthand

FigureOut 不要求用户先手工算好 stat 再画图。

推荐模型：

```text
DSL 声明需要什么统计对象
  -> compiler 生成 stat requirements
  -> execution 生成 figure result atoms
  -> layer 绑定 result atoms
```

因此：

```tdsl
stat mean_ci
layer ribbon ci95
layer line
layer point
```

含义是：

- `stat mean_ci` 声明默认统计需求
- `layer ribbon ci95` 需要 y 的 95% CI 上下界
- `layer line` 在该 stat 下默认画 mean
- `layer point` 在该 stat 下默认画 mean

也允许更短：

```tdsl
layer ribbon ci95
layer line mean
layer point mean
```

如果没有显式 `stat`：

- pattern 可以补默认 stat
- layer 可以从 `ci95 / mean / median / count_pct` 推断 stat requirement

例如：

```tdsl
figure CHG by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  layer ribbon ci95
  layer line mean
end
```

编译器应自动生成：

```text
stat requirement: mean, ci95 of CHG by AVISIT + TRT01A
```

推荐保留 `stat` 语句，因为它让整张图的统计意图更清晰；但 layer shorthand 可以减少重复。

## 6.6 Layer 级 stat 覆盖

有些图需要不同 layer 使用不同统计。

例如：

```tdsl
figure AVAL by AVISIT
  use ADEFF
  series TRT01A
  layer boxplot stat=identity
  layer point stat=mean
```

这里：

- boxplot 使用原始分布
- point 叠加均值

这种能力应支持，但建议作为高级能力，不鼓励简单图一开始就写复杂 layer stat。

## 7. 第一批 Figure Pattern 清单

## 7.1 P0 Patterns

| key                            | 场景                  | 默认 stat       | 默认 layers                 | 默认 layout             |
| ------------------------------ | ------------------- | ------------- | ------------------------- | --------------------- |
| `mean_profile_plot`            | 均值随访视变化             | `mean_ci`     | ribbon/line/point         | `line_with_ci_band`   |
| `change_from_baseline_profile` | CHG 随访视变化           | `mean_ci`     | ribbon/line/point/hline   | `line_with_ci_band`   |
| `boxplot_by_group`             | 组间分布                | `identity`    | boxplot/point             | `boxplot_with_jitter` |
| `forest_plot_from_table`       | 预计算 effect table    | `inference_ci` | point/errorbar/vline      | `forest_standard`     |
| `forest_plot_from_model`       | 已有 model result       | `model_ci`    | point/errorbar/vline      | `forest_standard`     |
| `forest_plot_with_lm`          | 原始数据线性模型           | `model_ci`    | point/errorbar/vline      | `forest_standard`     |
| `forest_plot_with_logistic`    | 原始数据 logistic 模型    | `model_ci`    | point/errorbar/vline      | `forest_standard`     |
| `subgroup_forest_plot`         | 亚组 treatment effect | `identity`    | point/errorbar/vline/text | `forest_subgroup`     |
| `km_curve`                     | 生存曲线                | `km_survival` | step/risk\_table/censor   | `km_with_risk_table`  |
| `waterfall_plot`               | 最佳百分比变化             | `identity`    | bar/hline/text            | `waterfall_standard`  |
| `ae_incidence_bar`             | AE 发生率              | `count_pct`   | bar/text                  | `grouped_bar`         |
| `lab_value_profile`            | 实验室纵向指标             | `mean_ci`     | ribbon/line/point/hline   | `line_with_reference` |

## 7.2 P1 Patterns

| key                          | 场景        | 默认 stat     | 默认 layers          | 默认 layout             |
| ---------------------------- | --------- | ----------- | ------------------ | --------------------- |
| `spaghetti_plot`             | 个体轨迹      | `identity`  | line               | `subject_profile`     |
| `responder_bar`              | 应答率       | `count_pct` | bar/text           | `response_bar`        |
| `stacked_response_bar`       | 响应等级分布    | `count_pct` | stacked\_bar/text  | `stacked_bar`         |
| `lab_shift_heatmap`          | 实验室 shift | `count_pct` | tile/text          | `shift_heatmap`       |
| `swimmer_plot_time_ready`    | 已整理受试者时间线 | `identity`  | segment/point/text | `swimmer_timeline`    |
| `swimmer_plot`               | 多域组装受试者时间线 | assembly    | segment/point/text | `swimmer_timeline`    |
| `concentration_time_profile` | PK 浓度时间   | `mean_ci`   | ribbon/line/point  | `logy_line_profile`   |
| `correlation_scatter`        | 两变量关系     | `identity`  | point/smooth       | `scatter_with_smooth` |

## 7.3 P2 Patterns

| key                          | 场景    | 默认 stat                | 默认 layers         | 默认 layout           |
| ---------------------------- | ----- | ---------------------- | ----------------- | ------------------- |
| `disposition_flow`           | 受试者流转 | `count`                | flow/text         | `flow_standard`     |
| `enrollment_over_time`       | 入组速度  | `count`                | line/bar          | `cumulative_count`  |
| `dose_response_curve`        | 剂量反应  | `mean_ci`              | line/point/ribbon | `dose_response`     |
| `cumulative_incidence_curve` | 累积发生  | `cumulative_incidence` | step/risk\_table  | `cuminc_standard`   |
| `exposure_response_plot`     | 暴露-反应 | `identity`             | point/smooth      | `exposure_response` |

## 8. Pattern 与 Layer 的关系

pattern 是高层临床意图，layer 是局部覆盖机制。

```tdsl
figure CHG by AVISIT
  pattern change_from_baseline_profile
  use ADEFF
  population EFFFL
  series TRT01A
end
```

编译器可默认补：

```tdsl
stat mean_ci
layer ribbon ci95
layer line
layer point
layer hline y=0
layout line_with_ci_band
```

推荐规则：

- 没有 layer：pattern 注入默认 layers
- 有 layer：显式 layer 优先，pattern 只补缺失的必要 layer
- `layout` 只影响投影和默认样式，不改变计算语义

## 8.1 复合图不是普通图的例外

临床研究里有一类非常重要的复合图：

- `subgroup_forest_plot`：左侧亚组 label / N / estimate table，右侧 forest plot
- `km_curve`：上方 KM 曲线，下方 number-at-risk table
- `lab_shift_heatmap`：热图 + cell count / percentage label
- `waterfall_plot`：bar plot + response category annotation

这些不应被当成“画完标准图后再套一个表”的临时拼接。

推荐将它们建模为 `CompositeFigure`：

```text
CanonicalFigure
  components:
    plot_panel
    data_table_panel
    risk_table_panel
    annotation_panel
```

其中：

- forest plot 的左侧数据 table 是 figure 的 `data_table_panel`
- KM 的 risk table 是 figure 的 `risk_table_panel`
- 它们共享 x/y 对齐、行高、排序、provenance 和交互选择

这类 panel 不等同于完整 TableOut table。

判断规则：

- 如果表格只是服务于一个图的坐标、风险人数、亚组 label、估计值展示，应归入 FigureOut composite figure
- 如果表格是独立交付物、可单独编号、可单独编辑和导出，应归入 TableOut

## 8.2 复合图语法

复合图应由 pattern 默认注入必要 panel。

例如：

```tdsl
figure HR by SUBGROUP
  pattern subgroup_forest_plot
  use EFFECTS
  panel table columns=SUBGROUP,N,ESTIMATE,CI95
  layer point x=HR y=SUBGROUP
  layer errorbar xmin=LOWER xmax=UPPER y=SUBGROUP
  layer vline x=1
  scale x log
end
```

KM 曲线：

```tdsl
figure survival by AVAL
  pattern km_curve
  use ADTTE
  population SAFFL
  where PARAMCD == "PFS"
  event CNSR
  series TRT01A
  stat km_survival
  layer step
  layer censor
end
```

KM v1 合同：

- `figure survival by AVAL` 中 `AVAL` 是事件/删失时间，`survival` 是输出 metric。
- `event CNSR` 使用 ADaM TTE 约定：`CNSR = 0` 表示事件，非 0 表示删失。
- `stats-survival` 的 `survival.km` 输出两类 atoms：
  - `metric_key = survival`：step curve 节点。
  - `metric_key = censor`：删失标记，value 为该时点曲线高度。
  - `metric_key = risk_table_n`：指定时间点的 at-risk 人数，用于下方 risk table panel。
- `FigureArtifactV1.layer_plan.step_layer / censor_layer` 驱动 SVG/static renderer。
- risk table 已进入 v1 复合面板合同：`FigureArtifactV1.panels[]` 中 `kind = risk_table`，由 SVG/static renderer 按同一条 x 轴对齐渲染。

推荐新增：

```tdsl
panel table columns=...
panel risk_table times=...
```

`panel` 只用于复合 figure 内部组件，不用于普通 TableOut 表。

当前已实现的是 `panel risk_table times=0,5,10,...`。它不会重新读取 dataset；run pipeline 会把 times 传给 `survival.km`，统计包产出 `risk_table_n` atoms，绑定层再把这些 atoms 固化成 `FigurePanelV1`。

## 8.3 对 CanonicalFigure 的影响

复合图要求 CanonicalFigure 不只是 layers 数组。

它至少要有：

- `layers`
- `components`
- `panel_layout`
- `shared_scales`
- `alignment_constraints`
- `component_provenance`

否则 forest plot 和 KM risk table 会被迫在 renderer 里临时拼接，后续交互、导出和审计都会不稳定。

## 9. DSL 示例

## 9.1 均值趋势图

```tdsl
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  where PARAMCD == "FEV1"
  series TRT01A
  stat mean_ci
  title "Mean FEV1 by Visit"
end
```

## 9.2 带参考线的实验室指标图

```tdsl
figure AVAL by ADY
  pattern lab_value_profile
  use ADLB
  population SAFFL
  where PARAMCD == "ALT"
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
  layer hline from LAB_LIMITS y=ULN label="ULN"
  layer hline from LAB_LIMITS y=LLN label="LLN"
  title "ALT Over Time"
end
```

## 9.3 Forest Plot

```tdsl
figure HR by SUBGROUP
  pattern subgroup_forest_plot
  use EFFECTS
  panel table columns=SUBGROUP,N,HR,CI95
  layer point x=HR y=SUBGROUP
  layer errorbar xmin=LOWER xmax=UPPER y=SUBGROUP
  layer vline x=1
  scale x log
  title "Subgroup Treatment Effect"
end
```

## 9.4 KM 曲线

```tdsl
figure AVAL by ADY
  pattern km_curve
  use ADTTE
  population EFFFL
  where PARAMCD == "PFS"
  series TRT01A
  stat km_survival
  layer step
  layer censor
  panel risk_table times=0,3,6,9,12
  layout km_with_risk_table
  title "Progression-Free Survival"
end
```

## 9.5 Waterfall Plot

```tdsl
figure PCHG by USUBJID
  pattern waterfall_plot
  use ADRS
  population EFFFL
  where PARAMCD == "BESTCHG"
  color RESP
  layer bar
  layer hline y=-30 label="Response threshold"
  title "Best Percentage Change from Baseline"
end
```

## 10. 与 ggplot2 的关系

FigureOut 应借鉴 ggplot2 的思想：

- default data
- mapping
- stat
- geom/layer
- facet
- scale

但不建议复刻 ggplot2 语法。

推荐对应关系：

| ggplot2 概念                | FigureOut 概念            |
| ------------------------- | ----------------------- |
| `ggplot(data, aes(x, y))` | `figure y by x` + `use` |
| `geom_line()`             | `layer line`            |
| `geom_point()`            | `layer point`           |
| `geom_ribbon()`           | `layer ribbon ci95`     |
| `facet_wrap()`            | `facet`                 |
| `stat_summary()`          | `stat mean_ci`          |
| `theme_*()`               | `layout`                |
| `scale_*()`               | 后续 `scale` 语句           |

这样 AI 可以迁移 ggplot2 心智，但不会生成大量通用绘图代码。

## 11. 后续可扩展语句

v1 暂不强制实现，但应预留：

```tdsl
legend position=bottom
annotate text x="Week 12" y=0.5 label="Primary timepoint"
theme clinical_default
```

这些属于投影、标注和主题控制，不应优先于 `pattern / stat / layer / scale / axis`。

## 12. CanonicalFigure IR 方向

FigureOut 编译后应进入 `CanonicalFigure`。

建议核心对象：

```text
CanonicalFigure
  semantic:
    figure_kind
    figure_pattern
    dataset_scope
    population_scope
    mappings
    series
    facet
    stat_requirements
  layers:
    layer_id
    mark
    dataset_scope
    mapping
    stat
    style
    provenance_ref
  components:
    component_id
    component_kind
    data_scope
    columns_or_marks
    alignment
    provenance_ref
  projection:
    layout_pattern
    panel_layout
    shared_scales
    scales
    legends
    annotations
    output_size
  provenance:
    source refs
    default resolution refs
```

关键原则：

- layer 不直接输出 SVG/Canvas
- layer 先进入 CanonicalFigure
- render 层再投影为 SVG/Canvas/HTML/PPTX
- 每个 mark 应有 provenance / interaction id

## 12.1 渲染后端建议

FigureOut 不应把某个前端图库作为唯一内部真相。

推荐：

```text
FigureOut DSL
  -> CanonicalFigure
  -> RenderSpec
  -> renderer adapter
```

可选 renderer：

- Plotly
- Vega-Lite / Vega
- ECharts
- 自研 SVG renderer
- Canvas/WebGL renderer

你的判断是对的：出图系统的大量工程量会落在 adapter 上。

但 adapter 的工作量不只取决于图库 API，还取决于我们把 `CanonicalFigure` 设计得是否接近目标 renderer 的能力边界。

因此早期 renderer 选择必须考虑：

- 临床常用图型覆盖度
- 复合图布局能力
- 交互能力
- 静态导出质量
- SSR / server-side export
- 与前端工作台集成成本
- 后续是否容易替换或增加 adapter

### Plotly 是否适合

Plotly 适合第一阶段作为交互式预览 renderer：

- 常见 line / scatter / bar / box / heatmap / subplot 支持好
- hover、legend、zoom、selection 交互成熟
- 支持 SVG 和 WebGL 路线
- 做 exploratory preview 和 web workbench 很方便
- Plotly trace 模型和 FigureOut layer 模型比较接近，早期 adapter 成本较低

但不建议把 Plotly JSON 当 CanonicalFigure。

原因：

- Plotly 的 trace/layout 是具体渲染器合同，不是临床图语义合同
- forest + data table、KM + risk table 这类复合临床图可能需要额外布局层
- 未来 DOCX / PPTX / PDF / 静态审计导出不应被单一 JS renderer 绑死
- Plotly 的 publication-grade 细节控制、复杂复合排版和 regulatory-style 输出，可能需要额外封装

推荐策略：

- 第一阶段主 renderer：Plotly adapter，用于 web workbench 交互预览
- 复合图：由 CanonicalFigure 的 `components / panel_layout` 先建模，再由 adapter 选择 Plotly subplot/table 或自研 SVG 组合
- 交付级静态图：保留 SVG renderer / server-side export 路线，不把导出质量完全压在 Plotly 上
- 大量点或高性能场景：可再接 Canvas/WebGL renderer

### Vega-Lite / ECharts 的位置

Vega-Lite 的优势是声明式 grammar、layer、facet、transform 和 interaction 体系很成熟，适合借鉴 IR 思路或作为部分 renderer adapter。

ECharts 的优势是工程渲染能力强，Canvas/SVG 切换和大数据场景较成熟，适合 dashboard / preview 场景。

但 FigureOut 的核心仍应是自己的 `CanonicalFigure`，而不是直接选择某个库的 spec 作为内部 IR。

## 12.2 Renderer 选择建议

短期建议：

```text
CanonicalFigure
  -> Plotly adapter for interactive preview
  -> SVG/static adapter for publication/export-critical figures
```

不建议第一阶段同时深度做 Plotly、Vega-Lite、ECharts 三套 adapter。

原因：

- 三套 adapter 会分散核心 IR 打磨
- 临床图型的复合布局和审计语义比图库覆盖度更关键
- 先用 Plotly 快速验证 FigureOut DSL 和交互工作台更现实

中期建议：

- Plotly adapter 继续负责快速交互和多数普通图
- 自研 SVG/static adapter 负责 forest、KM risk table、regulatory-style composite figure
- 如果 dashboard / 大量点 / Canvas 性能需求明确，再接 ECharts 或 Canvas/WebGL adapter

最终形式：

```text
CanonicalFigure 是唯一内部语义真相
RenderSpec 是中间渲染合同
Plotly / SVG / ECharts / Canvas 都只是 adapter
```

其中：

- `CanonicalFigure` 负责临床语义、stat requirements、components、provenance
- `RenderSpec` 负责已解析的视觉布局、panel、scale、legend、mark geometry
- adapter 负责把 RenderSpec 翻译为具体图库或导出格式

这样可以承认 adapter 是主要工程量，同时避免在第一版就被某个图库的表达边界锁死。

## 12.3 交付级 SVG / static renderer

交付级 static renderer 工作量不小，但可控。

前提是目标不是重做 ggplot2 / Plotly，而是只覆盖临床交付高频图型。

推荐输出策略：

```text
SVG 为主
PNG 为辅
PDF / PPTX / DOCX 通过 SVG 或中间图形对象导出
```

不推荐把 PNG 或 GIF 作为正式交付主格式。

原因：

- `SVG` 是矢量格式，放大不糊，适合报告、PPT、PDF 和审查
- `SVG` 可以保留 mark / annotation / panel 的结构 id，利于 provenance 和批注
- `PNG` 适合兜底、预览和兼容性导出，但不适合作为主交付格式
- `GIF` 基本不适合临床正式输出，除非用于动画预览
- `PDF` 更像最终包格式，不宜作为 renderer 内部第一产物
- `PPTX / DOCX` 可以先嵌 SVG 或高分辨率 PNG，后续再考虑 native shapes

推荐导出路径：

```text
RenderSpec
  -> SVG static renderer
  -> SVG
      -> PNG fallback
      -> PDF embed/convert
      -> PPTX/DOCX embed
```

后期如果要做特别高质量的 PPTX，可再增加：

```text
RenderSpec -> PPTX native shapes
```

但这不应是第一阶段目标。

## 12.4 Static renderer 的边界

不要一开始做完整通用 SVG 绘图库。

第一版 static renderer 只需要有限 primitive：

- `line`
- `polyline`
- `path`
- `rect`
- `circle`
- `text`
- `axis`
- `legend`
- `grid`
- `clip`
- `panel`
- `table cell`
- `errorbar`
- `ribbon polygon`

优先支持的图型：

- `mean_profile_plot`
- `forest_plot_from_table / forest_plot_from_model / forest_plot_with_lm / forest_plot_with_logistic`
- `km_curve` + risk table
- `waterfall_plot`
- `lab_shift_heatmap`
- `ae_incidence_bar`
- `boxplot_by_group`

真正复杂的不是这些 primitive，而是：

- 文本测量和换行
- 轴刻度计算
- 多 panel 对齐
- forest 左表右图同步行高
- KM risk table 对齐时间轴
- 字体一致性和导出稳定性
- mark / cell provenance id 的保留

因此 static renderer 应在 FigureOut DSL 和 CanonicalFigure 稳定后再做。

## 12.5 推荐的长期渲染路线

推荐路线：

```text
Phase 1:
  RenderSpec -> Plotly -> interactive HTML

Phase 2:
  RenderSpec -> Plotly for preview
  RenderSpec -> SVG static renderer for core composite figures

Phase 3:
  RenderSpec -> SVG / PNG / PDF / PPTX / DOCX export pipeline
```

最终判断：

- 早期不自己做完整绘图系统
- 中期必须自己做复合图布局层
- 长期需要自己掌握 SVG/static renderer，至少覆盖临床高频图
- Plotly 适合作为早期主 renderer，但不应成为最终唯一绘图系统

## 13. 实施顺序

## 13.1 Phase 1：文档和 registry

先冻结：

- FigureOut DSL v1
- 第一批 figure patterns
- 第一批 layer marks
- CanonicalFigure 草案

## 13.2 Phase 2：Markdown fenced block 接入

支持：

````markdown
```{figureout #fig-id}
...
```
````

并能提取：

- block id
- source range
- figure DSL source

## 13.3 Phase 3：最小 parser

先支持：

- `figure y by x`
- `pattern`
- `use`
- `population`
- `where`
- `series`
- `color / linetype / shape / alpha`
- `stat`
- `layer`
- `scale`
- `axis`
- `panel`
- `layout`
- `title`
- `end`

## 13.4 Phase 4：P0 图型渲染

先做：

- `mean_profile_plot`
- `boxplot_by_group`
- `forest_plot_from_table / forest_plot_from_model / forest_plot_with_lm / forest_plot_with_logistic`
- `km_curve`
- `waterfall_plot`

这些覆盖疗效、安全和审查里最有价值的图型。

## 13.5 Mean profile v1 最小合同冻结

mean profile v1 先冻结一条窄而完整的链路：

```text
FigureOut DSL
  -> CanonicalFigure.render_spec
  -> ExecutionPlan(summary.mean_ci / stats-summary)
  -> ResultAtomBundle(mean / ci95)
  -> figureout-core.bind_figure / figureout-wasm.bind_figure_json
  -> FigureArtifactV1(contract_version = "figure_artifact.v1")
  -> SVG/static renderer
```

### 13.5.1 DSL 最小输入

```text
figure CHG by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
end
```

最小语义：

- `figure y by x` 定义分析变量和横轴。
- `use` 定义 dataset。
- `population` 定义 population flag，先进入 subtitle 和后续 executor request scope。
- `series` 定义分组线。
- `stat mean_ci` 绑定 `summary.mean_ci`，运行包为 `stats-summary`。
- `layer ribbon ci95 / line / point` 只表达图层意图，不直接表达某个 renderer 的 series 类型。

### 13.5.2 stats-summary atom 合同

`summary.mean_ci` 的最小输出 atoms：

- `metric_key = "mean"`：`value` 为均值，`result_family = "descriptive"`。
- `metric_key = "ci95"`：`components.lower / components.upper` 为 95% CI 上下界。
- `dimensions` 至少包含 Figure render_spec 的 `x` 和 `series(or color)` 维度，例如 `AVISIT`、`TRT01A`。

FigureOut 不直接复刻统计计算。TableOut 和 FigureOut 共享 `stats-summary` executor，但调用合同不同：

- TableOut 通过 projection cell slots 和 `ExecutionNode.result_contract` 绑定表格单元。
- FigureOut 通过 `render_spec.x / y / series / layers` 绑定图形点和区间。

### 13.5.3 FigureArtifactV1 合同

`FigureArtifactV1` 是 renderer-neutral 的图形交付中间件，不是某个前端图库的 option。

最小字段：

- `contract_version = "figure_artifact.v1"`。
- `x.order` 明确横轴类别顺序。
- `series[].points[]` 使用 typed coordinate value 表达坐标；有区间时使用显式 `interval.axis` 表达区间方向。
- `layers[]` 保留 canonical layer 意图。
- `layer_plan: FigureLayerRenderPlan` 把 layer 意图规整为 renderer-neutral 渲染计划：
  - `mean_line`
  - `mean_point`
  - `ci_band`
  - `ci_whisker`

坐标与区间合同固定为：

```ts
type FigureCoordinateValueV1 =
  | { kind: "category"; value: string }
  | { kind: "number"; value: number };

type FigureIntervalV1 = {
  axis: "x" | "y";
  low: number;
  high: number;
};
```

mean profile v1 使用 `point.x = category(visit)`、`point.y = number(mean)`、`point.interval.axis = "y"`。forest plot v1 使用 `point.x = number(estimate)`、`point.y = category(row)`、`point.interval.axis = "x"`。普通 numeric x/y 图也使用同一套 typed coordinate，不再靠字符串解析 numeric x。

PK concentration-time profile 是普通 numeric x/y 图的第一条验证链路：

```text
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  color TRT01A
  layer line
  layer point
end
```

- DSL 仍用 `figure y by x`，不为 numeric x 新增专用 head。
- `series` 只表示几何连接单位；`color` 只表示视觉分组。二者相同时是冗余但不冲突，二者不同时表示“按 A 成线，按 B 着色”。
- `concentration_time_profile` 默认 stat 是 `identity`，表示 subject-level raw profile；如果 DSL 没写 `series`，compiler 默认补 `series USUBJID`，run pipeline 通过 `figure.identity` 生成 observation atoms，renderer 不直接读 dataset rows。
- 如果 DSL 写 `series TRT01A` 但没有显式 `stat`，compiler 认为用户表达的是 treatment-level mean profile，自动推断 `stat mean_ci` 并补 `layer errorbar ci95`。
- `TIME` 在 dataset profile 中没有 discrete levels，因此 binder 推断 `artifact.x.scale = linear`。
- raw atom 的 `TIME` dimension 虽然以字符串传输，但 `FigurePointV1.x` 绑定为 `{ kind: "number", value }`。
- `AVAL` observation 绑定为 `FigurePointV1.y = { kind: "number", value }`。
- subject-level line group 使用 `USUBJID`，`color TRT01A` 进入 series style；legend 按 treatment 去重，不为每个 subject 重复显示 legend。
- 如需均值图，显式写 `stat mean_ci` 和 `layer errorbar ci95`；此时 `summary.mean_ci` atoms 绑定为 mean + `interval.axis = "y"`。
- SVG/static renderer 走普通 `linear x + linear y` 坐标系统，不进入 forest 分支。

BE crossover 中同一 subject 可有多条曲线，例如 period 1/2 各一条。v1 用 composite series field 表达连接单位：

```text
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPKBE
  population PKFL
  series USUBJID+PERIOD
  color TRT01A
  layer line
  layer point
end
```

`figure.identity` 会生成 `USUBJID+PERIOD` 组合 dimension，binder 按组合值成线，按 `TRT01A` 着色。

横轴顺序规则固定为：

1. 优先使用 `x + "N"` 的数值变量，例如 `AVISITN`。
2. 其次使用 dataset profile 的 level order。
3. 最后才使用观测值字典序兜底。

不能只靠 `localeCompare` 决定 visit 顺序，否则 `Week 12`、`Week 4` 这类访视会错序。

### 13.5.4 Renderer 边界

SVG/static renderer 只能消费 `FigureArtifactV1`：

- 从 `artifact.x.order` 生成 category axis。
- 从 `artifact.layer_plan` 决定是否生成 mean line、point、CI whisker。
- whisker 的端帽、SVG path/line/circle 等都是 renderer 实现细节，不能反向污染 FigureOut IR。

mean profile v1 的第一批范围收敛为 `line / point / capped ci whisker`；`ribbon` 只能作为后续可选层，不能让默认折线图呈现为面积图。这样先避免一开始把 forest、KM、model prediction 全部混进来，也避免 preview 语义误导。

### 13.5.5 Clarion 展示边界

正式方向已经固定：

- Fabric run pipeline 调用 `figureout-wasm.bind_figure_json` 生成 `FigureArtifactV1`。
- Clarion 输入应是 `ReportRunArtifactV1`，只负责展示、批注、provenance 阅读和 change request。
- Clarion 不应从 dataset 构造 figure series，也不应把任何 renderer 私有结构当作 artifact。
- 前端不再保留 `buildFigureArtifactV1` 这类平行 binder；`FigureArtifactV1` 的 TS 定义只作为共享合同类型存在。

## 13.6 Boxplot 与 Forest v1 最小合同

### 13.6.1 boxplot_by_group

DSL 最小输入：

```text
figure CHG by TRT01A
  pattern boxplot_by_group
  use ADEFF
  population EFFFL
  stat box_summary
  layer box
  layer point
end
```

artifact 最小合同：

- `stat box_summary` 当前映射到 `summary.median_q1q3` executor。
- `FigureArtifactV1.series[].points[]` 以分组变量为 `x`。
- 如果 DSL 同时声明 `series` / `color`，同一个横坐标内的多个 box 使用 categorical slot 内 dodge/offset 并列展示，不能重叠。
- 每个 point 的 `y` 等于 `median`，并带：

```ts
box: {
  median: number;
  q1: number;
  q3: number;
  whisker_low?: number | null;
  whisker_high?: number | null;
  outliers?: number[];
}
```

箱线图规则固定为 Tukey boxplot：

- box = Q1 到 Q3。
- median line = median。
- IQR = Q3 - Q1。
- fence = `[Q1 - 1.5 * IQR, Q3 + 1.5 * IQR]`。
- whisker = fence 内最远的非离群观测值。
- outliers = fence 外观测值，用独立点显示。

`stats-summary` 负责按原始 observations 计算 `whisker_low / whisker_high / outlier` atoms。SVG/static renderer 只消费 `FigureArtifactV1.point.box`，不从 dataset rows 重新算分位数或离群点。

### 13.6.2 forest plot pattern 命名收口

当前 forest plot 分成四条合同，避免把 table、model、预计算效应数据和原始数据建模混在一个 pattern 里：

- `forest_plot_from_table`：从预计算效应数据表生成 inference atoms，例如 `ADINFER`、外部模型结果导入、meta-analysis summary。这里的 table 指“效应量数据表”，不是 TableOut artifact。
- `forest_plot_from_model`：消费同一 report run 中已有 model block 的 `ResultAtomBundle`，例如 `from #tbl-lm-base`。它不重新执行模型，只把模型 atoms 绑定成图。
- `forest_plot_with_lm`：从原始 subject-level 数据执行 `lm.fit`，再把模型项 estimate + CI 绑定成森林图。
- `forest_plot_with_logistic`：从原始 subject-level 数据执行 `logistic.fit`，再把模型项 OR + OR CI 绑定成森林图。

从预计算效应数据表生成 forest 的最小输入：

```text
figure estimate by comparison_id
  pattern forest_plot_from_table
  use ADINFER
  stat inference_ci
  layer point
  layer errorbar ci95
end
```

这条链路会由 report-run 执行 `figure.inference_dataset`，把 `ADINFER` 行转换成 inference `ResultAtomBundle`，再绑定为 `FigureArtifactV1`。它适合用户已有一张效应量数据集，例如 subgroup treatment effect、meta-analysis、外部模型结果导入。

从已有 TableOut/model block 生图的最小输入：

```text
figure estimate by model_term
  pattern forest_plot_from_model
  from #tbl-lm-base
  stat model_ci
  layer point
  layer errorbar ci95
  layer vline x=0
end

figure odds_ratio by model_term
  pattern forest_plot_from_model
  from #tbl-logistic-response
  stat model_ci
  layer point
  layer errorbar odds_ratio_ci95
  layer vline x=1
end
```

从原始数据直接建模并生成 forest 的最小输入：

```text
figure estimate by model_term
  pattern forest_plot_with_lm
  use ADEFF
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
  layer vline x=0
end

figure odds_ratio by model_term
  pattern forest_plot_with_logistic
  use ADEFF
  where AVISIT = "Week 12"
  model RESP ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar odds_ratio_ci95
  layer vline x=1
end
```

artifact 最小合同：

- `forest_plot_from_table` 执行内置 `figure.inference_dataset`，只把预计算效应行转换为 inference atoms。
- `forest_plot_from_model` 只消费已有 model atoms，不再次执行模型。
- `forest_plot_with_lm / forest_plot_with_logistic` 会在 FigureOut execution plan 中声明 `lm.fit / logistic.fit`，由 report-run 对原始数据构造模型请求。
- `figure <metric> by <row_dimension>` 中：
  - `<metric>` 是点估计 atom 的 `metric_key`，例如 `estimate`、`odds_ratio`。
  - `<row_dimension>` 是行维度，例如 `comparison_id`、`model_term`。
- `layer errorbar <metric>` 指定水平区间 atom 的 `metric_key`，例如 `ci95`、`odds_ratio_ci95`。
- model forest 默认不展示 `model_term = Intercept`，因为截距通常不是临床可解释效应；后续如果需要展示，可增加显式 include policy。
- `odds_ratio / hazard_ratio / risk_ratio` 这类比值 metric 默认使用 log 横轴，参考线为 1；difference / beta / estimate 默认使用线性横轴，参考线为 0。
- DSL 仍写成 `figure estimate by comparison_id`，但 artifact 语义必须翻转为森林图坐标：
  - `artifact.x.field = estimate`，`artifact.x.scale = linear`，用于水平效应值坐标。
  - `artifact.y.field = comparison_id`，`artifact.y.scale = categorical`，用于森林图行。
- `FigurePointV1` 使用 typed coordinate value：
  - `point.x = { kind: "number", value: estimate }`，用于水平效应值坐标。
  - `point.y = { kind: "category", value: row_key }`，例如 `comparison_id / subgroup / term`。
  - `point.interval = { axis: "x", low, high }`，用于水平 95% CI。
- `layer_plan.forest_layer = true` 时，renderer 必须画 horizontal CI，不得使用 mean profile 的 vertical `ci_whisker`。
- point 必须保留 `atom_id / result_ref`，用于 Clarion provenance drawer 从 mark 追溯到 inference atom。
- 纯图 forest v1 只负责点、水平 CI、参考线和 row labels；左侧 N / estimate text table 属于后续 composite figure 的 `data_table_panel`，不是本阶段的 `BoundTableV1` 嵌套。

如果没有 compatible atoms，FigureArtifactV1 应生成明确 diagnostic；不允许在 binding 阶段临时回退读取 dataset。

### 13.6.3 waterfall_plot

瀑布图 v1 的目标是先打通肿瘤研究中最常见的“最佳百分比变化”图，同时为后续 responder bar、AE incidence bar、stacked response bar 建立 bar primitive。

DSL 最小输入：

```text
figure PCHG by USUBJID
  pattern waterfall_plot
  use ADTUMOR
  population EFFFL
  color BOR
  sort y ascending
  layer bar
  layer hline y=-30
  layer hline y=20
end
```

合同规则：

- `waterfall_plot` 默认 `stat identity`，执行 `figure.identity`，每个受试者一条 listing-value atom；renderer 不直接读取 dataset rows。
- `figure PCHG by USUBJID` 中 `USUBJID` 固定为 categorical x，`PCHG` 固定为 numeric y。
- `color BOR` 只负责响应分类着色；同一个 subject 不做 dodge，并且 legend 使用 bar swatch。
- response legend 默认按临床顺序展示：`CR / PR / SD / Non-CR/Non-PD / PD / NE`，不能按字母序把 `PD` 排到 `PR` 前面。
- `sort y ascending/descending` 进入 `RenderSpec.sort`，绑定层按 bound point 的 y 值生成 `artifact.x.order`；不把排序逻辑留给 renderer。
- `layer hline y=<number>` 绑定为 `FigureArtifactV1.reference_lines[]`，axis 为 `y`；常用阈值是 `-30` response 和 `20` progression。
- `FigureLayerRenderPlan` 新增 `bar_layer`，SVG/static renderer 用 0 作为 bar baseline，并把 baseline 和 reference line 都纳入 y scale domain。
- SVG/static renderer 的发表/CSR 默认不显示逐个 `USUBJID` tick label；瀑布图横轴语义是排序后的 subjects，轴标题即可表达。subject id 仍保留在 mark provenance/data attrs 中，供 Clarion 审查追溯。

当前边界：

- v1 不做 bar label、受试者标签旋转优化、BOR 自动派生、非靶病灶/新病灶 annotation。
- v1 不计算 best percent change；它消费 ADTUMOR/ADRS 等数据集中已经准备好的最佳变化记录。后续可以增加 `stat best_percent_change`，由肿瘤 response executor 从多访视肿瘤测量中计算。

### 13.6.4 spider_plot / tumor_response_profile

蜘蛛图 v1 的目标是展示肿瘤靶病灶百分比变化随时间的个体轨迹。它不是通用 PK profile 的别名，而是 oncology response pattern；实现上复用 `identity + numeric x/y + subject series` 的底层链路。

DSL 最小输入：

```text
figure PCHG by ADY
  pattern spider_plot
  use ADTUMOR
  population EFFFL
  where PARAMCD = "TLPCHG"
  series USUBJID
  color BOR
  layer line
  layer point
  layer hline y=-30
  layer hline y=20
end
```

合同规则：

- `spider_plot` 默认 `stat identity`，执行 `figure.identity`，每个受试者每个分析日一条 listing-value atom。
- `figure PCHG by ADY` 中 `ADY` 固定按 numeric x 推断，`PCHG` 为 numeric y。
- `series USUBJID` 是必需语义，决定每条线如何连接；`color BOR` 用最终/最佳响应分类着色。
- `layer hline y=<number>` 继续绑定为 `FigureArtifactV1.reference_lines[]`，普通 line/point 图和 waterfall 一样消费 reference line。
- response legend 默认按临床顺序展示：`CR / PR / SD / Non-CR/Non-PD / PD / NE`。

当前边界：

- v1 不自动从肿瘤评估多记录计算 BOR、new lesion、non-target lesion 或 nadir；这些应由 ADTUMOR/ADRS 预处理或后续肿瘤 response executor 产出。
- v1 不做 end-of-treatment marker、best response point annotation、on-treatment/off-treatment segment styling；这些属于 spider v2 annotation 层。

### 13.6.5 responder_bar / stacked_response_bar

肿瘤 response bar v1 覆盖两类常见图：

- `responder_bar`：按治疗组展示 ORR / DCR 等响应率 grouped bars。
- `stacked_response_bar`：按治疗组展示 BOR 构成 stacked bars，例如 CR / PR / SD / PD。

DSL 最小输入：

```text
figure USUBJID by TRT01A
  pattern responder_bar
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  response BOR
  series ENDPOINT
  layer grouped_bar
end

figure USUBJID by TRT01A
  pattern stacked_response_bar
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  response BOR
  color BOR
  layer stacked_bar
end
```

合同规则：

- 两个 pattern 默认 `stat response_summary`，由内置 `figure.response_summary` 以 `USUBJID`/subject 为分析单位从 BOR 数据聚合，不要求用户预先准备 `percent` 汇总列。
- 输入响应变量推荐显式写 `response BOR`；为兼容紧凑写法，执行层按 `response`、`color`、默认 `BOR` 的优先级寻找输入变量：
  - `responder_bar` 将 `BOR in {CR, PR}` 聚合为 `ORR`，`BOR in {CR, PR, SD}` 聚合为 `DCR`。
  - `stacked_response_bar` 按 BOR 原分类聚合。
- 聚合输出仍进入 `FigureArtifactV1.series[].points[]`：
  - x 为治疗组，例如 `TRT01A`。
  - y 为派生百分比；DSL 中的分析变量是 subject id，默认写 `figure USUBJID by TRT01A`。
  - grouped bar 用 `series ENDPOINT`。
  - stacked bar 用 `color BOR`。
- `FigureLayerRenderPlan` 增加 `grouped_bar_layer` 和 `stacked_bar_layer`；SVG/static renderer 分别用 dodge bar 和 0-100 stacked bar 渲染。
- y 轴 domain 对 response bar 固定包含 0 和 100，避免不同图之间比例不可比。

当前边界：

- v1 已支持 `response BOR`；后续可扩展为 `response variable=BOR endpoint=ORR,DCR` 这类更完整的 endpoint policy。
- v1 不做精确 CI、分母脚注、Clopper-Pearson 区间或组间比较 P 值；这些应作为 response summary v2 / responder contrast 扩展。

### 13.6.6 swimmer_plot_time_ready / swimmer_plot

swimmer 图是肿瘤和早期临床常用 subject-level timeline 图。它不是普通 bar chart：每个 subject 一条横向治疗/随访段，并叠加 response、progression、death、ongoing 等事件。

当前拆成两套 pattern：

- `swimmer_plot_time_ready`：消费已经整理好的 subject timeline table，直接绘图。
- `swimmer_plot`：保留给后续从 ADSL / ADRS / ADTTE / exposure 等原始/ADaM 域组装 timeline 的复杂 pattern。

time-ready DSL：

```text
figure AENDY by USUBJID
  pattern swimmer_plot_time_ready
  use ADSWIM
  population EFFFL
  start ASTDY
  event EVENT
  response BOR
  color BOR
  layer segment
  layer point
end
```

合同规则：

- `AENDY` 是 segment 结束或事件发生时间。
- `USUBJID` 是 subject 轴。
- `start ASTDY` 让有起点的记录绑定为 x interval，用于治疗/随访 segment。
- `event EVENT` 区分 Treatment、Response、Progression、Death 等 marker。
- `response BOR` 明确响应分类输入；`color BOR` 是视觉编码，两者可以同列。
- ongoing 通过 `ONGOING` / `ONGOINGFL` 进入 atom component，SVG 渲染为 segment 末端箭头。

后续 assembly DSL 方向：

```text
figure by USUBJID
  pattern swimmer_plot
  use ADSL
  population EFFFL
  treatment from ADSL start TRTSDY end TRTEDY ongoing ONTRTFL
  response from ADRS time ADY value BOR
  progression from ADTTE time AVAL event CNSR=0
end
```

说明：`CNSR=0` 在常见 ADaM TTE 约定中表示事件发生、非删失，但不能作为全局硬编码规则；真实 study 应从 dataset profile / study metadata / DSL 显式 event rule 读取。

边界：

- `swimmer_plot_time_ready` v1 先要求输入数据已经整理成 subject timeline rows。
- `swimmer_plot` 的多数据源组装、停药原因、dose modification、AE/event lane 和更正式 marker taxonomy 放到后续实现。

### 13.6.7 regression_fit_plot

`regression_fit_plot` 覆盖临床报告中常见的 scatter + linear fit + CI band，用于展示 baseline、biomarker、exposure 等连续变量和疗效/安全性 endpoint 的关系。`smooth_fit_plot` 是第一阶段 spline smoother 的显式 pattern，语义等价于 `regression_fit_plot method spline`，但名字更强调探索性平滑趋势。

DSL 最小输入：

```text
figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method loess
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
```

合同规则：

- pattern 默认 `stat regression_fit`，由执行层同时生成 observed scatter atoms 和 fit prediction atoms。
- `method` 控制 smoother，当前支持 `linear`（默认）、`loess` 和 `spline`。`method loess` / `method spline` 仍输出 Fit atoms，因此 renderer 不需要感知算法差异。
- `smooth_fit_plot` 默认走 `method spline` / `spline.fit`，从 stats-linear-models 输出 prediction grid atoms。
- `series` 在回归图中表示建模/拟合分组：写 `series TRT01A` 时，每个 treatment level 单独拟合一条线。
- `color` 表示视觉配色分组；如果未写 `series` 但写了 `color`，v1 也按 `color` 分组拟合。推荐临床分组图显式同时写 `series TRT01A` 和 `color TRT01A`。
- 执行层内部用 `FIGURE_SERIES = <组> Observed / <组> Fit` 区分散点和拟合线，用 `FIGURE_STYLE = <组>` 保证同组散点、拟合线和 CI band 使用同一颜色；无分组时仍使用 `Observed / Fit` 两个 style。
- Fit atoms 使用 `metric_key=value`，在 `components.lower/upper` 携带 y 方向 CI，绑定为 `point.interval.axis = y`。
- 坐标轴 domain 不因 scatter / fit 强制包含 0；只有 bar/grouped_bar/stacked_bar 这类面积型 mark 的 y 轴必须包含 0，response stacked bar 额外包含 100。

当前边界：

- v1 的 linear 和 LOESS 都是前端内置 Figure smoother；linear t 临界值暂用 1.96，LOESS band 是基于局部平滑残差的近似 mean band。后续正式推断应下沉到 `stats-linear-models`，支持 Student t、mean CI / prediction interval 切换、协变量调整。
- v1 不支持 GAM；GAM/样条需要新的 stats kernel 和拟合结果合同。
- 每个分组至少需要 4 个 finite x/y observations，否则该分组不输出 fit。

## 13.7 SVG/static renderer v1

SVG/static renderer 是 FigureOut 自己掌握交付级静态图的第一步，但 v1 必须保守：

- 输入只接受 `FigureArtifactV1`。
- 不读取 dataset rows。
- 不执行统计计算。
- 不消费外部图库 option。
- 输出 deterministic SVG string。

文件夹分配：

```text
crates/figureout-core/src/renderers/
  mod.rs
  plotly.rs
  svg_static/
    mod.rs          # renderer public API: render_svg()
    layout.rs       # canvas size, margin, plot area
    scale.rs        # categorical/linear x scale, linear y scale
    primitives.rs   # SVG escape, text, line, path, circle
```

v1 支持范围：

- mean profile:
  - `line`
  - `point`
  - `ci whisker` with caps
- boxplot:
  - box body
  - median line
  - Tukey whisker with caps
  - outlier points
- waterfall/bar:
  - zero-baseline vertical bar
  - y-axis reference line
  - response category color legend
- spider/tumor response profile:
  - numeric x/y line and point
  - y-axis response/progression reference line
  - subject-level provenance with response-category color legend
- responder / stacked response bar:
  - grouped bar for ORR/DCR
  - 0-100 stacked bar for BOR distribution
  - response category clinical legend order
- forest plot:
  - numeric x axis
  - categorical row axis
  - horizontal CI with caps
  - estimate point
  - reference line
- generic numeric x/y plot:
  - numeric x axis + numeric y axis
  - line / point
  - vertical CI when layer requests ordinary y-interval
- regression fit:
  - scatter points
  - fit line
  - y-axis CI band
  - optional group-wise fit with shared group color
- legend
- axis / grid / labels

SVG/static v1 的布局责任：

- renderer 必须在 SVG 内部绘制完整 legend，包括 series label；Clarion 不再额外画一套图外 legend。
- 只有 0 或 1 个 series 时不绘制 legend，也不为 legend 预留空间；例如单一 `Overall` 不应显示 legend。
- `layout.rs` 负责 canvas、plot area、legend area 的空间分配，避免 legend label 被 viewBox 裁切。
- legend area 先按 series label 字符长度估算宽度，并设置上下限；短 label 不应浪费大面积空白，长 label 也不能把 plot area 挤没。
- render options 已支持 `width / height`，Clarion 可以用这些展示参数切换长宽比例；这不改变 `FigureArtifactV1`。
- categorical x 轴不能把第一个/最后一个 level 的中心点映射到 plot area 左右边界；离散轴采用类似 ggplot2 的 additive expansion，首尾分类中心点要向内收。
- 同一个 categorical slot 内的多 series 并列展示由 `CategoryScale::group_position()` 统一计算，CI whisker、point、boxplot 都必须走这套位置；不能每个 mark 自己写 offset。
- box width / CI cap width / point dodge 都从 slot width 推导并设置上下限，只让出避免重叠的空间，不能把 mark 推到远离对应 x tick 的位置。
- mean profile 使用更紧的 `compact_group_position()`，让 line/point/CI 在同一 visit 附近只做轻量错位；boxplot 使用 `group_position()`，因为箱体本身需要按宽度并列避免重叠。
- numeric x 不是 forest 特例。SVG/static renderer 必须按 `artifact.x.scale` 选择 `categorical | linear` x scale；PK/time profile、KM、scatter/correlation、regression 等都应走普通坐标轴系统。
- numeric x/y 的 ordinary scatter / line / regression domain 不强制包含 0；bar 类 y 轴通过把 0 加入 domain 保持面积型 mark 的正确基线。
- forest 的特例只在于 mark orientation：它是 `x = numeric estimate`、`y = categorical row`、CI 沿 x 轴水平展开；不是因为它拥有 numeric x。
- point coordinate 已推进为 typed coordinate value；当前支持 `category / number`，后续如需日期轴，应扩展为 `date` kind，而不是把日期塞回字符串后由 renderer 猜测。

SVG/static v1 的样式责任也要固定：

- series class 只提供颜色，例如 `color: #174c38`。
- 几何 class 决定 `stroke` / `fill` 语义：
  - `mean-line` 必须 `fill: none`，只能用 `stroke` 画开放折线。
  - `mean-point` 使用 `fill: currentColor`。
  - `ci-whisker` 必须 `fill: none`，用 `stroke` 画竖线和端帽。
- 不允许让 series class 同时设置 `stroke` 和 `fill`，否则开放 path 会被浏览器按闭合区域填充，折线图会误呈现为面积图。

SVG/static v1 的交互/provenance 预留：

- 统计 mark 元素必须带 `data-mark-kind`。
- 能绑定 ResultAtom 的 mark 应带 `data-atom-id`、`data-series-key`、`data-x`、`data-metric-key`。
- Clarion 可以通过事件委托读取这些属性：hover 展示轻量摘要，click 固定选中 mark，后续接到 `ReportProvenanceV1` drawer；renderer 本身不打开 executor、不重新计算。

v1 不支持范围：

- 默认 CI ribbon / 面积带
- forest 左表右图
- KM + risk table
- facet / panel
- label collision
- pagination / DOCX embedding policy

这些后续应继续扩同一个 `svg_static` adapter。当前主线不再保留 ECharts/Plotly fallback；如果未来确实需要外部图库，也必须作为独立 adapter 重新评估，artifact 事实来源仍必须是 `FigureArtifactV1`。

## 14. 结论

FigureOut 应该是：

- 独立于 TableOut 的 sibling engine
- 共享 TableOut 的领域槽位和 report 接入方式
- 以临床图型 pattern 为主
- 以受控 layer 为灵活扩展点
- 借鉴 ggplot2，但不复刻 ggplot2
- 支持默认数据集和 layer 级数据集覆盖

这条路线能同时满足：

- AI 容易生成
- 人容易审阅
- 常见临床图快速落地
- 复杂图可以通过 layer 扩展
- 后续和 Markdown report、交互批注、审计回放统一
