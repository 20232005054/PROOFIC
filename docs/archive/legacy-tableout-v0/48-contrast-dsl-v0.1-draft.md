# Contrast DSL v0.2 草案

## 目标

这份文档用于启动 `contrast grammar` 的第一版设计，作为后续算法 authoring 的主要承载层。

当前目标不是一次性做完全部比较分析，而是先冻结最小主线，让后续实现有稳定合同可以落地：

- grammar
- intent
- plugin executor / core executor 分工
- binding
- projection
- UI authoring

## 一、为什么现在应该启动 contrast

根据当前总体规划：

- `summary` 只允许轻量 compare
- `contrast` 承接显式比较定义
- `model` 承接复杂模型和重复测量结构

因此在当前阶段：

- `summary` 应收回到内置 compare
- `contrast` 应接手：
  - `method`
  - `adjust`
  - `report`

这也是后续 `model` 之前最合理的下一条主线。

## 二、Contrast 的定位

`contrast` 用来描述“明确的比较请求”，而不是普通描述统计增强。

一旦用户明确表达以下内容，就应进入 `contrast grammar`：

- reference group
- comparator group
- effect / estimate 类型
- 协变量调整
- 报告输出结构
- 决策规则

但这不等于 `contrast` 的默认输出应只保留“右侧差异列”。

对临床试验中最常见的 efficacy / repeated-measure / change-from-baseline / binary response 场景，`contrast` 默认输出应优先同时呈现：

- 各 treatment group 的描述性结果
- 组间 contrast 的推断性结果
- 必要时再叠加 decision 字段

也就是说，`contrast` 的默认目标不是“只有 estimate / ci / p 的瘦表”，而是“以比较为主语义、但默认保留足够 descriptives 方便临床解释和审阅”的结果表。

但 v0.2 也明确不把“默认保留 descriptives”理解成“默认把表做得很宽”。

默认布局原则应区分为：

- 单 comparison
  - 可以使用较丰富的复合列头
  - 典型形态为 `Reference / Comparator / Contrast`
- 多 comparison
  - 默认按行比较
  - 一行一个 comparison，例如 `Low Dose vs Placebo`
  - 不默认把多个 comparison 横向展开成超宽列壳
- visit-aware comparison
  - 默认仍以“按行比较”为主
  - 主表优先使用 `visit -> comparison` 的两层行轴
  - 而不是在列上同时铺开 visit 与 comparison

这条规则的原因很简单：

- 临床试验表阅读中，过宽的 comparison 展开会迅速失控
- descriptives 是默认保留的信息层，不等于必须改成宽表
- 默认主线应优先保证可读性和审阅效率

### 2.1 默认 descriptives 原则

默认建议保留以下几类 descriptives，并允许通过 `report` / projection 配置裁剪，而不是默认省略：

- 样本量
  - `n`
  - 对二分类可进一步区分 `responders / total`
- 各组主结果值
  - 连续型：`mean` / `mean (SD)` / `change from baseline`
  - 模型型：`lsmean` / `lsmean (SE)`
  - 二分类：`rate` / `count (%)`
- 各组区间估计
  - `95% CI`
- 组间比较结果
  - `difference` / `ratio` / `odds ratio` / `risk difference`
  - `95% CI`
  - `p value`
- 决策型扩展
  - `margin`
  - `decision`

默认心智应改为：

- descriptives 默认显示
- inferential contrast 默认显示
- 用户可以按需要去掉 descriptives
- 而不是先只显示 inferential，再把 descriptives 作为额外增强功能补上

## 三、最小语法草案

### 主句

第一版建议先采用和 summary 一致的“主句开块 + 配置句增强 + end 收块”。

```text
contrast <response-var> by <group-var>
end
```

这里的 `response-var` 当前明确限定为单个变量，不支持 `A+B+C` 这类多变量主句。

这样约束的原因是：

- `contrast` 表达的是“针对一个明确 endpoint / response 的显式比较请求”
- `method / effect / hypothesis / margin / success level / report slots` 往往都围绕单个 response 成立
- 如果主句直接允许多 response，很快会出现“同一个 block 里不同 response 需要不同方法或不同判定规则”的语义歧义

因此当前推荐心智是：

- `summary` 适合 `AGE+SEX+RACE` 这类多变量并列汇总
- `contrast` 适合 `contrast CHG by TRT01A` 这类单 response 显式比较

后续如果需要支持多 endpoint authoring，优先采用：

