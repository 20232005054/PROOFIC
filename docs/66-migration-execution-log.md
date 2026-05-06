# 架构重启迁移执行记录

## 目标

本文记录从旧 TableOut 单工作台，迁移到 Proofic Markdown-first Report Composition System 的实际执行状态。

对应规划：

- `64-frontend-technology-plan.md`
- `65-architecture-reset-migration-plan.md`
- `70-plugin-lifecycle.md`

## 2026-04-27 第一轮迁移

已完成：

- 新建 `apps/report-web`
- 新建 `crates/report-shared`
- 新建 `crates/tableout-core`
- 新建 `crates/figureout-core`
- 新建 `crates/report-core`
- 新建 `crates/report-wasm`
- 新建 `crates/tableout-wasm`
- 新建 `crates/figureout-wasm`
- 新建 `crates/stats/hypothesis-tests`
- 新建 `crates/stats/hypothesis-tests-wasm`
- 新建 `crates/stats` 统计分层说明和未来包占位目录
- 新建 `crates/plugin-lab/legacy-stats-reference`
- 将 Quiculator 统计源码复制到 `legacy-stats-reference/src`

旧路径处理：

- `crates/core` 保留为 legacy reference
- `crates/wasm` 保留为 legacy reference
- 为避免新旧 crate package name 冲突，旧 package 名改为：
  - `tableout-core-legacy`
  - `tableout-wasm-legacy`
- 旧 `crates/core` / `crates/wasm` 已从当前 Cargo workspace members 移出，避免旧测试继续阻塞新架构验证
- 已移除 workspace 和 crate 中的 license 继承声明；当前私有快速演进阶段不维护开源 license 元数据

新主线原则：

- `report-shared` 放共享合同
- `tableout-core` 放 TableOut 纯 Rust core
- `figureout-core` 放 FigureOut 纯 Rust core
- `report-core` 放 Markdown report composition 和 block routing
- `*-wasm` 只放 browser facade
- `plugin-lab/legacy-stats-reference` 不加入 workspace，不直接编译进 wasm

## 当前骨架能力

Rust 侧已经具备最小 stub：

- Markdown fenced block extraction
- `report-core` fenced block extraction smoke test
- `report-core` fixture suite
  - mixed report with `{tableout}` and `{figureout}`
  - diagnostics report for missing id, duplicate id, missing dataset, unclosed statement
  - block index parser fixture for unknown fenced code, indented fence, missing id, duplicate id, source span
  - unclosed fenced block fixture
  - fenced block parser 已加入错误恢复策略：
    - active block 内遇到新的 executable fenced header，报告前一个 block 未闭合并恢复新 block
    - active block 内遇到裸 `{tableout ...}` / `{figureout ...}`，报告缺少 opening fence 并恢复新 block
    - active block 内遇到跨 engine DSL 起始语句，例如 TableOut 内出现 `figure ...`，报告前一个 block 未闭合、推断新 block 并生成临时 id
- `report-core` block index diagnostics
  - missing block id
  - duplicate block id
  - unclosed fenced block
- `{tableout}` 路由到 `tableout-core`
- `{figureout}` 路由到 `figureout-core`
- `tableout-core` TableOut DSL v1 最小 parser
  - `pattern`
  - `use`
  - `population`
  - `title`
  - `summary / contrast / listing / model`
  - `method`
  - `report`
  - `end` 结束主语句
- `tableout-core` 已能把 `by / report / method` 投影到 `CanonicalTable` skeleton
- `tableout-core` 已增加 method key 归一化
  - 内部 DSL 只接受 canonical method key，例如 `ttest.paired`
  - 不再兼容 `paired t-test` / `paired_t_test` 这类自由别名，避免 parser 和 execution plan 歧义
  - 未注册 method 生成 `tableout.method.unknown` warning，但不阻断 canonical 输出
- `tableout-core` DSL parser 已从最小抽取推进到带恢复的逐行 parser
  - 识别 stray `end`、空 `method / report / by`、重复 header、未知顶层行、未知主语句内部行
  - active 主语句内遇到新的 `summary / contrast / listing / model` 时，报告前一条未闭合并恢复解析新语句
  - parser diagnostics 保存在 `TableDslDocument.diagnostics`，compiler 会与语义校验 diagnostics 合并
  - diagnostics 已带 `SourceSpan`，缺失类语义错误会落到 block/statement anchor
- `tableout-core` 已增加第一批 pattern-specific validation
  - `crates/tableout-core/src/registry.rs` 已承载可序列化 `TableSemanticPatternSpec` registry 资产
  - registry 覆盖 `baseline_characteristics`、`visitwise_efficacy_summary`、`change_from_baseline_contrast`、`mixed_effect_visit_table`、`adverse_event_listing`
  - 字段对齐规划中的 semantic pattern 资产：`key / label / grammar_kind / clinical_domain / required_slots / default_projection_pattern / default_report_items / validation_rules / dsl_examples / maturity`
  - compiler 不再维护私有 pattern 字典，只通过 registry lookup 执行 validation
  - 校验 pattern 与主语句 kind 是否匹配
  - 校验 target / by group / pattern 必需 DSL 语句，例如 `stats`、`visit`、`subject`、`repeated`
  - 对 pattern 推荐输出项生成 warning，例如 contrast 的 `estimate / ci95 / p_value`
  - 未注册 pattern 生成 `tableout.pattern.unknown` warning，并继续按 generic table 输出 canonical
- `CanonicalTable` / `CanonicalFigure` 已新增 `execution_plan`
  - `required_plugins` 暂时保留为兼容字段
  - `execution_plan.nodes[]` 包含 `method_key / scope / loading / input_roles / output_fields`
  - 已有真实 executor 的 `ttest.*` 指向 `stats-hypothesis-tests` wasm package
  - 尚未实现 executor 的 figure stat 先使用 `manifest_only`，避免前端误加载不存在的 wasm 方法
- `figureout-core` FigureOut DSL v1 最小 parser
  - `pattern`
  - `use`
  - `population`
  - `title`
  - `figure Y by X`
  - `series`
  - `color / linetype / shape / facet`
  - `layer`
  - `layer ribbon ci95`
  - `end` 结束主语句
- `figureout-core` 已能把 mapping / layer 投影到 `RenderSpec` skeleton
- `figureout-core` DSL parser 已从最小抽取推进到带恢复的逐行 parser
  - 识别 stray `end`、重复 header、未知行、非法 `figure Y by X`、空 mapping、缺失 `layer geom / stat`
  - 已识别顶层 `stat`，避免文档中的 `stat mean_ci / km_survival` 被当作 unknown line
  - layer 内无法识别的 token 会生成 warning 并继续保留后续可解析 mapping
  - active figure 内遇到新的 `figure` 时，报告前一条未闭合并恢复解析新 figure
  - parser diagnostics 保存在 `FigureDslDocument.diagnostics`，compiler 会与语义校验 diagnostics 合并
  - diagnostics 已带 `SourceSpan`，缺失 mapping/layer 会落到 figure anchor
- `figureout-core` 已增加第一批 pattern-specific validation
  - `crates/figureout-core/src/registry.rs` 已承载可序列化 `FigurePatternSpec` registry 资产
  - registry 覆盖 `longitudinal_profile / mean_profile_plot`、`change_from_baseline_profile`、`km_curve`、`correlation_scatter`
  - 字段覆盖图型 authoring 所需的 `default_stat / default_layers / allowed_layers / default_layout / validation_rules / dsl_examples / maturity`
  - compiler 不再维护私有 pattern 字典，只通过 registry lookup 执行 validation
  - 校验 pattern 推荐 stat、series 需求、支持的 layer geom、默认 layer 缺口
  - 已知 pattern 没有显式 layer 时不再直接作为 generic hard error，而是提示后续应由 pattern 默认 layer 补齐
  - 未注册 pattern 生成 `figureout.pattern.unknown` warning，并继续按 generic figure 输出 canonical
- `report-core` 已聚合 TableOut / FigureOut 子 block diagnostics
- `report-wasm` 暴露 `compile_report_json`
- `tableout-wasm` 暴露 `compile_table_json`、`plugin_manifest_json` 和 `pattern_registry_json`
- `figureout-wasm` 暴露 `compile_figure_json` 和 `pattern_registry_json`
- `stats-hypothesis-tests` 作为第一个共享统计 executor 包
  - crate 不带 `tableout` 前缀，后续可同时服务 TableOut / FigureOut / Report
  - 当前已实现 `ttest.one_sample / ttest.independent / ttest.welch / ttest.paired`
  - `statrs` 计算 p-value
  - 可选 CI 输出，并用单元测试固定 p-value / CI 数值
  - 输出 `ResultAtomBundle`
  - 不进入 `tableout-core`
- `stats-hypothesis-tests-wasm` 暴露统计方法包 wasm facade
  - `manifest_json`
  - `execute_method_json(method_key, request_json)`
- 前端 `plugin-loader` 已从硬编码 smoke flow 改为读取 `execution_plan.nodes`
  - `manifest_only` 节点跳过执行
  - 尚未 wired 的 wasm package 跳过执行并展示 skipped outcome
  - `stats-hypothesis-tests + execute_method_json` 节点按 method key 执行
  - t-test 方法已不再使用硬编码 demo request builder
  - 前端新增最小 `DatasetView`，execution node 输入从 block canonical/document 与当前 dataset view 绑定生成
  - 当前内置 `ADEFF` demo dataset 只是数据源占位；绑定链路已经按真实数据路径设计，后续替换为上传/导入的数据注册表即可
  - Clarion 已新增最小 `Dataset Registry` 面板
    - 未 compile 时显示当前可用 demo dataset profile
    - compile 后显示报告 block 引用的数据集、使用该数据集的 block id、行数和字段
    - 当前仍不在 Fabric 全文编辑器中展示数据明细，避免把 source authoring 和 data management 过早耦合
  - 前端已抽出最小 `DatasetRegistry` 合同
    - App 持有 registry provider
    - Clarion 面板只消费 registry profile/resolve
    - plugin executor 只通过 registry 解析 execution node 输入，不直接依赖 demo data 常量
    - 后续真实数据导入可以替换 registry provider，不需要改执行计划合同
  - Clarion 已新增 plugin result binding
    - 按 `block_id + execution_plan.nodes[].node_id` 把 `PluginExecutionOutcome` 绑定回 artifact
    - 每个 artifact card 内展示自己的 execution node 状态和 `ResultAtomBundle` atoms
    - 不再把插件执行结果只作为全局列表展示
    - 这层是后续 Table/Figure renderer v0 消费执行结果的入口
  - Clarion 已新增 Table artifact renderer v0
    - `TableArtifactV0` 最初从浅层 `CanonicalTable.projection.value_slots` 生成；2026-04-27 后已改为只消费正式 `CanonicalTable.projection.metric_bundles`
    - 初始 proof slice 依赖 `estimate -> mean_diff`、`ci95 -> ci_low/ci_high`、`p_value -> p_value` 硬编码；2026-04-27 后已改为按 `semantic_unit_id + metric_key` 绑定
    - artifact card 内显示真实表格 preview，CanonicalTable JSON 改为折叠查看
    - v0 不引入 legacy `TableLayoutGraph`，避免过早绑定旧 shell/render 合同
    - 后续 v1 再引入 projection pattern、cell slot、provenance 和多格式 renderer
  - Clarion 已将 Figure preview 从手写 SVG v0 推进到 `FigureArtifactV1 + ECharts adapter`
    - `FigureArtifactV1` 从 `CanonicalFigure.render_spec` 和 `DatasetRegistry` 生成，不依赖 ECharts option
    - 当前仍是 proof slice：按 `x / y / series` 从 dataset 聚合均值点
    - `figureEchartsAdapter` 负责把内部 artifact 转成 ECharts option
    - ECharts 通过动态 import 加载，作为 preview adapter，不作为内部 IR
    - ECharts 已改为 `echarts/core` 按需注册 `LineChart / Grid / Tooltip / Legend / SVGRenderer`
    - 动态 chunk 从全量 import 约 1.13MB 降到约 530KB，gzip 从约 375KB 降到约 181KB
    - 后续再引入 stat execution、scale/layout/theme、复合图结构和交付级 static renderer
  - Clarion 已新增 report-level artifact list 薄层
    - 从 Markdown heading 解析章节
    - block artifact 按 source span 归属到最近章节
    - 非 fenced block 的普通 Markdown 内容会生成 text artifact
    - `ReportArtifactList.sections[].artifacts[]` 统一承载 Text/Table/Figure/Unsupported artifact
    - Clarion 右侧按章节折叠展示，默认展开第一节
    - 当前只做预览组织，不做 annotation/review request 数据模型
  - Report preview Markdown 拆分已从 compiled block span slicing 改为源文本 tokenizer
    - heading 只作为章节标题，不再重复生成正文 artifact
    - paragraph 只从 fenced code block 外部生成
    - executable fenced block 用 block id 映射到 Table/Figure artifact，避免 DSL 半截混入正文
    - tokenizer 已抽成 `markdownPreviewTokenizer.ts`
    - 已新增 Vitest fixture 测试，覆盖 heading、paragraph、executable fence 不泄漏、block id span 映射
    - 空的虚拟 preamble section 不再显示；标题前有正文时显示为 `Opening`，不显示 `H0`
  - Clarion 已新增 report artifact snapshot 测试
    - `reportArtifactList.test.ts` 验证章节归属、Text/Table/Figure 顺序、artifact id、preview 可生成状态
    - snapshot 不依赖 DOM 或具体 renderer 细节
  - Clarion artifact card 已新增状态 badge
    - `compiled`
    - `executed`
    - `waiting`
    - `diagnostics`
    - 状态只挂在 artifact 层，不绑定未来 cell/mark anchors
  - Clarion 已新增 section navigation
    - 基于 `ReportArtifactList.sections[]`
    - 右侧顶部显示章节 outline 和 item 数
    - outline 已从扁平列表升级为标题层级树，保留 `# / ## / ###` 的父子关系
    - 空的虚拟 `Opening` 不显示；真实父标题即使没有直接 artifact 也会保留，用来承载子章节
    - 右侧 section card 同步按层级缩进展示
    - 点击父级标题定位并展开整个大章节，点击子级标题定位并展开小章节
    - outline 点击只展开目标 section 及其父级，不主动收起其他已展开 section，避免打断审阅上下文
    - 已用 `reportArtifactList.test.ts` snapshot 固定 Markdown text/table/figure 顺序、章节归属、父子标题关系和 artifact id
  - Clarion debug 信息已分层
    - `Canonical JSON`
    - `Artifact JSON`
    - `Execution Result`
    - 避免 canonical、artifact、plugin result 混在同一个 card 中
  - Clarion diagnostics 已从顶部全量列表改为分层展示
    - 顶部保留全局 summary，显示 error / warning / info 数量
    - 顶部只展示没有 `SourceSpan` 的 report-level diagnostics 明细
    - 有 `SourceSpan` 的 diagnostics 按 Markdown section range 归入对应 section card
    - block/plugin diagnostics 继续归入对应 artifact card，和 artifact status badge 保持一致
    - section 只展示自身范围内的 diagnostics，不主动重复展示子 section 的 diagnostics
- 前端 authoring panel 已消费 pattern registry wasm JSON
  - Fabric 内新增 registry-driven authoring panel
  - TableOut pattern 下拉来自 `tableout-wasm.pattern_registry_json()`
  - FigureOut pattern 下拉来自 `figureout-wasm.pattern_registry_json()`
  - panel 根据 registry 展示 required slots、TableOut default report items、FigureOut default stat/default layers/allowed layers
  - UI 不再手写 pattern 名称；authoring form 消费同一份 registry 资产
  - panel 已从只读摘要推进到 active block inspector
    - 未 compile 时可按当前 engine/pattern 插入新的 fenced block skeleton
    - 前端已新增 lightweight live block index，实时识别 Markdown source 内的 `{tableout}` / `{figureout}` fenced block
    - active block inspector 不再依赖 compile result；未 compile、compile 失败或 DSL 有语义错误时仍可选择并 patch block
    - 可 patch 当前 block 的 pattern、dataset、TableOut target/by/method/report、FigureOut y/x/series/stat/layers
    - active block inspector 已与 CodeMirror 光标/点击位置联动：光标落在 live fenced block 内时自动切换 active block
    - CodeMirror 会高亮当前 active block，inspector 标记 `cursor` 来源
    - patch 直接更新 Markdown source，保持 source truth；更新后清空旧 compile result，避免旧 diagnostics span 错位
    - FigureOut layer patch 保留 `ribbon ci95` 这类 layer raw 参数，避免只保留 geom 降低语义
    - 当前 live index 是前端轻量实现；后续章节化编辑时可替换为章节内 block index，机制一致

前端侧已经具备最小 skeleton：

- `FabricWorkspace`
- `ClarionWorkspace`
- `wasm-loader`
- `plugin-loader`
- `apps/report-web -> report-wasm -> report-core` compile flow
  - Fabric 内置 Markdown 示例
  - Fabric editor 已从 textarea 升级到 CodeMirror 6
  - Fabric 已消费 DSL diagnostics 的 `SourceSpan`
    - `report.*` diagnostics 直接按 report source span 标注
    - TableOut / FigureOut 子 block diagnostics 通过 block source 映射回 Markdown 全文位置
    - source 编辑后清空旧 compile result，避免旧 span 标注到新文本
  - Clarion 显示 block index、diagnostics、CanonicalTable skeleton、CanonicalFigure skeleton
  - Clarion artifact 已生成 annotation-ready anchors
    - `block` anchor 绑定 block / artifact
    - TableOut projection 的 row / column / value slots 生成 `cell` anchors
    - FigureOut render layers 生成 `mark` anchors
    - 当前 cell/mark anchor 先保留稳定 id/path，后续等 IR 细化后再接入精确 source span
  - Clarion 显示 `execution_plan` 和 plugin execution outcomes
  - `plugin-loader` 按 `execution_plan.nodes[].loading.package` 进行 package 级 lazy load
  - wasm-pack 产物位于 `public/wasm`
  - 前端通过浏览器原生 dynamic import 加载 public wasm JS，避免 Vite 把 public 文件当源码 transform

已新增脚本：

- `npm run build:wasm:report`
  - 当前使用 `wasm-pack --no-opt`，避免 smoke 阶段被 `wasm-opt` 环境权限阻塞
- `npm run build:wasm:tableout`
  - 构建 `tableout-wasm` 后自动补建 `report-wasm`，因为整份 report compile 也静态链接 `tableout-core`。
- `npm run build:wasm:figureout`
  - 构建 `figureout-wasm` 后自动补建 `report-wasm`，因为整份 report compile 也静态链接 `figureout-core`。
- `npm run build:wasm:tableout:only`
  - 只构建单独 facade；一般不用于前端验证。
- `npm run build:wasm:figureout:only`
  - 只构建单独 facade；一般不用于前端验证。
- `npm run build:wasm:tableout:facade` / `npm run build:wasm:figureout:facade`
  - 保留为安全别名，实际会走上面的自动补建 report 流程，避免旧命令造成 report registry / compiler 过期。
- `npm run build:wasm:stats`
- `npm run build:wasm`
- `npm run dev:web`
- `npm run build:web`
- `npm run check:web`
- `npm --prefix apps/report-web run test`

## 下一步

优先任务：

1. 增加真实 dataset registry / schema profile / role binding，让 `use ADEFF` 指向用户导入数据而不是内置 demo data。
   - registry 需要支持 dataset import、字段类型推断、missing profile、分组变量枚举、主键/配对键/visit 键等角色声明。
2. 把 Clarion anchors 接到 annotation / review request 数据模型。
3. 为 CodeMirror diagnostics 增加点击跳转、hover 面板和 block-local language service 扩展点。
4. 为 active block inspector 增加更细的 slot picker，例如 dataset variable picker、report item picker、layer picker。
5. 基于 `ReportArtifactList` 继续推进 diagnostics 按 section/block 归组；精细 anchors/annotation 等 Table/Figure artifact 元素 id 稳定后再做。

删除条件：

- 新 `tableout-core` 覆盖旧 DSL compile 主链后，删除旧 compile response 主链。
- 新 `report-web` 覆盖旧 Svelte workbench 核心路径后，删除或归档 `apps/web`。

## 2026-04-27 TableOut CanonicalTable v1 第一推进

已完成：

- `crates/tableout-core/src/canonical.rs` 新增 `CanonicalTable v1` 骨架字段：
  - `version`
  - `semantic`
  - `projection`
  - `provenance`
- TableOut 新 canonical 已删除旧浅层 `projection` 兼容字段；当前只保留一套正式 `projection`。
- TableOut 新 canonical 已删除 `required_plugins` 冗余字段；插件需求以 `execution_plan.nodes[]` 为准。
- `semantic` 已开始承载：
  - grammar kind
  - semantic pattern ref
  - dataset / population scope
  - semantic units
  - analysis variables
  - grouping dimensions
  - methods
  - report items
- `projection` 已开始承载：
  - registry 驱动的 `projection_pattern`
  - row axis specs
  - metric bundle
  - cell slots
  - result atom selector skeleton
- `compiler.rs` 已从直接拼浅层 projection，推进为：

```text
TableDslDocument
  -> build_semantic
  -> build_projection
  -> execution_plan
  -> CanonicalTable
```

- `projection.projection_pattern` 已消费 semantic pattern registry 的 `default_projection_pattern`，registry 不再只是 UI 展示和校验资产。
- `semantic.semantic_units[]` 已成为 `projection.cell_slots[].expected_result.semantic_unit_id` 的来源，避免 cell slot 自己临时发明语义单元。
- `cell_slots` 已按 semantic unit + metric 生成稳定 slot id，为后续 `ResultAtom -> BoundTable -> RenderArtifact` 链路准备入口。
- 前端 `CanonicalTable` TypeScript contract 已补齐 v1 字段。
- Clarion anchors 已只从 `projection.cell_slots` 生成 cell anchors。

### `metric_key` 与 `semantic_unit_id` 当前约定

这两个字段已经进入系统规划，但仍处在第一版合同冻结阶段。

- `semantic_unit_id`
  - 含义：表内可被执行、绑定、投影和审计引用的语义单元。
  - 当前生成规则：`statement:{index}:target:{variable}`；没有 target 时退化为 `statement:{index}`，空表退化为 `table`。
  - 归属：属于 `semantic.semantic_units[]`，projection 和 result binding 只能引用它，不应自行生成另一套 id。
  - 后续演进：contrast 引入 comparison unit 后，可能扩展为 `statement:{index}:target:{variable}:comparison:{comparison_id}`，但仍应由 semantic layer 统一生成。
- `metric_key`
  - 含义：系统级标准指标键，不是插件私有 atom id，也不是展示 label。
  - 当前来源：DSL `report` item 或 pattern 的 `default_report_items`，例如 `estimate / ci95 / p_value`。
  - 归属：属于 `projection.metric_bundles[].metrics[]`，`cell_slots.expected_result.metric_key` 只能引用 metric bundle 中已声明的 key。
  - 后续演进：应进入 metric registry，区分 composite metric（如 `ci95`）和 atomic output（如 `ci_low / ci_high`），再由 ResultAtom binding 负责展开或组合。

当前限制：

- `projection` 仍是第一版 skeleton，axis member 尚未接入 dataset profile 的真实 levels。
- `ResultAtom` 合同还没有升级到 `result_family / metric_key / comparison_id / semantic_unit_id`，所以 `TableArtifactV0` 仍保留旧 atom id 绑定逻辑。
- `TableArtifactV0` 还没有迁移为 `BoundTable`，仅完成 canonical/projection 的上游推进。
- legacy `TableLayoutGraph` 仍只作为参考，没有直接搬入新主线。
- `semantic_unit_id` 当前还没有纳入 comparison unit / visit unit / subgroup unit，因此还不能表达复杂 contrast 表的全部语义粒度。

下一步优先：

1. 把 `report_items`、`metric_bundles`、`cell_slots` 与 `ResultAtom` 合同对齐，减少前端硬编码 atom id。
2. 不直接照搬 legacy `pairwise_inline_basic`；先设计一个新的 canonical contrast fixture，再从 legacy fixture 中吸收 pairwise row shape、judge packet 和 snapshot 经验。
3. 接入 dataset profile 的 group levels，使 `projection.row_axes[].members` 从真实数据或 metadata 解析，而不是只有 axis placeholder。

## 2026-04-27 ResultAtom 与 cell slot 对齐推进

已完成：

- `report-shared` 的 `ResultAtom` 从旧的 `atom_id + semantic_role + value` 推进为：
  - `atom_id`
  - `semantic_unit_id`
  - `metric_key`
  - `result_family`
  - `value`
  - `components`
  - `unit / dimensions / provenance_refs`
- `stats-hypothesis-tests` 的 t-test executor 已改为输出 canonical metric atoms：
  - `estimate`
  - `ci95`
  - `p_value`
- `ci95` 不再拆成前端硬编码的 `ci_low / ci_high` atom id，而是作为 composite atom，使用 `components[{key: lower|upper}]` 承载上下界。
- 前端构建 execution request 时，会从 `CanonicalTable.projection.cell_slots[].expected_result` 派生 `result_contract`，传给 stats wasm executor：

```json
{
  "semantic_unit_id": "statement:0:target:CHG",
  "metrics": ["estimate", "ci95", "p_value"]
}
```

- stats executor 按 `result_contract` 回填 `semantic_unit_id` 和 `metric_key`，因此 Table artifact binding 可以直接按：

```text
cell_slots[].expected_result.semantic_unit_id
cell_slots[].expected_result.metric_key
```

匹配 `ResultAtom.semantic_unit_id + ResultAtom.metric_key`。

- `TableArtifactV0` 已不再查找 `mean_diff / ci_low / ci_high / p_value` 这些插件内部 atom id；它只消费 projection cell slot 和 canonical result atom key。
- 插件 manifest 的 t-test `output_fields` 已收束为 canonical metric keys：`estimate / ci95 / p_value`。

当前限制：

- `ResultAtom.result_family` 当前由 t-test executor 固定为 `inference`，后续 summary/model/listing executor 需要各自补齐 family。
- `ci95` composite atom 的 component key 目前是 `lower / upper`，后续应进入 metric registry，统一置信区间、可信区间、预测区间等区间型 metric 的 component contract。
- 当前 `result_contract` 只传第一个 semantic unit；多 endpoint、多 comparison、多 visit 的执行拆分需要在 execution plan node 粒度继续细化。

## 2026-04-27 Canonical contrast fixture 第一版

已完成：

- 新增新主线自己的 canonical contrast fixture：
  - `crates/tableout-core/tests/fixtures/canonical_contrast/all_vs_control_treatment_contrast/dsl.tdsl`
  - `crates/tableout-core/tests/fixtures/canonical_contrast/all_vs_control_treatment_contrast/expected.canonical.json`
  - `crates/tableout-core/tests/canonical_contrast_fixture_suite.rs`
- fixture 使用当前 TableOut DSL v1，不照搬 legacy 的 `method auto`、`layout inline_contrast` 和旧 render contract。
- DSL parser 已识别：
  - `compare all_vs_control reference "Placebo"`
  - `reference "Placebo"`
- 已明确禁止 `compare pairwise reference ...`：
  - `pairwise` 表示全部两两比较，不接受 reference。
  - 带 reference 的对照组比较应写 `compare all_vs_control reference ...`。
- `CanonicalTable.semantic` 新增 `comparison_units[]`，当前覆盖：
  - `comparison_unit_id`
  - `family`
  - `group_variable`
  - `reference`
  - `source_statement_index`
- all-vs-control contrast 的 `semantic_units[]` 已生成 comparison-aware id：

```text
statement:0:target:CHG:comparison:all_vs_control
```

- all-vs-control contrast 的 projection row axis 已从普通 group axis 调整为 comparison axis：

```text
role = comparison
source_dimension = TRT01A
member = comparison:all_vs_control
```

- fixture 固定的不是最终 HTML/快照表格，而是 canonical 层最关键的合同：
  - semantic unit
  - comparison unit
  - row axis shape
  - metric keys
  - cell slots
  - execution node package

从 legacy 吸收的经验：

- contrast 表应以“一行一个 comparison”为 row shape，而不是简单把 treatment group 当 row。
- Reference / Comparator / Contrast 复合列头仍是后续 BoundTable / RenderArtifact 的重要目标。
- legacy judge packet 的自然语言期望可继续作为 renderer 语义验收参考，但不作为新 canonical 合同原样照搬。

当前限制：

- 还没有 dataset profile level expansion，因此 `comparison:all_vs_control` 只是 comparison row axis 的占位 member，尚未展开成 `Low Dose vs Placebo` 等具体 comparison rows。
- `reference` 已进入 canonical semantic，但尚未参与 execution node 拆分。
- 当前 execution plan 仍是一条 table-level node；per-comparison execution node 需要等 comparison row expansion 后再做。

## 2026-04-27 Dataset profile 驱动 comparison row expansion

已完成：

- `tableout-core` 新增最小输入 profile 合同：
  - `DatasetProfile`
  - `VariableProfile`
  - `LevelProfile`
  - `VariableProfileRole`
- `TableCompileRequest` 新增可选 `dataset_profiles`：
  - Rust 调用方可直接传入 profile。
  - serde 反序列化使用默认空数组，未接入 profile 的 wasm/report 调用仍能走 generic canonical 输出。
- `all_vs_control` projection builder 已消费 treatment variable levels：

```text
TRT01A levels:
  Placebo
  Low Dose
  High Dose

reference = Placebo
```

会展开为：

