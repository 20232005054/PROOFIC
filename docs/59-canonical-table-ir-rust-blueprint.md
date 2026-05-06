# Canonical Table IR Rust 数据结构草案与目录落点

## 目标

这份文档给出 `Canonical Table IR` 的 Rust 数据结构草案、目录落点和迁移策略。

它服务于三个目标：

1. 在 `Normalized Intent` 和 `ShellSpec / LayoutGraph` 之间补上正式中间层
2. 让 `summary / contrast / model / listing` 共享同一套表语义主链
3. 支撑后续模板批量化、插件执行、多格式导出和审计回放

## 一句话结论

当前系统不建议空仓重写，但必须新增一条更稳定的核心合同：

```text
Normalized Authoring Intent
  -> CanonicalSemanticTable
  -> CanonicalProjectionTable
  -> ExecutionPlan
  -> ResultAtomSet
  -> BoundTable
  -> RenderArtifact
```

其中最重要的是：

- `CanonicalSemanticTable`
  描述这张表在临床和统计语义上是什么
- `CanonicalProjectionTable`
  描述这张表应该如何投影成行列槽位
- `ResultAtom`
  统一承接所有执行结果，避免插件和渲染层各自定义输出键

## 1. 目录落点

推荐新增：

```text
crates/core/src/canonical/
  mod.rs
  table.rs
  semantic.rs
  projection.rs
  result_atom.rs
  provenance_ref.rs

crates/core/src/registry/
  mod.rs
  semantic_pattern.rs
  projection_pattern.rs
```

推荐调整：

```text
crates/core/src/compiler/
  canonical_builder.rs
  projection_builder.rs
  execution_plan_builder.rs
```

长期关系：

```text
dsl/
  只负责源码、AST、span、parser

intent/
  只负责 normalized authoring intent

registry/
  管 semantic pattern / projection pattern / template preset

canonical/
  管正式内部 IR

compiler/
  管 intent -> canonical -> execution/projection 的转换

render/
  继续管 LayoutGraph 和最终 render artifact
```

## 2. 为什么不直接扩现有 TableSpec

当前 `TableSpec` 已经接近渲染前合同：

```rust
pub struct TableSpec {
    pub table_id: String,
    pub shell: ShellSpec,
    pub bindings: ResultBindingSpec,
}
```

但它不适合作为 Canonical IR。

原因：

- `ShellSpec` 已经偏 projection / render
- `bindings` 已经接近结果绑定
- 它缺少 clinical semantic table 的独立表达
- 它无法自然承接 model / listing

因此推荐保留 `TableSpec`，但把它下沉为：

```text
Canonical IR 之后的 render-facing spec
```

而不是继续让它承担全部内部真相。

## 3. 核心类型草案

以下代码是结构草案，不要求一次完整实现。字段命名应优先稳定语义，而不是贴合当前临时实现。

## 3.1 顶层 CanonicalTable

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalTable {
    pub version: String,
    pub table_id: String,
    pub semantic: CanonicalSemanticTable,
    pub projection: CanonicalProjectionTable,
    pub provenance: CanonicalTableProvenance,
}
```

说明：

- `version` 用于以后 IR schema 迁移
- `semantic` 和 `projection` 必须分开
- `provenance` 记录 authoring 来源，不污染主结构

## 3.2 CanonicalSemanticTable

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalSemanticTable {
    pub grammar_kind: CanonicalGrammarKind,
    pub semantic_pattern: Option<SemanticPatternRef>,
    pub title: Option<String>,
    pub dataset_scope: DatasetScopeRef,
    pub population_scope: Option<PopulationScopeRef>,
    pub visit_scope: Option<VisitScopeRef>,
    pub subject_role: Option<VariableRoleRef>,
    pub analysis_variables: Vec<AnalysisVariableRef>,
    pub grouping_dimensions: Vec<GroupingDimensionRef>,
    pub endpoints: Vec<EndpointRef>,
    pub comparison_units: Vec<ComparisonUnit>,
    pub model_spec: Option<CanonicalModelSpec>,
    pub listing_spec: Option<CanonicalListingSpec>,
    pub required_result_families: Vec<ResultFamilyRequirement>,
    pub policies: CanonicalPolicyBundle,
}
```

设计原则：