- 多个 `contrast` block 的批量 authoring
- 或模板展开 / 批量生成多个单-response contrast block

而不是把主句扩成：

```text
contrast A+B+C by TRT01A
```

这条约束应作为后续扩展时的默认边界，除非未来出现非常强且稳定的多 endpoint 同构比较合同，否则不建议直接放开主句多 response。

### 推荐第一版配置句

```text
contrast <response-var> by <group-var>
  use <dataset>
  where <filter-expr>
  population <population-var>
  visit <visit-var>
  visit <visit-var> = "<value>"
  paired <visit-var>
  paired strategy <strategy-name> [reference "<level>"]
  paired reference "<level>" vs "<level>"[, "<level>"]
  method <method-name>
  adjust <var-list>
  report <report-item-list>
  title "<text>"
end
```

这里的 `report` 不应只理解成“要不要显示 p 值/CI”。

在 v0.2 语义下，`report` 同时承担：

- 控制默认 descriptives 是否保留
- 控制各组显示哪些 descriptive slots
- 控制 contrast 结果保留哪些 inferential slots
- 控制是否进入 decision-oriented 输出

但 `report` 只控制“显示哪些 slot”，不直接决定“多 comparison 要不要横向摊宽”。

默认布局仍由 shell 规则决定：

- 普通多 comparison
  - 默认按行比较
- visit-aware / paired
  - 默认优先切到 `visit_contrast`
  - 再由 `visit -> comparison` 行轴承接

这里补充 v0.2 的 visit / paired 语义分工：

- `visit <visit-var> = "<value>"`
  - 表示单 visit 过滤
  - 只在该 visit 内做横向组间比较
- `visit <visit-var>`
  - 仅对 contrast 生效
  - 表示声明 visit 维度
  - compiler 会按 visit level 自动 fan-out
  - 默认进入 `visit_contrast`，并按 `visit -> comparison` 两层行轴渲染
- `paired <visit-var>`
  - 表示声明组内纵向比较所使用的配对维度
  - 当前主线语义是“在 `by` 的每个组内，沿 `paired` 变量做纵向比较”
  - 默认缺省等同 `paired strategy pairwise`
- 多组横向比较若未显式指定 control/reference 主语义
  - authoring 主线应显式写 `compare strategy pairwise`
- `paired strategy pairwise`
  - 在每个组内，对 `paired <visit-var>` 的 level 做两两比较
- `paired strategy all_vs_control reference "<level>"`
  - 在每个组内，所有 level 都与指定 reference level 比较
- `paired reference "<level>" vs "<level>"`
  - 在每个组内，显式指定一个或多个纵向比较对
- summary 目前仍只接受带等号的 `visit <visit-var> = "<value>"`
  - 裸 `visit <visit-var>` 不在 summary 中启用

旧语法：

- `time ref ...`
- `time target ...`
- `pairing paired|unpaired|auto`

在 v0.2 主线中不再保留。后续 DSL 与前端 authoring 都统一迁到 `paired <visit-var>` / `paired strategy ...` / `paired reference ... vs ...`。

### 后续扩展句

第一阶段先不正式 parser，但要在文档上预留：

- `reference <group-level>`
- `compare <group-level>`
- `effect <effect-kind>`
- `decision <rule>`

## 四、第一版最小示例

### 1. ANCOVA 风格比较

```text
contrast CHG by TRT01A
  use ADLB
  population ITTFL
  visit AVISIT = "Week 12"
  method ancova
  adjust BASE, REGION, SEX
  report estimate_ci, p_value
end
```

### 1b. Visit-Aware 横向比较

```text
contrast CHG by TRT01A
  use ADLB
  visit AVISIT
  compare strategy all_vs_control reference "Placebo"
  method ancova
  adjust BASE
end
```

这条 DSL 的含义不是过滤到某一个 visit，而是：

- 按 `AVISIT` 自动展开多个 visit
- 每个 visit 内再做横向组间比较
- 默认主表行轴为 `visit -> comparison`

### 1c. Paired 组内纵向比较

```text
contrast CHG by TRT01A
  use ADLB
  paired AVISIT
  paired strategy all_vs_control reference "Baseline"
  method ancova
end
```

这条 DSL 的含义是：

- 在 `TRT01A` 的每个组内
- 把 `AVISIT` 视为纵向配对维度
- 默认将各 visit 与 `Baseline` 做配对比较

如果没有显式写 `paired strategy`，则默认等同：

