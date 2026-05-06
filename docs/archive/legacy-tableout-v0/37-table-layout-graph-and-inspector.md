# Table Layout Graph 与 Inspector 架构草案

## 背景

当前 `render_html` 已经打通了：

`DSL -> compile -> render_html -> HTML preview -> provenance drawer`

但现有实现仍然偏向“平铺 summary 表”：

- 列头默认是一层字符串
- 行头默认是变量名或 level 文本
- provenance 以 value cell 为中心
- HTML 既承担结构表达，也承担点击定位

这套模型可以支撑最小版 summary table，但无法稳定承接临床研究里常见的复杂表结构：

- 多级列标题
- 多级行 stub
- 同一父节点下重复二级、三级标题
- 统计量列与分组列混合
- visit / arm / endpoint / measure 共同组成列轴
- section row / subtotal / spacer / note anchor
- rowspan / colspan 合并区域

因此，需要把“表结构”从 HTML 模板中抽离出来，提升为后端第一类对象。

## 目标

这份文档定义新的正式结构层：

- `TableLayoutGraph`
- 与现有 `render/html.rs` 的迁移策略
- 只读 `Inspector Drawer` 信息架构
- 一条最小重构路线图

核心原则：

1. 复杂表结构必须由后端统一建模
2. 前端不推断父子关系，不根据 DOM 猜结构
3. provenance 不只解释 value cell，也要解释结构节点
4. HTML / RTF / XLSX 必须共享同一套布局语义

## 为什么现有 `column header / row header` 不够

问题不在“名字不够细”，而在“模型不够深”。

当前如果只扩成：

- `column_header`
- `row_header`
- `data_cell`

仍然会在以下场景失真：

### 1. 多级复合列头

例如：

```text
Week 12
  Placebo
    N
    LS Mean
  Active
    N
    LS Mean
  Difference
    Estimate
    95% CI
    p-value
```

这里每个标题不是单个 label，而是列轴树中的节点。

### 2. 同名子标题

例如两个不同父节点下都存在 `95% CI`：

```text
Placebo -> 95% CI
Active  -> 95% CI
```

如果只按 `label = "95% CI"` 建模，后续点击、导出、审计都会混淆。

### 3. 行 stub 也会分层

例如：

```text
Cardiac disorders
  Tachycardia
  Bradycardia
GI disorders
  Nausea
  Vomiting
```

这里的行头不是一个纯文本列，而是行轴树。

### 4. 统计量列不是 group 列

临床表中经常同时存在：

- treatment arm
- visit
- endpoint
- estimate / SE / CI / p-value

这些节点的语义角色不同，不能都塞进一个 `column label`。

## 设计总览

建议把渲染层拆成三层：

1. `Table Semantic Plan`
2. `Table Layout Graph`
3. `Format Renderer`

### 1. Table Semantic Plan

负责表达“表想展示什么”：

- 使用哪个数据集
- 分析对象和过滤条件
- row / column / page 三条语义轴
- 统计量 bundle
- 显示规则

### 2. Table Layout Graph

负责表达“表最终长什么样”：

- 行轴树
- 列轴树
- 页面轴树
- 表格 grid
- cell span
- click target
- note anchor

### 3. Format Renderer

负责把 `Table Layout Graph` 投影为：

- HTML
- RTF
- XLSX
- 未来 DOCX / PDF

这样 HTML 就只是 renderer，不再是布局的唯一真实来源。

## Table Layout Graph 正式数据结构

## 总体对象

建议把 `render_html` 的核心结构升级为：

```ts
type RenderedTableView = {
  table_id: string;
  title: string;
  layout_graph: TableLayoutGraph;
  html: string;
  diagnostics: string[];
  provenance_index: TableProvenanceIndex;
  export_hints: ExportHints;
};
```

其中：

- `layout_graph` 是正式结构语义
- `html` 是其中一种投影结果
- `provenance_index` 同时覆盖 value cell 与结构节点

## 1. TableLayoutGraph

```ts
type TableLayoutGraph = {
  version: "table-layout-v1";
  table_id: string;
  axes: AxisForestBundle;
  regions: LayoutRegionMap;
  grid: LayoutCell[];
  footnotes: FootnoteBinding[];
  display_rules: DisplayRuleSnapshot[];
};
```

