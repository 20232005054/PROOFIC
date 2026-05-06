# Fabric / Clarion 分工与 ReportRunArtifactV1

## 目标

本文定义 Proofic 报告主线中三个边界：

1. Fabric 与 Clarion 的职责边界
2. compile、run、export 三个阶段的产物边界
3. `ReportRunArtifactV1` 的组织形式

这份文档用于约束后续实现，避免前端展示层继续承担计算、绑定或 render 事实来源。

## 一句话结论

```text
Fabric = 编排 + 计算 + artifact render/bind + export
Clarion = 展示 + provenance/diagnostics 阅读 + 批注 + change request
```

`CompileReportResponse` 不是最终预览产物。它只表示 source 已经被解析、路由、语义化，并生成 execution plan。

Clarion 的正式输入应是 `ReportRunArtifactV1`，而不是：

```text
source + compile response + plugin outcomes + dataset registry
```

## 1. Workspace 职责边界

## 1.1 Fabric Workspace

Fabric 是报告生成和修改的工作区。

Fabric 负责：

- 编辑 Markdown report source
- 维护 block index 和 source spans
- 调用 report compiler
- 根据 execution plan 调用统计 executor
- 生成 `ResultAtomBundle`
- 把 ResultAtom 绑定成 table / figure / narrative artifact
- 生成可展示的 artifact tree
- 生成导出用 artifact package
- 接收 Clarion change request 并回写 source
- 管理 report revision / run revision

Fabric 可以调用：

- `report-wasm.compile_report_json`
- `stats-*` executor wasm / native / server worker
- `tableout-wasm.bind_table_json`
- `figureout-wasm.bind_figure_json`
- `figureout` renderer adapter，例如 SVG/static
- export renderer，例如 DOCX / PDF / HTML / PPTX

Fabric 的核心职责不是“左侧编辑器 UI”，而是整条 report production pipeline 的 owner。

## 1.2 Clarion Workspace

Clarion 是审阅和批注工作区。

Clarion 负责：

- 展示 `ReportRunArtifactV1`
- 展示 section outline
- 展示 text / table / figure / unsupported artifact
- 展示 diagnostics summary
- 展示 provenance / evidence drawer
- 查看 cell / mark / paragraph 对应的计算来源、数据来源和 source 来源
- 展示 execution status
- 在 artifact / cell / mark / paragraph anchor 上创建批注
- 回复、编辑、删除自己有权限处理的批注
- 创建 change request
- 比较 run revision

Clarion 不负责：

- 编译 source
- 调用统计 executor
- 从 dataset 计算结果
- 从 ResultAtom 绑定 table cell
- 从 dataset 构造 figure series
- 直接修改 Markdown source
- 生成 Word / PDF 交付文件

如果 Clarion 需要触发重新计算或导出，它只能发起 command：

```text
Clarion command -> Fabric run/export pipeline
```

Clarion 自己不执行这些动作。

## 2. 三阶段产物

## 2.1 Compile

Compile 是 source 到 canonical IR 的过程。

输入：

```text
Markdown source
+ dataset profiles
+ pattern registry
+ plugin manifest / capability registry
```

输出：

```ts
type ReportCompileArtifactV1 = {
  contract_version: "report_compile.v1";
  source_snapshot: SourceSnapshotV1;
  block_index: ReportBlockIndexV1;
  compile_response: CompileReportResponse;
  diagnostics: Diagnostic[];
};
```

当前已有的 `CompileReportResponse` 可以继续作为 `ReportCompileArtifactV1.compile_response` 的主体，但不应被当作完整 report artifact。

Compile 阶段允许生成：

- block index
- TableOut / FigureOut DSL document
- CanonicalTable / CanonicalFigure
- projection slots
- execution plan
- compile diagnostics
- source anchors

Compile 阶段不应生成：

- 统计数值
- ResultAtomBundle
- BoundTable
- FigureArtifact
- Word / PDF

## 2.2 Run

Run 是 compile artifact 到可审阅 artifact package 的过程。

输入：

```text
ReportCompileArtifactV1
+ dataset registry snapshot
+ executor registry
+ renderer/binder registry
+ run options
```

输出：

