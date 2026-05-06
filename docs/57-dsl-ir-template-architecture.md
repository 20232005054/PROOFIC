# DSL、Canonical IR 与模板批量化一体化设计

## 目标

这份文档回答三个紧密相关、但不能混为一谈的问题：

1. 完整系统的 DSL 应该如何规划
2. 内部 Canonical Table IR 应该如何分层
3. 模板批量化应如何挂入主链，而不破坏 DSL-first 架构

本文的目标不是再补一份局部草案，而是给出一份上位设计，用来指导后续：

- grammar of tabulation 的冻结方式
- workbench 编辑器的定位
- plugin / execution / render 的边界
- 批量出表产品能力的落点

## 一句话结论

这三件事不是三套架构，而是一条主链上的三个层面：

- DSL
  是外部 authoring 合同
- Canonical Table IR
  是内部长期稳定真相
- 模板批量化
  是 DSL 之上的高层生产机制

推荐主链应明确为：

```text
Authoring DSL / Template DSL
  -> Parse / Validate
  -> Normalized Authoring Intent
  -> Canonical Table IR
  -> Execution Plan
  -> Result Atoms
  -> Projection Plan
  -> HTML / RTF / DOCX / XLSX
```

因此：

- `semantic pattern` 主要属于 DSL / authoring 规划
- `projection pattern` 主要属于 Canonical IR / projection 规划
- 模板批量化则是在 authoring 层之上做参数化生产

## 1. 三个问题的关系

## 1.1 什么是 DSL 规划

DSL 规划回答的是：

- 用户和 AI 应该写什么
- 语法暴露到什么粒度
- 哪些概念是正式关键字
- 哪些概念应该隐藏在默认值和模板里

它是外部合同。

## 1.2 什么是 Canonical IR 规划

Canonical IR 规划回答的是：

- 系统内部怎样表达“一张表”
- 哪些对象必须冻结成长期可维护的中间层
- authoring 语义、统计结果、布局投影应如何解耦

它是内部真相。

## 1.3 什么是模板批量化规划

模板批量化规划回答的是：

- 如何把成熟表型变成可复用资产
- 如何从“定义一张表”升级到“批量产生一组表”
- 如何让模板、参数和项目级 metadata 进入统一编译链

它是生产机制。

## 1.4 三者的正确关系

推荐关系如下：

```text
Template Library / Table Package
  -> 生成或扩展 Authoring DSL
  -> 编译到 Canonical Table IR
  -> 进入统一执行 / 投影 / 导出
```

也就是说：

- 模板不是替代 DSL
- IR 不是对外 authoring 语言
- 编辑器不是另一套 schema

## 2. 最终产品应稳定成什么样

最理想的产品，不是“一个表编辑器”，而是一个制表编译平台。

平台内部建议稳定成四层：

### 2.1 Authoring Layer

承接人和 AI 的输入，核心对象包括：

- DSL document
- 模板调用
- 项目级 metadata
- 局部编辑 mutation

### 2.2 Semantic Core Layer

把 authoring 输入归一成稳定内部真相，核心对象包括：

- normalized intent
- canonical table IR
- canonical projection IR

### 2.3 Runtime Layer

承接真正执行与绑定，核心对象包括：

- execution plan
- result atoms
- binding plan
- provenance plan

### 2.4 Presentation Layer

只承接输出，不拥有领域真相，核心对象包括：

- HTML preview
- RTF / DOCX / XLSX export
- inspector / audit package

## 3. DSL 规划不等于 IR 规划

这是后续最需要避免混淆的一点。

## 3.1 DSL 规划关注“少而稳”

DSL 应该尽量小，目标是：

- AI 好写
- 人好审
- parser 好做
- 错误定位清晰

因此 DSL 不应直接暴露全部内部结构。

## 3.2 IR 规划关注“完整且稳定”

IR 要承接：

- 默认补全
- 模板展开
- 复杂 projection
- 多输出一致
- provenance / audit