### 1.1 AxisForestBundle

```ts
type AxisForestBundle = {
  row: AxisForest;
  column: AxisForest;
  page: AxisForest;
};
```

```ts
type AxisForest = {
  axis: "row" | "column" | "page";
  root_ids: string[];
  nodes: Record<string, AxisNode>;
  leaf_ids: string[];
  max_depth: number;
};
```

### 1.2 AxisNode

`AxisNode` 是整个设计的核心。表头层级、行 stub 层级、page split 都靠它表达。

```ts
type AxisNode = {
  id: string;
  axis: "row" | "column" | "page";
  role:
    | "section"
    | "variable"
    | "level"
    | "group"
    | "arm"
    | "visit"
    | "endpoint"
    | "measure"
    | "statistic"
    | "interval"
    | "total"
    | "spacer"
    | "note_anchor";
  label: string;
  short_label?: string | null;
  order: number;
  depth: number;
  parent_id?: string | null;
  parent_chain: string[];
  child_ids: string[];
  sibling_key: string;
  lineage_key: string;
  leaf_span: number;
  header_depth_span: number;
  semantics: AxisNodeSemantics;
  render_hints: AxisNodeRenderHints;
  provenance_id: string;
};
```

### 1.3 父链与消歧策略

这是复杂标题能否长期稳定的关键。

必须同时保留：

- `parent_id`
- `parent_chain`
- `sibling_key`
- `lineage_key`

语义如下：

#### `parent_id`

直接父节点 id，用于树遍历。

#### `parent_chain`

从根到父节点的稳定 id 链，例如：

```json
["col.visit.week12", "col.arm.active"]
```

它解决“同名子标题位于不同父节点下”的定位问题。

#### `sibling_key`

同一父节点下的本地唯一键，不要求全局唯一。

例如在 `Active` 下：

- `measure.n`
- `measure.estimate`
- `measure.ci95`

#### `lineage_key`

跨整张表稳定唯一的层级路径键，是 click、导出、审计最推荐使用的结构主键。

例如：

```text
column|visit:week12/arm:active/measure:ci95
```

注意：

- 不允许只拿 `label` 做主键
- 不允许只拿某一级局部 key 做主键
- UI 点击时应优先使用 `id`，日志与外部引用可使用 `lineage_key`

### 1.4 AxisNodeSemantics

```ts
type AxisNodeSemantics = {
  variable?: string | null;
  level?: string | null;
  measure?: string | null;
  statistic?: string | null;
  unit?: string | null;
  cohort_size?: number | null;
  cohort_size_mode: "shown" | "hidden" | "not_applicable";
  population_ref?: string | null;
  visit_ref?: string | null;
  semantic_tags: string[];
};
```

这允许统一处理“有些 header 有 N，有些没有 N”的问题：

- `shown`: 标题中明确展示 N
- `hidden`: 该节点有 cohort size 概念，但当前不显示
- `not_applicable`: 该节点不适用 cohort size

### 1.5 AxisNodeRenderHints

```ts
type AxisNodeRenderHints = {
  css_role:
    | "column-header"
    | "row-header"
    | "section-header"
    | "measure-header"
    | "stub-label"
    | "spacer";
  sticky: boolean;
  emphasize: boolean;
  indentation_level?: number | null;
  suppress_repeat_label: boolean;
};
```

这部分是 renderer hint，不承载业务语义。

## 2. LayoutRegionMap

布局区域定义 grid 的坐标语义，而不是只靠 HTML 自己推断。

```ts
type LayoutRegionMap = {
  corner: GridRegion;
  column_header: GridRegion;
  row_header: GridRegion;
  body: GridRegion;
  footer?: GridRegion | null;
};
```

```ts
type GridRegion = {
  row_start: number;
  row_end: number;
  column_start: number;
  column_end: number;
};
```

## 3. LayoutCell

`LayoutCell` 表示最终 grid 上的一个显示单元，不区分它最后是不是 `<th>`、`<td>`、merged cell。

