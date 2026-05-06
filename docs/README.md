# Proofic / TableOut 当前文档索引

本目录现在只保留当前主线文档。

旧 TableOut v0 文档已经归档到：

```text
docs/archive/legacy-tableout-v0/
```

旧文档精华提取见：

```text
00-legacy-extracted-insights.md
```

## 当前产品主线

当前目标不再是单一 TableOut workbench，而是：

```text
Proofic Markdown-first Report Composition System
  + TableOut
  + FigureOut
  + Plugin Executor
  + Fabric / Clarion Review Loop
```

核心原则：

- Markdown report source 是用户侧 source of truth
- fenced block 按 `{tableout}` / `{figureout}` 路由
- TableOut / FigureOut 各自拥有 DSL 和 core engine
- Canonical IR 是内部真相，不把 Plotly、HTML 或旧 shell 当核心合同
- plugin manifest 常驻，重型 executor 按需加载
- Fabric 负责撰写和修改，Clarion 负责阅读、审阅、批注和 change request

## 推荐阅读顺序

### 1. 迁移与当前状态

1. [架构重启与迁移策略](./65-architecture-reset-migration-plan.md)
2. [架构重启迁移执行记录](./66-migration-execution-log.md)
3. [旧文档精华提取](./00-legacy-extracted-insights.md)

### 2. Report Composition

4. [图、表、文字与混排报告的一体化架构设计](./61-report-composition-architecture.md)
5. [前端技术路线与编辑器架构规划](./64-frontend-technology-plan.md)
6. [Fabric / Clarion 分工与 ReportRunArtifactV1](./68-fabric-clarion-report-run-artifact.md)

### 3. TableOut

7. [DSL、Canonical IR 与模板批量化一体化设计](./57-dsl-ir-template-architecture.md)
8. [DSL v1 与 Semantic / Projection Pattern 首批注册表规划](./58-dsl-v1-pattern-registry-plan.md)
9. [Canonical Table IR Rust 数据结构草案与目录落点](./59-canonical-table-ir-rust-blueprint.md)

### 4. FigureOut

10. [FigureOut DSL v1 草案：临床研究图形语法与 Pattern 规划](./62-figureout-dsl-v1-plan.md)

### 5. 数据、插件、治理

11. [元数据与术语治理](./60-metadata-governance.md)
12. [真实数据导入与 Dataset Registry 规划](./67-real-data-import-and-registry.md)
13. [AI Dataset Context Pack 与 DSL 自动生成架构规划](./69-ai-dataset-dsl-context-pack.md)
14. [插件生命周期](./70-plugin-lifecycle.md)
15. [审计包与回放协议](./80-audit-package.md)
16. [安全与合规预留](./90-security-compliance.md)

## 当前工程主线

后端：

```text
crates/
  report-shared/
  tableout-core/
  figureout-core/
  report-core/
  report-wasm/
  tableout-wasm/
  figureout-wasm/
  plugin-lab/
```

前端：

```text
apps/report-web/
  Fabric Workspace
  Clarion Workspace
  wasm-loader
  plugin-loader
```

旧路径：

```text
crates/core/   legacy reference
crates/wasm/   legacy reference
apps/web/      legacy reference
```

## 文档维护规则

- 新架构文档优先写在 `57-70` 主线附近，必要时新增 `67+`。
- 旧概念如果要复用，先写入当前主线文档，再实现。
- 不再把 0.1 / 0.2 / 0.3 DSL 草案作为正式依据。
- 不再把旧 Svelte workbench 文档作为前端依据。
- 不删除归档文档，除非确认其精华已经提取且不再有历史价值。