因此 IR 必然比 DSL 更细、更完整。

结论：

- DSL 要克制
- IR 要充足

不能为了“内部需要更多信息”而把 DSL 做成 verbose schema。

## 4. 推荐的 grammar 总体分层

建议把 grammar of tabulation 明确分成四层，而不是只停留在 `summary / contrast / model`。

## 4.1 第一层：Grammar Kind

这是最顶层分类，应该非常稳定。

建议当前保留：

- `summary`
- `contrast`
- `model`
- 后续可增加 `listing`

这一层回答的是：

- 这张表的主对象是什么

例如：

- `summary` 的主对象是描述结果
- `contrast` 的主对象是比较结果
- `model` 的主对象是模型输出结果

## 4.2 第二层：Semantic Pattern

这是最值得系统化建设的一层。

它不按统计方法分，而按“表意图模式”分。

例如：

- baseline characteristics
- disposition summary
- longitudinal efficacy summary
- adverse event SOC/PT summary
- subgroup effect table
- change from baseline contrast
- all-vs-control contrast
- timepoint repeated contrast
- responder analysis
- model coefficient table

这一层是：

- 模板库索引
- AI prompt 先验
- 产品能力命名
- workbench 快捷入口

的核心基础。

## 4.3 第三层：Projection Pattern

这一层回答的是：

- 同一种语义结果，应该如何摆成表

例如：

- variable-by-group
- visit-by-group
- metric-bundle-columns
- descriptive-plus-inference
- sectioned-rows
- subgroup-nested-rows
- endpoint-by-visit matrix

Projection pattern 不应该等同于渲染模板，而应是 layout / shell 语义。

## 4.4 第四层：Execution Binding

这一层才是：

- t test
- wilcoxon
- ancova
- logistic regression
- cox regression
- mmrm

等方法绑定。

它属于 runtime / plugin binding，不应上升为 grammar 顶层。

## 5. Semantic Pattern 的详细规划

如果你问“是不是完整系统的 DSL 设计规划”，答案是：

- 是，但只是一半
- 它主要定义外部 authoring 世界里可识别的表意图分类

建议先把 semantic pattern 当成正式字典治理，而不是零散模板名。

## 5.1 Semantic Pattern 的正式作用

每个 semantic pattern 至少应承载：

- pattern key
- pattern label
- 适用 grammar kind
- 必需输入槽位
- 可选输入槽位
- 默认统计策略
- 默认 projection pattern
- 默认模板建议
- 适用数据语义前提

例如：

```text
pattern: baseline_characteristics
kind: summary
required:
  analysis_variables
  treatment_variable
optional:
  population_filter
  total_column
default_stats:
  continuous=mean_sd
  categorical=count_pct
default_projection:
  sectioned_rows + treatment_columns + optional_total
```

## 5.2 推荐的第一批 Semantic Pattern

建议优先冻结一组高频、市场价值高、语义边界清晰的 pattern。

### Summary 主线

- `baseline_characteristics`
- `disposition_summary`
- `visitwise_summary`
- `ae_soc_pt_summary`
- `lab_shift_summary`
- `exposure_summary`
- `subgroup_summary`

### Contrast 主线

- `simple_group_contrast`
- `all_vs_control_contrast`
- `pairwise_contrast`
- `change_from_baseline_contrast`
- `visit_specific_contrast`
- `responder_contrast`
- `time_to_event_contrast`
- `subgroup_effect_contrast`
- `decision_contrast`

### Model 主线

- `ancova_effect_table`
- `logistic_effect_table`
- `cox_effect_table`
- `mixed_effect_visit_table`
- `model_coefficient_table`

## 5.3 为什么 Semantic Pattern 很关键

因为它能同时统一五件事：

- DSL 的高层入口
- 模板库索引
- AI 生成提示词
- 编辑器表单结构
- 文档与培训语言

没有这一层，系统会长期停留在“语法有了，但产品对象不清楚”。