```ts
type LayoutCell = {
  id: string;
  kind: "corner" | "header" | "stub" | "data" | "note" | "spacer";
  region: "corner" | "column_header" | "row_header" | "body" | "footer";
  grid_row: number;
  grid_column: number;
  rowspan: number;
  colspan: number;
  text: string;
  row_axis_path: string[];
  column_axis_path: string[];
  page_axis_path: string[];
  row_leaf_id?: string | null;
  column_leaf_id?: string | null;
  page_leaf_id?: string | null;
  value_ref?: ValueRef | null;
  render_hints: LayoutCellRenderHints;
  provenance_id: string;
};
```

### 3.1 为什么 `LayoutCell` 也需要 path

因为一个显示 cell 可能是：

- 一个 column header merged cell
- 一个 row section header
- 一个 value cell

仅靠 `grid_row/grid_column` 不足以回答它“属于哪条语义路径”。

### 3.2 ValueRef

```ts
type ValueRef = {
  result_key: string;
  value_kind: "analysis_value" | "display_value" | "derived_display";
  formatter?: string | null;
};
```

## 4. FootnoteBinding

临床表后期大概率会有脚注锚点，所以要提前留正式结构。

```ts
type FootnoteBinding = {
  id: string;
  marker: string;
  text: string;
  anchor_cell_ids: string[];
  provenance_id: string;
};
```

## 5. DisplayRuleSnapshot

用于记录“为什么最终显示成这样”，但不等于完整 provenance。

```ts
type DisplayRuleSnapshot = {
  id: string;
  rule_kind:
    | "show_cohort_size"
    | "hide_repeated_label"
    | "merge_same_parent"
    | "insert_total_column"
    | "indent_level_row"
    | "render_interval_column";
  target_ids: string[];
  resolved_value: string;
  source: string;
};
```

## 6. TableProvenanceIndex

建议把 provenance 从“只有 cell”升级为“值对象 + 结构对象”双索引。

```ts
type TableProvenanceIndex = {
  value_cells: Record<string, ValueCellProvenance>;
  layout_nodes: Record<string, LayoutNodeProvenance>;
};
```

### 6.1 ValueCellProvenance

延续当前 cell provenance 主线，用于解释：

- 一个统计值为什么是这个值
- 来自哪些过滤条件
- 用了哪些变量和规则

```ts
type ValueCellProvenance = {
  id: string;
  cell_id: string;
  result_key: string;
  dsl_ref: DslRef;
  dataset_ref: DatasetRef;
  filter_refs: FilterRef[];
  variable_refs: string[];
  rule_refs: RuleRefs;
  binding_ref: BindingRef;
  default_resolution_trace: DefaultResolutionStep[];
  execution_nodes: ExecutionNode[];
};
```

### 6.2 LayoutNodeProvenance

用于解释结构节点为什么存在、为什么有这个父链、为什么显示或隐藏 cohort size。

```ts
type LayoutNodeProvenance = {
  id: string;
  object_kind: "axis_node" | "layout_cell" | "footnote";
  axis?: "row" | "column" | "page" | null;
  role: string;
  dsl_ref: DslRef;
  dataset_ref: DatasetRef;
  filter_refs: FilterRef[];
  structural_ref: {
    node_id?: string | null;
    parent_id?: string | null;
    parent_chain: string[];
    lineage_key?: string | null;
    row_axis_path: string[];
    column_axis_path: string[];
    page_axis_path: string[];
  };
  display_rules: DisplayRuleSnapshot[];
  execution_nodes: ExecutionNode[];
};
```

## 统一点击模型

HTML 中每个可检查对象只挂稳定 id，不挂推导逻辑。

建议统一使用：

- `data-inspector-kind`
- `data-inspector-id`

例如：

- value cell: `kind=value_cell`
- 多级列标题单元: `kind=layout_node`
- 行 section 标题: `kind=layout_node`
- 脚注锚点: `kind=layout_node`

前端只读这两个字段，然后按 id 去 `provenance_index` 查详情。

## 复杂多级标题的承接方式

## 例子一：Arm 下挂统计量列

```text
Placebo
  N
  Estimate
  95% CI
Active
  N
  Estimate
  95% CI
```

列轴树：

```text
column
  arm:placebo
    measure:n
    measure:estimate
    measure:ci95
  arm:active
    measure:n
    measure:estimate
    measure:ci95
```