```text
comparison:TRT01A:Low_Dose_vs_Placebo
comparison:TRT01A:High_Dose_vs_Placebo
```

- `projection.row_axes[].members[]` 不再只有 `comparison:all_vs_control` 占位；fixture 中已固定为两个具体 comparison members。
- `projection.cell_slots[]` 已按展开后的 comparison rows 生成，并使用 row-major 顺序：
  - Low Dose vs Placebo: `estimate / ci95 / p_value`
  - High Dose vs Placebo: `estimate / ci95 / p_value`
- `all_vs_control_treatment_contrast` fixture 已更新 expected canonical JSON，固定 profile-driven row member 和 cell slot 形状。

当前限制：

- profile 只进入 `tableout-core` 编译请求，还没有接到 report-level dataset registry 或前端真实导入。
- comparison row member 目前只支持 `all_vs_control` 的 reference 排除逻辑；真正的 `pairwise` 全组合展开尚未实现。
- execution plan 还没拆成 per-comparison nodes；当前 cell slots 已有 row_path，但 execution request binding 仍只取第一个 semantic unit。

## 2026-04-28 前端 build chunk 拆分

已完成：

- `apps/report-web/vite.config.ts` 增加 `manualChunks`，按运行时边界拆分第三方依赖：
  - `vendor-react`
  - `vendor-codemirror-view`
  - `vendor-codemirror-language`
  - `vendor-echarts`
- 主入口 chunk 从约 760KB 降到约 49KB。
- ECharts 预览去掉内置 legend/tooltip 组件，避免为了轻量 figure preview 拉入整组 legend/tooltip/axisPointer 模块。
- Clarion figure preview 改用 HTML 图例保留 series 识别能力。
- `npm run build:web` 已无既有 chunk size warning。

取舍：

- 没有用 `chunkSizeWarningLimit` 掩盖问题。
- 当前暂不启用 ECharts tooltip；如果后续需要 hover 细节，优先做 artifact-level 轻量交互，而不是直接拉回 ECharts tooltip 模块。

## 2026-04-28 Report-level dataset profiles 与 ResultAtom dimensions

已完成：

- `report-core::CompileReportRequest` 新增 `dataset_profiles`，并透传给 `tableout-core::TableCompileRequest`。
- `report-wasm` 通过同一个 request JSON 接收前端 dataset profiles。
- `apps/report-web` 的 demo dataset registry 现在输出与 Rust 最小合同对齐的 profile：
  - `dataset_name`
  - `variables[]`
  - `variables[].role`
  - `variables[].levels[]`
- 前端 `compile_report_json` 请求已携带 `dataset_profiles`，因此 report-level compile 可以触发 TableOut projection builder 的 profile-driven comparison row expansion。
- `report-core` 新增 fixture test，固定 report compile request 传入 TRT01A levels 后，TableOut canonical 会生成：

```text
comparison:TRT01A:Low_Dose_vs_Placebo
comparison:TRT01A:High_Dose_vs_Placebo
```

- `ResultAtom.dimensions` 从 tuple JSON 改为显式对象数组：

```json
[
  {
    "key": "comparison_id",
    "value": "comparison:TRT01A:Low_Dose_vs_Placebo"
  }
]
```

- `cell_slots[].expected_result` 新增 `dimensions`，all-vs-control comparison row 会写入 `comparison_id`。
- t-test executor 的 `result_contract` 新增 `dimensions`，输出 atoms 会携带同一组 dimensions，并把 dimensions 纳入 `atom_id`。
- 前端 Table artifact binding 已从：

```text
semantic_unit_id + metric_key
```

升级为：

```text
semantic_unit_id + dimensions + metric_key
```

这避免多 comparison row 共用同一 metric key 时误绑定到同一个 atom。

当前限制：

- 这一节完成时，execution plan 仍是一条 table-level node；该限制已在下一节通过 per-comparison execution plan 拆分处理。
- Dataset profile role inference 仍是前端 demo registry 的最小启发式规则；真实 import/profile/role binding 还没有独立 UI。

## 2026-04-28 Per-comparison execution plan 拆分

已完成：

- `report_shared::ExecutionNode` 新增可选 `result_contract`：

```json
{
  "semantic_unit_id": "statement:0:target:CHG:comparison:all_vs_control",
  "metrics": ["estimate", "ci95", "p_value"],
  "dimensions": [
    {
      "key": "comparison_id",
      "value": "comparison:TRT01A:Low_Dose_vs_Placebo"
    }
  ]
}
```

- TableOut compiler 不再只按 method 生成一条 table-level execution node；现在会按 `cell_slots[].expected_result.dimensions` 分组生成 per-comparison nodes。
- `all_vs_control_treatment_contrast` canonical fixture 已固定 execution nodes：
  - `table:ttest.independent:comparison:TRT01A:Low_Dose_vs_Placebo`
  - `table:ttest.independent:comparison:TRT01A:High_Dose_vs_Placebo`
- stats t-test executor 改为复用 shared `ExecutionResultContract`，request/result 合同不再在 stats crate 内部重复定义。
- 前端 request builder 优先消费 `ExecutionNode.result_contract`，按 node 自带的 `comparison_id` 选择 comparator/reference group。
- Clarion table artifact binding 会合并同一 table 的多个 executed bundles，再按 `semantic_unit_id + dimensions + metric_key` 绑定 cell slots。
- 前端新增测试，固定两个 per-comparison execution bundles 能合并为同一 table artifact 的两行结果。

当前限制：

- execution node 拆分目前依赖 projection cell slot dimensions；更复杂的 page/column dimensions 后续也应走同一机制，但还没单独覆盖 fixture。
- `all_vs_control` request builder 当前只处理 comparator/reference 两组 t-test；ANCOVA、MMRM 等模型类 executor 还需要自己的 role binding 和 request contract。
- execution plan 还没有显式 `batch_id` 或 `parent_node_id`，目前通过 shared method key 和 dimensions 识别同一组 per-row execution。

## 2026-04-28 Clarion TableArtifactV1 矩阵展示

已完成：

- 参考 legacy contrast render snapshot 的稳定输出形状：
  - `column_header_layers`
  - `body_rows[].row_headers`
  - `body_rows[].values`
- 前端删除旧的扁平 `TableArtifactV0`，新增 `TableArtifactV1`。
- `TableArtifactV1` 不再把 cell slots 展平成 `Statistic / Value` 两列，而是按 canonical projection 生成矩阵：
  - row path -> table row
  - metric bundle -> table columns
  - result atom dimensions -> cell binding key
- Clarion renderer 支持多层 column headers，并会把连续相同 header 合并成 `colSpan`。
- sample report 显式加入：

```text
compare all_vs_control reference "Placebo"
```

因此 demo registry 下的 ADEFF 会在 Clarion 展示 `Drug A vs Placebo` 的 contrast row，而不是普通 treatment 占位 row。

与 legacy 的关系：

- 迁移的是 snapshot-level 的表格矩阵概念，不迁移旧 `TableLayoutGraph`、旧 DSL、旧 binding id。
- 目前只显示 inference metrics：`Estimate / 95% CI / P Value`。
- legacy 中 `Reference / Comparator / Contrast` 三段列头仍是后续目标；需要先补 reference/comparator descriptives atoms 或 table-level descriptive executor，否则不能凭空显示 N 和 group value CI。

当前限制：

- `TableArtifactV1` 当时还在前端构建；Rust/wasm 输出已在后续 `BoundTableV1` 切片补上。
- 当前矩阵只有 row header + metric columns；Reference / Comparator 描述列、脚注、格式策略、导出适配还没进入新主线。
- `ci95` 仍按 atom components 简单格式化为 `lower, upper`，还没有 metric formatter registry。

## 2026-04-28 BoundTableV1 合同与 metric formatter

已完成：

- `apps/report-web/src/shared/contracts/report.ts` 新增 `BoundTableV1` 稳定 JSON 合同：
  - `contract_version = "bound_table.v1"`
  - `column_header_layers`
  - `body_rows[].row_headers`
  - `body_rows[].values[]`
- Clarion table builder 现在输出 `BoundTableV1`，不再使用临时 `value` 字段；cell 合同收敛为：

```ts
{
  slot_id: string;
  metric_key: string;
  text: string;
  status: "bound" | "missing";
  atom_id?: string | null;
}
```

- 新增 `metricFormatter.ts`，把展示格式从 table builder 中拆出：
  - `estimate`: 3 位小数
  - `ci95`: `[lower, upper]`
  - `p_value`: 4 位小数，极小值显示 `<0.0001`
- 新增 formatter 单测，固定 canonical contrast metrics 的显示规则。
- 前端 table artifact 测试已固定 `BoundTableV1` 的 `contract_version`、header layers、row headers 和 cell text/status。

与 legacy 的关系：

- legacy snapshot 中的 `column_header_layers/body_rows` 已被吸收到新合同。
- 这一步没有迁移 legacy 的 Reference/Comparator 描述列，因为当前新主线还没有对应 atoms；后续应由 descriptive executor 或 t-test executor 的 group summary contract 显式产出，不能在 renderer 中拼假值。

当前限制：

- `BoundTableV1` 当时只在 TS shared contract 中；Rust/wasm 侧结构体和 snapshot 输出已在后续切片补上。
- formatter registry 先覆盖 `estimate / ci95 / p_value`，还没有 metric metadata、单位、小数位策略和 locale 策略。
- Reference / Comparator 的 `Group / N / Value (95% CI)` 三段列仍未生成。

## 2026-04-28 FigureOut Canonical RenderSpec 默认补齐

已完成：

- `figureout-core` 开始把已注册 pattern 的默认 `stat` 和 `default_layers` 注入 `CanonicalFigure.render_spec`
  - `FigureDslDocument` 仍然保留用户源码中的显式语句，不把默认值假装成用户输入
  - `CanonicalFigure.render_spec` 成为下游 renderer / plugin planner 消费的补齐后合同
  - 例如 `pattern mean_profile_plot` 未显式写 `stat/layer` 时，canonical 会补：
    - `stat: mean_ci`
    - `layers: ribbon(ci95), line, point`
- `RenderSpec` 新增 `stat` 字段，用来承接 figure 级统计意图
- `summary_interval / survival` 的 `required_plugins` 推断改为消费补齐后的 `RenderSpec`
  - pattern 默认 `mean_ci` 会触发 `summary_interval`
  - pattern 默认 `km_survival` / KM 类 pattern 会触发 `survival`
- `ExecutionNode` 构造已补齐 `result_contract: None`，对齐 `report-shared` 当前合同
- `apps/report-web/src/shared/contracts/report.ts` 已同步 `render_spec.stat` 类型

当前边界：

- 默认补齐只发生在 canonical 层，不回写 Markdown source
- 缺少显式 `stat/layer` 仍保留 warning，用于 authoring 面板提示用户“这是 pattern 默认补齐”，但不作为阻断错误
- `summary_interval` 目前仍是 `manifest_only`，Figure renderer 仍使用前端 dataset 聚合均值点；后续要把 CI/ribbon 的真实统计结果接到 `ResultAtomBundle`

验证：

- `cargo test -p figureout-core`
- `npm --prefix apps/report-web run check`
- `cargo check`

## 2026-04-28 stats-summary 共享统计描述包

已完成：

- 新增 `crates/stats/summary`
  - package key: `stats-summary`
  - method keys:
    - `summary.mean`
    - `summary.mean_se`
    - `summary.mean_ci`
    - `summary.median_q1q3`
    - `summary.count`
  - 输入采用 dimension-oriented observations，不绑定 TableOut cell 或 FigureOut mark：

```json
{
  "observations": [
    {
      "value": 4.2,
      "dimensions": [
        { "key": "AVISIT", "value": "Week 4" },
        { "key": "TRT01A", "value": "Drug" }
      ]
    }
  ],
  "ci_level": 0.95
}
```

- 新增 `crates/stats/summary-wasm`
  - wasm package 输出到 `apps/report-web/public/wasm/stats-summary`
  - facade 与其他统计包保持一致：
    - `manifest_json()`
    - `execute_method_json(method_key, request_json)`
- `FigureOut` 的 `mean_ci` / `ci95` execution plan 已从临时 `summary_interval` 改为正式 `summary.mean_ci`
  - `pattern mean_profile_plot` 默认补齐 `stat mean_ci` 后会触发 `stats-summary`
  - FigureOut request builder 按 `x / series(or color) / facet` 生成 observation dimensions
- `TableOut` plugin registry 已注册同一组 `summary.*` method key
  - TableOut 当前通过 `method summary.*` 生成 execution plan；`stats continuous=...` 保留为未来 stat policy 语法，不再把它写成已经落地的编译合同
  - `visitwise_efficacy_summary` 已调整为要求 `visit + method`，让 semantic pattern 能直接参与可执行主线，而不是只作为展示/校验资产
- 前端 plugin loader 已支持按 `node.loading.package` 加载：
  - `stats-hypothesis-tests`
  - `stats-summary`
- `crates/stats/linear-models/README.md` 已明确模型/预测边界
  - `lm.fit / lm.predict`
  - `loess.smooth / loess.predict`
  - 置信区间 / 预测区间
  - 这些后续进入 `linear-models` 或更细模型预测包，不放进 `stats-summary`，也不在 FigureOut 内部单独实现

当前边界：

- `stats-summary` 是正式共享 executor；FigureOut 现有前端均值聚合仍可作为 preview fallback，但不能作为交付级计算路径
- Figure artifact 还没有消费 `ResultAtomBundle` 里的 `mean / ci95` 来画真实 ribbon；当前先完成 execution package 和 request/atom 合同
- TableOut summary DSL 当前以 `method summary.*` 作为 execution contract；后续如果要恢复 `stats continuous=...`，应先设计 stat policy 到 metric bundle/executor 的明确映射，再接回 compiler

验证：

- `cargo test -p stats-summary -p stats-summary-wasm -p figureout-core -p tableout-core`
- `npm --prefix apps/report-web run check`
- `npm run build:wasm:stats-summary`
- `cargo check`
- `npm --prefix apps/report-web run build`

## 2026-04-28 Figure artifact 绑定 stats-summary 结果

已完成：

- `FigureArtifactV1` 已从“只按 dataset 前端聚合均值”推进为：
  - 优先消费 artifact 绑定的 `summary.*` `ResultAtomBundle`
  - 从 atom dimensions 读取 `x / series(or color)` 分组
  - 从 `metric_key=mean` 绑定 line/point 的 y 值
  - 从 `metric_key=ci95` 的 `lower / upper` components 绑定 ribbon 区间
  - 没有 execution result 时才回退到 dataset fallback，并给 artifact diagnostic
- `reportArtifactList` 构建 figure artifact 时已传入 `bound.execution_nodes`
- `figureEchartsAdapter` 已把 CI 区间渲染为 ECharts stacked area band
  - lower 边界作为透明 stacked baseline
  - upper-lower 作为半透明 band
  - mean line 仍作为正式可见 line series
- `reportArtifactList.test.ts` 已新增 fixture，固定 Figure artifact 可以从 `summary.mean_ci` atoms 生成：
  - `Drug / Week 1` mean + CI
  - `Drug / Week 2` mean + CI
  - `Placebo / Week 1` mean + CI

当前边界：

- Figure artifact 仍是 preview artifact，不是最终 export renderer
- 当前只绑定 `mean + ci95` 这一类描述统计结果；`median_q1q3`、count/bar、KM/risk table 和模型预测 band 后续按 layer/stat 扩展
- ECharts 只是 preview adapter；内部合同仍是 `FigureArtifactV1` 和 `ResultAtomBundle`

验证：

- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts`
- `npm --prefix apps/report-web run build`

## 2026-04-28 Figure preview adapter 与 ADEFF demo 数据扩展

已完成：

- `ADEFF` demo dataset 已从单 visit / 8 行扩展为纵向测试数据：
  - 18 个受试者
  - 3 个治疗组：`Placebo / Drug A / Drug B`
  - 5 个访视：`Baseline / Week 4 / Week 8 / Week 12 / Week 16`
  - 常用变量：`STUDYID / USUBJID / TRT01A / TRT01P / EFFFL / ITTFL / SEX / AGE / REGION / PARAMCD / PARAM / AVISIT / AVISITN / BASE / AVAL / CHG / PCHG`
- 新增 `demoDatasets.test.ts`，固定 ADEFF 至少 80 行、多 visit、多治疗组和关键列，避免 demo 数据退回不可测状态。
- Figure preview 的 ECharts adapter 已按明确路径分层：

```text
CanonicalFigure.render_spec
  -> FigureArtifactV1.layers + FigureArtifactV1.series.points
  -> resolveEChartsLayerPlan()
  -> line / point / ribbon / ci whisker preview series
  -> ECharts option
```

- CI 展示从“只有半透明 ribbon”推进为：
  - `ribbon` layer 生成 CI band
  - 有 `ci95` points 时，同时生成可见 95% CI whisker，并带上下端帽
  - mean line / point 仍由 `line` / `point` layer 控制
- ECharts preview adapter 使用 `CustomChart` 渲染带端帽 whisker；这是 preview adapter 的渲染细节，不进入 IR
- Vite chunk warning 阈值调整为 1000KB
  - 当前仍按 React / CodeMirror / ECharts 运行时边界拆包
  - 体积优化不是此阶段第一目标，图形预览能力优先

当前边界：

- ECharts 仍只是 preview adapter，正式数据合同仍是 `FigureArtifactV1 + ResultAtomBundle`
- SVG/static renderer 应进入 FigureOut 下一阶段主线，而不是长期推迟
  - 目标：交付级 SVG/PDF/文档导出图形
  - 输入：`CanonicalFigure.render_spec + FigureArtifactV1/ResultAtomBundle`
  - 第一批优先支持 mean profile 的 `line / point / capped ci whisker`
  - `ribbon` 只保留为后续可选层；折线图默认不能画成面积图
  - 后续再做 forest plot、KM curve + risk table 这类复合图

验证：

- `npm --prefix apps/report-web run test -- demoDatasets.test.ts figureEchartsAdapter.test.ts reportArtifactList.test.ts`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run build`

## 2026-04-28 Mean profile v1 合同冻结

已完成：

- `FigureArtifactV1` 增加 `contract_version: "figure_artifact.v1"`，与 `BoundTableV1` 一样显式标记 artifact 合同版本。
- ECharts adapter 原先内部的 layer plan 已上移为 renderer-neutral 的 `FigureLayerRenderPlan`：
  - `mean_line`
  - `mean_point`
  - `ci_band`
  - `ci_whisker`
- `FigureArtifactV1.x.order` 已成为正式 artifact 字段，横轴顺序固定为：
  - 优先 `AVISITN` 这类 `x + "N"` 数值顺序
  - 其次 dataset profile level order
  - 最后才使用观测值字典序兜底
- ECharts adapter 现在只消费 `FigureArtifactV1`：
  - category axis 使用 `artifact.x.order`
  - layer 是否渲染使用 `artifact.layer_plan`
  - 带端帽 whisker 的 x 坐标使用全局 x order，避免某个 series 缺 visit 时错位
- 新增端到端 fixture：
  - FigureOut block source
  - ADEFF demo dataset
  - stats-summary 形状的 `mean / ci95` outcome
  - 输出 `FigureArtifactV1` snapshot

当前边界：

- mean profile v1 已足够作为 SVG/static renderer 的输入合同；后续 renderer 不应再绕过 `FigureArtifactV1` 直接读 dataset 或 ECharts option。
- 现在冻结的是 `mean + ci95` 最小链路；lm、loess、预测区间、KM、forest 等仍应在各自 stat/layer 合同稳定后进入。

验证：

- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- figureEchartsAdapter.test.ts demoDatasets.test.ts`
- `npm --prefix apps/report-web run build`

## 2026-04-28 FigureOut bind_figure_json 与 Clarion 边界收口

已确认：

- `docs/68-fabric-clarion-report-run-artifact.md` 与当前规划一致：
  - Fabric 负责 compile / run / artifact bind / export
  - Clarion 负责展示、批注、provenance 阅读和 change request
  - Clarion 不应从 dataset 计算或绑定 figure series
- Figure artifact 正式路径应是：

```text
CanonicalFigure
  + ResultAtomBundle[]
  + dataset profile/order
  -> figureout-core.bind_figure()
  -> figureout-wasm.bind_figure_json()
  -> FigureArtifactV1
```

已完成：

- `figureout-core` 新增 `bound_figure` 模块：
  - `BindFigureRequest`
  - `FigureArtifactV1`
  - `FigureLayerRenderPlan`
  - `bind_figure()`
- `bind_figure()` 当前覆盖 mean profile v1：
  - `mean` atom -> point `y`
  - `ci95.lower / upper` -> `ci_low / ci_high`
  - `layers` -> renderer-neutral `layer_plan`
  - 横轴顺序来自 `x_order` 或 dataset profile level order
  - 不接收原始 dataset rows，不重新计算统计量
- `figureout-wasm` 暴露 `bind_figure_json(request_json)`
- 前端 `figureoutEngine` 类型已加入 `bind_figure_json`
- `ADEFF` dataset profile 的 level order 已按 `AVISITN` 这类 companion numeric variable 固化，避免 `Week 12` / `Week 4` 字典序错位
- 已重新构建 `apps/report-web/public/wasm/figureout-wasm`

后续清理：

- `FigureArtifactV1` 的 TS 类型已经上移到 shared contracts，Clarion 不再保留 `buildFigureArtifactV1` 平行 binder。
- `DatasetProfile` 在 TableOut 和 FigureOut core 内仍各有 serde 兼容定义；后续可考虑上移到 `report-shared`，但这次不扩大迁移面。

验证：

- `cargo test -p figureout-core`
- `cargo check -p figureout-wasm`
- `wasm-pack build crates/figureout-wasm --target web --out-dir ../../apps/report-web/public/wasm/figureout-wasm`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- demoDatasets.test.ts figureEchartsAdapter.test.ts reportArtifactList.test.ts reportRunArtifact.test.ts`

## 2026-04-28 多 FigureOut block 与 boxplot/forest 合同推进

已完成：

- `sampleReport.ts` 从单一 efficacy snapshot 扩展为多章节 report：
  - Primary Week 12 Contrast
  - Longitudinal Mean Profiles
  - Distribution Check
  - Inference Summary
- 新增/使用 4 个 figureout block：
  - `mean_profile_plot`：`AVAL by AVISIT`
  - `change_from_baseline_profile`：`CHG by AVISIT`
  - `boxplot_by_group`：`CHG by TRT01A`
  - `forest_plot_from_table`：`estimate by comparison_id`
- `change_from_baseline_profile` 继续复用稳定的 `summary.mean_ci -> FigureArtifactV1 -> ECharts adapter` 链路，已经能走完整 run artifact。
- `figureout-core` registry 新增：
  - `boxplot_by_group`
  - `forest_plot_from_table`
- `boxplot_by_group` 最小合同已冻结：
  - `stat box_summary`
  - 当前执行映射到 `summary.median_q1q3`
  - artifact point 使用 `point.box = { median, q1, q3, whisker_low, whisker_high, outliers }`
  - renderer 暂未实现真实箱体，binder 会给明确 diagnostic
- `forest_plot_from_table` 最小合同已冻结：
  - `stat inference_ci`
  - 只消费 inference atoms：`estimate` + `ci95`
  - 不从 dataset rows 重新计算 effect
  - point 保留 `atom_id / result_ref`，为 Clarion mark provenance 做准备
- `figureout-core::bound_figure` 已新增单测固定：
  - mean profile `mean/ci95`
  - boxplot `median/q1/q3`
  - forest `estimate/ci95`
- 已重新构建：
  - `figureout-wasm`
  - `report-wasm`

当前边界：

- ECharts adapter 仍只完整支持 mean profile 的 line/point/ribbon/whisker；SVG/static renderer 的 mean profile v1 则收敛为 line/point/capped whisker，避免把折线图画成面积图。
- forest 的 inference atoms 还没有从 table contrast 自动共享到 figure block；当前先固定 artifact 合同和 diagnostic 行为，后续需要 ReportRun 级 result atom routing。

验证：

- `cargo test -p figureout-core`
- `npm run build:wasm:figureout`
- `npm run build:wasm:report`

## 2026-04-28 SVG/static renderer v1

已完成：

- `figureout-core` 新增 SVG/static renderer v1，输入为 `FigureArtifactV1`，输出 deterministic SVG string。
- renderer 文件夹已按后续扩展分层：

```text
crates/figureout-core/src/renderers/svg_static/
  mod.rs
  layout.rs
  scale.rs
  primitives.rs
```

- v1 支持 mean profile 的核心 primitive：
  - axis / grid / labels
  - legend
  - mean line
  - mean point
  - capped CI whisker
  - 不默认绘制 CI ribbon / 面积带
- `figureout-wasm` 新增 `render_figure_svg_json(request_json)`：

```json
{
  "artifact": "FigureArtifactV1",
  "options": { "width": 760, "height": 420 }
}
```

返回：

```json
{ "svg": "<svg ...>" }
```

当前边界：

- SVG/static v1 先只覆盖 mean profile；boxplot、forest、KM 继续保留 artifact 合同和 diagnostics，不在 v1 中勉强画。
- 如果后续复杂复合图效果不足，可以保留 ECharts/Plotly 作为 preview/fallback renderer，但不能让它们成为 artifact 事实来源。

验证：

- `cargo test -p figureout-core`
- `cargo check -p figureout-wasm`
- `npm run build:wasm:figureout`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts reportRunArtifact.test.ts figureEchartsAdapter.test.ts demoDatasets.test.ts`

## 2026-04-28 TableOut BoundTableV1、描述列 atoms 与 formatter registry

已完成：

- TableOut comparison 主线继续保持 canonical/projection/execution 分层，不回退旧 projection：
  - `CanonicalTable.projection.metric_bundles` 现在为 all-vs-control contrast 生成 9 个稳定 metric key
  - Reference 描述列：`reference_group`、`reference_n`、`reference_value_ci95`
  - Comparator 描述列：`comparator_group`、`comparator_n`、`comparator_value_ci95`
  - Contrast 推断列：`estimate`、`ci95`、`p_value`
- `cell_slots` 按展开后的 comparison row 生成，slot 继续用 `semantic_unit_id + metric_key + comparison_id` 定位 ResultAtom，不要求前端硬编码 atom id
- `ExecutionNode.result_contract.metrics` 已包含同一组 metric key，每个 comparison row 一条 execution node
- `stats-hypothesis-tests` 的 independent / Welch t-test executor 已补充 group summary atoms：
  - comparator 绑定为 group A
  - reference 绑定为 group B
  - executor 根据 request 中的 group label、样本量、均值、标准差生成描述类 ResultAtom
- 前端新增 `BoundTableV1` 稳定 JSON 合同：
  - `contract_version: "bound_table.v1"`
  - `column_header_layers`
  - `body_rows[].row_headers`
  - `body_rows[].values[].metric_key / text / status / atom_id`
- `tableArtifactV1` 已替代 `tableArtifactV0`，Clarion table preview 消费 BoundTableV1，而不是在 JSX 里临时拼 slot 列表
- 前端新增 `metricFormatter` registry：
  - `estimate` 固定 3 位
  - `p_value` 固定 4 位并支持 `<0.0001`
  - `ci95` 格式化为 `[lower, upper]`
  - group/value CI 描述列格式化为 `mean [lower, upper]`
- `reportArtifactList.test.ts` 已锁定完整 comparison-row table 形状，覆盖 Reference / Comparator / Contrast 三层列头和 9 列 atom 绑定
- `build:web` 的历史 chunk size warning 已处理：
  - React / CodeMirror / ECharts 按 vendor 运行时边界拆包
  - ECharts/ZRender 合并到同一 vendor chunk，避免 manualChunks 造成循环 chunk 提示
  - 已设置明确的 vendor chunk 阈值，避免把已知第三方体积误报为业务入口膨胀

当前边界：

- BoundTableV1 当时仍是前端 shared contract；Rust 侧结构体和 JSON snapshot 已在后续 “Rust BoundTableV1 snapshot” 切片补上
- Reference/Comparator 描述 atoms 当前先落在 t-test executor；后续如果要支持非 t-test contrast，需要把描述统计 executor 或共享 summary node 纳入 TableOut execution plan
- metric formatter registry 先覆盖当前 contrast proof slice；后续需要补 metric metadata，例如 scale、digits、unit、百分比、方向性、脚注和缺失值策略
- 当前 HTML preview 已消费 BoundTableV1，但 export renderer、footnote、跨页布局还没有进入主线

验证：

- `cargo test -p tableout-core -p stats-hypothesis-tests -p stats-hypothesis-tests-wasm`
- `cargo test -p report-core -p report-wasm -p stats-hypothesis-tests-wasm`
- `npm run build:wasm:report`
- `npm run build:wasm:stats`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test`
- `npm run build:web`

## 2026-04-28 Rust BoundTableV1 snapshot 与 summary executor 维度绑定

已完成：

- `tableout-core` 新增正式 `bound_table` 模块：
  - 输入：`CanonicalTable + ResultAtomBundle[]`
  - 输出：`BoundTableV1`
  - 只做语义投影和 ResultAtom 绑定，不引入 legacy `TableLayoutGraph`
  - 保留 legacy snapshot 的精华：稳定 title/subtitle、分层列头、row headers、body cells、bound/missing 状态
- `tableout-core` 新增 `metric_format` 模块：
  - `MetricFormatSpec`
  - `MetricFormatKind`
  - `metric_format_spec(metric_key)`
  - `format_metric_atom(metric_key, atom)`
  - 当前覆盖 contrast proof slice 与 summary 常用 metric：`n/mean/sd/se/median/q1/q3`