```text
paired strategy pairwise
```

### 2. 二分类结局比较

```text
contrast RESPFL by TRT01A
  use ADSL
  population ITTFL
  method logistic
  adjust REGION, AGEGR1
  report estimate_ci, p_value
end
```

## 五、Intent 最小合同

第一版建议新增 `NormalizedContrastIntent`。

建议最小字段：

- `dataset`
- `response_variable`
- `group_by`
- `filters`
- `population_ref`
- `visit_ref`
- `method_binding`
- `adjustment`
- `report_spec`
- `title`
- `span`

### 字段语义

- `response_variable`
  - 当前要比较的结局变量
  - 当前阶段只承接单个 response / endpoint，不承接主句级别的多变量列表
  - 如需一次 author 多个 endpoint，优先在 authoring 层生成多个 contrast block，而不是让单个 intent 同时承载多个 response
- `group_by`
  - 当前要比较的组变量
- `method_binding`
  - 显式统计方法
- `adjustment`
  - 协变量列表
- `report_spec`
  - 默认 projection slot 结构
  - v0.2 起默认应包含 descriptives + contrast 两层，而不是只承接差异列

### 第一版暂不强制进入 intent 的字段

下面这些字段第一版可以先不进 parser，但应保留后续位：

- `reference_group`
- `comparator_group`
- `effect_kind`
- `decision_rule`
- `estimand_ref`

## 六、Contrast 与 Policy 的关系

按现有策略层文档，`contrast` 是 policy orchestration 的重点区域。

因此 `contrast` 最终必须能接：

- `estimand`
- `intercurrent event strategy`
- `missing data policy`
- `decision rule`

但第一版最小实现不建议一次性全做完。

建议顺序：

1. 先把 DSL / intent / execution / binding 打通
2. 再补 policy binding / resolver
3. 再把 decision rule 放进 DSL

## 七、Plugin Executor 与 Core Executor 分工

这是 `contrast` 最关键的架构点之一，必须先冻结。

### Core Contrast Executor 的职责

建议新增一层 `Contrast` core executor。

它负责：

- 消费 `CompiledContrastContract`
- 绑定 policy
- 生成统一 `ContrastExecutionSpec`
- 决定调用哪类 plugin family

也就是说，core executor 负责“编排和结构”，不是直接算。

### 当前最小 skeleton

当前第一步可以先落一个 `contrast core executor skeleton`，只负责：

- 消费 `CompiledContrastContract`
- 生成 `ContrastExecutionPlan`
- 把 `dataset / response / group / method / group_members / projection_slots` 显式带到执行前
- 对缺失 `group_members / projection_slots` 给出 diagnostics

在下一步推进里，这个 skeleton 应再补一层：

- compiler 先产出 `plugin_binding_hint`
- contrast core executor 不再自己临时判断 method family
- contrast core executor 直接调用 `plugin_executor`
- `plugin_executor` 产出 contrast-specific plugin plan

这样 `contrast` 的算法路由就能形成单一路径：

`DSL -> intent -> CompiledContrastContract(plugin_binding_hint + group_members + projection_slots) -> contrast core executor -> plugin executor`

### Plugin Executor 的职责

plugin executor 负责：

- 根据 `method_binding` 和 capability 生成具体执行计划
- 暴露输入角色
- 暴露输出 schema
- 把结果规范到统一结果通道

### 分工结论

- `contrast core executor`
  - 管 intent、policy、binding target、plan skeleton
- `plugin executor`
  - 管具体算法执行计划和结果 schema

这样后续：

- `ancova`
- `anova`
- `logistic`
- `cox`

都能挂到同一 contrast 主线上，而不是每个插件各自接 DSL。

## 八、Binding 合同

`contrast` 的 binding 不应复用 `summary` 的“纯描述表”心智，而应显式承接比较输出。

第一版建议 binding 至少显式表达：

- planned contrast slots
- actual output members
- reconciliation
- projection slot reconciliation

### planned contrast slots

这是 `report_spec` 投影后的默认列结构。

例如：

- `report estimate_ci, p_value`
  - slot 1: `estimate + ci_lower + ci_upper`
  - slot 2: `p_value`

binding 层要保证：

- 下游 export/render 不需要重新猜列结构
- plugin 返回结构变化时，可以正式 reconciliation

### 当前最小落地

当前实现已经把 `contrast` 的 binding 拆成两层正式合同：

- `member_contract`
  - 行/列成员对账
  - 当前最小实现里：
    - 行成员 = `group_members`
    - 列成员 = `projection_slots`