其中两个 `95% CI` 不会混淆，因为：

- `id` 不同
- `parent_chain` 不同
- `lineage_key` 不同

## 例子二：Visit 下挂 Arm，再挂统计量

```text
Week 12
  Placebo
    LS Mean
    95% CI
  Active
    LS Mean
    95% CI
Week 24
  Placebo
    LS Mean
    95% CI
  Active
    LS Mean
    95% CI
```

这仍然只是同一棵列轴树的更深层版本，不需要引入新模型。

## 例子三：行侧也有 section / variable / level

```text
Cardiac disorders
  Tachycardia
  Bradycardia
GI disorders
  Nausea
  Vomiting
```

行轴树：

```text
row
  section:cardiac
    level:tachycardia
    level:bradycardia
  section:gi
    level:nausea
    level:vomiting
```

## 与现有 `render/html.rs` 的迁移策略

当前 `render/html.rs` 同时承担：

- 过滤求值
- summary 统计计算
- 列构造
- 行构造
- HTML 字符串拼装
- provenance 组装

后续复杂度一上来，这个文件一定会继续膨胀。

因此建议把迁移拆成四步。

## 阶段 1：引入 `TableLayoutGraph`，先不改变前端合同

目标：

- 后端内部先产出 `layout_graph`
- 仍然对外返回 `html + provenance_index`

建议在 `core/render/` 下新增：

```text
crates/core/src/render/
  html.rs
  layout_graph.rs
  layout_builder.rs
  table_view.rs
```

职责建议：

- `layout_graph.rs`
  定义 `TableLayoutGraph`、`AxisNode`、`LayoutCell`
- `layout_builder.rs`
  从 normalized intent + execution result 生成 graph
- `table_view.rs`
  组装正式 `RenderedTableView`
- `html.rs`
  只负责 `layout_graph -> html`

这一阶段 `html.rs` 不再直接从 summary intent 拼 `<thead>` / `<tbody>`，而是消费 graph。

## 阶段 2：把当前单层 summary 表映射到 graph

先不追求复杂表，先让现有主线完整迁到 graph：

- 当前平铺列转成单层列轴树
- 当前变量行/level 行转成单层或双层行轴树
- 当前 cell provenance 接到 `value_cells`
- 当前行列标签先接到 `layout_nodes`

这样做的目标不是立刻支持复杂表，而是先完成“渲染依赖 graph，而不是依赖临时字符串拼接”。

## 阶段 3：多层表头支持进入 HTML renderer

等 graph 成为正式输入后，再增强 renderer：

- `<thead>` 支持多行
- 每个 header cell 根据 `leaf_span` 和 `header_depth_span` 计算 `colspan/rowspan`
- row stub 支持 section / variable / level 缩进和合并

这一步 HTML 会变复杂，但复杂度被隔离在 renderer 内，不再污染统计和 provenance。

## 阶段 4：正式对外暴露 `layout_graph`

最终 wasm / web 合同建议从：

```ts
{
  html,
  diagnostics,
  provenance_index
}
```

升级为：

```ts
{
  html,
  diagnostics,
  layout_graph,
  provenance_index
}
```

这样前端后续如果要：

- 做结构调试
- 做导出预检
- 做 richer inspector

都不需要再从 DOM 反推。

## Inspector Drawer 的只读信息架构

Inspector 必须坚持只读，不承载编辑动作。

## 当前实现进展

截至当前版本，前端 Inspector 已经完成第一步 layout-aware 接线：

- preview 点击事件优先消费后端返回的 `data-inspector-kind` 与 `data-inspector-id`
- `value_cell` 继续展示值 provenance
- `layout_node` 开始展示结构 provenance
- drawer 会同时读取 `layout_graph.grid` 中与当前 inspector id 对应的 `LayoutCell`

这意味着：

- 点击普通值单元格时，前端不再只看旧的 `cell_id -> cells`
- 点击列头、行头、corner cell 等结构对象时，前端已经能消费 `layout_nodes`
- 前端仍然不推断结构语义，只渲染后端返回的对象

当前这一步仍然是“只读 Inspector”，不负责改 DSL、改 profile 或改 layout。