- summary 可以只填 `analysis_variables / grouping_dimensions`
- contrast 可以填 `endpoints / comparison_units`
- model 可以填 `model_spec`
- listing 可以填 `listing_spec`
- 这不是四套 IR，而是一套 IR 中不同槽位的组合

## 3.3 CanonicalGrammarKind

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalGrammarKind {
    Summary,
    Contrast,
    Model,
    Listing,
}
```

当前 `grammar::GrammarKind` 里有 `Aggregation / Record / EvaluationScenario` 等更抽象概念。

建议：

- 保留它作为内部理论分类也可以
- 但对 Canonical Table IR，应使用面向产品和 DSL 的四类

## 3.4 Scope 与变量引用

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetScopeRef {
    pub dataset_name: String,
    pub dataset_id: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopulationScopeRef {
    pub variable: String,
    pub positive_value: String,
    pub label: Option<String>,
    pub source: ScopeSourceKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisitScopeRef {
    pub variable: String,
    pub mode: VisitScopeMode,
    pub value: Option<String>,
    pub selected_values: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitScopeMode {
    Filter,
    Dimension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeSourceKind {
    Dsl,
    ProjectMetadata,
    ProfileInference,
    TemplateDefault,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisVariableRef {
    pub name: String,
    pub label: Option<String>,
    pub role: AnalysisVariableRole,
    pub domain_kind: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisVariableRole {
    Continuous,
    Categorical,
    Binary,
    Ordinal,
    TimeToEvent,
    Count,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupingDimensionRef {
    pub variable: String,
    pub label: Option<String>,
    pub levels: Vec<DimensionLevelRef>,
    pub role: GroupingRole,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionLevelRef {
    pub value: String,
    pub label: String,
    pub order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupingRole {
    Treatment,
    Visit,
    Subgroup,
    Category,
    Time,
    Custom,
}
```

关键点：

- `visit` 必须支持 filter 和 dimension 两种模式
- population positive value 不应硬编码为 `Y`
- levels 应来自 profile / metadata merge 后的 resolved domain