## 6. Projection Pattern 的详细规划

Projection pattern 不等于导出格式，也不等于前端组件。

它是 Canonical Table IR 中“结果如何摆成表”的模式层。

## 6.1 Projection Pattern 应回答的问题

- 行轴按什么组织
- 列轴按什么组织
- metric bundle 怎样展开
- 是否混合 descriptive / inferential
- totals / references / comparator 是否并列
- section header / indentation 是否是正式语义

## 6.2 推荐的 Projection Pattern 基类

建议先冻结少量高价值基类，而不是一开始允许任意拼装。

### 行组织类

- `flat_variable_rows`
- `sectioned_variable_rows`
- `nested_category_rows`
- `visit_nested_rows`
- `subgroup_nested_rows`

### 列组织类

- `group_columns`
- `group_plus_total_columns`
- `visit_rows_group_columns`
- `metric_bundle_columns`
- `descriptive_plus_inference_columns`

### 复合布局类

- `baseline_standard_layout`
- `longitudinal_standard_layout`
- `contrast_default_layout`
- `subgroup_forest_table_layout`

## 6.3 Projection Pattern 在系统中的位置

推荐位置：

```text
Semantic Pattern
  -> 选默认 Projection Pattern
  -> 生成 Projection Plan
  -> 再映射到 ShellSpec / LayoutGraph
```

因此 projection pattern 是 Canonical IR 的一部分，不建议直接暴露成 DSL 的低层语句集合。

后续如果需要更强 authoring，再逐步暴露 axis override DSL。

## 6.4 DSL 是否要直接写 Projection Pattern

建议分阶段：

### 第一阶段

用户通常不直接写 projection pattern，只通过：

- semantic pattern
- layout/template
- 少量 show / compare / columns 语句

间接选择。

### 第二阶段

对高级用户开放有限 projection override。

例如：

- `layout baseline_standard`
- `columns group+total`
- `rows sectioned`

### 第三阶段

再考虑开放完整 axis DSL。

这个顺序更稳，因为：

- 大多数用户并不想写低层布局
- AI 也更适合从 pattern 出发，而不是从 axis graph 出发

## 7. Canonical Table IR 的推荐分层

你问“这是不是内部 IR 的规划分层”，答案是：

- semantic pattern / projection pattern 跨 DSL 与 IR
- 但真正需要冻结的，是下面这组内部对象分层

## 7.1 推荐的正式 IR 链路

```text
Source DSL
  -> Source AST
  -> Normalized Authoring Intent
  -> Canonical Table IR
  -> Execution Plan
  -> Result Atom Set
  -> Projection Plan
  -> Bound Table
  -> Render Artifact
```

## 7.2 每层对象的职责

### Source AST

负责：

- 保留源码结构
- 保留 source span
- 支撑错误定位和回写

不负责：

- 默认值补全
- 复杂语义决策

### Normalized Authoring Intent

负责：

- 把 DSL / template sugar 归一
- 补齐显式和隐式 authoring 槽位
- 保留作者意图与默认值来源

它应仍然偏 authoring 视角。

### Canonical Table IR

这是系统内部最重要的一层。

它应回答：

- 表逻辑对象是什么
- 需要哪些 result families
- 哪些部分是 descriptives，哪些部分是 inference
- 结果单位是什么
- 投影需求是什么

它不应该再保留“作者写的是哪一句 DSL”的痕迹作为主结构，只保留引用。

### Execution Plan

负责：

- 统计执行单位拆分
- plugin / builtin 绑定
- 数据 scope 解析
- result contract 冻结

### Result Atom Set

负责：

- 统一承载计算结果原子
- 避免每个方法私有输出键污染上层

### Projection Plan

负责：

- 把 result atoms 投影为行列槽位
- 生成表壳语义
- 准备 binding 和 renderer 消费

### Bound Table

负责：

- cell 级值绑定
- header / body / footnote 绑定
- provenance payload 绑定