```ts
type ReportRunArtifactV1 = {
  contract_version: "report_run.v1";
  report_id: string;
  run_id: string;
  source_snapshot: SourceSnapshotV1;
  compile: ReportCompileArtifactV1;
  execution: ReportExecutionArtifactV1;
  dataset_snapshot: ReportDatasetSnapshotV1;
  artifacts: ReportArtifactTreeV1;
  diagnostics: Diagnostic[];
  anchors?: ArtifactAnchorIndexV1 | null;
  provenance?: ReportProvenanceV1 | null;
  review_state?: ReportReviewStateV1;
};
```

`dataset_snapshot` 是 run artifact 的一部分，不是 Clarion 运行时依赖。当前先纳入 metadata/profile：

- dataset 名称
- row count
- variable count
- `DatasetProfile[]`
- variable role
- categorical levels/order

不要把原始 dataset rows 放进 `ReportRunArtifactV1`。计算仍在 Fabric/run pipeline；Clarion 只需要 profile snapshot 来展示 provenance、annotation context 和后续 rebase 辅助信息。

当前实现先在 shared TS contract 中保留 `anchors`、`provenance`、`review_state` 三个可选入口，但不填复杂结构。短期重点是先打牢 artifact 内部稳定 id：

- table cell 必须保留 `slot_id`、`row_id`、`metric_key`、`atom_id`
- figure series 必须保留 `series.key`
- figure point 必须保留 `x`，并在有 ResultAtom 时保留 `atom_id` 和 `result_ref`

这些内部 id 是未来生成 anchor、provenance drawer 和 review rebase 的来源。不要在 id 体系稳定前提前展开复杂 anchor graph。

Run 阶段允许生成：

- `ResultAtomBundle`
- `BoundTableV1`
- `FigureArtifactV1`
- narrative artifact
- rendered markdown text artifact
- section tree
- artifact diagnostics
- artifact anchors
- provenance index
- review anchor index

Run 阶段的 artifact 是 Clarion 的输入合同。

### Diagnostics 定位约定

统计执行器返回的 diagnostics 可能没有 source span，例如模型收敛警告、奇异设计矩阵错误、RMST pseudo-value 提示等。这类信息不能直接作为“report-level diagnostics”展示，否则审阅者只能靠 code/message 猜测来源。

当前约定是在 `ReportRunArtifactV1` 组装阶段补齐定位：

- compile diagnostics 保留原始 span；
- execution diagnostics 如果没有 span，使用所属 execution outcome 的 block span；
- Clarion 顶部 Diagnostics 列表展示全部 error / warning / info，并显示“章节 + 产物 + 行列”；
- 顶部诊断项可点击跳转到所属章节或产物；分页阅读模式下先切到包含该章节的页，再滚动定位。
- Clarion 顶部 Diagnostics 默认收起，只显示 error / warning / info 计数；展开后用 tabs 切换查看 Errors、Warnings、Info，默认 tab 为 Errors。
- table artifact 的 notes / display notes 归入表格内部脚注区域，按 Error / Warning / Note 合并成紧凑行，避免在表格下方堆叠多个独立提示框。

这是一层展示定位信息，不改变统计执行器的数值合同。后续如果 executor 能返回更细的 result atom / term / cell anchor，可在同一机制下替换为更精细 anchor。

## 2.3 Export

Export 是 `ReportRunArtifactV1` 到交付文件的过程。

输入：

```text
ReportRunArtifactV1
+ export profile
+ style/template package
+ target format
```

输出：

```ts
type ReportExportArtifactV1 = {
  contract_version: "report_export.v1";
  export_id: string;
  run_id: string;
  target: "docx" | "pdf" | "html" | "pptx";
  files: ExportedFileRefV1[];
  diagnostics: Diagnostic[];
  provenance: ExportProvenanceV1;
};
```

Word / PDF 导出应该发生在 Fabric 的 export pipeline，不应该放在 Clarion。

原因：

- 导出需要消费完整 artifact tree 和 provenance
- 导出需要处理分页、脚注、标题编号、cross reference、样式模板
- 导出可能需要重新执行静态 figure renderer
- 导出会生成外部文件，是 report production action，不是 review display action
- 导出结果需要记录在 audit package 中，属于 Fabric/revision 管理范围

Clarion 可以提供“请求导出”按钮，但实际动作应是：

```text
Clarion request export
  -> Fabric export command
  -> Export renderer consumes ReportRunArtifactV1
  -> ReportExportArtifactV1
  -> Clarion displays exported file status/link
```

## 3. ReportRunArtifactV1 组织形式

## 3.1 SourceSnapshotV1

```ts
type SourceSnapshotV1 = {
  source: string;
  source_hash: string;
  revision_id?: string;
  created_at?: string;
};
```

