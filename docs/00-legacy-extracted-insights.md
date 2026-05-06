# 旧文档精华提取

## 目的

本文件从已归档的 TableOut v0 文档中提取仍然有价值的设计经验。

归档位置：

```text
docs/archive/legacy-tableout-v0/
```

这些旧文档不再作为当前架构依据。当前主线以 Markdown-first Report Composition System、TableOut、FigureOut、Canonical IR、Plugin Executor 和 Proofic Fabric / Clarion 工作流为准。

## 仍然保留的设计原则

### 1. DSL 必须适合 AI 写、人类验证

旧 DSL 0.1 / 0.2 / 0.3 的核心经验是正确的：

- DSL 应该短小、稳定、可读
- DSL 不应暴露 renderer 细节
- DSL 应表达临床统计意图，而不是 UI 操作步骤
- DSL round-trip 必须稳定，编辑器修改后能写回源码
- source span / diagnostics 是一等能力

当前继承方式：

- 由 `57-dsl-ir-template-architecture.md`
- `58-dsl-v1-pattern-registry-plan.md`
- `61-report-composition-architecture.md`

继续承接。

### 2. Parser / AST / normalize 分层是必要的

旧文档反复强调：

```text
source
  -> lexer/parser
  -> AST
  -> normalized intent
  -> execution / projection
```

这个方向仍然成立。

但当前不再沿用旧 Summary-only AST 和旧 normalized summary/contrast 合同。新的目标是：

```text
DSL source
  -> authoring AST
  -> semantic pattern / projection pattern
  -> Canonical Table/Figure IR
  -> ResultAtom / RenderSpec / Artifact
```

### 3. 统计策略层不能散落在 UI 或 renderer

旧 `statistical-policy`、`policy-orchestration`、`estimand/missing/ICE/sensitivity` 的经验仍然重要：

- population、visit、estimand、missing data、ICE、sensitivity 是策略层
- 策略层应在统计执行前完成校验和补全
- renderer 只消费已确定的结果与展示合同

当前继承方式：

- 放入 `report-shared` 的 policy / semantics / provenance 合同
- 放入 TableOut / FigureOut pattern registry
- 后续由 plugin execution plan 消费

### 4. Shell / layout graph 的经验保留，但不作为 Canonical IR

旧文档中关于 shell、layout graph、shape reconciliation、preview placeholder 的经验有价值：

- 表结构需要 planned vs actual 对账
- preview 可以在统计结果缺失时先显示结构
- row/column/value slot 必须稳定
- export 不能自己重推 layout

但旧 shell/layout 不应直接成为新的 Canonical IR。

当前继承方式：

- Canonical Table IR 承接语义真相
- projection pattern 负责投影
- layout/render artifact 是下游产物

### 5. Provenance / audit 是核心能力，不是附加功能

旧 cell provenance、audit package、replay 的方向仍然有效：

- 每个 cell / mark / artifact 需要可追溯
- 统计结果需要记录输入、方法、参数、版本
- 批注和 review loop 需要稳定 anchor
- export 需要保留审计信息

当前继承方式：

- `60-metadata-governance.md`
- `61-report-composition-architecture.md`
- `80-audit-package.md`

### 6. Plugin capability 是正确抽象，但 executor 不能全内置

旧文档中 plugin capability / algorithm authoring / plugin bridge 的经验保留：

- UI 不应硬编码算法输入控件
- 插件必须声明 input role、parameter、output schema
- 插件输出必须归一化

当前调整：

- manifest 常驻
- executor 按需加载
- 统计结果进入 `ResultAtomBundle`
- executor 可以是 browser wasm、local native 或 server worker

当前继承方式：

- `70-plugin-lifecycle.md`

## 明确废弃的旧方向

### 1. Summary-only DSL 版本线废弃

这些文档已归档：

- `22-dsl-spec-v0.1.md`
- `36-dsl-v0.2-population-visit-draft.md`
- `44-dsl-v0.3-summary-boundary-draft.md`
- `48-contrast-dsl-v0.1-draft.md`

原因：

- 当前系统不再只做 summary / contrast
- DSL 必须同时服务 TableOut / FigureOut / report composition
- semantic pattern / projection pattern 已取代旧的 Summary-only 增量设计

### 2. 旧 Svelte workbench 不再作为前端主线

旧前端工作台相关文档已归档。

当前主线：

```text
apps/report-web
React + Vite
Fabric Workspace
Clarion Workspace
Markdown source as truth
```

### 3. HTML preview 不再是核心输出合同

旧链路：

```text
DSL -> compile -> render_html -> web preview
```

当前链路：

```text
Markdown report source
  -> block index
  -> TableOut / FigureOut core
  -> Canonical IR
  -> artifact / RenderSpec
  -> preview / export adapter
```

HTML 可以存在，但只是 artifact adapter，不是核心合同。

### 4. 旧目录规划废弃

旧 `crates/core` / `crates/wasm` 仍作为 legacy reference，但不再作为新功能主线。

当前主线：

```text
crates/
  report-shared/
  tableout-core/
  figureout-core/
  report-core/
  report-wasm/
  tableout-wasm/
  figureout-wasm/
```

### 5. 旧 bug 记录只保留历史价值

`81-85` 系列是旧 summary authoring / compare kernel / wasm refresh 的历史问题记录。

它们不进入当前正式阅读路径。若后续迁移旧功能，只能作为排查参考。

## 后续使用规则

- 新开发优先读 `docs/README.md` 当前索引
- 旧文档只能作为设计背景，不作为实现依据
- 如果从旧文档迁移概念，必须先改写进当前主线文档
- 不允许新代码直接按旧 DSL 版本文档实现
- 不允许为了兼容旧文档长期保留双主线