后端 layout graph builder 也已经进入下一阶段：

- column axis 不再只靠“单个 group root + ad hoc 表头拼接”
- row stub 不再只靠“按行列表直接输出”
- 当前 HTML renderer 已经开始消费 axis forest 与 leaf span
- corner / header / stub / body 的 grid 坐标已经统一由 graph 控制
- `NormalizedSummaryIntent` 已正式补上 `row_axis_spec / column_axis_spec`
- `render/html.rs` 已开始优先消费 `AxisSpec`，先把默认 spec 映射回当前 `path_segments`

这意味着后续接入多层列头、多层 stub 时，主要工作会集中在 builder 如何提供更深的 path，而不是重写 renderer。

## 统一入口

顶部统一展示：

- 对象类型
- 显示文本
- 对象 id
- lineage key

对象类型建议固定为：

- `值单元格`
- `结构节点`
- `布局单元`
- `脚注锚点`

## 1. 值单元格视图

对应 `value_cells[id]`。

展示块：

- `Value Snapshot`
- `Binding`
- `Filter Sources`
- `Rule Summary`
- `Default Resolution Trace`
- `Execution Nodes`

这部分沿用当前 cell provenance drawer 主线。

## 2. 结构节点视图

对应 `layout_nodes[id]`，对象来自 `AxisNode`。

展示块建议如下。

### 2.1 Structure Summary

- Axis: row / column / page
- Role: arm / visit / measure / section / variable / level / total
- Label
- Short Label
- Node ID
- Lineage Key

### 2.2 Parentage

- Parent ID
- Parent Chain
- Child Count
- Order
- Depth

这个区块是为了解决“同名二级、三级标题混淆”。

### 2.3 Semantics

- Variable
- Level
- Measure
- Statistic
- Unit
- Cohort Size
- Cohort Size Mode

当 `cohort_size_mode` 为：

- `shown`: 显示具体样本量
- `hidden`: 显示“已计算但当前未展示”
- `not_applicable`: 显示“不适用”

### 2.4 Display Rules

- 哪些规则让它显示成现在这样
- 是否隐藏重复标签
- 是否作为 total / interval / note anchor 渲染

### 2.5 Source Provenance

- DSL refs
- dataset / subset
- filter refs
- execution nodes

## 3. 布局单元视图

对应 `layout_nodes[id]`，对象来自 `LayoutCell`。

展示块：

- Cell Kind
- Region
- Grid Position
- Rowspan / Colspan
- Row Axis Path
- Column Axis Path
- Page Axis Path

这个视图主要服务：

- merged header cell
- corner cell
- note cell

## 为什么 Inspector 要分三种只读视图

因为用户点到的可能是三种不同对象：

- 一个统计结果值
- 一个树节点
- 一个 merged 显示单元

它们的问题不是同一个：

- 值单元格回答“怎么算的”
- 结构节点回答“为什么在这里、属于谁”
- 布局单元回答“为什么这样合并和摆放”

## 最小重构路线图

为了不打断当前主线，建议按以下顺序推进。

## 第一步：冻结正式结构合同

先完成：

- `TableLayoutGraph`
- `AxisNode`
- `LayoutCell`
- `TableProvenanceIndex`

这一步只写结构，不改完整功能。

产出：

- Rust 结构体
- TypeScript 对应合同
- 文档更新

## 第二步：把当前 summary table 映射到 graph

目标：

- 现有单层表结构可无损转成 graph
- 当前 HTML 结果与旧版本尽量一致

范围：

- 单层列头
- 单层或双层行 stub
- total 列
- special row

风险最小，收益最大。

## 第三步：HTML renderer 改为消费 graph

目标：

- 把 `<thead>` / `<tbody>` 组装从业务逻辑里剥离
- 所有 `rowspan/colspan` 都从 graph 计算

这一步完成后，`render/html.rs` 的职责会明显收敛。

## 第四步：Inspector 改为 layout-aware

目标：

- 前端点击统一读取 `data-inspector-kind/id`
- drawer 支持：
  - value cell
  - axis node
  - layout cell

仍然保持只读。

## 第五步：再支持复杂多级标题