`source_hash` 用于确认 run artifact 和 source 是否匹配。Clarion 批注和 change request 都应引用这个 snapshot。

Fabric 的 source 草稿可以先于下一次 compile/run 变化。此时 Clarion 不应该清空当前 `ReportRunArtifactV1`，而应该继续展示上一次 run artifact，并用当前 source 与 `source_snapshot.source_hash` / `source_snapshot.source` 判断其为 stale snapshot。只有新的 compile/run 成功并生成新的 `ReportRunArtifactV1` 后，Clarion 输入才被替换。

## 3.2 ReportExecutionArtifactV1

```ts
type ReportExecutionArtifactV1 = {
  status: "not_started" | "running" | "completed" | "completed_with_warnings" | "failed";
  outcomes: PluginExecutionOutcomeV1[];
  result_bundles: ResultAtomBundleRefV1[];
};
```

原则：

- execution outcome 记录 executor 运行状态
- ResultAtomBundle 是计算输出事实来源
- artifact binder 只消费 ResultAtomBundle，不重新读 dataset 计算

## 3.3 ReportArtifactTreeV1

```ts
type ReportArtifactTreeV1 = {
  sections: ReportSectionArtifactV1[];
};

type ReportSectionArtifactV1 = {
  section_id: string;
  heading: string;
  level: number;
  source_span?: SourceSpan | null;
  artifacts: ReportArtifactV1[];
  children: ReportSectionArtifactV1[];
};

type ReportArtifactV1 =
  | MarkdownTextArtifactV1
  | TableReportArtifactV1
  | FigureReportArtifactV1
  | UnsupportedReportArtifactV1;
```

表 artifact：

```ts
type TableReportArtifactV1 = {
  artifact_id: string;
  block_id: string;
  kind: "table";
  source_span: SourceSpan;
  canonical_ref: string;
  execution_node_refs: string[];
  table: BoundTableV1 | null;
  diagnostics: Diagnostic[];
};
```

图 artifact：

```ts
type FigureReportArtifactV1 = {
  artifact_id: string;
  block_id: string;
  kind: "figure";
  source_span: SourceSpan;
  canonical_ref: string;
  execution_node_refs: string[];
  figure: FigureArtifactV1 | null;
  diagnostics: Diagnostic[];
};
```

这里 `BoundTableV1` 和 `FigureArtifactV1` 是 renderer-neutral artifact，不是 HTML、外部图库 option 或 DOCX XML。

### 3.3.1 FigureArtifactV1 绑定边界

FigureOut 的 run 阶段绑定路径固定为：

```text
CanonicalFigure
  + ResultAtomBundle[]
  + dataset profile/order
  -> figureout-core.bind_figure()
  -> figureout-wasm.bind_figure_json()
  -> FigureArtifactV1
```

`bind_figure_json` 的输入不包含原始 dataset rows。统计计算必须已经由 `stats-*` executor 完成，并以 `ResultAtomBundle` 形式进入 binder。

mean profile v1 的最小规则：

- `summary.mean_ci` atoms 提供 `metric_key = mean / ci95`。
- `mean` 的 `value` 绑定到 `FigureArtifactV1.series[].points[].y = { kind: "number", value }`。
- 横轴 level 绑定到 `FigureArtifactV1.series[].points[].x = { kind: "category", value }`。
- `ci95.components.lower / upper` 绑定到 `FigureArtifactV1.series[].points[].interval = { axis: "y", low, high }`。
- forest / inference 图同样使用 typed coordinate，但方向相反：`x = number(estimate)`、`y = category(row)`、`interval.axis = "x"`。Clarion 不能按旧的 `ci_low / ci_high` 字段猜测区间方向。
- 横轴顺序优先由 run pipeline 传入的 `x_order` 或 dataset profile levels 固化；例如 ADEFF 的 `AVISIT` 应由 `AVISITN` 在 profile 阶段确定顺序。
- SVG/static renderer 只能消费 `FigureArtifactV1`，不能回读 dataset 重新计算 series。

Clarion 当前只展示 FigureOut 自研 SVG/static renderer 的输出，不再保留 ECharts preview 分支。renderer 仍只是展示层，不改变 artifact，也不触发重新计算。

SVG/static 由 FigureOut renderer 从 `FigureArtifactV1` 生成，是后续 export renderer 的候选基础。

## 3.4 ArtifactAnchorIndexV1