- `tableout-wasm` 新增浏览器侧导出：
  - `bind_table_json(request_json)`
  - `metric_format_registry_json()`
- canonical contrast fixture 新增 `expected.bound_table.json`
  - 固定 Reference / Comparator / Contrast 三段列头
  - 固定 2 个 comparison row 的 9 列文本、slot id、metric key、atom id、bound 状态
- 非 t-test 描述统计链路补齐了 TableOut summary 的维度绑定：
  - summary row axis 会优先用 `DatasetProfile.VariableProfile.levels` 展开为 concrete group rows
  - 例如 `summary AVAL by TRT01A` 会生成：
    - `group:TRT01A:Placebo`
    - `group:TRT01A:Low Dose`
  - `cell_slots.expected_result.dimensions` 写入真实 group dimension：`TRT01A = Low Dose`
  - execution plan 按 group dimension 拆出 per-group `summary.mean_ci` node
  - 前端 request builder 会按 node 的 bound dimensions 过滤 observations，避免一个 per-group node 误返回所有组的 atoms
- 前端 formatter 改成 metadata-driven：
  - 新增 `metricFormatRegistry`
  - `metricFormatter` 消费 registry 的 kind/digits
  - `tableArtifactV1` 的列标签也从 registry 读取，减少 projection label 与 formatter label 双写

当前边界：

- `BoundTableV1` 已在 Rust core 和 wasm 有正式出口，但前端 Clarion 仍先使用 TS builder；下一步可以把 Clarion table builder 切到 `bind_table_json`
- summary executor 已经可以服务非 t-test 描述统计表，但当前 TableOut summary proof slice 还没有补独立 fixture 和 Clarion 页面用例
- `metric_format` 和前端 `metricFormatRegistry` 目前是同构双实现；后续应由 wasm registry JSON 或共享生成物驱动前端，减少漂移
- 仍未处理正式 export renderer、footnote、分页和跨页布局

验证：

- `cargo test -p tableout-core -p tableout-wasm -p stats-summary -p stats-summary-wasm`
- `cargo test -p report-core -p report-wasm -p stats-hypothesis-tests -p stats-hypothesis-tests-wasm`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test`
- `npm run build:wasm:tableout`
- `npm run build:web`

## 2026-04-28 Clarion table preview 切到 Rust BoundTableV1

已完成：

- Clarion table preview 不再在前端本地执行 ResultAtom 绑定、列头构建和 metric 格式化
- `tableArtifactV1` 现在只负责：
  - 收集已执行的 `ResultAtomBundle`
  - 调用 `tableout-wasm.bind_table_json`
  - 返回 Rust 侧生成的 `BoundTableV1`
- `reportArtifactList` 改为异步构建 artifact list，table artifact 等待 wasm bound table，figure preview 仍沿用当前 FigureArtifactV1 preview 路径
- `ClarionWorkspace` 增加 artifact list state/effect，避免 render 阶段做异步 wasm 绑定
- 前端删除已不在生产链路使用的 `metricFormatter` / `metricFormatRegistry`
  - formatter metadata 和格式化事实来源保留在 `tableout-core::metric_format`
  - 浏览器侧通过 `tableout-wasm.metric_format_registry_json()` 暴露
- 测试中只 mock `bind_table_json` 的 wasm 边界，不再把生产 table binding 留在前端实现

当前边界：

- Table preview 已经消费 Rust BoundTableV1；后续如果要展示 formatter metadata，应从 wasm registry JSON 拉取，而不是恢复前端静态 registry
- Figure preview 仍有前端 artifact adapter；这是 FigureOut 的独立链路，不影响 TableOut “前端不做计算”的收口

验证：

- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test`

## 2026-04-28 Model forest plot 接入 TableOut 模型结果

设计判断：

- 常见 forest plot 有两类：
  - 纯效应图：每行一个 comparison / subgroup / endpoint，横轴是 estimate / HR / OR / difference，水平 95% CI。
  - 复合图：左侧 table panel 展示 subgroup、N、estimate text，右侧 forest panel 展示点和区间。
- 当前先做纯图；复合 table panel 仍留在后续 `forest_with_table_panel` 合同，不把 `BoundTableV1` 临时嵌进 Figure renderer。
- 模型 forest 不应从 dataset rows 重新拟合模型。FigureOut 通过 `from #table-block-id` 消费同一 report run 中 TableOut/model block 已执行出的 `ResultAtomBundle`。

已完成：

- FigureOut DSL 新增结果来源声明：

```tdsl
from #tbl-lm-base
```

- `CanonicalFigure` 新增 `source_result_id`，`from #tbl-lm-base` 归一为 `tbl-lm-base`。
- forest pattern 拆分：
  - `forest_plot_from_table`：从预计算效应数据表生成 inference atoms 后绘图，例如 `use ADINFER`。这里的 table 是 effect table / imported result table，不是 TableOut artifact。
  - `forest_plot_from_model`：消费同一 report run 中已有 model block 的 result atoms，例如 `from #tbl-lm-base`。
  - `forest_plot_with_lm`：从原始数据执行 `lm.fit` 后绘制模型项 estimate + CI。
  - `forest_plot_with_logistic`：从原始数据执行 `logistic.fit` 后绘制 OR + OR CI。
- `forest_plot_from_table + use ADINFER` 不再依赖 report-run fallback；compiler 会生成内置执行节点 `figure.inference_dataset`，由 Fabric execution pipeline 把 `comparison_id / estimate / ci_low / ci_high` 行转换为 inference `ResultAtomBundle`。
- `report-run` 在绑定 FigureArtifactV1 时，会把引用 block 的 executed bundles 注入给 `bind_figure_json`：
  - 表格继续由 TableOut 绑定 BoundTableV1。
  - 图形只消费同一批 model atoms。
  - 不触发第二次模型执行，也不从 ADEFF 重新计算效应。
- `forest` binder 不再硬编码 `estimate + ci95`：
  - `figure estimate by model_term` 使用 `estimate` 作为点估计 metric。
  - `layer errorbar ci95` 使用 `ci95` 作为水平区间 metric。
  - `figure odds_ratio by model_term` 使用 `odds_ratio` 作为点估计 metric。
  - `layer errorbar odds_ratio_ci95` 使用 `odds_ratio_ci95` 作为 OR 区间 metric。
- model forest 默认过滤 `model_term = Intercept`，因为截距通常不是临床解释的效应项。
- 比值型 forest metric（`odds_ratio / hazard_ratio / risk_ratio`）的 artifact 横轴 scale 设为 `log`，SVG/static renderer 使用 log 横轴并以 1 为参考线；普通 estimate/beta 仍使用线性横轴和 0 参考线。
- sample report 新增两个模型 forest：
  - `fig-lm-coef-forest`：消费 `tbl-lm-base`，画线性回归系数 estimate + 95% CI，参考线 0。
  - `fig-logistic-or-forest`：消费 `tbl-logistic-response`，画 Logistic OR + OR 95% CI，参考线 1。
- sample report 也保留 `fig-forest-adinfer-data`，作为“不依赖 TableOut 表格，直接从 ADINFER 预计算效应数据集生图”的 proof slice。

当前边界：

- 参考线值目前 SVG renderer 仍按数值域自动选择 0 或 1；DSL `layer vline x=...` 已进入 layer raw/mapping，但 renderer 尚未完全消费该参数。
- 模型项排序由 model executor 输出 atom 顺序传入 figure binder；更正式的 term display label、term grouping、reference label 需要 model_design / projection metadata 继续补齐。
- 复合 forest table panel 还未实现。

验证：

- `cargo test -p figureout-core`
- `cargo test -p report-core`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts`
- `npm run build:wasm:figureout`
- `npm run build:wasm:report`

## 2026-04-28 Model 主线第二刀：二项 Logistic 回归系数表

设计判断：

- Logistic 回归继续沿用 `model_coefficient_table` / `model_coefficient_layout`，先输出模型系数表，不新开 Clarion/UI 计算路径。
- 模型项展开仍由 Rust compile 侧的 `ExecutionResultContract.model_design` 决定：
  - response
  - continuous / categorical predictor
  - reference level
  - categorical terms
- 前端只按 `model_design` 把 dataset rows marshal 成数值 design matrix；不负责判断变量类型、reference 或模型项。

已完成：

- `stats-linear-models` 新增 `logistic.fit`：
  - 二项 logistic 回归
  - complete-case 行过滤
  - IRLS / Newton 求解
  - response 要求为 0/1
  - 输出 `estimate / beta / se / z_value / p_value / odds_ratio / odds_ratio_ci95 / ci95`
- TableOut plugin registry 新增 `logistic.fit`，仍加载 `stats-linear-models` wasm package。
- `build_execution_plan()` 把 `lm.fit` 和 `logistic.fit` 都视为 model fit：
  - 每个 model block 生成一次 fit execution node
  - `result_contract.dimensions` 不按 term 拆 node
  - `model_design` 下沉到 execution contract
- metric formatter 新增：
  - `z_value`
  - `odds_ratio`
  - `odds_ratio_ci95`
- `model_coefficient_table` 的 report item validation 改为 method-aware：
  - `lm.fit` 推荐 `estimate, se, ci95, t_value, p_value`
  - `logistic.fit` 推荐 `odds_ratio, odds_ratio_ci95, p_value`
  - 不再对 logistic 表误报缺 `t_value`
- Logistic 的 beta / se / z 仍可显式展示：
  - 默认推荐 OR 口径
  - 全参数展示可写 `report beta, se, z_value, odds_ratio, odds_ratio_ci95, p_value`
- ADEFF demo dataset 新增 `RESP` 二分类终点，供 logistic demo 使用。
- 2026-04-29 调整：`fig-logistic-direct-forest` 从 `RESP ~ BASE + TRT01A * SEX` 改为 `RESP ~ BASE + TRT01A`。Week 12 demo 只有 18 条完整观测，加入 treatment-by-sex 交互后参数数接近样本量且每个 treatment/sex 小格只有 3 人，容易出现准分离并触发 `logistic.fit did not converge`。这是 Logistic 模型本身不稳定，不是 Cox PH 或执行路由错误；交互 Logistic 后续应使用更大的 demo 数据、惩罚 Logistic/Firth，或在 DSL 中显式声明允许不稳定估计。
- Artifact note v1：执行 warning/error 仍进入 diagnostics，同时会进入对应 table/figure artifact 的 `notes`，Clarion 在表格/图形外部下方紧跟展示。这样模型不收敛、准分离、绑定不完整等问题不只出现在顶部诊断列表，也能和具体结果放在一起阅读。
- Report Source 新增示例：

```tdsl
model RESP ~ BASE + TRT01A
  pattern model_coefficient_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Logistic Model: Week 12 Response by Baseline and Treatment"
  layout model_coefficient_layout
  method logistic.fit
  report beta, se, z_value, odds_ratio, odds_ratio_ci95, p_value
end
```

边界：

- 当前是二项 logistic 的模型项表，仍复用 `model_coefficient_layout`；默认推荐 OR 口径，但 DSL `report` 可以显式加入 beta / SE / z。
- `ci95` 保留为 log-odds scale 的系数区间；`odds_ratio_ci95` 是 OR scale 的 Wald 区间，供默认展示使用。
- 还没有支持 response level event 指定，例如 `event "Y"` 或 `event 1`；当前要求 response 已经编码为 0/1。
- 还没有处理 separation / Firth correction / profile likelihood CI；demo 和早期 proof slice 用 Wald 近似。

验证：

- `cargo test -p stats-linear-models -p tableout-core -p report-shared`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- --run`
- `npm run build:wasm:stats-linear`
- `npm run build:wasm:report`
- `npm run build:wasm:tableout`
- `npm run build:web`

# Model Kernel 共享层

本轮开始把各统计方法包里的重复估计逻辑收敛到共享 kernel。项目目标不是把所有模型塞进一个大包，而是稳定 TableOut / FigureOut DSL 的同时，让执行层共享关键合同和数值内核。

最佳拆分方案：

- `stats-model-kernel`：跨 OLS / MMRM / GLM / Cox 共享的估计和数值 kernel，不负责具体方法拟合。
- `design matrix / coding`：保留 DSL 语义和 reference/coding 元数据，生成稳定 term 顺序、contrast row、LSMean row；这是 TableOut / FigureOut 共同依赖的合同层。
- `linear algebra`：QR、rank、condition、matrix inverse、quadratic form、设计矩阵 preflight 统一实现，避免 OLS、logistic、Cox grouped Wald 各自维护数值细节。
- `estimand / LSMean / contrast`：统一 design row 校验、estimate、SE、CI、p-value、reference/comparator/contrast atom 输出；方法包只注入 df 或 link 函数。
- `GLM logistic`：后续把 IRLS、ridge、separation diagnostic、link/variance、marginal standardization 从 `linear-models` 中继续拆出，保留 `logistic.fit` request 兼容。

已落地：

- 新增 `stats-model-kernel` crate，定位为共享模型 kernel，不承载具体拟合算法。
- `lm.fit` 和 `mmrm.fit` 共享 LSMean / estimand atom 生成：design row 校验、估计值、SE、CI、p-value、reference/comparator/contrast 输出和跳过诊断。
- MMRM 的 Satterthwaite / fallback df 仍留在 mixed-effects 方法包，通过 `df_resolver` 回调注入共享 kernel。
- OLS 的 QR 求解、rank/condition/scale ratio、矩阵求逆、dot/matvec、quadratic form、singular preflight 已从 `linear-models` 迁到 `stats-model-kernel`。
- `logistic.fit` 的 IRLS、marginal standardization、grouped interaction Wald 已开始复用 kernel 的 matrix inverse / matvec / quadratic form。
- `cox_ph.fit`、log-rank 和 Cox grouped interaction 也复用 kernel 的 matrix inverse / matvec / dot / quadratic form，避免 survival 包保留另一套数值实现。
- `linear-models` 继续拥有 OLS/logistic/spline 的方法入口，但数值基础已开始下沉；后续可继续把 logistic IRLS 和 contrast test 迁成更完整的 kernel API。

兼容边界：

- 旧 TableOut / FigureOut 语句保持 DSL 面稳定；变化发生在 execution request 和 executor 内部。
- 不再自动从 profile 注入隐式协变量；LSMean / MMRM / ANCOVA 的协变量必须来自 DSL `adjust` 或显式 `covariate_at` 合同。
- FigureOut 的 adjusted mean / lsmean 图形继续消费同一批 atom，不需要单独实现模型估计逻辑。

## Design Matrix / Coding Contract

本轮把模型公式和执行矩阵之间的合同显式化，减少前端和 executor 依赖字符串猜测：

- `ModelDesignContract` / `MmrmDesignContract` 增加 `contract_version=model_design.v1`、`coding` 和 `term_order`。
- `coding` 固定当前实现为 treatment coding，记录 intercept 和 reference 来源；现在 reference 主要来自 dataset profile level 顺序。
- `ModelPredictorContract` 增加变量 label、reference level label、reference source、level metadata。
- `ModelTermContract` 增加 `role`、`source_variables`、`factors`。前端 request builder 会优先按结构化 factors 编码连续项、分类 dummy 和交互项；老的 term 字符串解析只作为 fallback。
- `LsMeanRequestContract` 增加 `design_row_provenance` 和 `provenance_refs`。执行请求会把 LSMean / contrast 的 at、reference_at、covariate_at 和 terms 固化到 provenance 里。
- `covariate_at` 增加 `source`：`model_default` 表示 compiler 根据模型合同补全，`execution_resolved` 表示前端在构建设计行时解析出的实际值，后续 DSL 显式指定可标为 `dsl`。
- `stats-model-kernel` 会把 LSMean request 的 `provenance_refs` 透传到 result atom，后续审计包可以从单元格结果追溯到具体 design row。

当前边界：

- DSL 表面不变；新增字段都在 execution contract / request 内部。
- MMRM 的最终 fixed-effect design column order 仍由 mixed-effects executor 拟合结果决定；`term_order` 先作为合同字段预留，后续可把 MMRM design expansion 也下沉到共享 builder。
- logistic marginal standardization 还没有完整 `DesignRowProvenanceContract`，下一步和 contrast kernel 一起统一。

```tableout
model AVAL ~ TRT01A + AVISIT + TRT01A:AVISIT
  pattern lsmean_contrast
  use ADEFF
  population EFFFL
  method mmrm.fit
  report reference_group, reference_n, reference_value_ci95,
         comparator_group, comparator_n, comparator_value_ci95,
         difference, ci95, p_value
end
```

## 2026-04-28 Figure preview 收敛到 SVG/static

已完成：

- Clarion figure 面板撤下 renderer switch，只保留 SVG/static 单一路径。
- 删除前端 ECharts preview 实现：
  - `EChartsFigurePreview.tsx`
  - `echartsCore.ts`
  - `figureEchartsAdapter.ts`
  - `figureEchartsAdapter.test.ts`
- `apps/report-web/package.json` 移除 `echarts` 依赖。
- `vite.config.ts` 移除 ECharts/ZRender vendor chunk 分支。
- Clarion 现在展示路径固定为：

```text
FigureArtifactV1
  -> figureout-wasm.render_figure_svg_json()
  -> SVG/static
```

当前边界：

- 不再维护外部图库 preview adapter。
- 后续图形能力优先扩 `figureout-core::renderers::svg_static`。
- 如果未来确实需要外部图库，必须作为新的 renderer adapter 重新评估，不能回到 Clarion 内部计算或把图库 option 当作 artifact。

验证：

- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts reportRunArtifact.test.ts demoDatasets.test.ts`
- `npm --prefix apps/report-web run build`

## 2026-04-28 SVG/static boxplot renderer v1

规则确认：

- 箱式图采用 Tukey boxplot 规则。
- box = Q1 到 Q3。
- median line = median。
- IQR = Q3 - Q1。
- fence = `[Q1 - 1.5 * IQR, Q3 + 1.5 * IQR]`。
- whisker = fence 内最远的非离群观测值。
- outlier = fence 外观测值，用独立点显示。

已完成：

- `stats-summary` 的 `summary.median_q1q3` 现在输出：
  - `n`
  - `median`
  - `q1`
  - `q3`
  - `whisker_low`
  - `whisker_high`
  - `outlier`
- FigureOut binder 会把这些 atoms 绑定到 `FigureArtifactV1.point.box`：
  - `median/q1/q3`
  - `whisker_low/whisker_high`
  - `outliers[]`
- SVG/static renderer 已支持 boxplot：
  - box body
  - median line
  - whisker + caps
  - outlier points
- `boxplot_by_group` 的 “renderer support is not implemented yet” diagnostic 已删除。
- `CategoryScale` 新增 categorical slot 内的 series dodge：
  - `group_position(x, series_index, series_count)`
  - `mark_width(series_count)`
- mean profile 的 line/point/CI whisker 和 boxplot 都走同一套 dodge，解决同一横坐标多组 mark 重叠的问题。
- 分类 x 轴改为类似 ggplot2 的离散轴 expansion：首尾 level 的中心点不再贴住 plot area 边界，避免 Placebo 与 y 轴重合、最后一组与右边界重合。
- dodge/box width/CI cap width 改为从 categorical slot width 推导并收窄，给重叠 mark 留出必要空间，但不把组内 mark 推离对应 tick 太远。
- 进一步拆分 mean profile 与 boxplot 的 dodge：mean profile 使用 `compact_group_position()`，三组默认只占约 16px 横向跨度；boxplot 继续按 box width 并列。CI 端帽半宽同步收窄到 3px，避免端帽决定过大的横向错位。

当前边界：

- boxplot renderer 仍只消费 `FigureArtifactV1`，不从 dataset rows 重新计算。
- 如果旧 artifact 没有 `whisker_low/high/outliers`，renderer 用 Q1/Q3 做保守 whisker fallback，但不会补算离群点。
- jittered raw points、notch、variable width box、facet 还没有进入 v1。

验证：

- `cargo test -p stats-summary -p figureout-core`
- `cargo check -p figureout-wasm -p stats-summary-wasm`
- `npm run build:wasm:stats-summary`
- `npm run build:wasm:figureout`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts demoDatasets.test.ts`
- `npm --prefix apps/report-web run build`

## 2026-04-28 SVG/static legend、比例与 mark 预留

已完成：

- SVG/static renderer 在 SVG 内部绘制完整 legend label，Clarion 不再额外画图外 legend。
- 只有 0 或 1 个 series 时不绘制 legend，也不为 legend 预留空间；单一 Overall 不再显示无意义 legend。
- `plot_area()` 为右侧 legend 预留宽度，避免 legend label 被 viewBox 裁切。
- legend area 改为按最长 series label 粗估宽度，并设置上下限，减少短 label 造成的右侧空白。
- Clarion `SvgStaticFigurePreview` 增加展示尺寸切换：
  - `4:3`
  - `Wide`
  - `Tall`
- 尺寸切换只传 `render_figure_svg_json.options.width/height`，不改变 `FigureArtifactV1`。
- SVG mark 预留 provenance 入口：
  - `data-mark-kind`
  - `data-atom-id`
  - `data-series-key`
  - `data-x`
  - `data-metric-key`
  - `data-semantic-unit-id`
- Clarion 已用事件委托读取这些 `data-*`：
  - hover 点或 whisker 时显示类似 Plotly 的轻量摘要浮层
  - click 点或 whisker 后展示 selected mark 摘要
  - 后续 provenance drawer 可以从这里接入

当前边界：

- 这只是 marker 选择入口，还不是完整 provenance drawer。
- 复杂图型仍应继续扩 `svg_static` 的 layout / scale / mark primitives，而不是把图形计算放回 Clarion。

验证：

- `cargo test -p figureout-core`
- `cargo check -p figureout-wasm`
- `npm run build:wasm:figureout`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts reportRunArtifact.test.ts demoDatasets.test.ts`
- `npm --prefix apps/report-web run build`

## 2026-04-28 SVG/static forest plot 纯图 v1

设计收口：

- forest plot 先只做纯图，不做左侧 table panel。
- 统计计算不放在 FigureOut；forest 只消费 inference / model estimate `ResultAtomBundle`：
  - `metric_key = estimate`
  - `metric_key = ci95`，components 为 `lower / upper`
  - dimensions 至少提供 `comparison_id`、`subgroup` 或 `term` 这类 row key。
- DSL 仍可写：

```tdsl
figure estimate by comparison_id
  pattern forest_plot_from_table
  stat inference_ci
  layer point
  layer errorbar ci95
end
```

- `FigureArtifactV1` 的 forest 坐标语义固定为：
  - `artifact.x = estimate / linear`
  - `artifact.y = comparison_id / categorical`
  - `point.x = { kind: "number", value: estimate }`
  - `point.y = { kind: "category", value: row key }`
  - `point.interval = { axis: "x", low, high }`
- `layer_plan.forest_layer = true` 时，SVG/static renderer 走 forest 分支，不再复用 mean profile 的 vertical whisker。
- 这里必须避免误判：numeric x 不是 forest 的专属能力。PK/time profile、KM、scatter/correlation、regression 都会用 numeric x，普通 renderer 必须按 axis scale 支持它们。

已完成：

- `bind_figure()` 会把 forest artifact 的 x/y 轴语义翻转为 numeric x + categorical row。
- binder 接受 `Inference` 和 `ModelEstimate` family atoms，便于后续 ANCOVA/MMRM/Cox executor 接入同一合同。
- demo registry 新增 `ADINFER`，作为预计算 inference result dataset：
  - `comparison_id`
  - `comparison_idN`
  - `estimate`
  - `ci_low`
  - `ci_high`
  - `subgroup`
- sample report 的预计算效应 forest block 改为 `pattern forest_plot_from_table + use ADINFER`。
- report-run 在 `forest_plot_from_table + ADINFER` 下执行 `figure.inference_dataset`，把这些预计算行转换成 inference atoms 后再调用 `bind_figure_json`；不从原始 subject-level dataset 重新计算 effect。
- SVG/static 的普通坐标轴系统已从固定 categorical x 拆为 `XAxisScale::Categorical | XAxisScale::Linear`。
- 普通 line/point/vertical CI 可以走 numeric x + numeric y，不需要进入 forest 分支。
- SVG/static renderer 已支持纯 forest：
  - row labels
  - numeric x axis
  - horizontal CI with caps
  - estimate point
  - reference line
  - forest 专用左边距估算，避免较长 comparison/subgroup row label 被裁切
- 新增不依赖真实模型 executor 的 inference fixture/test，直接用 estimate + ci95 atoms 验证 binding 和 renderer。

当前边界：

- 参考线 v1 先用启发式：全部效应值为正时使用 1，否则使用 0；后续应从 DSL `layer vline x=...` 或 artifact style/panel contract 显式传入。
- 左侧 `Subgroup / N / estimate (95% CI)` 这类 table panel 还没有实现；后续应作为 composite figure 的 `data_table_panel`，不把 `BoundTableV1` 嵌入 figure。
- 不实现真实 ANCOVA/MMRM/Cox 计算，等 stats-model/TableOut model executor 稳定后只需产出同一批 inference atoms。
- `FigurePointV1` 已升级为 typed coordinate value，当前支持 `category / number`；区间使用 `interval.axis = "x" | "y"` 显式表达方向，renderer 不再通过字符串解析 numeric x，也不再靠 forest 分支重新解释 `x/y/ci` 字段。

验证：

- `cargo test -p figureout-core`
- `npm run build:wasm:figureout`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts demoDatasets.test.ts`

## 2026-04-28 PK concentration-time profile numeric x 验证链路

设计收口：

- forest plot 不是 numeric x 的唯一入口；numeric x/y 是普通图坐标系统的一等能力。
- 第一条普通 numeric x/y 验证链路使用 `concentration_time_profile`：

```tdsl
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  color TRT01A
  layer line
  layer point
end
```

- `TIME` 是 ADPK 的 numeric analysis variable，dataset profile 不给 discrete `levels`；FigureArtifact binder 因此推断 `artifact.x.scale = linear`。
- `concentration_time_profile` 默认 stat 已改为 `identity`，因为不写 `stat mean_ci` 的 PK 图应是 subject-level raw profile，而不是均值图。
- `series` 语义固定为“几何连接单位”，`color` 语义固定为“视觉分组”：
  - 没写 `series` 时，PK pattern 默认补 `series USUBJID`。
  - 写 `series TRT01A` 且没写 stat 时，compiler 认为用户表达 treatment-level mean profile，自动推断 `stat mean_ci` 并补 `layer errorbar ci95`。
  - BE crossover 场景可写 `series USUBJID+PERIOD`，表示同一 subject 不同 period 各自成线。
- `figure.identity` 是 report-run 内置执行节点：它从 dataset rows 生成 `listing_value` atoms，仍然保持 Clarion/SVG renderer 只消费 `FigureArtifactV1`，不直接读 dataset。
- raw atom 的 dimension value 作为传输层字符串进入 binder，但 artifact 点坐标绑定为 typed value：
  - `point.x = { kind: "number", value: TIME }`
  - `point.y = { kind: "number", value: observed AVAL }`
  - `point.interval = null`
- subject-level line group 使用 `USUBJID`；`color TRT01A` 进入 `series.style_key/style_label`，SVG legend 按 treatment 去重，避免每个 subject 一条 legend。
- 如果 DSL 显式写 `stat mean_ci`，仍走 `summary.mean_ci` executor，输出 mean + `interval.axis = "y"`。
- SVG/static renderer 走普通 `linear x + linear y` line/point 路径，不进入 forest 分支。

已完成：

- demo registry 新增 `ADPK`，包含 3 个 treatment、8 个 nominal time point、每组 4 个 subject，用于浓度-时间曲线测试。
- demo registry 新增 `ADPKBE`，包含 Test/Reference、TR/RT sequence、period 1/2、同一 subject 多 period profile，用于 BE crossover 个体图测试。
- sample report 新增 Pharmacokinetics Figures 章节和 `fig-pk-conc-time` / `fig-pk-mean-conc-time` / `fig-pkbe-subject-period` figureout blocks。
- sample report 章节结构已收口为 H1 大类：
  - `Efficacy Tables`
  - `Safety Tables`
  - `Efficacy Figures`
  - `Pharmacokinetics Figures`
  具体分析项使用 H2，避免所有内容挂在单一 demo package H1 下。
- FigureOut pattern registry 新增 `concentration_time_profile`，默认 `stat identity`，默认 `line / point`；显式 `stat mean_ci` 才生成均值区间图。
- FigureArtifact binder 根据 dataset profile 推断普通图 x 轴 scale；有 levels 时为 categorical，无 levels 的 numeric profile 为 linear。
- 新增 Rust binder 测试，固定 PK raw 图不是 forest，但 `x.scale = linear`、point.x 为 number、series 按 subject 成线并按 treatment 着色。
- 新增 demo dataset 测试，固定 ADPK/ADPKBE 的 `TIME` profile 为 numeric analysis variable 且无 levels。

验证：