### Render Artifact

负责：

- HTML / RTF / DOCX / XLSX 的最终输出对象

## 7.3 Canonical Table IR 内部至少应拆成两块

建议不要做成一个巨大 struct。

至少拆成：

- `CanonicalSemanticTable`
- `CanonicalProjectionTable`

前者描述“表是什么”，后者描述“表怎么摆”。

否则语义层和布局层会重新耦合。

## 8. 推荐的 Canonical Table IR 核心对象

下面是建议的核心对象，不要求一次实现完，但建议按这个骨架收束。

## 8.1 CanonicalSemanticTable

至少包括：

- table identity
- grammar kind
- semantic pattern
- dataset scope
- population scope
- endpoint / variable set
- grouping dimensions
- comparison units
- decision rules
- required result families
- authoring provenance refs

## 8.2 CanonicalProjectionTable

至少包括：

- projection pattern
- row dimensions
- column dimensions
- metric bundles
- section plan
- total / reference / comparator placement
- formatting hints
- shell placeholder rules

## 8.3 Result Atom Contract

至少包括：

- atom key
- atom family
- semantic unit id
- metric key
- value
- formatter hint
- provenance ref

这一层非常关键。

如果不统一 result atom，后续：

- plugin 无法互换
- render 无法共享
- compare / model 会不断分叉

## 9. 模板批量化的推荐架构

这个能力不是附属功能，而是你的最终商业能力之一。

建议明确分成三层，不要只把模板理解成“DSL 语法糖”。

## 9.1 模板层级 1：Pattern Preset

这是最轻的一层，主要解决：

- 快速选择表意图
- 注入默认 stats / compare / layout

例子：

- `layout baseline_standard`
- `pattern baseline_characteristics`

它偏向单表便利性。

## 9.2 模板层级 2：Table Template

这是正式资产层。

一个 table template 应至少包括：

- template key
- semantic pattern
- 参数槽位定义
- 默认 DSL patch
- 默认 projection plan
- 可选 project metadata 依赖
- 导出命名规则

它可以理解成“可实例化单表蓝图”。

## 9.3 模板层级 3：Table Package / Table Set

这是批量生产层。

一个 package 应至少包括：

- 一组 table templates
- 公共参数集
- 公共数据域映射
- 输出顺序
- 编号规则
- 脚注 / 样式 / 审计策略

它可以理解成：

- `TFL package`
- `CSR package`
- `safety package`
- `efficacy package`

## 9.4 推荐的批量主链

```text
Project Metadata
  + Table Package
  + Parameter Pack
  + Dataset Context
  -> Template Expansion
  -> Authoring DSL Set / Normalized Intent Set
  -> Canonical Table IR Set
  -> Batch Execution / Export
```

## 9.5 为什么模板批量化不能直接绕过 DSL

因为一旦绕过 DSL，会立刻出现两套真相：

- 手工写表走 DSL
- 批量模板走另一套 schema

这会导致：

- AI 不知道该产哪一套
- 编辑器无法同源回写
- 审计链条断裂

因此推荐原则是：

- 模板可以直接编译到 normalized intent
- 但必须能反向打印出等价 DSL

也就是说，模板不是独立语言，而是高层 authoring 资产。

## 10. 模板批量化中的参数体系

批量化的关键不只是模板本身，而是参数体系要稳。

## 10.1 参数建议分三类

### 业务参数

例如：

- `population = SAFFL == "Y"`
- `treatment = TRT01A`
- `visit = AVISIT`
- `endpoint = AVAL`

### 表现参数

例如：

- `show_total = true`
- `display_p_value = true`
- `decimal_rule = standard`

### 项目参数

例如：

- `table_prefix = Table 14`
- `study_id = ABC123`
- `output_folder = efficacy`

建议把这三类分开，不要全部混在 DSL 关键字里。

## 10.2 参数进入系统的位置

推荐顺序：