```ts
type ArtifactAnchorIndexV1 = {
  anchors: ArtifactAnchorV1[];
};

type ArtifactAnchorV1 = {
  anchor_id: string;
  kind: "section" | "block" | "paragraph" | "cell" | "mark" | "caption" | "footnote";
  artifact_id: string;
  block_id?: string;
  source_span?: SourceSpan | null;
  artifact_path: string[];
  provenance_refs: string[];
  result_atom_refs?: string[];
  label: string;
};
```

Clarion 批注只能挂到 anchor，不直接挂到临时 DOM 节点。

`artifact_path` 是 artifact 内部稳定路径，不是 CSS selector。例如：

```text
table.body_rows[0].values[6]
figure.series[Drug A].points[Week 12]
markdown.blocks[3]
```

这样 Clarion 可以在不理解 TableOut DSL 或 FigureOut DSL 的情况下定位 cell、mark 和段落。

## 3.5 ReportProvenanceV1

`ReportRunArtifactV1.provenance` 必须允许 Clarion 从一个 cell/mark 追到：

- Markdown source range
- canonical semantic unit
- projection cell slot / figure mark slot
- execution node
- ResultAtom
- dataset snapshot / variable / group level
- executor package / method / version

建议合同：

```ts
type ReportProvenanceV1 = {
  entries: ProvenanceEntryV1[];
};

type ProvenanceEntryV1 = {
  provenance_id: string;
  kind:
    | "source"
    | "canonical"
    | "projection"
    | "execution_node"
    | "result_atom"
    | "dataset"
    | "renderer"
    | "export";
  label: string;
  refs: ProvenanceRefV1[];
  payload?: unknown;
};

type ProvenanceRefV1 = {
  kind:
    | "source_span"
    | "block_id"
    | "semantic_unit_id"
    | "cell_slot_id"
    | "mark_slot_id"
    | "execution_node_id"
    | "result_atom_id"
    | "dataset_name"
    | "variable"
    | "level"
    | "file_hash";
  value: string;
};
```

对表格 cell，最小链路应是：

```text
cell anchor
  -> BoundTableV1.body_rows[].values[]
  -> slot_id
  -> ResultAtom.atom_id
  -> ExecutionNode.node_id
  -> CanonicalTable.semantic.semantic_unit_id
  -> source span
  -> dataset snapshot refs
```

对图形 mark，最小链路应是：

```text
mark anchor
  -> FigureArtifactV1.series[].points[]
  -> ResultAtom.atom_id 或 summary point provenance
  -> ExecutionNode.node_id
  -> CanonicalFigure.render_spec
  -> source span
  -> dataset snapshot refs
```

Clarion 的 provenance drawer 只读这些 entries。它不重新计算，也不直接打开 executor。

## 3.6 ReportReviewStateV1

```ts
type ReportReviewStateV1 = {
  threads: ReviewThreadV1[];
  change_requests: ChangeRequestV1[];
  decisions: ReviewDecisionV1[];
};
```

Review state 可以和 run artifact 分库存储，但必须引用：

- `run_id`
- `source_hash`
- `anchor_id`

这样 Fabric 接收 change request 时可以确认用户评论的是哪一次运行结果。

更完整的 review thread 合同：

```ts
type ReviewThreadV1 = {
  thread_id: string;
  run_id: string;
  source_hash: string;
  anchor_id: string;
  anchor_snapshot: AnchorSnapshotV1;
  status: "open" | "answered" | "change_requested" | "resolved" | "reopened" | "deleted";
  severity?: "note" | "minor" | "major" | "critical";
  messages: ReviewMessageV1[];
  change_request_ids: string[];
  created_by: ActorRefV1;
  created_at: string;
  updated_at: string;
};

type AnchorSnapshotV1 = {
  kind: ArtifactAnchorV1["kind"];
  artifact_id: string;
  block_id?: string;
  artifact_path: string[];
  label: string;
  rendered_text?: string;
  provenance_refs: string[];
  result_atom_refs?: string[];
};

type ReviewMessageV1 = {
  message_id: string;
  thread_id: string;
  author: ActorRefV1;
  body: string;
  created_at: string;
  updated_at?: string;
  deleted_at?: string;
  edit_history?: ReviewMessageEditV1[];
};
```

`anchor_snapshot` 很重要。即使后续 source 或 artifact 改了，系统仍能显示“这条批注当时指向的内容是什么”。

## 3.7 批注权限与操作

Clarion 和 Fabric 都可以查看批注，但动作语义不同。

