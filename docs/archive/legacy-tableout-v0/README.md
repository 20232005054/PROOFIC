# Legacy TableOut v0 文档归档

本目录保存 TableOut 早期文档。

这些文档已经从当前正式阅读路径中移除，原因是项目目标已经从单一 TableOut / Summary workbench，升级为：

```text
Proofic Markdown-first Report Composition System
  + TableOut
  + FigureOut
  + Plugin Executor
  + Fabric / Clarion Review Loop
```

## 使用规则

- 本目录文档只能作为历史参考。
- 不应按这里的 DSL v0.1 / v0.2 / v0.3 草案实现新功能。
- 不应按旧 Svelte workbench 或旧 `crates/core` 结构设计新模块。
- 如果需要复用旧设计，先提取到当前主线文档，再写代码。

## 已提取精华

旧文档中仍有价值的内容已经汇总到：

```text
../../00-legacy-extracted-insights.md
```

## 归档分类

DSL / Grammar 历史：

- `20-grammar.md`
- `21-dsl-summary-design.md`
- `22-dsl-spec-v0.1.md`
- `23-dsl-lexical-rules.md`
- `24-summary-ast-v0.1.md`
- `26-summary-normalization-v0.1.md`
- `36-dsl-v0.2-population-visit-draft.md`
- `44-dsl-v0.3-summary-boundary-draft.md`
- `48-contrast-dsl-v0.1-draft.md`
- `49-contrast-grammar-v1-architecture.md`

旧架构 / 目录 / workbench：

- `00-overview.md`
- `05-roadmap.md`
- `06-dependency-graph.md`
- `07-code-map.md`
- `08-minimal-startup.md`
- `10-architecture.md`
- `29-frontend-workbench-redesign.md`
- `40-folder-layout.md`
- `52-contrast-frontend-workbench-refactor-plan.md`

旧执行 / plugin / profiling / provenance：

- `25-statistical-policy.md`
- `31-data-profiling-and-meta-pipeline.md`
- `32-policy-orchestration-architecture.md`
- `33-profiling-module-and-demo-data.md`
- `34-ai-profile-collaboration.md`
- `35-cell-provenance-contract.md`
- `42-profile-domain-protocol-draft.md`
- `43-project-metadata-json-draft.md`
- `45-plugin-capability-and-ui-integration.md`
- `46-algorithm-authoring-and-plugin-blueprint.md`
- `51-contrast-builtin-provider-and-plugin-bridge.md`

旧 layout / preview / output：

- `30-output-contract.md`
- `37-table-layout-graph-and-inspector.md`
- `38-template-sugar-and-axis-mapping.md`
- `39-shell-preview-placeholder-strategy.md`
- `41-shell-domain-and-reconciliation.md`
- `47-preview-context-display-rules.md`

旧测试 / bug / implementation notes：

- `27-dsl-implementation-baseline.md`
- `28-dsl-compile-entrypoint.md`
- `50-testing-governance.md`
- `53-summary-simple-comparison-vs-contrast-boundary.md`
- `54-contrast-render-fixture-and-ai-judging-test-suite.md`
- `55-contrast-canonical-compare-and-paired-syntax.md`
- `55-summary-contrast-shared-authoring-refactor.md`
- `56-authoring-snapshot-backend-owned-plan.md`
- `81-summary-authoring-panel-compact-redesign.md`
- `82-summary-comparison-shared-kernel-architecture.md`
- `83-summary-ordinal-and-compare-dsl.md`
- `84-summary-compare-multi-column-preview.md`
- `85-history-bug-summary-authoring-analysis-variables-empty.md`