等 graph 和 renderer 都稳定后，再做：

- visit -> arm -> measure
- endpoint -> estimate / CI / p-value
- section row / subgroup hierarchy
- footnote anchor

不要在 graph 未落地前直接往 HTML 拼多层 `<thead>`。

## 多层列头 / 多层 stub 的接入建议

现在后端已经具备：

- `AxisForest`
- `AxisNode`
- `LayoutCell`
- `layout_nodes provenance`

因此下一步不应该先改前端，而应直接增强 `layout_graph builder`：

### 1. 多层列头

builder 需要从“平铺 column 列表”升级为“column axis tree”：

- 根层可表示 visit / endpoint / section
- 中间层可表示 treatment arm / subgroup
- 叶层可表示 N / estimate / 95% CI / p-value

当前代码已经具备：

- `column path -> AxisForest`
- `AxisForest -> header LayoutCell`
- 按 `leaf_span / header_depth_span` 计算 `colspan / rowspan`

所以下一步只需要把列路径从目前的二层：

- `group_by -> level`

扩展到任意深度，例如：

- `visit -> arm -> measure`
- `endpoint -> arm -> interval`

然后由 renderer 根据：

- `leaf_span`
- `header_depth_span`
- `parent_chain`

自动计算每个 header cell 的 `colspan` 与 `rowspan`。

### 2. 多层 stub

builder 需要从“body row list”升级为“row axis tree + body leaf cross product”：

- section
- variable
- level
- subtotal / spacer

当前代码已经具备：

- `row path -> AxisForest`
- `AxisForest -> stub LayoutCell`
- 叶节点按 `rowspan`，浅层叶节点按剩余深度 `colspan`

行侧缩进、合并与 section row 展示都必须来自 row axis，而不是前端 CSS 临时拼装。

### 3. Inspector 跟进点

一旦 builder 产出真正的多层 axis tree，Inspector 不需要再重构主结构，只需要在结构节点视图中继续展示：

- 更完整的 `parent_chain`
- 更深的 `row_axis_path`
- 更深的 `column_axis_path`
- 更明确的 `lineage_key`

也就是说，当前 Inspector 架构已经能够承接后续多层结构，只需要后端 builder 提供更深的树。

## DSL 与 Builder 的对齐策略

`layout graph builder` 不能长期只吃单一 `group_by`。

如果 builder 未来要稳定承接：

- `visit -> arm -> measure`
- `endpoint -> arm -> estimate / CI / p-value`
- `section -> subgroup -> measure`

那么它的输入必须升级成正式的“轴描述对象”，而不是继续靠零散字段临时拼装。

### 核心判断

答案不是二选一：

- 不是“完全靠 DSL 显式写死”
- 也不是“完全靠系统默认猜结构”

更合理的做法是三层：

1. DSL 提供可表达的轴描述能力
2. 标准化阶段补全默认结构
3. builder 只消费标准化后的轴描述对象

这样才能同时满足：

- 简单表写法不啰嗦
- 复杂表结构可显式控制
- HTML / RTF / Word 共用同一份结构输入

## 推荐的职责拆分

### 1. DSL 层

负责表达作者意图：

- 这张表按哪些轴组织
- 某个轴的层次顺序是什么
- 哪些 measure 要挂在叶子上
- 哪些层允许默认展开

DSL 不应该直接写：

- `rowspan`
- `colspan`
- HTML `<thead>` 行数

这些属于 layout builder / renderer 的职责。

### 2. Normalized Intent 层

负责把 DSL 作者意图整理成稳定合同。

这里应该新增类似：

```ts
type AxisSpec = {
  axis: "row" | "column" | "page";
  layers: AxisLayerSpec[];
  source_plan: AxisSpecSourcePlan;
};

type AxisLayerSpec = {
  role: string;
  source: "dsl" | "defaulted" | "derived";
  source_kind:
    | "variable_list"
    | "variable_levels"
    | "explicit_values"
    | "measure_bundle"
    | "derived_total"
    | "derived_compare"
    | "static_label";
  variable?: string | null;
  values?: string[] | null;
  measure_bundle?: string[] | null;
  label?: string | null;
  display_mode?: string | null;
};

type AxisSpecSourcePlan = {
  producer: "summary_defaults" | "summary_dsl" | "template_preset" | "mixed";
  template_name?: string | null;
  mapping_rules: AxisMappingRule[];
};

type AxisMappingRule = {
  source_kind:
    | "variables"
    | "group_by"
    | "population"
    | "visit"
    | "stats"
    | "show"
    | "compare"
    | "template"
    | "derived";
  source_ref?: string | null;
  target_role: string;
  notes: string;
};
```