Clarion 侧典型动作：

- 新建批注 thread
- 回复 thread
- 编辑自己的 message
- 删除自己的 message 或 thread
- 标记需要修改
- 创建 change request
- 重新打开已解决 thread

Fabric 侧典型动作：

- 查看所有批注和 change request
- 回复 thread
- 编辑自己的 message
- 删除自己有权限删除的 message / thread
- 将 thread 标记为 answered
- 接受 / 修改 / 拒绝 change request
- 把 change request 应用成 source patch
- 运行新 run 后把 thread 标记为 resolved 或 needs rebase

推荐权限规则：

```text
作者可以编辑/软删除自己的 message。
thread owner 或 reviewer lead 可以关闭/重开 thread。
Fabric editor 可以处理 change request，但不能静默改写 Clarion 的原始批注文本。
删除默认是 soft delete，保留 audit trail。
```

删除批注不应物理移除 audit 记录。建议：

```ts
type ReviewMessageV1 = {
  deleted_at?: string;
  deleted_by?: ActorRefV1;
  delete_reason?: string;
};
```

## 3.8 跨 run / revision 的批注 rebase

批注挂在 `run_id + source_hash + anchor_id` 上。source 修改后会产生新的 run，旧 anchor 可能：

- 完全匹配
- artifact path 变化但 source span 可匹配
- source span 变化但 block id / semantic unit 可匹配
- 无法匹配

建议 rebase 状态：

```ts
type ReviewThreadRebaseStateV1 =
  | { status: "current"; run_id: string; anchor_id: string }
  | { status: "rebased"; from_run_id: string; to_run_id: string; from_anchor_id: string; to_anchor_id: string; confidence: number }
  | { status: "stale"; from_run_id: string; reason: string }
  | { status: "orphaned"; from_run_id: string; reason: string };
```

Fabric 生成新 run 后负责尝试 rebase。Clarion 展示 rebase 结果：

- `current`：正常显示
- `rebased`：显示“已定位到新版本”，允许用户确认
- `stale`：显示旧批注，但提示内容可能已变化
- `orphaned`：显示旧批注，提示无法自动定位

rebase 不能只靠 DOM。优先级应是：

1. `anchor_id` 精确匹配
2. `block_id + artifact_path`
3. `semantic_unit_id / cell_slot_id / result_atom_id`
4. `source_span + text fingerprint`
5. fuzzy fallback

## 3.9 Provenance 与 review 的关系

批注不是 provenance，但批注必须引用 provenance。

例如用户在 Clarion 对一个 p-value cell 批注：

```text
"Please confirm multiplicity adjustment."
```

thread 应挂到 cell anchor，同时保存：

- anchor snapshot
- result atom refs
- execution node refs
- source hash
- provenance refs

Fabric 打开该批注时，应能看到：

- 这条批注指向哪个 cell
- cell 当前显示文本
- cell 当时显示文本
- 这个 cell 来自哪个 ResultAtom
- ResultAtom 来自哪个 executor
- executor 使用了哪个 dataset snapshot
- 对应 DSL/source 位置在哪里

这样 Fabric 才能判断是：

- 修改 DSL
- 修改 method
- 修改 report item
- 修改 dataset role binding
- 只回复解释
- 创建正式 change request

## 4. Fabric 交互修改流程

Clarion 不直接改 source。

推荐流程：

```text
Clarion annotation/change request
  -> review_state.change_requests[]
  -> Fabric opens proposed patch
  -> user accepts/revises/rejects
  -> source revision changes
  -> new compile
  -> new run
  -> Clarion shows resolved/rebased review state
```

Change request 应表达意图，而不是直接携带任意代码执行：

```ts
type ChangeRequestV1 = {
  change_request_id: string;
  thread_id?: string;
  anchor_id: string;
  run_id: string;
  source_hash: string;
  intent: "edit_text" | "edit_table_block" | "edit_figure_block" | "rerun" | "data_issue" | "style_issue";
  message: string;
  proposed_patch?: SourcePatchV1;
  status: "open" | "accepted" | "revised" | "rejected" | "applied" | "resolved";
  resolution_message?: string;
};
```

更完整的交互过程：