## 3.5 SemanticPatternRef

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticPatternRef {
    pub key: String,
    pub version: Option<String>,
    pub label: Option<String>,
    pub source: PatternSourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternSourceKind {
    ExplicitDsl,
    Template,
    Inferred,
    Default,
}
```

规则：

- 用户写了 `pattern`，就是 `ExplicitDsl`
- 模板展开带来的，是 `Template`
- 编译器根据形态判断的，是 `Inferred`
- 没有明显语义时，是 `Default`

## 3.6 ComparisonUnit

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonUnit {
    pub comparison_id: String,
    pub family: ComparisonFamily,
    pub reference: Option<ComparisonMember>,
    pub comparators: Vec<ComparisonMember>,
    pub paired_dimension: Option<PairedDimensionRef>,
    pub effect: Option<EffectSpec>,
    pub decision: Option<DecisionRuleSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonFamily {
    Simple,
    Pairwise,
    AllVsControl,
    ReferenceVsComparator,
    Trend,
    Paired,
    Subgroup,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonMember {
    pub variable: String,
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedDimensionRef {
    pub variable: String,
    pub strategy: ComparisonFamily,
    pub reference: Option<ComparisonMember>,
    pub comparators: Vec<ComparisonMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectSpec {
    pub effect_key: String,
    pub scale: EffectScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectScale {
    Difference,
    Ratio,
    OddsRatio,
    RiskRatio,
    HazardRatio,
    RateRatio,
    Mean,
    Median,
    Custom,
}
```

这层让 contrast 和 model 都可以复用 comparison 语义。

## 3.7 Model 与 Listing

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalModelSpec {
    pub formula: Option<String>,
    pub family: Option<String>,
    pub method: Option<String>,
    pub covariates: Vec<String>,
    pub subject: Option<String>,
    pub repeated: Option<RepeatedSpec>,
    pub estimates: Vec<ModelEstimateSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepeatedSpec {
    pub dimension: String,
    pub within: String,
    pub covariance: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEstimateSpec {
    pub target: String,
    pub at: Vec<String>,
    pub report_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalListingSpec {
    pub columns: Vec<ListingColumnRef>,
    pub sort_keys: Vec<ListingSortKey>,
    pub grouping_keys: Vec<String>,
    pub masks: Vec<ListingMaskRule>,
    pub row_limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListingColumnRef {
    pub variable: String,
    pub label: Option<String>,
    pub formatter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListingSortKey {
    pub variable: String,
    pub descending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListingMaskRule {
    pub variable: String,
    pub mask_kind: String,
}
```

Listing 不应被塞进 summary 的特殊情况里。

它有独立语义：

- 行级记录
- 排序
- 脱敏
- 列选择

## 3.8 CanonicalProjectionTable

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalProjectionTable {
    pub projection_pattern: Option<ProjectionPatternRef>,
    pub row_axes: Vec<ProjectionAxisSpec>,
    pub column_axes: Vec<ProjectionAxisSpec>,
    pub page_axes: Vec<ProjectionAxisSpec>,
    pub metric_bundles: Vec<MetricBundleSpec>,
    pub sections: Vec<SectionSpec>,
    pub cell_slots: Vec<CellSlotSpec>,
    pub display_rules: Vec<DisplayRuleSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionPatternRef {
    pub key: String,
    pub version: Option<String>,
    pub source: PatternSourceKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionAxisSpec {
    pub axis: ProjectionAxisKind,
    pub role: String,
    pub source_dimension: Option<String>,
    pub members: Vec<ProjectionAxisMember>,
    pub nesting: AxisNestingPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionAxisKind {
    Row,
    Column,
    Page,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionAxisMember {
    pub member_id: String,
    pub label: String,
    pub value: Option<String>,
    pub order: usize,
    pub parent_id: Option<String>,
    pub semantic_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisNestingPolicy {
    pub suppress_repeated_labels: bool,
    pub indent_children: bool,
    pub include_section_headers: bool,
}
```

这层是 `ShellSpec / TableLayoutGraph` 的上游。

它还不是具体 grid，因此：

- 不应包含 `grid_row`
- 不应包含 `rowspan / colspan`
- 不应包含 HTML class 细节

## 3.9 MetricBundle 与 CellSlot

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricBundleSpec {
    pub bundle_id: String,
    pub label: String,
    pub metrics: Vec<MetricSlotSpec>,
    pub source_family: ResultFamilyKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricSlotSpec {
    pub metric_key: String,
    pub label: String,
    pub formatter: Option<String>,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellSlotSpec {
    pub slot_id: String,
    pub row_path: Vec<String>,
    pub column_path: Vec<String>,
    pub page_path: Vec<String>,
    pub expected_result: ResultAtomSelector,
    pub placeholder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultAtomSelector {
    pub semantic_unit_id: String,
    pub result_family: ResultFamilyKind,
    pub metric_key: String,
    pub comparison_id: Option<String>,
}
```

CellSlot 是 projection 和 result atom 的桥。

如果没有它，render 层会重新理解执行结果，边界会再次混乱。

## 3.10 ResultAtom

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultAtomSet {
    pub table_id: String,
    pub atoms: Vec<ResultAtom>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultAtom {
    pub atom_id: String,
    pub semantic_unit_id: String,
    pub family: ResultFamilyKind,
    pub metric_key: String,
    pub value: ResultValue,
    pub formatter: Option<String>,
    pub comparison_id: Option<String>,
    pub provenance: ResultAtomProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultFamilyKind {
    Descriptive,
    Count,
    Inference,
    ModelEstimate,
    Decision,
    ListingValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ResultValue {
    Number(f64),
    Integer(i64),
    Text(String),
    Boolean(bool),
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultAtomProvenance {
    pub execution_node_id: String,
    pub input_scope_id: String,
    pub policy_refs: Vec<String>,
    pub source_refs: Vec<CanonicalSourceRef>,
}
```

统一 result atom 是多 plugin 和多输出一致性的关键。

## 3.11 Provenance 引用

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalTableProvenance {
    pub source_refs: Vec<CanonicalSourceRef>,
    pub default_refs: Vec<DefaultResolutionRef>,
    pub template_refs: Vec<TemplateResolutionRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalSourceRef {
    pub source_kind: CanonicalSourceKind,
    pub source_id: String,
    pub span: Option<SourceSpanRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalSourceKind {
    Dsl,
    Template,
    ProjectMetadata,
    Profile,
    CompilerDefault,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceSpanRef {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultResolutionRef {
    pub field_path: String,
    pub default_key: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateResolutionRef {
    pub template_key: String,
    pub parameter_refs: Vec<String>,
    pub generated_fields: Vec<String>,
}
```

注意：

- provenance 引用应在 canonical 层存在
- cell-level provenance 仍由 binding / render 层展开

## 4. Registry 类型草案

## 4.1 SemanticPatternSpec

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticPatternSpec {
    pub key: String,
    pub label: String,
    pub grammar_kind: CanonicalGrammarKind,
    pub clinical_domain: ClinicalDomainKind,
    pub description: String,
    pub required_slots: Vec<PatternSlotSpec>,
    pub optional_slots: Vec<PatternSlotSpec>,
    pub dataset_expectations: Vec<DatasetExpectation>,
    pub default_projection_pattern: String,
    pub compatible_projection_patterns: Vec<String>,
    pub default_stat_policy: Option<String>,
    pub default_execution_policy: Option<String>,
    pub default_report_items: Vec<String>,
    pub validation_rules: Vec<String>,
    pub maturity: RegistryMaturity,
}
```

## 4.2 ProjectionPatternSpec

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionPatternSpec {
    pub key: String,
    pub label: String,
    pub family: ProjectionPatternFamily,
    pub description: String,
    pub supported_grammar_kinds: Vec<CanonicalGrammarKind>,
    pub row_axis_template: Vec<AxisTemplateNode>,
    pub column_axis_template: Vec<AxisTemplateNode>,
    pub page_axis_template: Vec<AxisTemplateNode>,
    pub metric_bundle_template: Vec<String>,
    pub section_policy: String,
    pub total_policy: String,
    pub reference_policy: String,
    pub compatible_semantic_patterns: Vec<String>,
    pub override_points: Vec<String>,
    pub maturity: RegistryMaturity,
}
```

这些 registry 不只是文档，它们应被：

- compiler
- template resolver
- workbench
- AI review packet

共同消费。

## 5. 编译链调整

## 5.1 当前链路问题

当前大致是：

```text
DSL -> normalized intent -> compiled contract -> shell/binding/render
```

问题是：

- `compiled contract` 既有语义又有 projection
- contrast 已经明显比 summary 复杂
- model / listing 还没有自然入口
- 模板批量化缺少统一承接层

## 5.2 推荐链路

```text
DSL
  -> AST
  -> Normalized Intent
  -> Canonical Builder
  -> CanonicalTable
  -> ExecutionPlan Builder
  -> ResultAtomSet
  -> Projection Builder
  -> ShellSpec / LayoutGraph
  -> BoundTable / RenderArtifact
```

## 5.3 兼容迁移

短期可以让现有 compile response 同时返回：

```rust
pub struct CompileDslResponse {
    pub document: Option<DslDocument>,
    pub authoring: CompileDslAuthoringSnapshot,
    pub normalized_summaries: Vec<NormalizedSummaryIntent>,
    pub normalized_contrasts: Vec<NormalizedContrastIntent>,
    pub canonical_tables: Vec<CanonicalTable>,
    pub diagnostics: Vec<Diagnostic>,
}
```

然后逐步减少前端对旧 `compiled_*_contracts` 的依赖。

## 6. 和现有代码的关系

## 6.1 可保留

建议保留并复用：

- `dsl::lexer / parser / ast` 的 source span 设计
- `intent::normalized_summary_intent`
- `intent::normalized_contrast_intent`
- `render::layout_graph`
- `compiler::shell_spec`
- fixture 测试体系
- wasm facade 粗粒度入口

## 6.2 应重构

建议重构：

- summary 中过重的算法语句
- contrast compiled contract 中混合过多的 projection 字段
- `grammar::GrammarKind` 与产品 grammar kind 的命名关系
- 模板 registry 与 projection pattern 的边界

## 6.3 可删除

当 v1 链路稳定后，可删除：

- summary printer 输出的 `method / adjust / report`
- 前端把算法面板绑定到 summary 的路径
- 旧 compare strategy 非 canonical 写法

## 7. 是否重做系统

建议决策：

```text
不空仓重写
但按 v1 合同重构核心链路
```

原因：

- 当前系统已经验证了 DSL-first 和 backend-owned 的方向
- 当前代码里有大量真实边界问题的沉淀
- 直接重写会丢掉 parser、render、fixture、workbench 的可用资产
- 但如果继续在旧合同上堆功能，后续会越来越难收束

因此最优方案是：

```text
保留可运行系统
  -> 新增 canonical/ 和 registry/
  -> compiler 旁路产出 CanonicalTable
  -> 新 projection builder 接现有 LayoutGraph
  -> 新 DSL printer 只输出 v1 canonical syntax
  -> 旧字段逐步退役
```

这个方案符合当前“快速演进、没有历史负担”的原则：

- 不为旧兼容牺牲新架构
- 但也不浪费已经验证过的模块

## 8. 推荐实施计划

## 8.1 Phase 1：新增类型，不改变行为

新增：

```text
canonical/
registry/
```

实现：

- 类型定义
- 基础 registry 常量
- summary/contrast intent 到 canonical 的最小转换

## 8.2 Phase 2：compile response 暴露 canonical

让 wasm compile response 返回：

- canonical table 摘要
- semantic pattern
- projection pattern
- diagnostics

前端先只展示，不依赖。

## 8.3 Phase 3：projection builder 接 LayoutGraph

从 `CanonicalProjectionTable` 生成现有 `TableLayoutGraph`。

目标：

- 不立刻重写 HTML renderer
- 让新 IR 接上旧 render 出口

## 8.4 Phase 4：result atom 化

把 summary / contrast 执行结果逐步统一到 `ResultAtomSet`。

目标：

- plugin 输出统一
- render 只绑定 atom
- provenance 更稳定

## 8.5 Phase 5：DSL v1 printer

新增 canonical DSL printer：

- 只输出 v1 语法
- 自动把旧语句规范化
- workbench 写回统一走 printer

## 8.6 Phase 6：删除旧路径

当 fixtures 覆盖后，删除：

- 旧 summary 算法语句写回
- 旧 contrast compare strategy 写回
- 前端旧算法 authoring coupling

## 9. 决策点

现在需要尽快定下的不是每个字段，而是下面四个原则：

1. `CanonicalSemanticTable` 和 `CanonicalProjectionTable` 必须分开
2. `ResultAtom` 必须统一，不允许每个 plugin 私有输出键直达 render
3. `semantic pattern / projection pattern` 必须做成 registry，而不是散落 enum
4. `DSL v1 printer` 只输出 canonical syntax，不继续兼容旧 authoring 风格

## 结论

当前最合适的方案是“基于现有系统的核心合同重构”。

不是：

- 继续在旧 DSL 上堆功能
- 也不是空仓重写

而是：

- 用 `DSL v1`
- 用 pattern registry
- 用 Canonical Table IR
- 用 ResultAtom
- 用现有 LayoutGraph / renderer 承接输出

这样既能快速演进，又能避免系统继续向 UI 表单、插件私有结果和 renderer 特例膨胀。

## 10. 2026-04-28 当前实现对照评估

对照 `57-dsl-ir-template-architecture.md`、`58-dsl-v1-pattern-registry-plan.md` 和本文蓝图，当前 TableOut 主线没有跑偏。

已经走对的部分：

- `CanonicalTable` 已拆出 `semantic`、`projection`、`provenance` 和 `execution_plan`
- `CanonicalTableProjection` 已有 `row_axes`、`column_axes`、`metric_bundles`、`cell_slots`
- `cell_slots.expected_result` 已和 `ResultAtom` 的 `semantic_unit_id + metric_key + dimensions` 对齐
- `BoundTableV1` 已从 Rust 侧生成，Clarion 只消费 bound table，不再在前端计算 table binding
- `semantic pattern registry` 已作为正式资产存在，compiler 通过 registry 读取默认 projection pattern 和 report items
- legacy `TableLayoutGraph` 只作为经验来源，没有继续成为新主线合同

这说明主链仍然是：

```text
DSL
  -> CanonicalSemanticTable
  -> CanonicalProjectionTable
  -> ExecutionPlan
  -> ResultAtomBundle
  -> BoundTableV1
  -> Render/Preview
```

没有退回到“DSL 直连 renderer”或“插件私有输出键直连前端”的旧耦合。

## 10.1 多级行标目能力判断

合同方向是正确的：`row_axes[]` + `cell_slots[].row_path[]` 天然可以表达多级行标目。

例如：

```text
row_axes:
  REGION members: North America, Europe
  SEX members: Female, Male

row_path:
  [REGION=North America, SEX=Female]
  [REGION=North America, SEX=Male]
  [REGION=Europe, SEX=Female]
  [REGION=Europe, SEX=Male]
```

2026-04-28 已修正 projection builder：多行轴不再生成“每个维度一个占位行”，而是生成 member 笛卡尔组合 row path。这是支持 `subgroup -> level`、`SOC -> PT` 等显式嵌套行标目的基础。

注意：`visit` 不应靠 `by AVISIT, TRT01A` 的逗号位置隐式表达。按 DSL v1 规划，visit 应是独立语义槽位：

```tdsl
summary AVAL by TRT01A
  visit AVISIT
  layout visit_rows_group_columns
end
```

这里 `TRT01A` 是分析分组，通常进入列分组；`AVISIT` 是 visit 结构维度，由 projection pattern 决定放在列层、行层或 page/section 层。不要把 `AVISIT, TRT01A` 默认解释成 visit/treatment 行嵌套。

仍需补齐：

- `ProjectionAxisMember.parent_id`
- `ProjectionAxisMember.semantic_tags`
- `AxisNestingPolicy`
- section/header row 的正式表达
- row label suppress / indent / repeat policy

这些属于 projection contract 的增强，不应下沉到 HTML renderer 临时处理。

## 10.2 多级列标目能力判断

当前合同有 `column_axes[]` 和 `cell_slots[].column_path[]`，方向正确。2026-04-28 已补第一条可运行的通用列轴切片，并将 visitwise summary 默认收口为“visit 在行上、treatment 在列上”。

已经能支撑的最小能力：

- `BoundTableV1.column_header_layers` 可以承载多层列头
- contrast proof slice 已生成两层列头：`Reference / Comparator / Contrast` + metric label
- `cell_slots.column_path` 已作为 `BoundTableV1` 的列绑定来源
- `ProjectionPatternSpec` registry 已覆盖 `visit_rows_group_columns`
- `visit_rows_group_columns` 已生成真实 `column_axes`
- `BoundTableV1` 已能通用消费 `column_axes + column_path` 生成多层列头

已验证的例子：

```tdsl
summary AVAL by TRT01A
  use ADEFF
  visit AVISIT
  layout visit_rows_group_columns
  method summary.mean_ci
  report n, mean
end
```

生成行层：

```text
AVAL | Baseline
AVAL | Week 4
```

生成列层：

```text
TRT01A  -> Placebo | Placebo | Drug | Drug
Metric  -> N       | Mean    | N    | Mean
```

对应 `cell_slots.expected_result.dimensions` 会包含：

```text
AVISIT = Week 4
TRT01A = Drug
```

缺口：

- 当前只覆盖 `visit_rows_group_columns` 的最小行/列轴展开
- `group_plus_total_columns`、`shift_matrix_layout` 等 projection pattern 尚未真正展开列轴
- 还没有 column member 的 colspan/层级计算测试

结论：复杂多级列标目的路线正确，第一条 visitwise summary 例子已按更实用的“visit 行、treatment 列”跑通；但还不能说实现已经能负担真实复杂表。下一步应继续补更多 projection pattern fixture，而不是急着做 DOCX/PDF。

## 10.3 Pattern / Layout 方向判断

当前 pattern 方向基本正确：

- DSL 仍保持小而稳，未暴露完整 axis DSL
- `pattern` 作为 semantic pattern，`default_projection_pattern` 选择 projection pattern
- `layout/projection pattern` 仍是 IR/registry 概念，没有被误写成 HTML 样式

仍需推进的点：

- `layout` 语句已进入 parser，但 UI/文档样例还需要同步
- `ProjectionPatternSpec` registry 已有最小实现，但还没有覆盖所有 P0 pattern
- compiler 里存在部分 pattern-specific 逻辑，例如 all-vs-control 直接注入 reference/comparator metrics；后续应迁入 projection pattern / metric bundle policy

这些不是路线问题，是实现还没推进到 registry-driven projection builder。

## 10.4 下一步优先级

建议按以下顺序推进：

1. 给 `visit_rows_group_columns` 补独立 fixture 文件，固定 canonical JSON 和 BoundTable JSON
2. 补 `group_plus_total_columns` 或 `baseline_standard_layout` 的 column axis 展开
3. 补 `nested_category_rows` fixture，固定 `SOC -> PT -> metric` 多级行标目
4. 把 all-vs-control 的 reference/comparator metric 注入迁入 projection pattern / metric bundle policy
5. 再设计 colspan/rowspan 或 export renderer 需要的 header span artifact

这个顺序能继续保持 DSL 克制、IR 充足、render 不拥有领域真相。