- `cargo test -p figureout-core`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- demoDatasets.test.ts reportArtifactList.test.ts`

## 2026-04-28 ProjectionPatternSpec 与 visit_rows_group_columns 切片

已完成：

- `TableDslDocument` 新增：
  - `visit`
  - `layout`
- DSL parser 现在识别：

```tdsl
visit AVISIT
layout visit_rows_group_columns
```

- `tableout-core::registry` 新增 `ProjectionPatternSpec` registry：
  - `contrast_bundle_columns`
  - `descriptive_plus_inference_columns`
  - `visit_rows_group_columns`
  - `baseline_standard_layout`
- compiler 现在会优先使用显式 `layout`，否则使用 semantic pattern 的 `default_projection_pattern`。
- `visit_rows_group_columns` 已生成真实行轴和列轴：
  - `row_axes[0] = analysis variable`
  - `row_axes[1] = AVISIT`
  - `column_axes[0] = TRT01A`
- `cell_slots.column_path` 已按：

```text
treatment member -> metrics:primary -> metric
```

生成。

- `cell_slots.row_path` 已按：

```text
analysis variable -> visit member
```

- `cell_slots.expected_result.dimensions` 会同时带上 visit 和 treatment：

```text
AVISIT = Baseline
TRT01A = Drug
```

- `BoundTableV1` 现在通用消费 `column_axes + column_path` 生成多层列头，不再只从 metric bundle 或 contrast metric key 推导。

验证例子：

```tdsl
summary AVAL by TRT01A
  use ADEFF
  visit AVISIT
  layout visit_rows_group_columns
  method summary.mean_ci
  report n, mean
end
```

BoundTable 行头输出：

```text
AVAL | Baseline
AVAL | Week 4
```

BoundTable 列头输出：

```text
TRT01A: Placebo | Placebo | Drug | Drug
Metric: N       | Mean    | N    | Mean
```

当前边界：

- 这是第一条 visitwise summary projection proof slice，还没有覆盖 total columns、shift matrix、baseline standard layout。
- `visitwise_efficacy_summary` 现在要求 `visit + method`，当前主线先用 `method summary.mean_ci` 保证可执行；`stats continuous=...` 不再标记为短期必改方向，除非先补 stat policy 到 metric bundle/executor 的设计。
- all-vs-control 的 reference/comparator metric 注入仍在 compiler 特例里，后续应迁入 projection pattern / metric bundle policy。

本次继续推进：

- 新增 `canonical_summary/visit_rows_group_columns_summary` fixture：
  - DSL 明确 `pattern visitwise_efficacy_summary`、`visit AVISIT`、`layout visit_rows_group_columns`、`method summary.mean_ci`
  - expected canonical JSON 固定 `row_axes = analysis_variable -> visit`、`column_axes = treatment`、`cell_slots.column_path = treatment -> metric`
  - expected BoundTable JSON 固定 Clarion 消费形状：行上 `AVAL / Baseline`、`AVAL / Week 4`，列头为 `Placebo/N`、`Placebo/Mean`、`Drug/N`、`Drug/Mean`
- `slot_id` 生成不再重复 `semantic_unit:*` row path 成员，避免未来 anchors/provenance 从 cell slot 派生时出现冗余 id。
- Report Source 示例已加入 `summary AVAL + CHG by TRT01A` 的 visitwise table，用真实 ADEFF demo data 验证 Clarion 展示。
- 修正多 analysis variable 的 execution/binding：
  - parser 已能把 `AVAL + CHG` 拆成两个 semantic units
  - execution plan 现在按 `semantic_unit_id + dimensions` 拆 node，避免 AVAL/CHG 共享同一个 result contract
  - 多 semantic unit 场景下 `node_id` 会带上 target 片段，避免前端 execution outcomes 互相覆盖
  - 前端 dataset request builder 根据 `node.result_contract.semantic_unit_id` 选择目标变量，不再固定取第一条 analysis variable
  - 浏览器实测 `AVAL / *` 与 `CHG / *` 行均已绑定，无 `Not bound`

验证：

- `cargo test -p tableout-core`
- `npm --prefix apps/report-web run check`

## 2026-04-28 SOC/PT 多级行标目切片

已完成：

- 新增 `adverse_event_summary` semantic pattern：
  - grammar kind: `summary`
  - dataset expectation: `ADAE`
  - 默认 projection: `soc_pt_rows_group_columns`
  - 当前用 `method summary.count` 进入可执行主线
- 新增 `soc_pt_rows_group_columns` projection pattern：
  - `TRT01A` 进入列轴
  - `AEBODSYS -> AEDECOD` 进入多级行轴
  - `cell_slots.column_path = treatment -> metrics:primary -> n`
- `DatasetProfile` 新增最小 `level_paths`：
  - 用于表达真实父子层级，例如 `AEBODSYS -> AEDECOD`
  - compiler 对 SOC/PT 优先使用 `level_paths` 生成 row paths，避免把 SOC 和 PT 独立 levels 做笛卡尔积
- 前端 `profileDataset()` 会从 demo ADAE 行里生成 `AEBODSYS -> AEDECOD` observed paths。
- Report Source 示例新增：

```tdsl
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern adverse_event_summary
  use ADAE
  population SAFFL
  title "Adverse Events by SOC and Preferred Term"
  layout soc_pt_rows_group_columns
  method summary.count
  report n
end
```

- 新增 fixture：
  - `crates/tableout-core/tests/fixtures/canonical_safety/soc_pt_rows_group_columns/dsl.tdsl`
  - `expected.projection.json`
  - `canonical_safety_fixture_suite.rs`

浏览器验证：

- AE 表显示真实行：
  - `Respiratory disorders / Cough`
  - `Respiratory disorders / Dyspnea`
  - `Gastrointestinal disorders / Nausea`
  - `Gastrointestinal disorders / Diarrhea`
- 不再显示伪组合：
  - `Respiratory disorders / Nausea`
  - `Gastrointestinal disorders / Cough`
- 无 `Not bound`。

当前边界：

- 当前是 event row count，不是 subject-level `n (%)`，还没有 denominator、百分比、去重 subject、severity/relatedness 分层。
- `level_paths` 先是 DatasetProfile 的最小层级快照；后续可扩展 order source、parent totals、section totals 和 zero-policy。

继续推进：

- `BoundTableV1` 新增轻量 display metadata：
  - `display.row_header_layout = inline | cascade`
  - `display.cell_alignment = center`
- SOC/PT 表由 Rust BoundTable 设置 `cascade`，Clarion 渲染为父级 SOC 加粗、PT 缩进显示；visitwise 表继续保持 inline。
- Clarion 表头 renderer 调整：
  - 第一层 column group 继续按连续 label 合并，例如 `Placebo / Drug A / Drug B`
  - 第二层 metric header 不再跨上层 group 合并，避免三个 treatment 下的 `N` 或 `n (%)` 被误合并成一个 header
- 表体数值单元和非行头列标目统一居中，行头保持左对齐。
- column group header 的下划线改成 CSS pseudo-element 分段线，给相邻 treatment group 留出视觉断点。
- `stats-summary` 的 `summary.count` 支持 `n_pct`：
  - request 可带 `denominator`
  - 输出文本 atom，例如 `3 (37.5%)`
  - TableOut formatter registry 增加 `n_pct -> n (%)`
- 前端 TableOut request builder 在 `n_pct` 场景对 `USUBJID` 去重计数，并按 treatment 计算 denominator。
- demo ADAE 已增加事件/受试者数量，Report Source 的 AE 表改为 `report n_pct`。

浏览器验证：

- AE 表显示级联行头：
  - `Respiratory disorders`
    `Cough`
  - `Gastrointestinal disorders`
    `Diarrhea`
- 列头显示每个 treatment 下各自的 `n (%)`，不再只有一个合并的 `N`。
- 表体数值居中，并与列标目对齐。
- treatment group 下划线显示为分段线。
- AE 表无 `Not bound`，无伪 SOC/PT 组合。

修正：

- 上述“级联行头”不能理解为把 `SOC` 和 `PT` 两个 label 叠在同一条数据行里；临床 AE 表需要真实层级行树：
  - `SOC` 自己是一条父级汇总行
  - `PT` 是该 `SOC` 下的子行，并缩进展示
- `soc_pt_rows_group_columns` 的 projection builder 已改为从 `DatasetProfile.level_paths` 展开所有前缀 row path：

```text
[AEBODSYS=Respiratory disorders]
[AEBODSYS=Respiratory disorders, AEDECOD=Cough]
[AEBODSYS=Respiratory disorders, AEDECOD=Dyspnea]
```

- 因此 execution plan 也会生成两类 node：
  - SOC 汇总：只带 `AEBODSYS`
  - PT 汇总：带 `AEBODSYS + AEDECOD`
- `BoundTableV1.body_rows[]` 新增 `row_depth`，Clarion 根据 `row_depth` 缩进，只展示当前层级末级 label；不再用 `SOC / PT` 或同一格多行文本伪装层级。
- 前端 summary execution request 改为按 `ExecutionNode.result_contract.dimensions` 输出 observation dimensions；SOC 父行不再因为额外携带 `AEDECOD` 分组而生成无法绑定的 atom。
- 这个模型后续可以自然扩展到更深层级，例如 `SOC -> HLGT -> HLT -> PT`，但 parent total / zero row / section break policy 仍需要单独设计。

浏览器复验 AE 行：

```text
Respiratory disorders        5 (62.5%)  5 (55.6%)  4 (44.4%)
  Cough                      3 (37.5%)  2 (22.2%)  3 (33.3%)
  Dyspnea                    2 (25.0%)  3 (33.3%)  1 (11.1%)
Gastrointestinal disorders   3 (37.5%)  4 (44.4%)  5 (55.6%)
  Nausea                     2 (25.0%)  2 (22.2%)  2 (22.2%)
  Diarrhea                   1 (12.5%)  2 (22.2%)  3 (33.3%)
```

标准安全性表评估：

- FDA/CDISC 示例中常见的 AE 表族不是一张表塞完所有安全性维度，而是一组口径清楚的 subject-level `n (%)` 表：
  - treatment-emergent adverse events by SOC/PT
  - serious adverse events by SOC/PT
  - severe adverse events by SOC/PT
  - related adverse events by SOC/PT
  - leading AE / discontinuation / death 等专题表
- SOC/PT 表的标准主形态是：
  - 行：`System Organ Class` 父行 + `Preferred Term` 子行
  - 列：治疗组
  - 单元格：至少 subject-level `n (%)`
  - denominator：安全性总体或对应 treatment 安全性总体
- 严重程度、SAE、相关性通常是筛选口径或独立表族；如果做成同表多列，也需要显式 projection pattern，例如 `soc_pt_rows_group_columns_by_severity`，不能由 Clarion 临时拼。
- 当前 `soc_pt_rows_group_columns` 已覆盖总体 SOC/PT `n (%)`。还未覆盖正式 safety table family 的原因是 DSL/IR 还缺少：
  - `where TRTEMFL = "Y"` / `where AESER = "Y"` / `where AESEV = "SEVERE"` 这类 filter contract
  - denominator population 来自 ADSL/SAFFL，而不是只从 ADAE 事件行反推
  - severity/serious/relatedness 的 projection policy

demo ADAE 已向标准输入靠拢：

- 保留当前可执行字段：`USUBJID`、`TRT01A`、`SAFFL`、`AEBODSYS`、`AEDECOD`、`AESEQ`
- 新增安全性常用字段：
  - `TRTEMFL`
  - `AETERM`
  - `AESEV`
  - `AESEVN`
  - `AETOXGR`
  - `AESER`
  - `RELGR1`
  - `ASTDY`
- demo 数据包含 serious/severe/related event，足够支撑下一步 SAE/severe/related SOC/PT 表的 filter proof slice。
- `adverse_event_summary` registry 的默认统计口径已从 `event_count` 调整为 `subject_n_pct`，示例改为 `report n_pct`。

## 2026-04-28 TableOut `where` / filter 语义切片

设计决策：

- DSL 采用 `where VARIABLE = "VALUE"` 作为筛选语义入口。
- 当前只支持简单谓词：
  - `=`
  - `==`
  - `!=`
- 多条 `where` 按 AND 组合。
- 暂不支持复杂表达式、`in (...)`、数值比较、函数和括号；这些需要等 filter IR 更成熟后再加，避免一开始就维护半套表达式语言。

已完成：

- `TableDslDocument` 新增 `filters[]`。
- parser 支持：

```tdsl
where TRTEMFL = "Y"
where AESER != "N"
```

- `CanonicalTableSemantic` 新增 `filters[]`。
- `ExecutionResultContract` 新增 `filters[]`，每个 per-dimension execution node 都携带同一组 table-level filters。
- 前端 `buildExecutionRequestFromDataset()` 只消费 `ExecutionNode.result_contract.filters` 过滤 dataset rows；Clarion 不参与筛选。
- Report Source 新增 SAE SOC/PT 示例：

```tdsl
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern adverse_event_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  where AESER = "Y"
  title "Serious Adverse Events by SOC and Preferred Term"
  layout soc_pt_rows_group_columns
  method summary.count
  report n_pct
end
```

- Report Source demo 已按大章节重组：
  - `Efficacy Tables`
  - `Safety Tables`
  - `Efficacy Figures`
- `Safety Tables` 章节下保留总体 TEAE SOC/PT 表，并新增独立 SAE SOC/PT 表，避免 safety 表族继续平铺在 demo source 里。

边界：

- `population SAFFL` 仍是单独的 population scope，还没有自动归一为 `where SAFFL = "Y"`。
- denominator 仍是 demo 阶段从当前 ADAE treatment 内 distinct subject 估算；正式 safety denominator 应来自 ADSL/SAFFL snapshot。
- filter 当前是 table-level；未来如果同一个 block 内多 statement 需要不同 filter，应扩展为 statement-level filter。

## 2026-04-29 Summary P0 pattern 收敛切片

设计决策：

- `summary` 的 P0 表族先收敛为描述性计数/百分比或描述统计，不再要求 author 写 `method` / `report`。
- 执行方法由 pattern 的 `default_execution_policy` 推导；当前人数、处置、安全性总览和 AE SOC/PT 都默认走 `summary.count`。
- 输出指标由 pattern 的 `default_report_items` 推导；当前 P0 count summary 默认 `n_pct`。
- `adverse_event_summary` 明确保留为历史 alias，正式机器名收敛到 `ae_soc_pt_summary`。alias 只为旧内容识别服务，新示例和新 block 生成都使用 `ae_soc_pt_summary`。

已完成：

- 补齐 P0 summary semantic patterns：
  - `analysis_population_counts`
  - `disposition_summary`
  - `adverse_event_overview`
  - `ae_soc_pt_summary`
- 补齐对应 projection patterns：
  - `group_plus_total_columns`
  - `sectioned_category_rows`
  - `safety_overview_layout`
  - `nested_category_rows`
- `soc_pt_rows_group_columns` 降为 deprecated alias projection；`nested_category_rows` 成为 AE SOC/PT 默认 projection。
- compiler 支持 summary pattern 在没有 `method/report` 时从 registry 推导默认 execution plugin 和 metric bundle。
- `adverse_event_overview` 的 DSL 收敛为 `summary USUBJID by TRT01A`；`safety_overview_layout` 负责派生固定总览行，不再要求或生成 `AEOVIEW` 源数据列。源变量必须通过 `overview teae/serious/severe/related ...` 显式声明，执行层只按这些规则筛选。
- `ancova_effect_table` 已作为 model pattern 接入：默认 `lm.fit`，`model_effect_layout` 只展示 treatment effect 行，默认 report 为 `difference, ci95, p_value`。这验证 adjusted estimate 走 model/contrast 边界，不进入 summary。
- `mixed_effect_visit_table` 第一阶段改为 model coefficient 表：默认 `mmrm.fit`，projection 使用 `model_coefficient_layout`，输出固定效应项 `estimate/se/df/t_value/ci95/p_value`。暂不生成 visit contrast 和 LSMean。
- Report Source 和 canonical safety fixture 已改为：

```tdsl
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
end
```

边界：

- 当前 P0 count summary 的 `total` 列仍是 projection policy 预留，尚未正式展开 denominator/overall 列。
- `population SAFFL` 仍未自动归一成 ADSL denominator；`n_pct` denominator 继续沿用现有执行请求逻辑。
- `visitwise_efficacy_summary` 仍保留既有 `method summary.mean_ci` 主线；这次只补 P0 空洞，不扩展 effect/report/method 到 summary。

## 2026-04-28 Model 主线第一刀：线性回归系数表

设计判断：

- 不直接把 legacy/quiculator 的大模型实现搬进新主线；legacy 的 OLS/ANCOVA/MMRM 代码可以作为数值算法和输出经验来源，但新主线必须先固定合同：
  - model DSL 如何表达公式
  - executor request 如何表达 response / predictors / complete-case policy
  - ResultAtom 如何表达 model term 和 metric
  - BoundTable 如何消费 model term rows
- 第一刀选择普通线性回归系数表，而不是 ANCOVA/LSMean：
  - `lm.fit` 需要数值 response；predictor 先支持 continuous + profile levels 驱动的 categorical treatment coding
  - `model_coefficient_layout` 一行一个 model term
  - 输出 `estimate / se / t_value / p_value`
  - 不涉及 treatment contrast matrix、LSMean/EMMean、协方差结构

已完成：

- 新增 `stats-linear-models`：
  - method: `lm.fit`
  - 普通最小二乘 OLS
  - complete-case 行过滤
  - 输出 `ResultAtomBundle`
  - `result_family = model_estimate`
  - 每个 atom 带 `dimensions = [{ key: "model_term", value: <term> }]`
- 新增 `stats-linear-models-wasm`，前端可通过 `execute_method_json()` 调用。
- TableOut registry 新增：
  - semantic pattern: `model_coefficient_table`
  - projection pattern: `model_coefficient_layout`
- TableOut compiler 支持：
  - `model CHG ~ BASE + TRT01A`
  - response semantic unit 归一为 `CHG`
  - row axis: `model_term`
  - row paths: `Intercept`、`BASE`、`TRT01A=Drug A`、`TRT01A=Drug B`
  - 分类变量由 DatasetProfile `levels` 展开；第一个 level 是 reference，不生成系数行
  - `lm.fit` 只生成一个 fit execution node，而不是每个 term 一次 fit
- 前端 `buildExecutionRequestFromDataset()` 支持 `lm.fit`：
  - 不再从公式/profile 自行判断 predictor 类型
  - 只消费 Rust compile 输出的 `ExecutionResultContract.model_design`
  - 根据 `model_design.predictors[].terms` 从 dataset rows 构造数值 design matrix observations
  - filter 仍从 `ExecutionResultContract.filters` 进入
- ReportShared `ExecutionResultContract` 新增 `model_design`：
  - `response`
  - `intercept`
  - `predictors[].kind = continuous | categorical`
  - `predictors[].reference_level`
  - `predictors[].levels`
  - `predictors[].terms`
  - 这是 Rust/wasm 边界合同，不是 Clarion/UI 计算逻辑。
- DatasetProfile 的 shared TS contract 新增可选 `value_type`：
  - `continuous`
  - `categorical`
  - `boolean`
  - `unknown`
  - 当前 Rust compile 的分类变量展开仍以 DatasetProfile `levels` 为准；`value_type` 先作为数据管理合同的显式方向，避免后续再靠变量名猜测。
- Report Source 的 `Efficacy Tables` 新增：

```tdsl
model CHG ~ BASE + TRT01A
  pattern model_coefficient_table
  use ADEFF
  population EFFFL
  title "Linear Model: Change from Baseline by Baseline and Treatment"
  layout model_coefficient_layout
  method lm.fit
  report estimate, se, ci95, t_value, p_value
end
```

边界：

- 当前只支持数值 response、连续 predictor、以及 Rust `model_design` 驱动的无交互分类 predictor。
- reference level 当前取 DatasetProfile 中第一个 level；后续需要支持 DSL/metadata 显式 reference override。
- 尚未支持 interaction、ANCOVA treatment effect、LSMean/EMMean 和 contrast matrix。
- `population EFFFL` 仍未作为数据过滤执行；后续应和 `where` / DatasetProfile population contract 合并设计。
- `report-wasm` 当前受既有 `figureout-core::svg_static` 类型错误阻塞，`stats-linear-models-wasm` 和 `tableout-wasm` 已能单独构建。

验证：

- `cargo test -p stats-linear-models -p tableout-core`
- `npm --prefix apps/report-web run check`
- `npm run build:web`
- `npm run build:wasm:stats-linear`
- `npm run build:wasm:tableout`

## 2026-04-28 TableOut 架构对照与多级 row path 修正

对照文档：

- `docs/57-dsl-ir-template-architecture.md`
- `docs/58-dsl-v1-pattern-registry-plan.md`
- `docs/59-canonical-table-ir-rust-blueprint.md`

判断：

- 当前主线没有跑偏，仍保持 `DSL -> CanonicalSemanticTable -> CanonicalProjectionTable -> ExecutionPlan -> ResultAtomBundle -> BoundTableV1 -> Render`。
- `row_axes[] / column_axes[] / metric_bundles[] / cell_slots[]` 是正确骨架，能作为复杂多级行列标目的承载层。
- 当前实现还只是 proof slice，不应误判为已经覆盖真实复杂 TFL：
  - 多级行标目的合同方向正确，但缺少 parent/nesting/section policy
  - 多级列标目的合同方向正确，但 compiler 还没有生成通用 `column_axes`
  - `BoundTableV1.column_header_layers` 目前仍主要从 metric bundle 或 contrast metric key 推导，还不是通用 column axis renderer

已推进：

- 修正 `tableout-core` summary projection builder：
  - 多个 row dimensions 现在生成 member 笛卡尔组合 row path
  - 不再退化为“每个维度一个占位 row”
- 新增测试固定：

```text
summary AVAL by REGION, SEX
```

在 profile levels 下生成：

```text
[REGION=North America, SEX=Female]
[REGION=North America, SEX=Male]
[REGION=Europe, SEX=Female]
[REGION=Europe, SEX=Male]
```

并为每个组合生成对应 `cell_slots.expected_result.dimensions` 和 execution node。

架构澄清：

- `summary AVAL by AVISIT, TRT01A` 不应作为 visitwise summary 的推荐写法。
- 按 DSL v1 规划，visit 应是独立语义槽位，例如：

```tdsl
summary AVAL by TRT01A
  visit AVISIT
  layout visit_rows_group_columns
end
```

- `TRT01A` 是分析分组，常见投影是列分组。
- `AVISIT` 是 visit 结构维度，应由 projection pattern 决定进入列层、行层或 page/section，而不是靠 `by` 逗号顺序隐式决定。

下一步：

1. 给 `visit_rows_group_columns` 补独立 fixture 文件，固定 canonical JSON 和 BoundTable JSON。
2. 补 `group_plus_total_columns` 或 `baseline_standard_layout` 的 column axis 展开。
3. 加 `SOC -> PT` 多级行标目 fixture。
4. 把 all-vs-control 的 reference/comparator metric 注入迁入 projection pattern / metric bundle policy。

验证：

- `cargo test -p tableout-core`
- `npm --prefix apps/report-web run check`
- `npm run build:web`
- in-app browser `http://localhost:5174/` 编译后确认：
  - `Reference`
  - `Comparator`
  - `Drug A vs Placebo`
  - `Drug B vs Placebo`
  - `Value (95% CI)`
  - `<0.0001`

## 2026-04-28 ReportRunArtifactV1 与 Clarion 输入收口

已完成：

- 新增 `docs/68-fabric-clarion-report-run-artifact.md`
  - 明确 Fabric = 编排 + 计算 + artifact bind/render + export
  - 明确 Clarion = 展示 + provenance/diagnostics 阅读 + 批注 + change request
  - 明确 `CompileReportResponse` 是 compile IR，不是最终预览产物
  - 明确 `ReportRunArtifactV1` 是 Clarion 的输入合同
- 文档补齐了 review/provenance 设计：
  - cell / mark / paragraph anchors
  - `ReportProvenanceV1`
  - `ReportReviewStateV1`
  - review thread / message / anchor snapshot
  - soft delete 与 audit trail
  - 跨 run/revision 的 thread rebase
- 前端新增 `features/report-run/reportRunArtifact.ts`
  - `ReportRunArtifactV1`
  - `buildReportRunArtifact`
  - 组织 source snapshot、compile response、execution outcomes、artifact tree、diagnostics
- `reportArtifactList`、`markdownPreviewTokenizer`、`pluginResultBinding`、`artifactAnchors` 已从 `clarion-workspace` 移到 `report-run`
- `App` / Fabric run pipeline 现在负责：
  - compile report
  - execute planned plugins
  - 调用 `buildReportRunArtifact`
  - 生成 `reportRun`
- `ClarionWorkspace` 现在只接收 `reportRun`
  - 不再接收 `source`
  - 不再接收 `CompileReportResponse`
  - 不再接收 `pluginResults`
  - 不再接收 `DatasetRegistry`
  - 不再异步 build artifact list
- table 的 `bind_table_json` 调用已进入 report-run pipeline
- figure artifact binding 也已由 report-run pipeline 调用；Clarion 只展示生成后的 `FigureArtifactV1`
- `ReportRunArtifactV1.dataset_snapshot` 已纳入 dataset metadata/profile snapshot
  - `dataset_name`
  - `row_count`
  - `variable_count`
  - `DatasetProfile[]`
  - variable role 与 levels/order
  - 不包含原始 dataset rows

当前边界：

- `ReportRunArtifactV1` 外壳已提升到 shared TS contract，但还没有 Rust contract
- `ReportRunArtifactV1` 已预留 `anchors?: ...`、`provenance?: ...`、`review_state?: ...`，复杂结构暂不填充
- artifact 内部稳定 id 已开始收口：table 使用 `cell.slot_id` / `row_id` / `metric_key` / `atom_id`；figure 使用 `series.key` / `point.x` / `atom_id` / `result_ref`
- figure artifact binding 已由 report-run pipeline 编排并调用 FigureOut wasm；后续应补 FigureOut SVG/static/export renderer，而不是回到 Clarion 计算
- Clarion 暂时不显示 Dataset Registry panel；后续若要显示，应读 `reportRun.dataset_snapshot`，不是读运行时 registry

验证：

- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test`

## 2026-04-28 Baseline Characteristics 第一切片

目标：

- 把 `baseline_characteristics` 从 registry 展示资产推进到可编译、可执行、可绑定的主线 table。
- 参考 legacy 的 `value_type` 思路，但不照搬旧实现：Rust `DatasetProfile / VariableProfile` 也正式携带 `value_type`，用于区分连续、分类、布尔和未知变量。
- 明确 baseline summary 的 compare 是 summary 层的单因素比较能力，不等同于 contrast。contrast 仍负责估计量/CI/p-value 这类比较型结果；baseline compare 后续应作为 `summary.compare` 或 summary policy 增量进入，而不是塞进 `summary.baseline` 的描述统计 executor。

已完成：

- Rust profile 合同新增 `VariableValueType`
  - `continuous`
  - `categorical`
  - `boolean`
  - `unknown`
- `baseline_standard_layout` 现在生成真实 projection：
  - 左侧 `baseline_row` 行轴
  - 连续变量默认展开 `N`、`Mean (SD)`、`Median (Q1, Q3)`、`Min, Max`
  - 分类变量按 profile levels 展开 `<变量> / <level>`
  - 列轴按 `by TRT01A` 展开 treatment levels，并追加 `Overall`
  - cell slot 统一使用 `summary_value`，通过 `baseline_row_id` + group dimension 绑定 ResultAtom
- `stats-summary` 新增 `summary.baseline`
  - 接收 `BaselineSummaryRequest`
  - 连续变量输出描述统计文本值
  - 分类变量输出 `n (%)`
  - `Overall` 按全部组计算
- Fabric run pipeline 继续负责把 dataset rows 转为 wasm request；Clarion 不做计算。
- report source 示例新增 `Baseline Characteristics` 章节。
- DSL parser 正式识别 `stats ...` 行，不再把 baseline 示例自身标成 unknown raw line。

当前边界：

- `stats continuous=... categorical=...` 已是合法 DSL 行，但具体 stats policy 还没有结构化解析；当前 baseline 第一切片使用固定默认行策略。
- `summary.baseline` 只做描述统计，不做组间比较。
- baseline compare 下一步要单独设计：
  - 先基于变量 `value_type`、levels 数量、组数、样本量和期望输出选择方法。
  - 连续变量可进入 t-test / ANOVA / 非参数检验策略。
  - 分类变量可进入 chi-square / Fisher / CMH 等策略。
  - 输出应与 baseline table 的行/列结构对齐，但方法选择、p-value/效应量 atom 由 summary compare policy 负责。

验证：

- `cargo test -p tableout-core -p stats-summary -p report-shared`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- --run`
- `npm run build:wasm:stats-summary`
- `npm run build:wasm:tableout`
- `npm run build:wasm:report`
- `npm run build:web`
- in-app browser `http://localhost:5174/` compile 后确认：
  - `0 warnings`
  - baseline 表出现 `AGE / Mean (SD)`、`SEX / Female`、`Overall`
  - 没有 `Not bound`

补充修正：

- BoundTable 行标目不再直接展示 `semantic_unit:*` 技术路径。
- `semantic_unit:*` 仍保留在 `row_path`、`slot_id`、ResultAtom selector 和 provenance 语义里，用于绑定、追溯和未来 annotation anchor。
- baseline 行展示只消费 `baseline_row` 的展示 label，例如 `AGE / N`、`AGE / Mean (SD)`、`REGION / Asia`。
- 这类清理放在 Rust `bind_table` 层，不放到 Clarion 前端做字符串替换，保证 JSON snapshot、Clarion 和未来 export 使用同一展示合同。

## 2026-04-28 Baseline Summary Compare 第一切片

目标：

- 把 baseline table 的默认单因素 compare 从概念推进到新主线执行链路。
- 明确 compare 仍属于 summary/baseline 的附加推断能力，不进入 contrast 合同。
- 把 `ordinal` 正式纳入 `value_type`，避免把有序多分类和 nominal categorical 混在一起。

已完成：

