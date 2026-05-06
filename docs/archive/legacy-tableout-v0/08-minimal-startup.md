# 第一阶段最小启动清单

## 目标

这份清单不是完整实现计划，而是第一阶段的最小启动目录与文件列表。

原则很简单：

- 先把合同层和主链跑通
- 先把最容易返工的部分锁住
- 先做能直接支撑 HTML 闭环的文件

## 启动顺序

### 1. 合同层先建

先建立最小合同文件：

- `crates/core/src/policy/mod.rs`
- `crates/core/src/policy/estimand.rs`
- `crates/core/src/policy/intercurrent_event.rs`
- `crates/core/src/policy/missing_data.rs`
- `crates/core/src/policy/sensitivity.rs`
- `crates/core/src/provenance/mod.rs`
- `crates/core/src/provenance/cell_provenance.rs`
- `crates/core/src/provenance/provenance_summary.rs`
- `crates/core/src/audit/mod.rs`
- `crates/core/src/audit/audit_package.rs`
- `crates/core/src/intent/table_intent.rs`
- `crates/core/src/intent/constraint_patch.rs`
- `crates/core/src/semantics/dataset_semantics.rs`

这一层先保证：

- 数据语义可描述
- 策略可声明
- provenance 可表达
- 审计可落地

### 2. 编译与绑定层先建

接着建立编译与绑定骨架：

- `crates/core/src/compiler/table_spec.rs`
- `crates/core/src/compiler/shell_spec.rs`
- `crates/core/src/compiler/plan.rs`
- `crates/core/src/binding/cell_binding.rs`
- `crates/core/src/binding/scope_mapping.rs`
- `crates/core/src/binding/result_binding.rs`

这一层先保证：

- intent 可以编译成表壳
- 结果可以绑定到 cell
- scope 可以稳定映射

### 3. 执行层先建

优先建立最小执行器：

- `crates/core/src/execution/aggregation_executor.rs`
- `crates/core/src/execution/contrast_executor.rs`
- `crates/core/src/execution/model_executor.rs`
- `crates/core/src/execution/plugin_executor.rs`
- `crates/core/src/execution/preflight.rs`

这一层先保证：

- Summary / Contrast / Model 都有执行入口
- 插件能接入统一主链
- preflight 能先行阻断明显错误

### 4. 渲染层先建

先把 HTML 闭环跑通：

- `crates/core/src/render/html.rs`
- `crates/core/src/render/ascii.rs`
- `apps/web/src/features/preview/components/HtmlPreviewPanel.svelte`
- `apps/web/src/features/provenance/components/CellProvenanceDrawer.svelte`
- `apps/web/src/features/workbench/components/TableWorkbenchSurface.svelte`

这一层先保证：

- 表能看见
- cell 能点击
- provenance 能看见
- HTML 是第一闭环

### 5. 插件层先建

优先补入最关键的插件家族：

- `crates/core/src/plugins/mod.rs`
- `crates/core/src/plugins/summary_simple_comparison/manifest.rs`
- `crates/core/src/plugins/summary_simple_comparison/execute.rs`
- `crates/core/src/plugins/mixed_effects/manifest.rs`
- `crates/core/src/plugins/mixed_effects/execute.rs`
- `crates/core/src/plugins/ancova/manifest.rs`
- `crates/core/src/plugins/ancova/execute.rs`

这一层先保证：

- summary 轻量比较可用
- model 的核心家族可用
- 插件结果能进入统一结果通道

## 第一阶段最小文件集

如果只能先建最少的一批文件，建议优先是：

### `crates/core/src`

- `policy/mod.rs`
- `policy/estimand.rs`
- `policy/missing_data.rs`
- `intent/table_intent.rs`
- `semantics/dataset_semantics.rs`
- `compiler/table_spec.rs`
- `execution/aggregation_executor.rs`
- `execution/model_executor.rs`
- `binding/result_binding.rs`
- `provenance/cell_provenance.rs`
- `audit/audit_package.rs`
- `render/html.rs`
- `plugins/mod.rs`

### `apps/web/src`

- `features/authoring/components/IntentForm.svelte`
- `features/statistical-policy/components/EstimandEditor.svelte`
- `features/preview/components/HtmlPreviewPanel.svelte`
- `features/provenance/components/CellProvenanceDrawer.svelte`
- `features/workbench/components/TableWorkbenchSurface.svelte`

### `crates/wasm/src`

- `lib.rs`
- `facades/mod.rs`
- `facades/workbench.rs`

## 第一阶段不先建的东西

下面这些先不要抢第一阶段资源：

- `DOCX / RTF / XLSX` 适配
- `Hierarchy / Transition`
- `Record`
- `Evaluation / Scenario`
- 复杂 Pro 编辑器
- archive review UI 全套

## 完成判定

第一阶段完成的标志是：

1. 能从数据集走到 intent
2. 能从 intent 走到 table spec
3. 能执行出结果
4. 能绑定到 cell
5. 能在 HTML 里点击 cell 看到 provenance
6. 能把审计摘要收进 package