builder 后续只消费这个 `AxisSpec`，不直接理解 DSL 细节。

这里的关键不是字段多，而是要把两件事固定下来：

- 每一层到底是“取变量水平”“取显式枚举值”“取 measure bundle”，还是“派生 total / compare”
- 这份 spec 是由默认 summary 规则、模板 preset、显式 DSL，还是多者混合生成

这样 Inspector、HTML renderer、RTF/Word renderer 都能看到同一条结构来源链。

### 3. Builder 层

只做三件事：

- `AxisSpec -> AxisPath`
- `AxisPath -> AxisForest`
- `AxisForest -> LayoutCell`

这样 builder 就成为纯结构层，不再背 DSL 解析包袱。

## 默认与显式的关系

后面一定要允许“简单模式自动出结构，复杂模式显式覆盖”。

推荐原则：

### 简单模式

如果 DSL 只写：

```text
summary AGE by TRT01A
```

系统默认生成：

- column axis: `group_by -> level`
- row axis: `variable`
- `source_plan.producer = summary_defaults`

### 中等复杂度

如果 DSL 写了：

```text
summary CHG by AVISIT, TRT01A
  show estimate, ci95
```

系统可默认生成：

- column axis: `visit -> arm -> measure`
- 其中 `visit` 层通常来自 `visit` 绑定或模板
- `arm` 层通常来自 summary head 的 `by`
- `measure` 层通常来自 `show` 或统计模板派生

这里 measure 的末层可以由 `show` 或统计类型默认补齐。

### 高复杂度

如果作者明确要求：

- measure 顺序
- total 插入位置
- compare 列独立成组
- endpoint 在 visit 外还是内

那 DSL 必须允许显式指定 axis layers。

## DSL 如何落实

我建议不要立刻把 DSL 扩成非常复杂的版式语言，而是分两步。

### 第一步：先引入轻量 axis 语法

例如保留当前 summary 主体不变，补一组结构声明：

```text
summary CHG by TRT01A
  column_axis visit AVISIT
  column_axis group TRT01A
  column_axis measure estimate, ci95, pvalue
end
```

或者：

```text
summary CHG
  columns visit AVISIT -> group TRT01A -> measure estimate, ci95, pvalue
end
```

这一步的目标不是最终 DSL 美学，而是先把“多段列轴”显式表达出来。

### 第二步：再把常见模式抽成模板化简写

例如后续可支持：

- `columns visit*arm*measure`
- `rows section*variable*level`
- `layout efficacy_longitudinal`

这些都只是语法糖，最终仍要归一到 `AxisSpec`。

## DSL / 模板 到 AxisSpec 的映射规则

建议把映射固定成下面三类入口：

### 1. Summary 默认规则映射

适用于当前最小语法：

```text
summary AGE+SEX by TRT01A
  show total, n
end
```

默认映射为：

- `row_axis_spec.layers[0] = variable`
  `source_kind = variable_list`
  来自 `summary.head.variables`
- `column_axis_spec.layers[0] = group`
  `source_kind = variable_levels`
  来自 `summary.head.group_by`
- `show total`
  不直接新增 layer
  而是在 column leaf 阶段派生 `total`
- `compare`
  不直接改动主 layer
  而是在 layout leaf 阶段派生 compare 列

### 2. 模板 preset 映射

适用于临床里重复度很高的表型，例如：

- baseline
- ae_soc_pt
- longitudinal_efficacy
- forest_subgroup

模板层不直接产 HTML，而是先产 `AxisSpec`。

例如 `longitudinal_efficacy` 可默认映射为：

- column axis:
  `visit(variable_levels) -> group(variable_levels) -> measure(measure_bundle)`