- TS/Rust profile 合同新增 `ordinal`
  - TS: `continuous | categorical | ordinal | boolean | unknown`
  - Rust: `Continuous / Categorical / Ordinal / Boolean / Unknown`
- `baseline_standard_layout` 新增独立 `P Value` compare 列。
- baseline projection 现在区分两类 slot：
  - treatment/Overall 列只生成 `summary_value`，由 `summary.baseline` 绑定。
  - compare 列只生成 `p_value`，由 `summary.compare` 绑定。
- `summary.compare` 已进入 `stats-summary` wasm，和描述统计放在同一个轻量包内，避免为了 baseline compare 额外拆包。
- Fabric request builder 负责把 dataset rows、变量 `value_type`、变量 levels、treatment levels、`primary_row` 传给 wasm；Clarion 不做计算。
- ResultAtom 输出：
  - `p_value`
  - `effect_size`
  - `method`
  - `statistic`
- BoundTable 默认展示 `p_value`、`method`、`statistic` 三列；`effect_size` 先作为 atom 保留，后续可用于 provenance panel、tooltip 或显式列。
- DSL 新增 `compare_columns`，用于限制 summary compare 展示列：
  - 默认：`p_value, method, statistic`
  - 示例：`compare_columns p_value`
  - 示例：`compare_columns p_value, method`
- DSL compare 开关语义收口：
  - baseline 默认开启 compare，等价于 `compare auto`
  - `compare` 裸语句也解析为 `compare auto`
  - `compare none` 关闭 baseline compare
  - `compare off` / `compare false` / `compare no` 作为关闭别名
  - `compare_columns` 只控制 compare 结果显示哪些列，不负责开关

当前方法选择：

- `continuous`
  - 2 组：`t_test`
  - 多组：`anova`
  - effect size：2 组 Cohen's d，多组 eta-squared
- `categorical` / `boolean`
  - 2x2 且小样本或 expected count < 5：`fisher_exact`
  - 其他：`chi_square`
  - effect size：2x2 phi，其他 Cramer's V
- `ordinal`
  - 2 组：`wilcoxon_rank_sum`
  - 多组：`kruskal_wallis`
  - effect size：2 组 rank-biserial，多组 epsilon-squared
- `unknown`
  - 不自动比较，返回 diagnostic/NA。

展示规则：

- baseline compare 是按变量计算，不是按每个展示行计算。
- 当前用 `primary_row` 控制展示位置：
  - 变量父行显示 compare 结果。
  - 连续变量的 `N`、`Mean (SD)` 等子行不显示 compare。
  - 分类/有序分类变量的 level 子行不显示 compare。
  - 子行返回空文本 atom，避免 `Not bound` 和重复 compare 结果。
- 后续如果 BoundTable 支持 row span，可把 compare 结果视觉上提升成变量级单元格。

补充修正：

- 修复 compare columns 重复展开问题。
- 根因是 `baseline_compare:p_value/method/statistic` 已经是 compare column member，但 `build_cell_slots` 又把全部 compare metric 乘到每个 compare column 上，形成 `3 x 3` 重复列。
- 现在 slot 生成规则改为一一匹配：
  - `baseline_compare:p_value` 只生成 `p_value`
  - `baseline_compare:method` 只生成 `method`
  - `baseline_compare:statistic` 只生成 `statistic`
- 已加测试锁住默认 compare columns 不再产生笛卡尔积。

补充设计：

- `compare none` 从根上关闭 compare：
  - 不生成 `baseline_compare:*` column member
  - 不生成 compare cell slot
  - 不加入 `summary.compare` execution node
  - Clarion 因此不会显示 Compare 列，也不会有隐藏执行成本
- 这样比“前端隐藏列”更干净，符合 Fabric 负责编排/计算、Clarion 只消费 artifact 的边界。

验证：

- `cargo test -p tableout-core -p stats-summary`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- --run`
- `npm run build:wasm:stats-summary`
- `npm run build:wasm:tableout`
- `npm run build:wasm:report`
- `npm run build:web`
- in-app browser `http://localhost:5174/` compile 后确认：
  - baseline 表有独立 `Compare` 列组。
  - 默认二级列为 `P Value`、`Method`、`Statistic`。
  - 变量父行 `AGE`、`SEX`、`REGION` 显示 compare 结果。
  - 子行 `N`、`Mean (SD)`、`Female`、`North America` 等只显示描述统计。
  - 同变量后续展示行为空，不显示 `Not bound`。
  - `0 warnings`。

## 2026-04-28 Baseline 行标目层级化

问题：

- `AGE / Mean (SD)`、`SEX / Female` 这种单列拼接方式在 demo 阶段能看，但不适合作为正式 baseline table 的主展示合同。
- baseline 的 compare 是变量级结果，不是每个展示行自己的结果。旧的“连续变量放到 N 行、分类变量放到第一个 level 行”只是没有变量父行时的临时定位策略。

设计收口：

- `baseline_standard_layout` 的 row path 改成显式父子结构：
  - 父行：`baseline_row:<变量>:variable`
  - 连续变量子行：`baseline_row:<变量>:stat:n|mean_sd|median_q1q3|min_max`
  - 分类/有序/布尔变量子行：`baseline_row:<变量>:level:<level>`
- Rust `BoundTableV1.display.row_header_layout` 对 baseline 行轴输出 `cascade`，Clarion 只消费展示意图，不再猜测字符串。
- `summary.baseline` 正式接受两段式变量父行 id，例如 `AGE:variable`，并为父行生成空文本 `summary_value` atom，避免 BoundTable 出现 `Not bound`。
- `summary.compare` 的 `primary_row` 现在只对变量父行成立：
  - `AGE` 行显示 `p_value / method / statistic`
  - `N`、`Mean (SD)`、`Female`、`North America` 等子行 compare cell 为空

DSL 方向：

- 当前默认策略先固定为层级式 baseline row header，满足真实 TFL 常见阅读方式。
- 后续如果要支持不同篇幅策略，不应在 Clarion 前端硬切，而应进入 projection/display policy：
  - `row_header cascade`：父行独立一行，子行缩进。当前 baseline 默认即此策略。
  - `row_header row_span`：父级变量单元格纵向合并，子行更紧凑。需要 BoundTable 增加 row span 合同后再做。
  - `stats continuous=mean_sd` 或 `stats continuous=median_q1q3`：发表论文式紧凑展示，只保留一个代表统计行。
  - `stats continuous=auto`：未来可由 normality / distribution profile 选择 `Mean (SD)` 或 `Median (Q1, Q3)`，但这需要 dataset/profile 层先有分布诊断快照，不能在 Clarion 临时判断。

验证：

- `cargo test -p tableout-core -p stats-summary`
- `npm --prefix apps/report-web run check`
- `npm run build:wasm:stats-summary`
- `npm run build:wasm:tableout`
- `npm run build:wasm:report`
- `npm run build:web`
- in-app browser `http://localhost:5174/` compile 后确认：
  - `Not bound` 数量为 0。
  - 不再出现 `AGE / Mean (SD)` 这类拼接标签。
  - `AGE` 父行显示 `0.5939 / anova / f=0.524`。
  - `N`、`Mean (SD)`、`Female`、`North America` 子行不重复显示 compare。

## 2026-04-28 BoundTable 多级行标目通用化

问题：

- visitwise summary 也出现了 `AVAL / Baseline`、`CHG / Week 4` 这类 slash 拼接行标目。
- 这和 baseline 的问题同源：projection 已经有多级 row axes，但 BoundTable/Clarion 没有统一表达“父行 + 子行缩进”的展示意图。

设计收口：

- `BoundTableV1.display.row_header_layout` 现在由 Rust 侧统一判定：
  - 任意多级 `row_axes.len() > 1` 默认走 `cascade`。
  - 单级但语义上层级化的 `baseline_row`、`system_organ_class`、`preferred_term` 仍走 `cascade`。
  - 单级普通表继续走 `inline`。
- BoundTable bind 层新增 synthetic section row：
  - 如果某个 cascade 子行是 `["AVAL", "Baseline"]`，但 artifact 中没有 `["AVAL"]` 父行，绑定层会插入 `section:AVAL`。
  - 这个 section row 的 value cell 是空文本 bound cell，不参与统计执行，也不会出现 `Not bound`。
  - 如果 projection 本来已经有父行，例如 baseline 的 `AGE` 父行，则不会重复插入。
- 这解决的是 artifact 层结构，不是 Clarion 前端字符串替换；后续 Word/PDF export 会消费同一个 BoundTable JSON。

效果：

```text
AVAL
  Baseline
  Week 4
  Week 8
CHG
  Baseline
  Week 4
  Week 8
```

边界：

- synthetic section row 当前只负责层级视觉结构，不承载统计汇总。
- 对 SOC/PT 表，真正的 SOC subject-level 汇总仍应由 AE executor 输出父行统计 atom；synthetic row 只是防止没有父行时退回 slash 拼接。
- 后续如果需要更紧凑的期刊风格或 row-span，应扩展 BoundTable display policy，而不是在 Clarion 里按 pattern 特判。

验证：

- `cargo test -p tableout-core -p stats-summary`
- `npm --prefix apps/report-web run check`
- `npm run build:wasm:tableout`
- `npm run build:wasm:report`
- `npm run build:web`
- in-app browser `http://localhost:5174/` compile 后确认：
  - `Observed Value by Visit` 不再出现 `AVAL / Baseline`。
  - 表体显示 `AVAL` 父行、各 visit 子行、`CHG` 父行、各 visit 子行。
  - `Not bound` 数量为 0。

## 2026-04-29 row_header 展示覆盖语法

问题：

- 多级 `row_axes` 默认 `cascade` 是合适默认值，但不是所有表都应该强制层级展示。
- 有些紧凑表或探索表更适合 `AVAL / Baseline`、`AVAL / Week 4` 这种 inline/slash 展示。

语法决策：

- 推荐 DSL：

```tdsl
row_header inline
row_header cascade
```

- 兼容极简布尔别名：

```tdsl
row_cascade = false
row_cascade = true
```

- `row_header inline` 比 `row_cascade = false` 更适合作为主语法，因为它能自然扩展到后续 `row_header row_span` 等展示策略。

实现：

- `TableDslDocument` 新增 `row_header_layout`。
- `CanonicalTableProjection` 新增可选 `row_header_layout`，这是 compile artifact 合同的一部分。
- `BoundTableV1.display.row_header_layout` 优先消费 canonical override；没有 override 时才使用默认推断：
  - 多级 row axes 默认 cascade。
  - `baseline_row`、`system_organ_class`、`preferred_term` 默认 cascade。
  - 其他默认 inline。
- Report Source 的 `Observed Value by Visit` 示例已加入 `row_header inline`，用于演示平铺输出。

验证：

- `cargo test -p tableout-core -p stats-summary`
- `npm --prefix apps/report-web run check`
- `npm run build:wasm:tableout`
- `npm run build:wasm:report`
- `npm run build:web`
- in-app browser `http://localhost:5174/` compile 后确认：
  - `Observed Value by Visit` 出现 `AVAL / Baseline`。
  - `Not bound` 数量为 0。

## 2026-04-28 KM 曲线 v1 第一切片

设计收口：

- 第一刀先做纯 KM 曲线；第二刀已追加 risk table panel，仍保持同一份 `FigureArtifactV1` 合同。
- `km_curve` 现在使用 `survival.km` 执行节点，归属新包 `stats-survival / stats-survival-wasm`。
- DSL 最小写法：

```tdsl
figure survival by AVAL
  pattern km_curve
  use ADTTE
  population SAFFL
  event CNSR
  series TRT01A
  stat km_survival
  layer step
  layer censor
end
```

合同：

- `AVAL` 是时间轴。
- `event CNSR` 使用 ADaM TTE 约定：`CNSR = 0` 为事件，非 0 为删失。
- `survival.km` 输出：
  - `survival` atoms：step curve 节点。
  - `censor` atoms：删失点，value 为删失时点对应的 KM 曲线高度。
- `FigureArtifactV1.layer_plan` 新增：
  - `step_layer`
  - `censor_layer`
- SVG/static renderer 新增：
  - `km-step`
  - `km-censor`
  - survival y 轴固定 0 到 1。

已完成：

- 新增 demo `ADTTE` 数据集。
- sample report 新增 `Time-to-Event / Kaplan-Meier Curve` block。
- FigureOut registry 的 `km_curve` 默认 layer 收口为 `step + censor`，risk table 保留为允许 layer/后续 layout 能力。
- 前端 execution request builder 可从 `figure survival by AVAL + event CNSR + series TRT01A` 构造 KM 请求。
- 浏览器 wasm executor 已接入 `stats-survival`。

边界：

- 暂无 Greenwood CI。
- risk table v1 只支持指定时间点的 Number at risk，不支持事件数/删失数扩展行。
- 暂无 log-rank / median survival / Cox。
- 当前 event 规则固定为 ADaM CNSR convention，后续可扩展 `event CNSR value=0` 或 `event EVENTFL value=Y`。

KM 曲线末端删失修正：

- 问题：`survival.km` v1 只在事件时点输出 `survival` atoms，在删失时点只输出 `censor` atoms。SVG step curve 只消费 `survival` atoms，因此如果某组最后一个或多个观察时点是删失，曲线会停在最后事件时点，删失标记显示成孤立竖线。
- 合同修正：`survival` atoms 必须覆盖每个 distinct observed time。事件时点更新 survival，删失时点 survival 保持不变；`censor` atom 只是该时点的附加 mark。
- 这样 renderer 不需要推断或补线，后续 SVG/PDF/Canvas 和 risk table 都消费同一套 KM 支撑点。
- 新增单测 `extends_curve_to_last_censor_time`，固定末端删失时 step curve 支撑点必须延伸到最后删失时间。

KM + risk table 复合 panel：

- 复合图不再靠 renderer 临时拼接。`FigureArtifactV1` 新增 `panels[]`，作为 renderer-neutral 的内部面板合同。
- 第一类 panel 是 `kind = risk_table`：
  - DSL 使用 `panel risk_table times=0,5,10,15,20`。
  - compile 后进入 `RenderSpec.panels[]`。
  - report-run 构造 `survival.km` request 时把 times 传给统计包。
  - `survival.km` 输出 `risk_table_n` atoms。
  - `bind_figure_json` 把这些 atoms 绑定成 `FigurePanelV1`，保留 atom/result provenance。
  - SVG/static renderer 在主 KM 曲线下方绘制 Number at risk，并按主图 x scale 对齐列。
- 这个合同也预留给后续 `forest + table panel` 和 facet：复合布局应优先扩展 `panels[]` 的 kind/layout，不把 TableOut artifact 直接嵌进 Figure renderer。

布局修正：

- risk table 的标题不再挤在左边距右对齐，改为在 panel 内左对齐显示，避免 `Number at risk` 被裁切。

## 2026-04-29 生存分析推断能力第一切片

设计收口：

- 生存分析暂时不拆成多个小 wasm 包，统一放在 `stats-survival / stats-survival-wasm`。KM、median survival、log-rank、Cox PH 都共享 time/event/strata/model 语义，放在一个常用 survival 包里更内聚；Report/Fabric 仍按 method key 按需加载，不进入基础 summary/hypothesis 包。
- method key 使用：
  - `survival.km`：KM 曲线、删失点、risk table 和 group-level median survival。
  - `survival.logrank`：整体组间 log-rank 检验。
  - `cox_ph.fit`：Cox PH 模型，输出 HR 和模型诊断需要的系数 atoms。
- event 口径继续沿用 ADaM TTE demo 默认：`CNSR = 0` 表示事件，非 0 表示删失。后续如果接入真实 study registry，应把 `event value` 明确纳入 Dataset/Profile 或 block-level event mapping，而不是靠变量名推断。

已完成：

- `survival.km` 增加 group-level `median_survival` atom。这个 atom 不急着画进 KM 图，但已经进入 Artifact JSON / diagnostics / future TableOut survival summary 的稳定结果来源。
- 新增 `survival.logrank` executor：
  - 输入复用 `KmObservation`，按 dimensions 形成 strata。
  - 输出 `p_value`、`statistic`、`df`、`method` atoms。
  - p 值使用 wasm 友好的确定性近似，避免为了一个 survival 包引入会触发 `getrandom` wasm 配置问题的重依赖。
- 新增 `cox_ph.fit` executor：
  - 输入为 time/event/predictors 的已编码设计矩阵。
  - 输出 `hazard_ratio`、`hazard_ratio_ci95`、`beta`、`se`、`z_value`、`p_value` atoms。
  - 分类变量编码不在 stats 包里做，仍由 Fabric/App 的 Dataset/Profile 绑定层构造，这样 stats 包只关心数值设计矩阵。
- `stats-survival-wasm` manifest 同步暴露三类方法；Report Web plugin registry 和 TableOut plugin registry 都已注册 `survival.logrank`、`cox_ph.fit`。
- TableOut `model_coefficient_table` 接入 Cox PH model 表：
  - DSL 使用 `model AVAL ~ TRT01A` + `method cox_ph.fit` + `event CNSR`。
  - `event` 是 Cox PH 的 method-aware 必填项，缺失时编译期报错。
  - Cox PH 没有截距项，`model_coefficient_layout` 对 `cox_ph.fit` 不生成 `Intercept` row，避免产生不可绑定 cell。
  - 默认 Cox PH report items 为 `beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value`。
  - Report Source 的 `# Survival Analysis` 章节新增 `Cox PH Model Coefficients` TableOut 示例，FigureOut 的 `forest_plot_with_cox` 可继续消费同类 HR atoms。
- FigureOut 新增 `forest_plot_with_cox` pattern，并在 Report Source DSL 示例中加入 Cox HR forest plot：

```tdsl
figure hazard_ratio by model_term
  pattern forest_plot_with_cox
  use ADTTE
  population SAFFL
  event CNSR
  model AVAL ~ TRT01A
  stat model_ci
  layer point
  layer errorbar hazard_ratio_ci95
  layer vline x=1
end
```

边界：

- Cox v1 是基础 PH 模型；暂不支持 time-varying covariate、stratified Cox、robust sandwich variance、PH assumption diagnostics。
- log-rank 目前是整体比较；尚未做 pairwise log-rank、多重校正或 stratified log-rank。
- TableOut 已能识别 survival 方法并生成正确 loading hint；完整 survival summary table 的 semantic/projection/layout 还未定稿，下一步应单独设计 `survival_summary` 或 `time_to_event_summary` pattern，再让它消费 `median_survival`、`survival.logrank` 和必要的 KM quantile atoms。

## 2026-04-29 Time-to-Event Summary Table v1

规划边界：

- `time_to_event_summary` 归入 TableOut summary 主线，语义是“按组描述 time-to-event endpoint”。它不是简单 median survival 表，默认应覆盖样本量、事件数、随访暴露时间和 KM median survival。
- 生存比较不塞进 summary：后续应单独做 survival contrast pattern，例如 log-rank 的 overall / pairwise / stratified 比较，消费 `survival.logrank`。
- Cox PH 属于 model 主线：`cox_ph.fit` 继续和 `lm.fit`、`logistic.fit` 一样走 model coefficient / forest plot 链路，TableOut model 表和 FigureOut forest 都消费同一批 HR atoms；Cox 表不生成截距项，默认展示 beta/SE/z/HR/HR CI/P。
- median survival 95% CI 使用 Brookmeyer-Crowley 思路：先用 Greenwood 方差构造 KM log-log 置信带，再反推 survival=0.5 的时间区间。这是 TTE summary 中比普通正态近似更自然的默认选择，且和 KM 曲线 CI 同源。

实现：

- 新增 TableOut semantic pattern `time_to_event_summary`：

```tdsl
summary AVAL by TRT01A
  pattern time_to_event_summary
  use ADTTE
  population SAFFL
  event CNSR
  method survival.km
  report n, event_n, followup_total, followup_mean, followup_median, median_survival, median_survival_ci95
end
```

- 新增 projection pattern `time_to_event_summary_layout`：
  - 行：analysis variable / endpoint。
  - 列：treatment -> metric。
  - metric bundle 默认：`n`、`event_n`、`followup_total`、`followup_mean`、`followup_median`、`median_survival`、`median_survival_ci95`。
- TableOut DSL 增加 `event` 语句并进入 compile document；Fabric/App 侧 table execution request builder 用它构造 `survival.km` request。
- TableOut plugin registry 增加 `survival.km`，并继续把 `stats-survival` wasm export 固定为 `execute_method_json`。
- `survival.km` 对 median 未达到的组也输出 `median_survival = "Not reached"` atom，避免 BoundTable 出现 `Not bound`。这比让前端猜测更清楚，后续 formatter 可以按 study/template 改为 `NE`、`NR` 或 footnote。
- `survival.km` 现在同时输出 group-level summary atoms：
  - `n`：进入 KM 的可用 time/event 记录数。
  - `event_n` / `censor_n`：事件数和删失数。
  - `followup_total` / `followup_mean` / `followup_median`：观察随访时间的合计、均值、中位数。
  - `median_survival`：KM median；未达到时文本为 `Not reached`。
  - `median_survival_ci95`：Brookmeyer-Crowley / log-log KM CI；未估计的一侧显示 `NE`。
- DSL 策略：
  - 默认 `report` 可省略，由 pattern 输出上述默认 bundle。
  - 用户可用 `report median_survival, median_survival_ci95` 做极简 survival summary。
  - 随访时间相关指标作为一组默认报告，但仍是普通 report items；后续如需要更短语法，可加 `followup none|basic|full`，当前先不引入额外 DSL 分支。

## 2026-04-29 Time-to-Event Contrast Table v1

设计收口：

- 生存比较不混进 `time_to_event_summary`，单独注册 `time_to_event_contrast`。它仍然是 TableOut `contrast` 主线，但和疗效均值 contrast 不同，默认比较是多组 overall log-rank，不要求 reference。
- DSL 使用明确 compare family：
  - `compare overall`：三组或多组输出一个整体 log-rank p 值。
  - `compare all_vs_control reference "Placebo"`：输出每个 active arm vs control 的 log-rank 行。
  - `compare pairwise`：输出所有两两 log-rank 行。
  - 后续 `compare stratified overall strata ...`：可扩展为分层 log-rank。
- 默认表形是“组间基本描述 + 比较结果”：
  - `compare overall`：各 treatment 下面输出 `n`、`event_n`、`median_survival`、`median_survival_ci95`。
  - `compare all_vs_control` / `compare pairwise`：每个 comparison row 下输出 `Reference`、`Comparator` 两组描述列，避免把所有 treatment levels 横铺后产生非本行 arm 的空绑定。
  - 右侧 `Compare` 下面：`method`、`statistic`、`p_value`。
- `compare_columns` 控制 Compare 区显示项；`report` 控制各组描述项。

DSL：

```tdsl
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare overall
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
```

Control / pairwise 示例：

```tdsl
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare all_vs_control reference "Placebo"
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end

contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare pairwise
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
```

实现：

- 新增 semantic pattern `time_to_event_contrast`。
- 新增 projection pattern `time_to_event_contrast_layout`：
  - 行：analysis variable / endpoint。
  - 列：treatment 描述列 + `Compare` 推断列。
- Compile 时 `time_to_event_contrast` 自动需要两个执行方法：
  - `survival.km`：为每个 treatment 组输出描述 atoms。
  - `survival.logrank`：对所有 treatment strata 做 overall log-rank。
- cell slot 绑定规则：
  - treatment 列的 `n/event_n/median_survival/median_survival_ci95` 绑定 `survival.km`，带 treatment dimension。
  - `Compare` 列的 `method/statistic/p_value` 绑定 `survival.logrank`，不带 treatment dimension。
- 对 all-vs-control / pairwise，row axis 改为 comparison rows，column axis 使用 `Reference / Comparator / Compare`，描述 slots 由 comparison row 解析出实际 treatment value；`survival.logrank` request 按 comparison_id 过滤到对应两组。
- Report Source 的 `# Survival Analysis` 章节新增三类 contrast 示例：overall log-rank、all-vs-control log-rank、pairwise log-rank。
- Report Source DSL 重排出单独 `# Survival Analysis` 章节；KM 曲线、Cox HR forest 和 time-to-event summary 示例都放在该章节。
- x 轴标题在存在 risk table panel 时下移到 panel 下方，视觉顺序为主图 tick label、risk table、x-axis label。
- risk table 不再重复渲染无标签的时间 header 行，时间列直接共享主图横坐标。
- 多 treatment KM risk table 自动在最后增加 `Overall` 汇总行；当前不增加事件数/死亡数行，避免把 Number at risk panel 变成未设计完整的事件汇总表。
- bottom layout 改为按实际 panel stack 反推主图高度：`risk table title + rows + x-axis label + bottom padding` 累加决定底部保留空间，不再先固定扣一块过大的 panel 区域。

## 2026-04-29 KM Greenwood CI 第一切片

设计收口：

- Greenwood CI 属于 `survival.km` 的自然输出，不走 `summary.mean_ci`。
- 统计 atom 使用 KM 专属 metric：`survival_ci95`。
- DSL 可以写：

```tdsl
layer ribbon ci95
layer step
layer censor
panel risk_table times=0,5,10,15,20
```

合同：

- `survival.km` 对每个 KM 支撑时点输出：
  - `survival`
  - `survival_ci95`
  - `censor`，仅删失时点
  - `risk_table_n`，仅请求的 risk table 时间点
- `survival_ci95` 是 interval atom：
  - `value = Missing`
  - components 包含 `lower / upper`
  - components 也保留 `greenwood_sum / n_risk / n_event / n_censor`
- CI 方法使用 Greenwood 方差 + log-log transform，边界裁剪到 `[0, 1]`。
- `FigureArtifactV1` 不新增新结构；绑定层把 `survival_ci95` 绑定为 survival point 的 `interval.axis = y`。
- SVG/static renderer 新增 `km-ci-band`，绘制阶梯形 confidence band，不使用普通连续 ribbon。

当前边界：

- CI level 固定为 95%。
- 还没有 Hall-Wellner / equal precision bands。
- 还没有把 median survival、log-rank、Cox 接入。

## 2026-04-29 复合 Forest Plot 第一切片

设计收口：

- 复合 forest 继续沿用 `FigureArtifactV1.panels[]`，不把完整 TableOut artifact 嵌进 Figure renderer。
- v1 新增 `kind = data_table` 的 figure 内部 panel：
  - `placement = left`
  - `region = left_table`
  - rows 按 forest plot 的 categorical y row 对齐
  - columns 默认派生为 `Term / Estimate 或 OR / 95% CI 或 OR 95% CI / P Value`
- DSL 保持简洁，不要求用户额外写 panel：

```tdsl
figure estimate by model_term
  pattern forest_plot_with_lm
  use ADEFF
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
end
```

绑定规则：

- forest 主图仍消费同一批 inference/model atoms：
  - point metric：`estimate`、`odds_ratio` 等
  - interval metric：`ci95`、`odds_ratio_ci95` 等
  - side table 额外消费 `p_value`
- `forest_plot_with_lm / forest_plot_with_logistic` 的前端 request builder 默认追加 `p_value` metric，保证直接从原始数据建模出图时也能生成左表。
- `forest_plot_from_model` 若来源 table/model result 已包含 `p_value`，左表自动展示；没有则留空，不重新计算。

布局规则：

- 左侧 data table 参与 plot area 计算；forest 主图从左表之后开始。
- 2026-04-29 第二轮收紧为三栏 composite forest 模型：
  - `region = left_table`：左侧明细表，承载 term / estimate / CI / p-value 等逐行文本。
  - `region = plot`：中间 forest plot 主图，当前不作为显式 panel 存储，由 `series + layer_plan` 渲染。
  - `region = right_table`：右侧轻量表，预留给 interaction p-value、p-for-trend、subgroup p-value 等按同一 row 对齐的列。
- `placement` 只表达相对方位，`region` 表达复合图里的语义角色；renderer 优先使用 `region`，再兼容 `placement`。
- 有 `left_table` 时，forest 不再绘制 y-axis 纵线、row tick 和重复 row label；row 语义由左表负责。
- forest plot 区域按中心窄条处理，避免主图吞掉表格空间；左表字体上调，视觉目标更接近“表格 + 小型 forest 图”。
- forest 复合图不再用外层 SVG 高度均分 row。renderer 在 layout 层采用 table-like row height，默认每行 24px，并根据 forest row count 反推 SVG 高度；用户选择 `Tall` 时只把 forest row height 提高到 30px，不强行拉成普通图的 4:3 画布。
- forest 中间 plot 宽度继续收窄，带左表时默认上限 220px；主图不是信息表面积主体，而是表格中的 CI 可视化列。
- forest 的 SVG 画布宽度也按 `left_table + plot + optional right_table` 反推；没有 `right_table` 时不再保留固定 4:3 画布右侧空白。
- forest x 轴 label 移到 plot 顶部，与左表 column header 同一水平线和字体；优先显示左表 CI 列名，例如 OR 图显示 `OR 95% CI`，estimate 图显示 `95% CI`。
- log forest 的 x 轴刻度只用 10 的幂作为主刻度候选，再按像素最小间距过滤，避免 `0.10 0.20 0.50 ...` 这类标签在窄 plot 中重叠。
- `P Value` 列只有在绑定到至少一个非空 p-value atom 时才展示；来源数据没有 p-value 时不保留空列。
- 当前实现左表 + 中间 forest plot；renderer 也支持读取第二个 `data_table` panel：`region = right_table`，继续按同一 y row 对齐，用于后续 interaction p-value、p-for-trend、subgroup p-value 等列。
- Demo 新增 `ADINFEROR` 和 `fig-subgroup-or-forest`，用于查看常见亚组 OR forest：数据集直接提供 `odds_ratio / odds_ratio_ci_low / odds_ratio_ci_high / p_value`，`figure.inference_dataset` 转为 inference atoms 后由 FigureOut 绑定。