- `projection_contract`
  - 专门对账 `report -> projection slot`
  - 用来保证 export/final 不会再猜 “`estimate_ci` 到底是一列还是两列”

也就是说，当前 `contrast` 已经形成：

`CompiledContrastContract -> Contrast TableSpec -> ResultBindingSpec(member_contract + projection_contract)`

## 八点五、Compiler Contract

在真正进入 contrast executor 之前，compiler 应先显式产出一份 `CompiledContrastContract`。

当前最小结构建议包含：

- `intent`
- `plugin_binding_hint`
- `group_members`
- `projection_slots`

其中：

- `plugin_binding_hint`
  - 由 compiler 按 `method` 或默认方法解析得出
  - 至少包含：
    - `method_name`
    - `plugin_key`
    - `family`
  - 用来避免 contrast executor / plugin executor 各自再猜一遍算法路由

- `group_members`
  - 来自 `group_by` 变量在 formal domain 中的稳定成员
- `projection_slots`
  - 来自 `report` 解析后的默认列结构

这样后续：

- core executor
- binding
- export

都不需要在执行时再临时推一遍组别 levels 或 report slot。

### 默认 method resolve 规则

第一版建议先采用保守默认：

- 连续型/未识别分析类型
  - 默认 `ancova`
- 二分类/分类响应
  - 默认 `logistic`

这条规则的目的不是把最终统计决策永久固化在 compiler，而是先让 `contrast` 从 DSL 到 plugin route 有稳定、可审计、可复现的默认路径。

## 九、Projection 合同

当前建议继续沿用已有规则：

- `report` 决定默认 slot 数量
- 每个 slot 包含一组 value fields
- projection template 决定 slot 内文本格式

### 示例

- `report estimate_ci, p_value`
  - 默认 2 列
- `report estimate, ci, p_value`
  - 默认 3 列

这条规则对于 contrast 比 summary 更重要，因为 contrast 的输出通常更结构化、更算法敏感。

### 当前 final/export 投影

当前最小实现已经把 plugin plan 的 output schema 投影成正式 `TableSpec`：

- 行
  - 默认使用 `group_members`
- 列
  - 默认使用 `projection_slots`
- value cell
  - 当前先放占位 bound text / result key
  - 后续真实插件结果接入后，只替换值，不改结构合同

这样当前：

- final 渲染可以直接复用通用 `render_bound_table_html`
- docx / rtf / xlsx export 可以直接消费 `CompiledTableContract::Contrast`

## 十、UI 设计方向

`contrast` 的 UI 不能做成一次性专用表单。

更合理的方向是：

- 和未来 `model` 共用一套算法 authoring 外壳
- 由 capability 驱动输入区、参数区、输出区
- 当前 `contrast` 先接：
  - `method`
  - `adjust`
  - `report`
- 后续 `model` 再接：
  - `subject`
  - `time`
  - `covariance`
  - `ddfm`

### 推荐的前端组件复用策略

建议前端后续按下面方式组织：

- `AnalysisWorkbenchPanel`
  - 外层壳，负责 block kind 切换
- `CapabilityDrivenInputSection`
  - 渲染 `input_controls`
- `CapabilityDrivenParameterSection`
  - 渲染 `parameter_controls`
- `CapabilityDrivenReportSection`
  - 渲染 `report_items`

这样：

- `summary`
  - 保持轻量 helper
- `contrast`
  - 先正式接算法 authoring
- `model`
  - 后续在同一组件壳下扩展

## 十一、实现顺序建议

### Phase 1

- 写 `contrast DSL` 文档
- 冻结 grammar / intent / binding / projection

### Phase 2

- 新增 `ContrastAst`
- 新增 `NormalizedContrastIntent`
- 新增 `ContrastExecutionSpec`

### Phase 3

- `contrast core executor` skeleton
- plugin executor 接 `method / adjust / report`
- shell/final/export 走同一 binding/projection 合同

### Phase 4

- 前端 `contrast` 算法面板
- capability 驱动 UI
- 和未来 `model` 共用组件壳

## 十二、当前建议结论

当前阶段最合理的主线是：

1. `summary` 收回到内置 compare
2. `contrast` 正式承接算法 authoring
3. `model` 再承接复杂模型结构

这能保证：

- `summary`
- `contrast`
- `model`

三条 grammar 主线边界清晰，而且实现节奏与早期文档一致。