- project metadata 提供长期先验
- template parameter pack 提供批次上下文
- DSL block 提供单表局部覆盖

优先级从低到高依次覆盖。

## 11. 编辑器在这套架构中的正确位置

编辑器应被明确定位为：

- DSL 的结构化投影编辑器

而不是：

- 独立 schema 编辑器

推荐内部闭环：

```text
DSL
  -> parse block
  -> authoring form model
  -> user mutation
  -> authoring mutation plan
  -> DSL printer
```

这样才能保证：

- 手工编辑和点击编辑同源
- AI 改 DSL 后编辑器仍能接上
- 模板展开后的表也可落回统一编辑界面

## 12. 推荐的实施顺序

考虑你们当前仓库进展，建议按下面顺序推进。

## 12.1 Phase A：冻结 taxonomy

先冻结：

- grammar kind
- 第一批 semantic pattern
- 第一批 projection pattern

这一步主要是产品语义治理，不急着全落代码。

## 12.2 Phase B：补 Canonical Table IR

把现有：

- normalized intent
- compiled contract
- shell spec
- table snapshot

中间缺失的正式 IR 层补出来。

这是当前最高优先级。

## 12.3 Phase C：让模板进入 normalize 主链

先做：

- pattern preset
- 单表 template

暂时不急着做整包批量 UI。

## 12.4 Phase D：建立参数化批量编译

完成：

- table package
- parameter pack
- batch compile / render / export

这一步才是“自动化批量产生”的正式产品化阶段。

## 12.5 Phase E：高级 projection override

等 pattern、template、IR 稳定后，再逐步开放：

- columns override
- rows override
- metric bundle override
- 更完整 axis DSL

## 13. 关键决策建议

如果你现在要做判断，我的建议是下面五条。

### 13.1 先把 Semantic Pattern 当正式资产建设

不要让它继续隐含在文档、模板名和前端文案里。

### 13.2 Projection Pattern 先内部化，不急着全面外露

先作为 IR 与模板系统的一部分稳定，再决定对高级用户暴露多少。

### 13.3 Canonical Table IR 必须尽快落地

这是后续 summary / contrast / model 共平台化的关键。

### 13.4 模板批量化必须坚持同源可回写

模板或 package 产出的结果，必须仍然能落回可读 DSL。

### 13.5 编辑器必须坚持“投影器”定位

不能让 workbench 长成第二套 authoring 真相。

## 14. 最终推荐图

```mermaid
flowchart TB
    A["Project Metadata"]
    B["Pattern Registry"]
    C["Template / Package Registry"]
    D["Authoring DSL"]
    E["Parse / Validate"]
    F["Normalized Authoring Intent"]
    G["Canonical Semantic Table IR"]
    H["Canonical Projection Table IR"]
    I["Execution Plan"]
    J["Result Atom Set"]
    K["Binding / Provenance"]
    L["Render Artifacts"]
    M["Workbench Editor"]
    N["Batch Compiler"]

    A --> F
    B --> F
    C --> D
    C --> N
    D --> E --> F --> G --> H --> I --> J --> K --> L
    N --> F
    M -.编辑 DSL 投影.-> D
```

## 结论

对你现在的三个关注点，最直接的回答是：

1. `semantic pattern + projection pattern`
   不是只属于 DSL，也不是只属于 IR，而是连接两者的中层语义治理
2. 完整系统的 DSL 设计规划
   应该围绕 `grammar kind -> semantic pattern -> template/preset -> 少量 override` 展开
3. 内部 IR 规划
   应该围绕 `normalized intent -> canonical semantic table -> canonical projection table -> result atoms` 展开
4. 模板批量化架构
   应该围绕 `table template -> table package -> parameter pack -> batch compile/export` 展开

如果这三条主线同时收束，TableOut 才会从“现在这套能工作的 DSL 编辑与预览系统”，升级成“真正可扩展、可批量生产、可形成市场竞争力的制表平台”。