亚组 forest 的 P 值合同：

- 左侧 `P Value` 是每个 row / subgroup level 内的估计检验 P 值，metric 为 `p_value`。
- 右侧 `Interaction P` 是 subgroup variable 层面的交互效应 P 值，metric 为 `p_interaction`，由 `region = right_table` 的第二个 `data_table` panel 渲染。
- `Overall` 默认不应承担 interaction P；如果保留 Overall，`p_interaction` 留空。
- DSL 新增：

```tdsl
overall exclude
overall include
```

- 示例 `fig-subgroup-or-forest` 使用 `overall exclude`，避免亚组 forest 默认混入总体行。用户确实需要总体行时可写 `overall include`。

统计侧后续实现方向：

- 预计算 ADINFER/ADINFEROR：直接提供 `p_interaction` 列，`figure.inference_dataset` 转为 inference atom。
- 原始数据建模：线性模型可拟合 `outcome ~ treatment + subgroup + treatment:subgroup + covariates`，取交互项整体或特定交互项 P 值输出为 `p_interaction`；logistic/cox 同理分别走 logistic/Cox 的 interaction term 检验。FigureOut 不在 renderer 内重算交互效应，只消费 stats/model executor 输出的 `p_interaction` atom。

## 2026-04-29 Figure model interaction P 第一切片

实现：

- `forest_plot_with_lm / forest_plot_with_logistic` 的前端 request builder 支持模型公式中的交互写法：
  - `A * B` 展开为 `A + B + A:B`。
  - `A:B` 只加入交互项，不自动加入主效应。
- 分类变量交互按 dummy columns 展开，例如 `TRT01A * SEX` 会生成：
  - `TRT01A=Drug A`
  - `TRT01A=Drug B`
  - `SEX=Female`
  - `TRT01A=Drug A:SEX=Female`
  - `TRT01A=Drug B:SEX=Female`
- `stats-linear-models` manifest 和 executor 增加 `p_interaction`：
  - 按交互块输出，而不是按单个 dummy coefficient 输出。
  - 交互块根据 predictor term 自动归并，例如 `TRT01A=Drug A:REGION=EU` 和 `TRT01A=Drug A:REGION=US` 归为 `TRT01A:REGION`。
  - `lm.fit` 使用 full vs reduced partial F test；reduced model 删除该交互块所有列。
  - `logistic.fit` 使用同一交互块的多 df Wald chi-square test。
  - atom components 携带 `df_num`，OLS 额外携带 `df_den`；`test` 标明 `partial_f_full_vs_reduced` 或 `wald_chi_square`。
- Demo 的 raw-data forest 示例已改为：

```tdsl
model CHG ~ BASE + TRT01A * SEX
model RESP ~ BASE + TRT01A * SEX
```

补充修正：

- 2026-04-30 取消“包含 `:` 的 coefficient p 直接当 `p_interaction`”的旧语义。
- `p_value` 仍保留单个 coefficient 层面的 t/Wald 检验；`p_interaction` 现在是模型级交互块检验，供 subgroup forest right panel 消费。
- logistic 当前先采用多 df Wald chi-square；如果后续需要严格 LRT，可在同一交互块接口下增加 full/reduced log-likelihood 比较，不影响 atom contract。

边界：

- v1 没有做多级 subgroup indentation / section header / spanning row。
- v1 没有自动派生右侧 panel 的数据来源；合同和 renderer 已通过 `region = right_table` 预留。
- v1 的列集是默认派生，后续可以给 DSL 增加简洁控制，例如 `panel data_table columns=term,estimate_ci,p_value`。

## 2026-04-30 Forest plot v2 table-like subgroup rows

目标：

- 面向临床亚组分析 forest plot，把原来的 “row label + forest + interaction P” 提升为更正式的 table-like 结构。
- 第一版不重算统计模型，只增强 Figure artifact / renderer 对已有 inference/model atoms 的消费。

合同扩展：

- `FigurePanelRowV1` 增加：
  - `row_kind = section | data`：区分 subgroup header / 普通数据行。
  - `indent_level`：数据行缩进，当前 subgroup level 默认缩进 1。
- `figure.inference_dataset` 对预计算 forest 数据会额外透传这些字段为 atom dimensions：
  - `subgroup_var`
  - `subgroup_level`
  - `subgroup`
  - `comparison_label`
- 如果预计算数据提供 `n`，执行层会输出 `metric_key = n` 的 inference atom；forest 左表自动增加 `N` 列。

绑定规则：

- 左表第一列在有 `subgroup_var` 时显示为 `Subgroup`，否则仍是 `Term`。
- 同一 `subgroup_var` 下自动插入 section row，例如 `Sex`、`Age group`。
- 数据行的 label 会去掉 `subgroup_level: ` 前缀，例如 `Female: Drug A vs Placebo` 在 `Sex / Female` 下显示为 `Drug A vs Placebo`。
- `p_interaction` 优先显示在 subgroup section row 右侧，而不是随便落在某个 subgroup level 数据行上；如果来源只有 row-level p_interaction，绑定层会把同一 section 下第一个可用值提升到 header 行。

Renderer：

- forest table renderer 消费 `row_kind / indent_level`：
  - section row 使用加粗样式和分隔线。
  - data row 按 `indent_level` 做左侧缩进。
- forest 主图的 y row domain 优先来自左表 rows，因此 section row 会占据垂直空间，但没有 point/CI；数据点仍与对应数据行对齐。

Demo：

- `ADINFEROR` 增加 `subgroup_var / subgroup_level / n`。
- `fig-subgroup-or-forest` 继续使用 `forest_plot_from_table + ADINFEROR + odds_ratio_ci95`。

边界：

- 第一版的 `N` 是单一总 N；后续可扩展为 `N Ref / N Cmp` 或 event/N 组合列。
- 多层嵌套 subgroup 目前只实现一层 section + level 缩进；更深层级需要扩展 `section_path` 或 row hierarchy contract。

## 2026-04-29 Forest SVG size preset 合同修正

问题：

- 普通图和 KM 图直接使用 `SvgRenderOptions.width/height`，所以 4:3 / Wide / Tall 的效果明显。
- forest 图为了避免“表格 + 窄 forest plot”右侧留出大空白，在 renderer 内部做了 compact sizing：按左表、plot、右表和行数反推 SVG 画布尺寸。
- 这个 compact sizing 之前没有消费前端传入的 size preset，导致部分 forest 图点击 4:3 / Wide / Tall 后视觉变化很弱；这不是复合图的天然缺陷，而是 layout 合同缺少“preset 语义”。

修正：

- `SvgRenderOptions` 新增可选 `size_preset`，由 Clarion 的 SVG preview 传入。
- 普通图继续按 `width/height` 渲染。
- forest 图仍保持 content-driven compact 画布，避免重新出现右侧大空白，但会消费 preset：
  - `standard`：左表 + 中间 forest plot 维持 table-like 紧凑默认；带左表时 plot 上限仍为 220px。
  - 如果没有右表，缺失的右表空间优先补给左表，左表宽度额外增加 80px，并放宽 label 列上限，避免整张图因为少一列 right table 而视觉上小一圈。
  - `wide`：增加 forest plot column 上限；带左表时上限 300px，不带左表时上限 460px。
  - `tall`：行高从 24px 提高到 30px，适合行数较多的 forest / subgroup forest。
- 这样 `forest_plot_from_table`、`forest_plot_from_model`、`forest_plot_with_lm/logistic/cox` 和 subgroup composite forest 使用同一套规则；组合图没有单独缺陷，只是不能把 table-like forest 强行拉成普通连续图的固定 4:3 画布。
- 2026-04-30 再修正：没有 right table 时，旧 compact width 会接近 `left_table + 220px plot + 28px`，整体看起来比普通图小一圈；现在无右表时把剩余空间优先给左表而不是放大 CI 区，保持 forest column 的阅读密度。

## 2026-04-29 Figure facet grid 第一切片

现状判断：

- KM + number at risk 已经走 `FigureArtifactV1.panels[]` 的 bottom panel；后续可继续扩展 Greenwood band、median/log-rank 标注，但不阻塞 facet。
- table + forest 已经形成 left table / plot / right table 的三栏 composite forest；后续可做 subgroup indentation、section header、右表整体 interaction P，但不阻塞 facet。
- facet 与 panel 不是同一类东西：
  - `panel` 是同一个 figure 内部的辅助组件，例如 risk table、forest 左/右 data table。
  - `facet` 是把同一种 plot 按维度拆成 small multiples，应该共享同一份 `FigureArtifactV1` 和同一 renderer。

合同：

- `FigureArtifactV1` 新增可选 `facets[]`：
  - `key`：稳定 facet key，例如 `USUBJID=BE01`。
  - `label`：面板标题，单维 facet 默认使用 level value。
  - `dimensions`：facet 对应的 ResultAtom dimensions。
- `FigurePointV1.result_ref.dimensions` 继续作为 point 与 facet 关联的来源，不在 renderer 里回读 dataset。
- SVG/static renderer v1 对非 forest 图支持 facet grid：
  - 当前使用共享 x/y scale，保证 PK/BE 个体曲线可比较。
  - row/column grid 由 facet 数量自动推断；>4 个 facet 默认三列。
  - KM/forest 先不走 facet grid，继续使用 panel/composite 专属布局。

BE PK demo：

```tdsl
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPKBE
  population PKFL
  title "BE Subject-Period Concentration-Time Profiles"
  series PERIOD
  color FORMULATION
  facet USUBJID
  layer line
  layer point
end
```

解释：

- `facet USUBJID`：每个受试者一个小面板。
- `series PERIOD`：同一受试者内 Period 1 / Period 2 两条曲线。
- `color FORMULATION`：曲线按 Test / Reference 着色。

边界：

- v1 只覆盖非 forest 的 SVG/static facet grid，优先服务 PK/BE subject profiles。
- summary facet 的 atom 绑定还需要避免 `x + series` 聚合键跨 facet 碰撞；当前第一切片主要走 `figure.identity` 原始观测点。
- 后续需要 DSL 控制项，例如 `facet USUBJID columns=4`、`facet PERIOD by FORMULATION` 或 `facet wrap USUBJID ncol=4`。

## 2026-04-29 Figure facet grid 第二切片

问题：

- 8 个 BE subject facet 在 4:3 固定画布中被压成很小的 panel，标题、坐标轴 label、tick label 和曲线互相抢空间。
- facet 内部重复渲染 `TIME` / `AVAL` 和完整 tick label，会让 small multiples 变成很多小坐标轴而不是一组可比较曲线。
- `facet USUBJID` 只覆盖“每个 subject 一个 panel”，还缺少常见 BE 查看方式：行=制剂、列=周期，panel 内每条线=受试者。

修正：

- facet 图的有效画布高度改为 content-driven：
  - 多于 4 个 facet 时，标准 4:3 不再强行保持 520px 高度，而是按 facet 行数给出最低 panel 高度。
  - `Tall` 继续提供更舒展的 panel 高度。
- facet axes 独立于普通 axes：
  - 只有每列最底部 panel 显示 x tick 和 x label。
  - 只有每行最左侧 panel 显示 y tick 和 y label。
  - facet tick 字体更小，并按像素间距过滤线性 x tick，避免 `0/5/10/15/20/25` 在窄 panel 中挤压。
- facet marks 更轻：
  - line stroke 约为普通图的 70%。
  - point radius 约为普通图的 72%。
- 单维 facet 的 panel title 缩小并靠近 panel 顶部，避免和上一行 x-axis label 互相干扰。
- DSL 支持二维 facet 简写：

```tdsl
facet FORMULATION by PERIOD
```

语义：

- `facet A`：facet wrap，按 A 的 level 自动排网格。
- `facet A by B`：二维 grid，A 是行，B 是列。

新增 BE demo：

```tdsl
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPKBE
  population PKFL
  title "BE Concentration-Time Profiles by Formulation and Period"
  series USUBJID
  color TRTSEQ
  facet FORMULATION by PERIOD
  layer line
  layer point
end
```

边界：

- v2 仍不提供 `ncol/nrow` 显式控制，后续需要扩展 DSL：`facet wrap USUBJID ncol=4`。
- 二维 facet 当前按 dimension value 自然排序；如果 dataset profile 给出 level order，后续应接入 profile order。

## 2026-04-29 Figure facet axis 第二轮修正

问题：

- facet wrap 不是完整矩阵时，不能只按“最后一行”显示 x 轴。比如 8 个 subject、3 列布局时，第 3 列最后一个实际 panel 是 BE06，不是空白的第 3 行第 3 列；BE06 下方也应该显示 x tick 和 x label。
- x tick 过滤不能用固定像素阈值粗暴减少。panel 足够宽、标签不会重叠时，应保留完整 tick；只有标签接近重叠时才逐步减少。

修正：

- facet wrap 先计算每一列最后一个实际占用的 row，只在该 panel 显示 x tick / x label。
- 二维 facet 也按每列实际存在的最后 panel 计算，避免缺失 cell 时轴标签消失。
- 线性 x tick compact 规则改为基于标签宽度：
  - 用 tick label 字符数估算文本宽度。
  - 标签之间保留 6px 安全间距。
  - 能放下全部 tick 时不删；放不下时用稳定的贪心策略跳过会碰撞的标签。
- 新增 renderer 单测固定 8 facet / 3 列时应出现 3 个 `TIME` x-axis label。

## 2026-04-29 Figure facet style domain 修正

问题：

- facet renderer 在每个 panel 内过滤 series 后，用局部 series/style domain 重新分配颜色。
- 对 `series USUBJID + color TRTSEQ + facet FORMULATION by PERIOD` 这类 BE 图，某些 panel 只包含 `RT` 或只包含 `TR`，局部 domain 会把当前唯一组别映射为第一个颜色，导致 legend 显示 `TR/RT` 两色，但 panel 内实际曲线全部变成第一色。

规则：

- facet 变量用于拆 panel，不应自动参与颜色编码；如果用户没有写 `color`，颜色 domain 默认来自 `series`。
- 如果用户显式写了 `color TRTSEQ`，即使这个选择在统计/业务上不一定是最好的，renderer 也必须尊重它。
- facet 小图的几何数据使用局部 panel 过滤后的 series，但颜色和 legend domain 必须使用完整 artifact 的全局 domain。

实现：

- SVG renderer 新增 `plot_layers_with_style_domain`：
  - `artifact`：当前 panel 的局部数据。
  - `style_domain`：完整 artifact，用于稳定计算 `series-a / series-b / ...`。
- 普通图：`artifact == style_domain`。
- facet 图：局部 panel artifact 负责绘图，全局 artifact 负责颜色索引。
- 新增单测：当某个 facet panel 只含 `RT` 时，`RT` 仍渲染为全局 legend 中的第二色 `series-b`，不会退化为 `series-a`。

## 2026-04-29 Contrast 闭环第一阶段

本轮把 contrast 第一阶段从“在 `change_from_baseline_contrast` 里隐式写 `compare all_vs_control`”推进为正式 pattern 和比较行合同。

已完成：

- `tableout-core` registry 新增正式 semantic pattern：
  - `all_vs_control_contrast`
  - `pairwise_contrast`
- `contrast_bundle_columns` projection pattern 兼容范围扩展到：
  - `all_vs_control_contrast`
  - `pairwise_contrast`
  - `change_from_baseline_contrast`
- `all_vs_control_treatment_contrast` fixture 改用 `pattern all_vs_control_contrast`，避免继续用 change-from-baseline pattern 承载对照组比较语义。
- `projection_items_for_document` 不再只给 `all_vs_control` 增加 Reference / Comparator 描述列；`pairwise` 和 `reference_vs_comparator` 也会生成：
  - `reference_group`
  - `reference_n`
  - `reference_value_ci95`
  - `comparator_group`
  - `comparator_n`
  - `comparator_value_ci95`
  - 以及 `estimate / ci95 / p_value` 等 contrast metrics。
- 编译校验新增 pattern 与 compare family 的一致性：
  - `all_vs_control_contrast` 必须写 `compare all_vs_control reference ...`
  - `pairwise_contrast` 必须写 `compare pairwise`
- pairwise canonical 回归覆盖三治疗组展开出的 3 个 comparison rows：
  - `Low Dose vs Placebo`
  - `High Dose vs Placebo`
  - `High Dose vs Low Dose`
- pairwise execution plan 已按每个 comparison row 拆成 3 个 `ttest.independent` node，并用 `comparison_id` 维度绑定 result contract。
- Clarion 前端 request builder 不再只依赖 `all_vs_control` 的全局 reference；现在优先从 `comparison_id` 解析 comparator/reference，因此 pairwise 每行能按自己的两组数据构建 t-test request。

当前边界：

- `reference_group/reference_n/reference_value_ci95` 和 `comparator_*` 当前由 t-test executor 的 two-sample summary atoms 提供；更复杂模型类 contrast 还需要各自 executor 明确产出同一组 canonical metrics。
- pairwise comparison id 目前用 `comparison:{group_variable}:{comparator}_vs_{reference}`，适合单 group variable；多维 subgroup/visit contrast 需要后续把 visit/subgroup 维度并入 row path 和 result contract。
- 还没有做 superiority / non-inferiority / equivalence 的 decision metrics；下一阶段应在 `decision_contrast` 中补 `margin / alpha / sidedness / decision` 的 canonical 合同。

验证：

- `cargo test -p tableout-core --test canonical_contrast_fixture_suite`
- `cargo test -p tableout-core registry_is_serializable_and_lookupable`
- `npm --prefix apps/report-web run check`
- `npm --prefix apps/report-web run test -- reportArtifactList.test.ts`

## 2026-04-29 Decision contrast Canonical IR 第一切片

目标：

- 直接补 `decision_contrast` 的闭环第一阶段：superiority / non-inferiority / equivalence 的 margin、alpha、sidedness 和 decision 合同进入 Canonical IR。
- 吸收 legacy contrast 的经验，但不照搬旧 judge packet 和 render coupling；DSL 只保留必要判定语句。

DSL 收口：

```text
contrast CHG by TRT01A
  pattern decision_contrast
  compare all_vs_control reference "Placebo"
  method ttest.independent
  non_inferiority higher_better 5
  alpha 0.025
  sidedness one_sided
end
```

当前支持：

- `superiority`
- `superiority higher_better 5`
- `superiority lower_better 5`
- `non_inferiority higher_better 5`
- `noninferiority higher_better 5`
- `equivalence 5`
- `equivalence lower 5 upper 5`
- `alpha <number>`
- `sidedness one_sided | two_sided`

实现：

- `CanonicalTableSemantic` 新增 `decision_rules[]`。
- `DecisionRuleRef` 固定：
  - `family`
  - `direction`
  - `alpha`
  - `sidedness`
  - `margin`
  - `margin_lower`
  - `margin_upper`
- registry 新增 `decision_contrast` semantic pattern 与 `decision_contrast_layout` projection pattern。
- `projection_items_for_document` 会按判定类型追加：
  - superiority with margin：`margin / decision`
  - superiority without margin：`decision`
  - non-inferiority：`margin / decision`
  - equivalence：`margin_lower / margin_upper / decision`
- `BoundTableV1` 绑定层用 Canonical decision rule 和同一 comparison row 的 `ci95` 派生 margin/decision 单元，不要求 t-test executor 返回这些派生 atom。
- 编译校验新增：
  - `decision_contrast` 必须声明判定规则。
  - non-inferiority 必须有 margin。
  - equivalence 必须有上下界 margin。

边界：

- 当前 decision 文案是最小英文结论，例如 `Non-inferiority established`；后续可以在 formatter/locale 层扩展成 SAP 风格脚注或中文/英文模板。
- alpha/sidedness 当前进入 IR 合同，但第一切片的 decision 只基于 CI 与 margin 判断；更复杂的 p-value、多重性、层级 gatekeeping 需要新增 decision policy。
- margin 的方向性先在 DSL 解析阶段规范化：higher_better 的非劣 margin 进入 IR 为负值，lower_better 为正值，避免 executor 和 renderer 各自理解方向。

## 2026-04-29 Figure waterfall_plot 第一切片

目标：

- 复合 figure 第一阶段收口后，开始推进新的临床图型。
- 选择肿瘤研究常用瀑布图作为下一步，因为它同时补齐 bar primitive、排序后的 categorical x、响应分类颜色和阈值参考线。

实现：

- `figureout-core` registry 新增 `waterfall_plot`：
  - 默认 `stat identity`。
  - 默认 `layer bar`。
  - 支持 `layer hline y=<number>`。
- DSL 新增：
  - `sort y ascending`
  - `sort y descending`
- `RenderSpec` 新增 `sort`。
- `FigureLayerSpec/FigureLayerV1` 保留 layer-level `x/y` 参数，当前用于 `hline y=-30`、`hline y=20`。
- `FigureArtifactV1` 新增：
  - `reference_lines[]`
  - `layer_plan.bar_layer`
- `bind_figure` 对 `waterfall_plot` 固定 categorical x，并按 sort 结果写入 `artifact.x.order`，renderer 只消费已经确定的顺序。
- SVG/static renderer 新增 bar mark：
  - y=0 为 baseline。
  - bar 和 reference lines 共同参与 y scale domain。
  - waterfall legend 使用 bar swatch，不再用 line/point swatch。
- demo dataset 新增 `ADTUMOR`，sample report 新增 `fig-oncology-waterfall`。

边界：

- v1 不从多访视肿瘤测量计算 best percent change；当前消费已经准备好的 `PCHG`。
- v1 不做 subject label 旋转、bar label、BOR 自动派生、新病灶/非靶病灶 annotation。
- 后续若要做 spider plot，可以复用当前 `identity + numeric x/y + subject series` 链路，再增加肿瘤阈值 annotation。

验证：

- `cargo test -p figureout-core`

## 2026-04-29 Figure waterfall_plot 出版默认修正

问题：

- waterfall legend 的 bar swatch 用固定 y 偏移，视觉中心比文字偏高。
- `figure.identity` 以 `BOR` 着色时，series/legend 顺序来自内部 key 顺序，会出现 `CR / PD / PR / SD`，不符合肿瘤响应分类的常见阅读顺序。
- 瀑布图逐个显示 `USUBJID` tick label 时，subject 数稍多就会拥挤；正式论文/CSR 图通常不打印每个受试者 ID，只显示排序后的 subjects 轴。

修正：

- bar legend swatch 改为围绕文字 baseline 的视觉中心对齐。
- `waterfall_plot` 绑定后按响应分类顺序排序 series：`CR / PR / SD / Non-CR/Non-PD / PD / NE`。
- SVG/static renderer 对 `bar_layer` 默认隐藏 categorical x tick label 和逐个 tick mark，只保留 x 轴标题；mark 上仍保留 `data-atom-id` / provenance attrs，Clarion 可以追溯到具体 subject。

边界：

- 后续如果需要内部审查版显示 subject id，可以再加显式 DSL/display 开关，例如 `axis x labels=show` 或 `display subject_labels`；发表默认应保持不显示。

## 2026-04-29 Figure spider_plot 第一切片

目标：

- 在 waterfall 之后推进第二个肿瘤研究图型：个体肿瘤百分比变化随时间曲线。
- 语义上注册为 `spider_plot`，布局别名为 `tumor_response_profile`，避免把肿瘤 response 图混同为 PK concentration-time profile。

实现：

- `figureout-core` registry 新增 `spider_plot`：
  - 默认 `stat identity`。
  - 默认 `layer line` + `layer point`。
  - 支持 `layer hline y=<number>`。
  - 要求 `series`，通常为 `USUBJID`。
- `figure.identity` 前端内置 executor 开始消费 figure-level `where` filters；这样同一张 `ADTUMOR` 可同时承载：
  - `PARAMCD = "BPC"`：waterfall 的最佳百分比变化。
  - `PARAMCD = "TLPCHG"`：spider 的随时间百分比变化。
- `ADTUMOR` demo 从单行 best-change 数据扩展为长表：
  - 每个 subject 多个 `ADY` 记录用于 spider。
  - 每个 subject 一条 `BPC` 记录用于 waterfall。
- SVG/static renderer 把 `reference_lines[]` 提升为普通非 forest 图也能渲染；不再只在 bar/waterfall 分支显示 hline。
- response color legend 对 spider 也按临床顺序排序：`CR / PR / SD / Non-CR/Non-PD / PD / NE`。
- sample report 新增 `fig-oncology-spider`。

边界：

- v1 只消费已经准备好的 `PCHG` 和 `BOR`；不自动计算 BOR、nadir、新病灶、非靶病灶。
- v1 不做 EOT marker、best-response marker、治疗期 segment style；这些放到 spider v2 annotation。

## 2026-04-29 Figure responder_bar / stacked_response_bar 第一切片

目标：

- 在 waterfall/spider 之后补齐肿瘤 response 的组级汇总图。
- 复用 bar primitive，但不要求用户预先准备汇总数据；从 subject-level `BOR` 聚合 ORR/DCR 和 BOR 构成。

实现：

- `figureout-core` registry 新增：
  - `responder_bar`
  - `stacked_response_bar`
- 新增内置执行方法 `figure.response_summary`：
  - 前端内置 executor 从 figure dataset 读取 `BOR`。
  - 消费 `population` 和 `where` filters。
  - `responder_bar` 输出 `ENDPOINT = ORR / DCR` 百分比。
  - `stacked_response_bar` 输出 `BOR` 分类百分比。
  - atom 仍用 listing-value/value 进入 FigureArtifactV1，components 带 `n` 和 `denominator`。
- `FigureLayerRenderPlan` 新增：
  - `grouped_bar_layer`
  - `stacked_bar_layer`
- SVG/static renderer 新增：
  - grouped bar dodge 渲染。
  - stacked bar 0-100 累积渲染。
  - grouped/stacked response bar 的 y domain 固定包含 0 和 100。
- sample report 新增：
  - `fig-oncology-responder-bar`
  - `fig-oncology-stacked-response`

边界：

- v1 默认 response variable 是 `BOR`；后续应加 DSL 显式控制 `response BOR`。
- v1 不做响应率置信区间、分母脚注、组间比较 P 值或 responder contrast。

验证：

- `cargo test -p figureout-core`
- `npm run build` in `apps/report-web`
- `npm run test -- reportArtifactList.test.ts` in `apps/report-web`
- `npm run build:wasm:figureout`

## 2026-04-29 Bar / box categorical width 修正

问题：

- 之前为了 mean profile 折线图在同一 visit 附近只做轻量错位，收紧了 categorical dodge。
- 这个经验不应直接套到 boxplot / bar plot；box 和 bar 是面积型 mark，常见绘图库会让它们占用离散 slot 的大部分宽度。
- 当前 grouped responder bar 继承了过窄的 `mark_width()`，视觉上像细线，不符合临床报告图形习惯。

规则：

- line / point / CI whisker 的轻量错位继续使用 `compact_group_position()`。
- boxplot / bar / grouped bar 使用 `group_position()` 和 `mark_width()`。
- 单 series bar/box 默认占约 68% slot，并设置合理上下限。
- 多 series dodged bar/box 每个 mark 默认占约 24% slot，组内间距按 slot 约 4% 控制，并设置上下限。
- stacked bar 仍按单 series 宽度渲染。

实现：

- `CategoryScale::mark_width()` 拆出 `single_series_mark_width()` 和 `multi_series_mark_width()`。
- `group_band_width()` 的 gap 从固定 2px 改为与 slot 宽度相关的 3-6px。
- 新增单测约束：多 series mark 宽度不能过窄，单 series mark 应明显宽于 multi series mark。

## 2026-04-29 Response bar DSL 语义修正

问题：

- `responder_bar` / `stacked_response_bar` 示例曾写成 `figure percent by TRT01A`，容易误导为 ADTUMOR 中存在 `percent` 源变量。
- 实际语义是以 subject 为分析单位，从 subject-level `BOR` 聚合出 ORR/DCR 或 BOR 构成百分比。
- pattern 已有 `default_stat = response_summary`，编译器会自动补齐，因此不应再产生 `figureout.pattern.stat.missing` warning。

修正：

- 推荐 DSL 改为 `figure USUBJID by TRT01A`。
- `figure.response_summary` 执行层使用 y 轴变量作为 subject id，缺省回退到 `USUBJID/SUBJID`，并按 subject 去重计数。
- 派生输出仍是 `metric_key = value` 的百分比 atom，components 保留 `n` 和 `denominator`。
- 编译校验删除默认 stat 缺失 warning；缺省 stat 是 pattern 合同的一部分，不是用户错误。

## 2026-04-29 Response 变量显式声明

问题：

- response bar 依赖 response category 变量，但只写 `color BOR` 会把“统计输入变量”和“视觉编码变量”混在一起。
- 临床 DSL 更适合明文指定 response 来源，同时仍允许紧凑图形语法复用 `color BOR`。

规则：

- 新增 FigureOut mapping 语句：`response BOR`。
- `figure.response_summary` 输入变量优先级：
  - `response <var>`
  - `color <var>`
  - 默认 `BOR`
- `responder_bar` 输出分组仍是派生 `ENDPOINT = ORR/DCR`；即使用户只写 `response BOR`、不写 `series ENDPOINT`，绑定层也会默认按 `ENDPOINT` 做 grouped bar。
- `stacked_response_bar` 可写：
  - `response BOR` + `color BOR`
  - 只写 `response BOR`
  - 只写 `color BOR`
  三种都能得到 BOR 分类堆叠。