```text
1. Fabric 生成 ReportRunArtifactV1
2. Clarion 展示 artifact tree
3. reviewer 点击 cell/mark/paragraph
4. Clarion 读取 anchor + provenance refs
5. Clarion 展示 provenance drawer
6. reviewer 创建 thread 或 change request
7. review state 保存 run_id/source_hash/anchor_snapshot/provenance refs
8. Fabric workspace 显示 pending review items
9. Fabric editor 打开对应 source/block/artifact/provenance
10. Fabric 选择 reply / accept / revise / reject / delete
11. 如果修改 source，生成新 source revision
12. Fabric 重新 compile/run
13. rebase review threads 到新 ReportRunArtifactV1
14. Clarion 展示 resolved/rebased/stale/orphaned 状态
```

这意味着 Fabric 可以查看批注、回复批注、删除或修改有权限处理的批注；但这些动作应进入 `ReportReviewStateV1`，不应直接改写 `ReportRunArtifactV1` 的 historical snapshot。

## 5. Export 设计落点

导出应从 `ReportRunArtifactV1` 开始，而不是从 Markdown source 或 Clarion DOM 开始。

```text
ReportRunArtifactV1
  -> export planner
  -> format-specific renderer
  -> ReportExportArtifactV1
```

DOCX renderer 需要消费：

- section tree
- text artifacts
- BoundTableV1
- FigureArtifactV1 或静态 figure render output
- captions
- footnotes
- cross references
- style profile
- provenance ids

PDF renderer 可以有两种路径：

1. `ReportRunArtifactV1 -> paged HTML -> PDF`
2. `ReportRunArtifactV1 -> DOCX -> PDF`

早期建议优先：

```text
ReportRunArtifactV1 -> print-ready HTML -> PDF
```

原因是 HTML/PDF 更容易复用 Clarion 的视觉验证，但不能把 Clarion DOM 当导出输入。导出 HTML 必须由 export renderer 从 artifact tree 生成。

DOCX 建议作为独立 renderer：

```text
ReportRunArtifactV1 -> docx renderer -> .docx
```

不要从浏览器 table DOM 或外部图库 option 反推 DOCX。

## 6. 当前实现差距

当前实现已经完成第一轮职责收口：

- App/Fabric 层已有 `buildReportRunArtifact`
- `ReportRunArtifactV1` 已成为 Clarion 的输入对象
- 当前 `buildReportRunArtifact` 会组织 compile response、execution outcomes、artifact tree、diagnostics 和 source snapshot
- table 的 `bind_table_json` 调用已在 report run pipeline 中发生，不再由 Clarion render 阶段触发
- figure artifact binding 已由 report run pipeline 调用；Clarion 只展示生成后的 `FigureArtifactV1`
- `reportArtifactList`、Markdown preview tokenizer、plugin result binding、artifact anchors 已从 `clarion-workspace` 移到 `report-run` 模块
- `ReportRunArtifactV1` 外壳已提升到 shared TS contract
- `ReportRunArtifactV1.dataset_snapshot` 已纳入 dataset metadata/profile snapshot，Clarion 后续 provenance/annotation 不需要读取运行时 registry
- `ReportRunArtifactV1` 已预留 `anchors?: ...`、`provenance?: ...`、`review_state?: ...`
- figure point 已保留 `atom_id` / `result_ref`，table cell 已保留 `slot_id` / `row_id` / `metric_key` / `atom_id`
- Clarion figure 面板已收敛为 SVG/static 单一路径，直接消费 `FigureArtifactV1`

仍有差距：

- `CompileReportResponse` 尚未包进 `ReportCompileArtifactV1`
- `ReportRunArtifactV1` 还没有 Rust contract
- `ReportRunArtifactV1` 还没有完整 anchors/provenance/review_state 结构和填充逻辑
- figure artifact binding 已由 report-run pipeline 编排并调用 FigureOut wasm；后续要继续补 export renderer，而不是回到 Clarion 计算
- `App.compileReport()` 按钮文案仍叫 Compile，但实际执行 compile + execution + report run artifact build，后续 UI 应改为 Run 或 Compile & Run

## 7. 下一步实现顺序

建议按下面顺序推进：

1. Fabric UI 区分 Compile 和 Run，或把按钮命名改为 Run Report
2. 实现 provenance drawer 所需的 `ReportProvenanceV1`
3. 实现 review thread / change request store
4. 再设计 `ReportExportArtifactV1` 和第一版 print-ready HTML/PDF renderer

这条路径能保证：

- Fabric 可以逐步变成完整生产管线
- Clarion 可以稳定做 review / annotation / comparison
- Word / PDF 导出不会绑定临时 DOM
- 后续 audit package 可以回放同一份 run artifact