- row axis:
  `endpoint(variable_list) -> statistic(measure_bundle)`

此时应记录：

- `source_plan.producer = template_preset`
- `source_plan.template_name = longitudinal_efficacy`
- `mapping_rules[*].source_kind = template / visit / group_by / stats`

### 3. 显式 axis DSL 映射

适用于作者要覆盖默认层次时。

例如未来 DSL：

```text
summary CHG by TRT01A
  columns visit AVISIT -> group TRT01A -> measure estimate, ci95, pvalue
  rows variable CHG -> statistic estimate, ci95
end
```

映射规则应是：

- `visit AVISIT`
  -> `role = visit`
  -> `source_kind = variable_levels`
- `measure estimate, ci95, pvalue`
  -> `role = measure`
  -> `source_kind = measure_bundle`
- 如果作者混用默认层和显式层
  -> `source_plan.producer = mixed`

这套规则的意义是：

- DSL 只负责声明层次与来源
- 模板只负责快速产出预设结构
- builder 永远只认统一的 `AxisSpec`

## 为什么必须先定 Normalized AxisSpec

因为如果先发明 DSL 语法，再临时让 builder 理解每种写法：

- DSL 会越来越像 renderer 指令
- builder 会和 DSL 强耦合
- 导出格式会越来越难统一

反过来，如果先冻结 `AxisSpec`：

- DSL 只是一个前端语言入口
- AI 生成、模板生成、UI 向导都可以输出同一份 spec
- HTML / RTF / Word 都能共用 builder

这才是系统级可扩展的路线。

## 推荐的后续主线

下一阶段建议按这个顺序推进：

1. 把 `AxisSpec` 扩成可描述 layer 来源与 source plan 的正式合同
2. 先让当前 DSL 通过默认规则生成这些 spec
3. 再补模板 preset 到 `AxisSpec` 的映射
4. 再在 DSL 中增加轻量 axis 声明语法
5. 再让 builder 从“默认 spec 映射”走到“完整消费多层 spec”
6. 最后再补更复杂的模板与语法糖

## 结论

后面 builder 的路不能单独走，必须和 DSL/normalized intent 一起设计。

正确的主线是：

- DSL 负责表达作者想要什么结构
- 标准化层负责补全和冻结 `AxisSpec`
- builder 负责把 `AxisSpec` 变成真正的 layout graph

也就是说，后面一定要给 DSL 留出承接 builder 功能的入口，但不应该让 DSL 直接变成 HTML 指令语言。

## 推荐目录落点

建议在 `core` 中新增或细化：

```text
crates/core/src/
  render/
    html.rs
    layout_graph.rs
    layout_builder.rs
    table_view.rs
  provenance/
    value_cell.rs
    layout_node.rs
```

前端建议演进为：

```text
apps/web/src/features/
  preview/
    components/HtmlPreviewPanel.svelte
    inspectors/
      inspectorTypes.ts
      InspectorDrawer.svelte
      ValueCellInspector.svelte
      StructureNodeInspector.svelte
      LayoutCellInspector.svelte
```

这里仍然符合当前原则：

- 后端负责结构和 provenance
- 前端只负责渲染和查看

## 对开发主线的建议

下一步开发不要直接冲“复杂表最终效果”，而要先把结构主线立起来。

建议主线顺序：

1. `layout graph` 成为正式中间层
2. `render/html.rs` 改为 graph renderer
3. `provenance` 从 value-only 升级为 value + layout
4. 前端 inspector 改为 layout-aware
5. 再做复合列头、复合行 stub 和导出对齐

这样能同时兼顾：

- 当前 summary 主线可持续推进
- 后续复杂临床表不会把架构推倒重来

## 结论

要系统解决复杂临床表，关键不是继续补 `column header` 和 `row header` 两个概念，而是把：

- 轴节点树
- 布局网格
- 结构 provenance

提升为后端正式对象。

一旦 `TableLayoutGraph` 成为正式中间层：

- 多级标题可以自然表达
- 父链可以稳定消歧
- HTML 不再承担结构真相
- Inspector 可以解释“值”和“结构”两类对象
- RTF / XLSX / HTML 可以共享同一语义来源

这才是后续复杂表长期可扩展的主线架构。