## 2026-04-30 Figure categorical_response_over_time 第一版

目标：

- 支持临床常见的 categorical response over time 图：ORR/BOR、等级改善、NCI CTCAE grade shift、PRO responder category 等。
- 图形形态采用 stacked percent bar by visit/time，并通过 facet 展示 treatment。

DSL 示例：

```figureout
figure USUBJID by AVISIT
  pattern categorical_response_over_time
  use ADTUMOR
  population EFFFL
  where PARAMCD = "TLPCHG"
  response RESPCAT
  color RESPCAT
  facet TRT01A
  layer stacked_bar
end
```

实现：

- 新增 `categorical_response_over_time` pattern，默认 `stat response_summary`，复用 `figure.response_summary` 和 `stacked_bar` renderer。
- `figure.response_summary` 的分母从单一 `x` 扩展为 `x + facet` 共同分组；例如 `AVISIT + TRT01A` 下每个 panel / visit 独立以 subject 去重计算 100% 构成。
- atom dimensions 保留 `x`、facet 维度和 response category，binder / facet renderer 可以直接消费。
- demo `ADTUMOR` 增加 `RESPCAT` 和 `AVISITN`，用于 visit-wise RECIST-like response category 示例。

边界：

- 第一版推荐用 `facet TRT01A` 展示 treatment；真正的 “visit 内 treatment dodge + stacked bar” 后续可在 categorical x group layout 上扩展。
- 不在 renderer 中做分母计算；所有百分比仍由 `figure.response_summary` 执行层输出，保证 table/figure 后续可共享同一统计合同。

## 2026-04-30 Figure shift_plot 第一版

目标：

- 覆盖实验室异常、CTCAE grade、PRO 分类等级改善等临床常见 shift 展示。
- 第一版做 figure 侧的 baseline grade vs worst post-baseline grade heatmap；正式 shift table 后续可复用同一个 categorical matrix summary 口径。

DSL 示例：

```figureout
figure BASEGR by WORSTGR
  pattern shift_plot
  use ADLB
  population SAFFL
  where PARAMCD = "ALT"
  response LBTOXGR
  facet TRT01A
  layer tile
  layer text
end
```

语义：

- `figure BASEGR by WORSTGR` 中：
  - `BASEGR` 是输出矩阵的 baseline grade 行轴。
  - `WORSTGR` 是输出矩阵的 worst post-baseline grade 列轴。
- `response LBTOXGR` 指定原始 long data 中的等级变量；执行层从原始 ADLB rows 里按 subject 找 baseline 和 post-baseline worst，不要求用户预先准备宽表。
- baseline 判定优先 `AVISIT = Baseline`，也支持 `AVISITN = 0`；post-baseline 默认 `AVISITN > 0`，没有 visit number 时用非 baseline visit。
- worst 选择第一版按等级数字从低到高取最大值；非数字等级保留简单顺序兜底。

实现：

- 新增 `shift_plot` pattern，默认 `stat shift_summary`，默认 layer 为 `tile + text`。
- 新增内置执行方法 `figure.shift_summary`：
  - subject-level 去重。
  - 输出每个 facet 内完整 baseline × worst 组合。
  - atom value 为百分比，components 带 `n` 和 `denominator`。
- `FigureArtifactV1` 的 point 增加可选 `value` 字段，用于 heatmap tile 的强度映射。
- SVG/static renderer 增加 `heatmap_layer/text_layer`，绘制 tile 和 `n (%)` cell label。
- demo `ADLB` 增加 `LBTOXGR`，示例 `fig-lab-alt-shift-plot` 使用 `facet TRT01A`。

边界：

- 第一版没有单独的 row/column total、diagonal highlight、improved/worsened 统计汇总。
- 热图颜色是单色强度映射；后续可以给 diagonal、worsening、improvement 分区增加更强的视觉语义。
- 对 LOW/HIGH 这类非单调实验室异常方向，推荐先使用 CTCAE-like grade；如果需要 LOW/HIGH 双方向 shift，应增加方向字段或拆图。

## 2026-05-06 Figure bland_altman_plot 第一版

临床语义：

- Bland-Altman 图用于方法学/一致性研究，常见于诊断方法、中心实验室 vs 本地实验室、设备比对、读片者/算法测量一致性。
- 标准差值版展示：
  - x 轴：两种方法均值 `(reference + comparator) / 2`。
  - y 轴：差值 `comparator - reference`。
  - 参考线：mean difference / bias，以及 `bias ± 1.96 * SD(diff)` 的 95% limits of agreement。
- 当误差随测量量级放大时，临床上也会使用 log-ratio / ratio BA 图；第一版先把 DSL 的 `method` 位置预留出来，正式推荐默认 `method difference`。`ratio/log_ratio` 执行层可计算 log ratio，但图上解释仍需后续补充 multiplicative LoA 标注。

DSL 示例：

```figureout
figure DIFF by MEAN
  pattern bland_altman_plot
  use ADMETHOD
  population EFFFL
  reference METHOD_A
  comparator METHOD_B
  method difference
  layer point
end
```

实现：

- 新增 `reference` / `comparator` 映射语句，用于声明两种测量方法的原始列。
- 新增 `bland_altman_plot` pattern，默认 `stat bland_altman`。
- 新增内置执行方法 `figure.bland_altman`：
  - 读取同一 row 内的 reference/comparator paired measurement。
  - 输出 listing points：atom value 为差值，dimension 中的 `MEAN` 作为 x 坐标。
  - 输出 descriptive atoms：`bias`、`loa_lower`、`loa_upper`。
- Figure binding 层复用 identity point binding，并把 BA summary atoms 转成 y 轴参考线。
- SVG/static renderer 支持 reference line label，用于显示 `Mean diff`、`Upper LoA`、`Lower LoA`。
- 新增 demo 数据集 `ADMETHOD`，包含 `METHOD_A / METHOD_B`，示例 `fig-method-bland-altman`。

边界：

- 第一版要求两种方法在同一 row 内成对出现；如果后续数据是 long format（`METHOD` + `AVAL`），需要在执行层按 subject/sample pivot。
- 暂不输出 LoA 的 CI，也不做 proportional bias 回归检验。
- ratio/log-ratio 的图形计算已有入口，但解释性标注仍按基础线显示；论文级 ratio BA 后续应显示回原始比值尺度的 LoA。

## 2026-04-29 Figure swimmer_plot_time_ready 第一切片

临床语义：

- swimmer plot 在肿瘤、I/II 期和罕见病研究里常用于 subject-level 时间轴展示。
- 每个 subject 一条横向治疗/随访段，x 轴是 study day 或 treatment day，y 轴是 subject。
- 常见叠加要素包括：
  - 治疗/随访持续时间 segment。
  - ongoing 箭头。
  - response、progression、death、discontinuation 等事件 marker。
  - BOR/response category 着色。

time-ready DSL：

```tdsl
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

合同：

- `figure AENDY by USUBJID`：分析值是结束/事件时间，分组轴是 subject。
- `start ASTDY`：用于 segment 的起点；有 start 的 atom 绑定为 x interval。
- `event EVENT`：用于区分 Treatment / Response / Progression / Death 等事件。
- `response BOR`：统计语义上的 response category 输入；`color BOR` 是视觉编码，可与 response 同列。
- `figure.identity` 会把 `start/event/response/color/USUBJID` 作为 dimensions 或 components 输出，绑定层不重新读 dataset。

实现：

- registry 新增 `swimmer_plot_time_ready`，默认 `stat identity`，默认 layer 为 `segment + point`。
- registry 另保留 `swimmer_plot` 作为后续多数据源组装 pattern；当前标记为 planned，不把 ADTUMOR 伪装成天然 swimmer 参数域。
- `RenderSpec` / DSL mapping 新增 `start`。
- `FigureLayerRenderPlan` 新增 `swimmer_layer`。
- `bind_figure` 对 swimmer 特殊绑定：
  - x 轴使用 duration/end time。
  - y 轴使用 subject categorical order。
  - 有 start 的点生成 `FigureIntervalAxisV1::X` interval。
  - ongoing 进入 point dimensions，SVG 渲染为箭头。
- SVG/static renderer 新增 swimmer 专用 axes 和 marks：
  - segment 使用粗横线。
  - ongoing 使用箭头。
  - response/progression/death 等无 interval 点作为事件 marker。
- demo 新增独立 `ADSWIM` subject-level 时间轴表；不再用 `ADTUMOR where PARAMCD = "SWIM"` 表示 swimmer-ready 数据。
- sample report 新增 `fig-oncology-swimmer`。

assembly 规划：

```tdsl
figure by USUBJID
  pattern swimmer_plot
  use ADSL
  population EFFFL
  treatment from ADSL start TRTSDY end TRTEDY ongoing ONTRTFL
  response from ADRS time ADY value BOR
  progression from ADTTE time AVAL event CNSR=0
end
```

- `CNSR=0` 是常见 ADaM TTE 事件编码：0 表示 event occurred，非 0 表示 censored；但这不是全局规则，正式实现必须从 study metadata 或 DSL event rule 显式声明。
- 多数据源 assembly 难点在于 subject-level row 合并、事件优先级、随访 cutoff、治疗段重叠、多 line of therapy 和跨域日期/day 对齐，不能简单靠单个 ADTUMOR 参数完成。

边界：

- v1 不做多治疗段、多 line of therapy、dose modification、停药原因图例拆分。
- v1 的 event marker 形状仍是轻量默认，后续应按 clinical event taxonomy 固定 marker set。
- v1 不自动从 ADAE/ADRS/ADSL 多域拼 swimmer dataset；真实项目应由 profile/executor 或预处理生成 subject timeline rows。

## 2026-04-29 Model LSMean kernel 第一切片

决策：

- LSMean 属于 model/adjusted estimate，不进入 summary。
- 第一切片不新建独立 `lsmean.fit` executor，而是把 `ExecutionResultContract.lsmeans` 挂到现有 `lm.fit` / `mmrm.fit` 节点。
- executor 在同一次模型 fit 后复用 beta / covariance / df 计算 LSMean atoms，避免跨 wasm 暴露临时 beta/vcov artifact。

合同：

- `LsMeanRequestContract` 包含 `lsmean_id`、展示 label、结果维度、`at` 条件；用于 ANCOVA effect 表时还会带 `output_prefix`、`group_label`、`sample_size`，把同一个 LSMean kernel 输出映射为 `reference_*` / `comparator_*` 组内描述列。
- 前端执行请求会把 `at` 条件和过滤后数据均值转换为 executor 内部 `design_row`。
- 连续协变量第一版取 observed mean；后续需要 equal-weight / custom-at / observed-margin 时扩展合同。

实现：

- `model_lsmean_table` + `model_lsmean_layout` 新增。
- ANCOVA / `lm.fit`：按 treatment level 生成 LSMean。
- ANCOVA effect / `lm.fit`：默认每个 comparator 行生成 reference 和 comparator 两个 LSMean 请求，先绑定 Group/N/LSMean(95% CI)，再绑定 Difference/CI/P Value/Margin/Decision。
- MMRM / `mmrm.fit`：按 treatment × visit level 生成 LSMean。
- `stats-linear-models` 和 `stats-mixed-effects` 都有 `ModelEstimateKernelInput` / `LsMeanRequest` 形态，基于 design row 计算 `lsmean / se / df / ci95 / p_value`。

边界：

- v1 不做 LSMean difference、pairwise、all-vs-control，也不生成 multiplicity-adjusted p value。
- MMRM 的 LSMean df 第一版用 design-row 权重对 coefficient df 做近似聚合，后续应换成更正式的 estimand-level Satterthwaite。

## 2026-04-29 LSMean contrast 语义边界修正

问题：

- 显式 `report` 是列选择，但 validator 曾把 pattern 默认列当成建议必填项，导致用户裁剪 `ancova_effect_table` 时出现 `tableout.pattern.report_item.missing` 噪声。
- reference/comparator LSMean summary 和 contrast estimate 共用 `model_term` 维度时，通用 `ci95` atom 会与 prefixed LSMean summary 冲突，导致差值 CI 被组内 LSMean CI 覆盖。
- 表头分组原来依赖 row axis 是否为 `comparison`，但 ANCOVA effect 行当前是 `model_term`，无法显示 Reference / Comparator / Contrast 层级。

修正：

- 取消默认 report item 的缺失 warning。默认列只在用户省略 `report` 时生效；一旦显式写 `report`，就是合法裁剪。
- 带 `output_prefix=reference/comparator` 的 LSMean request 只产出 `reference_*` / `comparator_*` metrics，不再产出通用 `lsmean/ci95/p_value`，避免覆盖 contrast atoms。
- BoundTable 根据 metric key 识别列组：`reference_*`、`comparator_*`、其余 contrast 指标分为三层语义组，并将该类表的行头显示为 `Comparison`。
- 后续 MMRM `Drug A - Placebo @ Visit` 不应塞进 `model_lsmean_table`；需要新增 LSMean contrast pattern，消费同一个 LSMean kernel 的 design row / covariance，但输出走 contrast/decision bundle。

## 2026-04-29 MMRM LSMean contrast 第一切片

决策：

- 新增 `model_lsmean_contrast_table`，grammar 使用 `contrast`，而不是 `model`。模型只负责提供 LSMean kernel；表语义是 comparison/decision。
- DSL 采用 `contrast CHG by TRT01A, AVISIT`、`method mmrm.fit`、`subject`、`repeated`、`compare all_vs_control reference ...`。
- 编译器为 MMRM contrast 自动生成默认模型结构：`TRT + VISIT + TRT:VISIT`。额外协变量必须由 DSL 显式 `adjust` 声明，例如 `adjust BASE`；不再从 dataset profile 自动吸纳所有 continuous 变量。执行合同里交互项统一用冒号，和前端 design row 展开规则保持一致。

实现：

- `LsMeanRequestContract` 增加 `reference_at`。前端构造 `mmrm.fit` 请求时，如果 `reference_at` 非空，则用 comparator design row 减 reference design row 作为 contrast design row。
- `stats-mixed-effects` 的 LSMean kernel 支持 `output_prefix=reference/comparator/contrast`：reference/comparator 只产出组内描述列，contrast 产出 `difference / ci95 / p_value` 等比较列。
- `tableout-core` 为每个 comparator × visit 生成三类 request，并用 comparison row 维度绑定结果。
- 已加回归测试验证 `Drug A vs Placebo @ Week 12` 的非劣 decision 可由 contrast CI + margin 绑定为 established。

补充：

- `compare reference "Placebo" vs "Drug A"` 进入 `reference_vs_comparator`，并写入显式 comparator 列表；用于单个明确 estimand。
- MMRM LSMean contrast 会消费 `where AVISIT = "Week 12"`，限制 projection rows 和 LSMean requests；但该 visit filter 不进入 `mmrm.fit` 的执行数据过滤。MMRM fit 必须保留多 visit 数据来估计 visit/interaction，visit 限定只属于 estimand/display。

## 2026-04-29 Figure regression_fit_plot 第一切片

目标：

- 增加散点图 + 线性拟合线 + 95% CI band 的常用图型。
- 先覆盖 OLS linear fit；LOESS / GAM 需要专门 stats kernel，后续再接。

DSL：

```tdsl
figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  layer point
  layer ribbon ci95
  layer line
end
```

实现：

- FigureOut registry 新增 `regression_fit_plot`，默认 `stat regression_fit`，默认图层为 point / ribbon / line。
- compile 时自动执行两个内置节点：
  - `figure.identity`：输出原始散点，标记为 `FIGURE_SERIES = Observed`。
  - `figure.regression_fit`：基于当前 dataset/filter/population 做简单 OLS，输出拟合网格点，标记为 `FIGURE_SERIES = Fit`。
- `figure.regression_fit` v1 输出 `metric_key=value`，并在同一 atom 的 components 中携带 `lower/upper`，绑定为 y-axis interval。
- SVG/static renderer 新增普通 `ci-band` polygon；`Fit` series 画 ribbon + line，不画点；`Observed` series 画点，不连线。
- sample report 新增 `fig-regression-fit`。

边界：

- v1 的 t 临界值先用 1.96 近似；后续下沉到 stats-linear-models 后应使用 Student t 和正式 prediction/mean CI 选项。
- v1 只支持单变量 numeric x/y OLS，不支持分组拟合、协变量调整、LOESS/GAM、prediction interval。

## 2026-04-29 Figure regression_fit_plot 分组拟合与坐标域修正

问题：

- SVG/static 的 `LinearScale::new()` 曾在所有非负 numeric domain 上强制把最小值设为 0。这个规则适合 bar 的 y 轴，但不适合 scatter / regression：baseline 从 9 到 15 时，x 轴从 0 开始会浪费大量空间并压缩趋势。
- `regression_fit_plot` 第一切片只生成全局 Fit / Observed 两组 series，遇到明显治疗组分层的数据时只能画一条总拟合线。

决策：

- 坐标域规则改为由 mark 类型决定：
  - ordinary numeric x/y、scatter、line、regression fit 不强制包含 0。
  - bar / grouped_bar / stacked_bar 的 y 轴必须包含 0。
  - response grouped/stacked bar 继续包含 100，保证百分比图可比。
- `series` 在 regression fit 中承担“建模/拟合分组”语义；`color` 承担视觉配色语义。如果只写 `color`，v1 也可以按 `color` 分组拟合，但临床报告推荐同时写 `series TRT01A` 和 `color TRT01A`。

实现：

- `figure.identity` 对 regression 图输出：
  - 无分组：`FIGURE_SERIES = Observed`，`FIGURE_STYLE = Observed`。
  - 有分组：`FIGURE_SERIES = <group> Observed`，`FIGURE_STYLE = <group>`。
- `figure.regression_fit` 按 `series ?? color` 分组做 OLS；每组输出 `<group> Fit` atoms，并用同一个 `FIGURE_STYLE = <group>` 保证散点、拟合线、CI band 同色。
- renderer 不再用硬编码 `series.key == Fit/Observed` 判断 mark 角色，而是同时识别 `Fit` / `<group> Fit`、`Observed` / `<group> Observed`。
- sample report 的 regression 示例增加 `series TRT01A` 和 `color TRT01A`。

边界：

- 每个分组少于 4 个 finite x/y observations 时，该分组不输出 fit。
- 目前仍是前端内置 OLS 和 1.96 近似 CI；正式模型预测合同后续应迁移到 stats-linear-models。

## 2026-04-29 Figure regression_fit_plot LOESS 第一切片

规划：

- linear / loess 先作为 `regression_fit_plot` 的 smoother method，而不是新增一套 artifact 类型。
- LOESS 主要服务 figure 展示和探索性趋势线，先放在 Figure executor 中实现；GAM/样条会涉及公式、自由度、协变量调整和推断解释，后续更适合进入 stats-linear-models。
- DSL 使用 `method loess`，默认仍是 `method linear`。

实现：

- `RenderSpec` / `FigureDslDocument` 增加 `method` 字段，FigureOut parser 支持：

```tdsl
figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  method loess
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
```

- `figure.regression_fit` 执行器按 `render_spec.method` 选择 smoother：
  - `linear`：原 OLS 预测网格。
  - `loess`：tricube kernel + local linear fit，默认 span 0.75。
- LOESS 仍输出 `metric_key=value` + `components.lower/upper`，所以 binder 和 SVG renderer 继续复用 Fit line / CI band 逻辑。
- sample report 保留 `method linear` 线性拟合案例，并新增 `method loess` 案例；二者共用 `regression_fit_plot`。

边界：

- LOESS CI band 当前是基于平滑残差和有效样本量的近似 mean band，用于图形展示，不作为正式统计推断。
- span 第一版固定 0.75；后续可加 DSL `smooth span=...` 或 `method loess span=...`，但需要先统一 figure method option 语法。

## 2026-04-29 GAM / spline 规划

决策：

- LOESS 暂时保留在 FigureOut executor。它的主要用途是 figure smoother，不产出可解释模型参数，也不应直接进入正式统计表。
- GAM / spline 进入 stats-linear-models，而不是 FigureOut executor。原因是 GAM 不只是画一条平滑线，还可能成为正式模型：
  - 暴露-反应 / dose-response 的非线性关系建模。
  - baseline、年龄、biomarker 等连续协变量的非线性调整。
  - 安全性事件率、二分类 response、计数 endpoint 的非线性风险曲线。
  - time trend / longitudinal profile 的非线性变化描述。
  - threshold、plateau、turning point 等模型派生量。

建议 pattern / 输出形态：

- 图：
  - `smooth_fit_plot` / `regression_fit_plot method gam`：scatter + GAM smooth + CI band。
  - `dose_response_curve`：dose/exposure vs response probability or mean response。
  - `covariate_effect_plot`：固定其他协变量，展示某个连续协变量的 adjusted smooth effect。
  - `partial_effect_plot`：GAM term 的 centered partial effect + CI。
- 表：
  - `gam_model_summary_table`：parametric terms、smooth terms、edf、F/Chi-square、p value。
  - `smooth_contrast_table`：指定 x 点之间的 estimated difference / ratio / odds ratio。
  - `threshold_summary_table`：如果后续支持 threshold/plateau 搜索，报告拐点和 CI。

第一切片建议：

- stats-linear-models 新增 `gam.fit` 或更保守的 `spline.fit`。
- 先支持单连续 x 的 cubic regression spline / natural cubic spline，输出 prediction grid atoms：
  - `value`
  - `lower/upper`
  - `x`
  - `FIGURE_SERIES / FIGURE_STYLE`
- 第一版不要急着做完整 mgcv 风格 GAM；先做 spline basis + OLS/GLM 的 deterministic kernel，能支撑图和基础表，再扩展 edf / smooth term test。

## 2026-04-29 spline.fit 第一阶段

范围：

- 新增 stats-linear-models `spline.fit`，第一阶段只支持 continuous y + continuous x。
- 使用 natural cubic spline basis + OLS，默认 df=4，输出 50 个 prediction grid atoms。
- 支持按 Figure DSL 的 `series ?? color` 分组分别拟合；输出 `<group> Fit` + `FIGURE_STYLE=<group>`，从而复用现有分组颜色和 CI band renderer。

Figure 接入：

- 新增 `smooth_fit_plot` pattern，默认 `stat regression_fit`，推荐 DSL：

```tdsl
figure CHG by BASE
  pattern smooth_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method spline
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
```

- compile plan 为 `figure.identity + spline.fit`。
- binder 不新增 artifact 类型；`spline.fit` 输出 `listing_value/value` atoms 和 `lower/upper` components，继续绑定为 ordinary fit series。

边界：

- 当前不输出 edf、smooth term p value、partial effect 或 contrast table。
- 当前是 OLS spline，不覆盖 binary endpoint / logistic spline；dose-response binary curve 后续再扩。

## 2026-04-29 dose_response_curve 第一阶段

目标：

- 补齐 exposure-response demo 场景，让 `spline.fit` 不只服务普通 baseline-response scatter，也能展示连续 exposure 与连续 endpoint 的响应曲线。
- 为下一步 Emax 回归预留数据结构。

实现：

- 新增 demo dataset `ADEXRESP`：
  - `USUBJID`
  - `DOSE / DOSEGRP`
  - `EXPOSURE / AUC / CMAX`
  - continuous endpoint `CHG`
  - 预留 `TRUE_E0 / TRUE_EMAX / TRUE_EC50 / EMAX_MODEL`
- 新增 `dose_response_curve` pattern：
  - 默认 `stat regression_fit`
  - 默认 `method spline`
  - compile plan 为 `figure.identity + spline.fit`
  - renderer 仍复用 scatter + Fit line + CI band。
- sample report 新增 `fig-exposure-response-curve`：

```tdsl
figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  method spline
  layer point
  layer ribbon ci95
  layer line
end
```

边界：

- v1 是 continuous endpoint 的 exposure-response smooth，支持通过 `series/color` 做 subgroup 分层拟合。
- `DOSEGRP` 与 exposure 范围天然强相关，更适合作为剂量层信息；示例分组曲线使用跨 exposure 全域分布的 `BMRKGRP`。
- Emax 下一步基于同一 `ADEXRESP` 增加 `emax.fit`，需要支持带 E0 和不带 E0 两种参数化。

## 2026-04-29 dose_response_curve 分组曲线

已完成：

- `ADEXRESP` 保留 `DOSE / DOSEGRP / EXPOSURE / AUC / CMAX / CHG`，并新增 `BMRKGRP` 作为 subgroup 字段。
- `spline.fit` 不新增专门分组语法，继续从 Figure DSL 的 `series` / `color` 推导 group。
- sample report 新增 grouped exposure-response 示例：

```tdsl
figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  method spline
  series BMRKGRP
  color BMRKGRP
  layer point
  layer ribbon ci95
  layer line
end
```

执行合同：

- `figure.identity` 绑定 observed points。
- `spline.fit` 按 `BMRKGRP` 输出每组 prediction grid atoms。
- renderer 继续通过 `FIGURE_STYLE` 共用颜色域，让 observed point、fit line、CI band 使用同一组颜色。

## 2026-04-29 correlation_scatter 基础示例与 shape 映射

目标：

- 补齐最普通的散点图样例，覆盖三种常用用法：
  - 不分组：单色散点。
  - `color` 分组：按治疗组着色。
  - `shape` 分组：按分类变量切换点形状。

实现：

- sample report 新增：
  - `fig-scatter-simple`
  - `fig-scatter-color`
  - `fig-scatter-shape`
- `correlation_scatter` registry 的 optional slots 增加 `series / shape`，并补充分组着色和分组 shape 示例。
- `figure.identity` 输出 `FIGURE_SHAPE` 维度，保留原始 shape 字段维度，方便 renderer 和后续交互检查。
- SVG/static renderer 对普通 point mark 支持稳定 shape 映射：
  - circle
  - square
  - triangle
  - diamond
  - cross

边界：

- 当前 shape legend 复用 series/style legend，不新增独立 shape-only legend 结构。
- 如果只写 `shape SEX` 而不写 `series SEX` 或 `color SEX`，点会变形状，但图例仍不会拆成 shape domain；临床报告中建议写 `series SEX + shape SEX`。

## 2026-04-29 correlation_scatter size / alpha / jitter 映射

目标：

- 继续补齐普通散点图的常见 aesthetic：
  - `size`：按连续变量映射点大小，或用常量控制点大小。
  - `alpha`：控制透明度，可用常量，也可按数值字段缩放。
  - `jitter`：对点位做轻微确定性扰动，减少重叠。

实现：

- Figure DSL / RenderSpec 新增 `size / alpha / jitter` 三个映射字段。
- `figure.identity` 输出：
  - `FIGURE_SIZE`
  - `FIGURE_ALPHA`
  - `FIGURE_JITTER`
- SVG/static renderer 对普通 point mark 支持：
  - size 数值域缩放到可读点半径。
  - alpha 常量直接作为 opacity；数值字段会缩放到轻透明范围。
  - jitter 使用基于 series、atom id、x/y 的稳定 hash，保证同一数据每次渲染位置一致。
- sample report 新增：
  - `fig-scatter-size`
  - `fig-scatter-alpha`
  - `fig-scatter-jitter`

边界：

- 当前不新增独立 size/alpha legend；主图例仍由 `series/color/style` 控制。
- jitter 第一版按像素扰动，`0..1` 解释为相对强度，`>1` 解释为像素上限；后续若要严格 ggplot 风格的 data-unit jitter，需要在 artifact 中保留 scale-aware jitter 语义。

## 2026-04-29 scatter size / alpha 轻量 guide

决策：

- 借鉴 ggplot2 / Matplotlib 的思路，但不做完整多 guide 排版系统。
- `color / shape` 继续由 series/style legend 管理。
- `size` 如果映射到字段，生成 3 档代表点：min / mid / max。
- `alpha` 如果是常量，不生成 guide；如果映射到字段，生成 3 档透明度代表点。
- `jitter` 不生成 guide，因为它是防重叠绘图技术，不是数据变量解释。

实现：

- `FigureArtifactV1` 新增轻量 `guides`：

```json
{
  "aesthetic": "size",
  "title": "BASE",
  "entries": [{ "label": "9", "size": 2.8 }]
}
```

- bound figure 从 `FIGURE_SIZE / FIGURE_ALPHA` dimensions 推导 guide entries。
- SVG/static legend 右侧先画分类 legend，再画 `guides`。
- legend 预留宽度会同时考虑 series labels 和 guide labels，避免 size-only / alpha-only 图例被挤出画布。
- alpha 示例改为连续变量映射：`alpha AVAL`。

## 2026-04-29 Box jitter 与 mean CI dot plot

目标：

- 补齐连续 endpoint 分布和均值估计的两类高频临床图：
  - `box_jitter_plot`：box summary + subject-level jitter points。
  - `estimate_ci_plot`：mean/estimate point + CI whisker，后续可接 LSMean / model estimate。

实现：

- registry 新增 `box_jitter_plot`：
  - 默认层为 `box + point`。
  - compile plan 为 `figure.identity + summary.median_q1q3`。
  - bound figure 将 raw listing points 和 box summary points 合并到同一 artifact。
  - SVG renderer 对 box overlay 的 raw points 自动给轻微确定性 jitter，避免点完全重叠。
- registry 新增 `estimate_ci_plot`：
  - 默认 `stat mean_ci`。
  - 默认层为 `point + errorbar`。
  - 支持三类语义：
    - `stat mean_ci`：非模型校正的组内均值和 CI，消费 `summary.mean_ci`。
    - `stat model_ci`：模型系数和 CI，x 轴通常为 `model_term`。
    - `stat adjusted_mean_ci` / `stat lsmean_ci`：基于 `model ...` 的校正后组均值和 CI，x 轴通常为治疗组或其他分组变量。
- sample report 新增：
  - `fig-box-jitter-chg`
  - `fig-mean-ci-dot-chg`
  - `fig-adjusted-mean-ci-dot`
  - `fig-model-estimate-ci-dot`

边界：

- `box_jitter_plot` 第一版不做 violin density；violin 需要 KDE/密度统计，建议另开 `violin_plot`。
- `estimate_ci_plot` 的 `adjusted_mean_ci` 第一版只做单一 `by` 分组变量的 ANCOVA-style adjusted group mean；MMRM visit-level LSMean 图后续单独接 `mmrm.fit`。

修正：

- `box_jitter_plot` 保留 dodge：当 `color/series` 声明分组时，box summary 与 raw points 使用同一分组偏移，避免两者重叠干扰视线。
- 修正 figure summary 请求没有带入 `population/where` 的问题；此前 box summary 可能在全数据集上计算，而 raw points 已经按 figure 过滤，导致箱体/须线与散点分布不一致。
- renderer dodge 改为按每个 x 分类的 active series 计算，而不是按全局 series 数计算；`x=TRT01A` 且 `color=TRT01A` 时，统计 mark 的分组中心回到该分类中心。
- renderer 对 box overlay 增加独立 side-dodge：box 保持分类中心，raw points 的中心基于 `box_width / 2 + gap + point_radius` 放到箱体右缘之外，避免遮挡箱体/中位线。
- renderer 对 box overlay 的 raw points 使用 stacked dot 规则：默认所有点落在 side-dodge 中轴上；只有同一 x 内 y 像素位置重合的点，才在该 y 水平线上按居中队列横向排开，不做随机 jitter。
- `estimate_ci_plot` 增加 `stat model_ci + model ...` 语法案例，直接执行 `lm.fit` 并绘制模型系数的 point + vertical CI。
- `estimate_ci_plot` 增加 `stat adjusted_mean_ci`：figure executor 会为 `by` 变量的每个 level 生成 LSMean request，连续协变量默认取过滤后分析集均值，分类协变量默认取参考水平；`lm.fit` 返回的 LSMean atoms 直接绑定为分组 point + CI。

## 2026-04-29 MMRM estimand-level Satterthwaite df

决策：

- MMRM LSMean / LSMean contrast 的 df 不再使用 design row 对 coefficient df 的加权平均。
- 执行器在 MMRM fit 时保留 Satterthwaite 中间量：协方差参数估计方差近似，以及 beta covariance 对协方差参数的有限差分梯度。
- LSMean 和 contrast 使用自己的线性 estimand `L beta` 计算 df：
  - `var = L Cov(beta) L'`
  - `g = d var / d theta`
  - `df = 2 * var^2 / (g' Var(theta_hat) g)`
- 这使 `Drug A - Placebo @ Week 12` 这类 visit-specific contrast 获得 estimand-level df，而不是从 TRT、VISIT、TRT:VISIT 等系数 df 中拼接。

实现：

- `stats-mixed-effects` 的 `SatterthwaiteResult` 增加 `workspace`，保存任意 estimand 复用的中间量。
- `ModelResult` 增加 `estimand_df_workspace`，只在 MMRM fit 成功且 Satterthwaite 中间量可用时填充。
- LSMean kernel 优先调用 estimand-level Satterthwaite；如果 workspace 不可用，则回退到模型 residual df 路径，而不是恢复旧的加权平均逻辑。
- 单元测试验证 MMRM contrast 的 df 不再等于旧的 design-row weighted coefficient df。

边界：

- 本切片不实现 Dunnett、Hochberg、Bonferroni 或 adjusted p value；多重性仍属于设计/SAP 层声明，执行器后续只消费明确合同。
- non-inferiority / equivalence 的 sidedness 语义后续应固定为合同字段：NI 使用 one-sided alpha 判定，可展示 two-sided `1 - 2 alpha` CI；equivalence 使用 TOST 语义，要求对应 CI 完整落在等效界值内。

## 2026-04-29 Contrast 合同收口：decision / pairwise / comparison contract

目标：

- 推进 contrast 后续三件事：
  - decision 的 `alpha / sidedness / ci_level` 不再只停留在 DSL。
  - pairwise comparison expansion 进入 model LSMean contrast，不只服务 raw contrast / survival contrast。
  - reference/comparator 语义进入共享 execution contract，减少 t-test request builder 反解字符串。

实现：

- `DecisionRuleRef` 增加 `ci_level`：
  - superiority 默认 `alpha = 0.05`、two-sided，CI level 为 `1 - alpha`。
  - non-inferiority / equivalence 默认 `alpha = 0.025`、one-sided，展示/判定 CI level 为 `1 - 2 * alpha`。
  - 显式 `alpha` / `sidedness` 会覆盖默认推导。
- `ExecutionResultContract` 增加：
  - `ci_level`
  - `comparison`
- `ComparisonContract` 显式承载：
  - `comparison_id`
  - `family`
  - `group_variable`
  - `reference`
  - `comparator`
  - `stratifiers`
  - `family_size`
- `model_lsmean_contrast_table` 支持 `compare pairwise`，按 treatment levels 展开所有两两 LSMean contrast；MMRM visit-specific contrast 继续把 visit 作为 stratifier 写入 comparison id / contract。
- 前端 execution request builder 优先消费 `result_contract.comparison`，只有旧合同缺失时才回退解析 `comparison_id` 字符串；`ci_level` 也优先来自 contract。

边界：

- 当前 metric key 仍沿用 `ci95`，这是历史 formatter/render 合同；当 `alpha` 导出非 95% CI 时，后续应引入泛化 `ci` metric 或 metric metadata，避免标签和数值口径不一致。
- 本切片不实现 adjusted p value，也不做 Dunnett / Hochberg / Bonferroni。
- paired / one-sample contrast 还没有纳入 reference/comparator contract；它们分别需要 before/after 与 target-vs-null 语义，不应强行套两臂 comparison。

## 2026-04-29 Contrast CI metric 泛化：CI90 与参数化 CI

目标：

- 支持 `ci90` 这类常见非 95% 置信区间。
- 支持 `ci=<level>` 这类参数化 metric，例如 `ci=0.8`。
- 让 decision 的 `ci_level`、projection metric、executor 产出的 interval atom 三者口径一致。

实现：

- `metric_format` 增加 CI metric 解析：
  - `ci95` / `ci90` 解析为 `0.95` / `0.90`。
  - `ci=0.8` 解析为 `0.8`。
  - 解析大小写不敏感，`CI90` 也能识别；自动生成的 metric key 仍保持小写。
- compiler 在没有显式 decision rule 时，会从 `report` 中第一个 CI metric 推导 `ExecutionResultContract.ci_level`。
- decision rule 推导出的 CI level 会把默认 projection 的 `ci95` 替换为对应 metric：
  - `0.95` -> `ci95`
  - `0.90` -> `ci90`
  - 其他 level -> `ci=<level>`
- BoundTable decision 绑定不再固定找 `ci95`，而是根据 rule 的 `ci_level` 找对应 interval atom。
- t-test、linear model、mixed-effects executor 支持按请求 metric 动态计算 CI interval；`ci=0.8` 会用 80% 双侧区间，`ci90` 会用 90% 双侧区间。

边界：

- `reference_value_ci95` / `comparator_value_ci95` 仍是历史命名，暂未泛化为 reference/comparator value 的任意 CI。
- `odds_ratio_ci95`、`hazard_ratio_ci95`、`median_survival_ci95` 这类专门 ratio/survival metric 仍保留 95% 后缀；本切片只泛化通用 contrast/estimate CI。
- 多重性调整仍不在执行器层实现；后续若 SAP 合同给出 adjusted p value 或 gatekeeping policy，再让 executor 消费明确合同。

## 2026-04-29 Paired within-subject wide table 最小版

目标：

- 新增宽表结构的受试者内 paired contrast pattern，名称固定为 `paired_within_wide_table`，避免和后续 long-format / visit 展开 pattern 混淆。
- 先覆盖 `BASE` vs post-baseline、within-group before/after 这类一行一个 subject 的宽表场景。
- 不处理多重性，不做多 visit 展开；缺失配对策略第一版固定为 complete pairs。

DSL：

```text
contrast AVAL
  pattern paired_within_wide_table
  use ADEFF
  subject USUBJID
  pair BASE vs AVAL
  method ttest.paired
  report estimate, ci90, p_value
end
```

实现：

- DSL AST 新增 `pair BEFORE vs AFTER`，第一版只表示宽表 paired columns。
- `ExecutionResultContract` 新增 `paired`：
  - `subject_variable`
  - `value_mode = wide`
  - `before_variable`
  - `after_variable`
  - `difference_direction = after_minus_before`
  - `missing_pair_strategy = complete_pairs`
- `paired_within_wide_table` 注册为 contrast pattern：
  - 必须声明 `subject`、`pair`、`method`。
  - 第一版只允许 `method ttest.paired`。
  - 默认 report items 为 `estimate, ci95, p_value`，同时继承 CI90 / `ci=<level>` 的泛化能力。
- compiler 在 result contract 中写入 paired contract；如果没有 `by` 分组，projection 使用 analysis-variable row；如果有 `by`，继续复用现有 row dimension 机制。
- 前端 execution request builder 对 `ttest.paired` 优先读取 `result_contract.paired`，按 `before_variable` / `after_variable` 抽取 paired vectors，并应用 result dimensions 与 filters；旧合同缺失时才回退 `BASE` vs target 的兼容路径。

边界：

- 当前只支持宽表：每个 subject 一行，before/after 是两列。
- long-format 形式，例如 `AVISIT = Baseline` vs `Week 12`，需要后续新增独立 pattern / pair contract，不复用 `paired_within_wide_table` 名称。
- 当前 executor 接收的是 paired vectors，subject id 主要用于合同表达和后续审计；若未来需要报告 unpaired/drop count，应把 subject-level pairing audit 写入 request 或 diagnostics。

## 2026-04-29 Paired within-subject long table 第一版

命名：

- long-format pattern 独立命名为 `paired_within_long_table`。
- 不复用 `paired_within_wide_table`，因为 long-format 的配对由同一 value variable 在同一 subject 的两个 visit/time level 形成，而不是两个宽表列形成。

目标场景：

```text
USUBJID  TRT01A   AVISIT    AVAL
01       Drug A   Baseline  10
01       Drug A   Week 12   14
02       Drug A   Baseline  12
02       Drug A   Week 12   15
```

建议 DSL：

```text
contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method ttest.paired
  report estimate, ci95, p_value
end
```

合同草案：

```text
paired: {
  subject_variable: "USUBJID",
  value_mode: "long",
  value_variable: "AVAL",
  within_variable: "AVISIT",
  reference: "Baseline",
  comparator: "Week 12",
  difference_direction: "comparator_minus_reference",
  missing_pair_strategy: "complete_pairs"
}
```

实现：

- DSL `pair` 现在支持两种互斥语法：
  - wide：`pair BASE vs AVAL`
  - long：`pair AVISIT reference "Baseline" vs "Week 12"`
- `ExecutionResultContract.paired` 的 `value_mode` 支持：
  - `wide`：写入 `before_variable / after_variable`
  - `long`：写入 `value_variable / within_variable / reference / comparator`
- `paired_within_long_table` 已注册为 contrast pattern：
  - 必须声明 `subject`、`pair`、`method`
  - 第一版只支持 `method ttest.paired`
  - 默认 `estimate, ci95, p_value`
- 前端 request builder 对 long-format 做 subject-level pivot：
  - 先应用 filters 和 result dimensions。
  - 按 `subject_variable` 分组。
  - 每个 subject 内找到 `within_variable == reference` 和 `within_variable == comparator` 的记录。
  - 用同一个 `value_variable` 取 before/after paired vectors。

如果 `by TRT01A` 存在：

- row axis 第一版直接复用现有 grouping row：每个 treatment 组一行。
- execution node 按 `TRT01A` 维度拆开，每个 node 内只 pivot 该组 subjects。
- paired vectors 的构造逻辑：
  - 先应用 population / where filters。
  - 再按 result dimensions 过滤分组。
  - 以 `subject_variable` 分组。
  - 每个 subject 内找 `within_variable == reference` 和 `within_variable == comparator` 的两条记录。
  - 两端 value 都 finite 才进入 paired vectors。

如果后续需要多行展开：

- `pair AVISIT all_vs_control reference "Baseline"`：展开 Baseline vs 每个 post-baseline level。
- `pair AVISIT pairwise`：展开所有 visit level pair。
- 这些展开应进入结构化 row axis：
  - treatment/group axis 可作为父层。
  - paired comparison axis 作为子层，member id 例如 `paired_comparison:AVISIT:Week_12_vs_Baseline`。
- column 仍用 metric bundle，不需要新增多重性列；多重性不在执行层处理。

边界：

- 第一版 `paired_within_long_table` 只做单 comparator，即 `reference "Baseline" vs "Week 12"`。

## 2026-04-29：paired within summary table 第一版

- 新增 `paired_within_summary_table`，定位为描述性 summary pattern，而不是 contrast pattern。
- 临床研究里常见的 paired / within-subject 展示通常会并列给出 reference、post-baseline comparator 和 change 的描述统计，例如 `Baseline Mean (SD)`、`Week 12 Mean (SD)`、`Change Mean (SD)`，并同时给出配对完整性审计列。当前系统列固定为 `N before`、`N after`、`N pairs`、`N incomplete`：前三者分别统计有 before 值、有 after 值、有完整 before/after 值的 subject 数，`N incomplete` 统计仅一侧有值的 subject 数。第一版按 treatment 行展开，列上按 paired measure 自动层级化，支持 `Baseline / Week 12 / Change` 下自由展开连续型描述统计；四个配对审计列独立成列且只绑定 `N`。
- DSL 示例：

```tableout
summary AVAL by TRT01A
  pattern paired_within_summary_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method summary.mean
  report n, mean_sd, median_q1q3, min_max
end
```

- 执行合同复用 `PairedWithinSubjectContract`，但 executor 走 `summary.mean`；前端 request builder 会先按 subject 构造配对状态，再根据 `paired_measure = before / after / change / n_before / n_after / n_pairs / n_incomplete` 生成 observation。
- `paired_within_summary_table report ...` 可自由指定连续型描述统计。当前已支持 `mean_sd`、`median_q1q3`、`min_max` 这类组合展示 metric，也保留 `mean / sd / median / q1 / q3 / whisker_low / whisker_high` 等基础 metric。
- 这个 pattern 暂不输出 p-value、CI 或多重性调整；如需推断，仍使用 `paired_within_wide_table` 或 `paired_within_long_table`。

## 2026-04-29：paired descriptive + inference table 第一版

- 新增 `paired_within_descriptive_inference_table`，用于临床上常见的“描述统计 + 组内配对推断”同表展示。
- 设计上不引入 `decision`；inference bundle 仅表示推断统计列，例如 `Mean Change / CI / p value`。
- DSL 示例：

```tableout
contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
```

- compiler 会在同一个 table 内拆分执行：
  - `Baseline / Week 12 / Change / N before / N after / N pairs / N incomplete` 描述和审计列走 `summary.mean`。
  - `Mean Change / CI / P Value` 推断列走 `ttest.paired`。
- 配对审计列独立保留，永远只绑定 `N`；`ttest.paired` 的 result contract 不携带 `paired_measure` 维度，避免和描述列混淆。
- long-format 的配对审计按 subject 聚合后计算，缺 visit 时不会从 change 向量间接推导，避免把不完整 subject 从审计口径里吞掉。

### 多 timepoint 展开

- `paired_within_descriptive_inference_table` 支持 long-format 多 post-baseline comparator：

```tableout
contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs post_baseline
  response_visits post_baseline
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
```

- compiler 会从 dataset profile 的 `AVISIT` levels 中排除 reference level，系统化生成 row axis：
  - `Treatment`
  - `Paired comparison`
- 行标目示例：
  - `Placebo -> Baseline vs Week 4`
  - `Placebo -> Baseline vs Week 8`
  - `Placebo -> Baseline vs Week 12`
- 每个 row path 的 execution contract 都带 `paired_comparison` 维度；同时 `PairedWithinSubjectContract.comparator` 会按行改写为对应 visit level，保证 request builder 做正确的 complete-pair pivot。

## 2026-04-30：Wilcoxon signed-rank paired inference 第一版

- 新增显式统计方法 `wilcoxon.signed_rank`，作为 paired t-test 的非参数替代选项；不做自动正态性检验，也不自动替换 `ttest.paired`。
- 支持的 paired pattern：
  - `paired_within_wide_table`
  - `paired_within_long_table`
  - `paired_within_descriptive_inference_table`
- DSL 示例：

```tableout
contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method wilcoxon.signed_rank
  report estimate, statistic, p_value
end
```

- 第一版 executor 使用非零 paired differences 的绝对值秩，输出：
  - `estimate`：paired difference 的 median。
  - `statistic`：`min(W+, W-)`。
  - `z_value`：正态近似 z 值。
  - `p_value`：正态近似 p value，带简单 continuity correction。
- 暂不输出 Hodges-Lehmann CI；如果 SAP 需要，可后续把 `estimate` 升级为 HL estimator，并补 `ci95`。
- 不做多重性调整。
- 不做 imputation；缺失配对仍是 `complete_pairs`。
- 如果同一 subject / within level 出现多条记录，第一版应报 diagnostic，后续再考虑 `aggregate mean` 或 `last observation` 策略。
- wide 和 long 的 baseline 语义不同：
  - wide 的 before 来自 `BASE` 列。
  - long 的 before 来自 `AVISIT = "Baseline"` 那行的 `AVAL`，因此会保留 subject-level baseline observation 的实际值。

补充修正：

- 2026-04-29 发现 demo ADEFF 的 Baseline 行 `AVAL` 带入了 subject offset，导致 long-format paired diff 中 offset 被抵消，组内差值退化为常数，CI 也退化为点估计。
- 已修正 demo ADEFF baseline 语义：`AVISIT = Baseline` 时 `AVAL = BASE`、`CHG = 0`、`PCHG = 0`。
- `P Value` formatter 统一规则：有限 p value 在 `[0, 0.0001)` 时显示 `<0.0001`，避免 p value 下溢或被 clamp 成 0 后展示为 `0.0000`。
- paired t-test 增加 near-zero difference variance guard，避免浮点残差把不可估的常数 paired difference 输出为虚假的极小 p value。
- 2026-04-29 定位 `tbl-ancova-week12-ni` 的 `lm.fit design matrix is singular`：不是 subject id 与分类变量冲突，而是 `model_lsmean_contrast_table + lm.fit` 默认把 ADEFF profile 中所有 continuous 变量都作为协变量，`where AVISIT = "Week 12"` 后 `AVISITN` 变成常数列，与截距完全共线；同时 `AVAL/ORR/DCR/RESP/AGE` 等也不应自动进入 ANCOVA contrast。
- 修正策略：lm LSMean contrast 的协变量必须由 DSL 显式 `adjust` 声明；未写 `adjust` 时不自动加入任何协变量，包括 `BASE`。需要 ANCOVA 基线校正时应写 `adjust BASE`，需要更多协变量时写 `adjust BASE, AGE`，避免根据数据集里所有数值列隐式扩展模型。
- 2026-04-30 复核 Quiculator / legacy-stats-reference 的 OLS：`SolveMethod::QR` 只是 API 名称，内部仍先构造 `X'X`，再用 Cholesky / LU 解 normal equation；标准误也继续来自 `(X'X)^-1`，不是真正 QR。
- 主线 `stats-linear-models::lm.fit` 已改为带列主元的 QR 求解：beta 由 `QR` 回代得到，协方差所需的 unscaled matrix 由 `R^-1 R^-T` 还原并映射回原始列顺序，不再直接对 `X'X` 做 Gauss-Jordan inverse。
- `lm.fit` 的模型审计 note 增加 `solver=qr`、`rank`、粗略 `condition`；当列尺度差异超过阈值时追加 `scale_ratio`。这些信息只作为结果尾部注释/审计信息，不进入 Diagnostics，避免用户界面被低优先级技术细节淹没。
- 2026-04-30 LSMean 的 nuisance covariate “at” 策略显式进入合同：
  - `LsMeanRequestContract.covariate_at` 记录非目标协变量如何取值。
  - 默认策略与当前 design row 生成逻辑一致：连续协变量 `mean`，分类协变量 `reference`，显式 `at` / `reference_at` 指定的 treatment、visit 等变量不重复记录。
  - 前端 request builder 在生成 `design_row` 时会把实际使用的 `covariate_at` value 一并写回执行 request，例如 `BASE` 使用过滤后均值，分类协变量使用 reference level。
  - 预留策略枚举：`mean | reference | observed_marginal | value`；当前默认只自动生成 `mean/reference`，后续 DSL 可扩展显式 `at value` 或 observed-marginal LSMean。
- 2026-04-30 `logistic.fit` 增加小样本/分离保护第一版：
  - request 支持 `logistic_options.max_iterations`、`logistic_options.convergence_tolerance`、`logistic_options.ridge_penalty`。
  - IRLS 使用 request 中的最大迭代和收敛容差，默认仍为 50 / `1e-8`。
  - 当 `ridge_penalty > 0` 时，对非截距系数加入 ridge penalty，截距不惩罚；结果 diagnostics 记录 `stats.logistic.ridge_penalty`。
  - 拟合前扫描 0/1 dummy term 的 outcome 分布；如果某 term 出现时只有单一 outcome class，输出 `stats.logistic.separation_risk` warning，提示 sparse interaction / quasi-separation 风险。
  - Firth 暂未实现；后续可作为 `logistic_options` 下的 penalization method 扩展，不改变 request 主结构。

ADEFF demo 扩样：

- 2026-04-29 将内置 `ADEFF` 从每臂 6 例扩到每臂 60 例，三臂共 180 个受试者、5 个 visit、900 行。
- MMRM demo 默认从 `covariance=un` 改为 `covariance=ar1`。`un` 仍是 DSL 支持的协方差结构，但作为 demo 默认会显著拖慢浏览器 wasm 拟合；`ar1` 更适合纵向 visit demo 的交互速度。
- 扩样目标不是模拟真实试验规模，而是让 demo 能稳定支撑 MMRM、all-visits LSMean contrast 和 paired/figure proof slices。过小样本会让 optimizer convergence warning 和 Satterthwaite fallback warning 淹没 DSL/executor 本身的问题；过大样本又会拖慢编辑器即时反馈。
- ADEFF 仍用确定性生成器，不引入随机数；baseline、offset、visit noise 均由 subject index / treatment index 派生，保证每次 demo 和测试结果可复现。
- 相关 request builder 测试从“精确等于 6 个手写数值”改为固定样本量、方向性和均值约束，避免以后扩展 demo 数据时测试被手工样本常量绑死。

## 2026-04-29 Spaghetti + Mean Profile

目标：

- 支持“淡个体线 + 粗均值线 + CI”的纵向 profile 图。
- 同一能力服务两类高频临床图：
  - efficacy / lab / PRO：change-from-baseline visit profile，例如 `CHG by AVISIT`。
  - PK：individual concentration-time profiles + mean concentration-time profile，例如 `AVAL by TIME`。

DSL：

```figureout
figure CHG by AVISIT
  pattern spaghetti_mean_profile
  use ADEFF
  population EFFFL
  series TRT01A
  color TRT01A
  layer ribbon ci95
  layer line
  layer point
end
```

实现：

- 新增 `spaghetti_mean_profile` pattern，默认 `stat identity_mean_ci`。
- compile plan 同时执行：
  - `figure.identity`：生成 subject-level raw/listing atoms。
  - `summary.mean_ci`：生成 mean + CI atoms。
- binder 规则：
  - 个体线默认按 `USUBJID` 成 series，key 前缀为 `__individual__:`。
  - 个体线的 `style_key` 使用 `color` 或 `series` 指定的组变量，例如 `TRT01A`。
  - 均值线按 `series/color` 变量分组。
  - 个体线和均值线共享同一 style domain，因此 legend 只显示 treatment/formulation 等组，不显示每个 subject。
- SVG renderer：
  - 个体 series 渲染为 `.mean-line.individual-line`，stroke 更细且透明。
  - 个体 series 不渲染 point / CI whisker / CI band。
  - 均值 series 正常渲染粗 line、point 和 CI band/whisker。
  - profile line / point / CI 默认不做横向 dodge，保证个体轨迹和均值轨迹都落在真实 visit/time 上。
  - 新增轻量 `dodge` DSL 语句作为显式开关；只有写了 `dodge` 且 series 本身带 Y 方向 CI interval 时，summary line / point / CI 才会轻量错位。
  - 无 CI 的线无论是否写 `dodge` 都不横向错位，避免 spaghetti overlay 或普通折线偏离真实 x。

边界：

- 第一版默认 subject id 为 `USUBJID`；BE / crossover 后续如果需要 `USUBJID + PERIOD` 作为个体轨迹键，可以扩展 DSL 的 subject/series contract。

# Cox 模型能力增强案例

2026-04-30 增强 `cox_ph.fit`，目标是覆盖临床 TTE 表和 subgroup forest 常见需求。Cox 相关知识和后续改动继续沉淀在本章节，避免分散到多个文档。

## ties method：Efron / Breslow

- `CoxPhFitRequest` 新增 `ties`，支持 `efron` 和 `breslow`，默认 `efron`。
- Efron 是优先默认；Breslow 用于显式复现旧 SAP 或外部软件配置。

```tableout
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  event CNSR
  ties efron
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
```

# Stratified Cox 分层案例

- `strata SITEID` 不估计 `SITEID` 的 HR；它让每个 strata 有自己的 baseline hazard，并共享 `TRT01A / AGE` 等协变量 beta。
- request builder 会把 `strata` 原始 DSL 透传为 `strata_keys`，并在每条 Cox observation 上附带 strata dimension。

```tableout
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  event CNSR
  strata SITEID
  ties efron
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
```

# RMST tau 选择与报告备注案例

RMST 这里不应过度命名为 Estimand；当前增强点主要是 tau 选择策略、时间单位和表备注。Estimand 仍需要 population、endpoint、intercurrent event、summary measure 等完整要素；tau 是其中影响 RMST summary measure 的关键时间窗口。

- `time_unit` 从数据集时间变量对应的 unit 列带入：`AVAL` 优先读取 `AVALU`。
- `tau` 显式写在 DSL 时，备注说明为 explicit tau，可作为预设临床时间点使用。
- 未显式写 `tau` 时，RMST contrast 默认 `min(max follow-up by group)`，避免超出最短组随访范围。
- 如果显式 `tau` 超过某组最大 event/follow-up time，返回 warning。
- 备注明确方向：`RMST difference = comparator - reference`。

## Explicit Clinical Tau

```tableout
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  tau 12
  compare all_vs_control reference "Placebo"
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
```

## Default Tau from Follow-up

```tableout
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare all_vs_control reference "Placebo"
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
```

## Tau Range Warning

```tableout
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  tau 24
  compare all_vs_control reference "Placebo"
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
```

## Robust Sandwich SE / Cluster

- `cluster SITEID` 不改变 beta 的估计方式，只把 Cox score residual 按 cluster 聚合后计算 sandwich covariance，用于 SE / CI / p-value。
- 如果 cluster 数不足或请求不完整，执行层回退到 model-based covariance，并通过诊断信息暴露拟合选项。

```tableout
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  event CNSR
  cluster SITEID
  ties efron
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
```

## Interaction Term for Subgroup Forest

- TableOut model formula 支持 `*` / `:` 交互展开，前端按 dummy 或连续项生成乘积列。
- `cox_ph.fit` 的 `p_interaction` 与 `lm.fit` / `logistic.fit` 对齐为交互块整体检验，而不是单个 dummy coefficient 的 Wald p。
- 交互块按 term 自动归并，例如 `TRT01A=Drug:REGION=EU` 和 `TRT01A=Drug:REGION=US` 归为 `TRT01A:REGION`。
- Cox 采用多 df Wald chi-square：从交互块 beta 子向量和 covariance 子矩阵计算 `β'Σ^-1β`，atom components 输出 `statistic`、`df_num`、`test=wald_chi_square`。
- `p_value` 仍是单个 coefficient 的 Wald p；`p_interaction` 是模型级交互块 atom，供 subgroup forest right panel 消费。

```tableout
model AVAL ~ TRT01A * REGION + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  event CNSR
  ties efron
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value, p_interaction
end
```

# Log-rank 细化案例

本轮把 `survival.logrank` 的方法名和分层备注继续细化：

- Weighted log-rank 的 method atom 改为 Fleming-Harrington 简写：`FH(rho,gamma) weighted log-rank`。
- `rho>0,gamma=0` 标注 `early emphasis`；`rho=0,gamma>0` 标注 `late emphasis`；`rho>0,gamma>0` 标注 `middle follow-up emphasis`。
- `method` atom components 增加 `effective_strata_count` 和 `skipped_strata_count`，保留 `rho/gamma/strata_count/weight_family`。
- 分层 log-rank preflight 增加 `stats.survival.logrank_strata_summary`，表备注压缩显示为 `Stratified analysis used effective/total effective strata (skipped skipped).`
- `weighted + stratified` 场景下，表格会同时显示规范方法名和 strata 有效性摘要；少于两个比较组的 strata 继续作为 warning 暴露。

```tableout
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  strata SITEID
  weight fleming_harrington rho=0 gamma=1
  compare overall
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, df, p_value
end
```
