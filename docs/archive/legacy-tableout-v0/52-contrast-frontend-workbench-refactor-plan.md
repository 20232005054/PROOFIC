# Contrast 前端工作台改造方案

## 1. 文档目标

这份文档定义当前阶段 `workbench` 前端如何从 `summary-first` 推进到 `summary / contrast` 双主线。

重点回答 4 个问题：

1. 页面结构如何改，才能让 contrast 不只是塞进 summary 页面里的附加控件
2. `SummaryAuthoringPanel / ContrastAuthoringPanel` 应怎样拆
3. 当前状态与类型如何迁移，避免前端逻辑继续堆在单文件里
4. 哪些文件应保留、哪些应重构、哪些应新建

## 2. 一句话结论

当前最稳的前端方案不是继续在单一 `AlgorithmWorkbenchPanel` 里堆功能，而是：

- 保留同一工作台
- 增加 `Summary / Contrast` 模式切换
- 复用 profile / preview / provenance 主线
- 拆出独立的 `SummaryAuthoringPanel / ContrastAuthoringPanel`

也就是说：

- 左侧数据理解主线继续复用
- 中间 authoring 主线按模式分开
- 右侧 preview / provenance 主线继续复用

## 3. 页面结构草图

推荐结构如下：

```text
WorkbenchToolbar
  - 状态
  - 重新 profile / 编译 / 重置
  - Summary / Contrast 模式切换

左列
  - DataProfilePanel
  - VariableWorkbenchPanel
  - SemanticBindingsPanel
  - SummaryAuthoringPanel 或 ContrastAuthoringPanel

中列
  - DslAuthoringPanel

右列
  - PreviewDiagnosticsPanel
  - provenance / inspector drawer
```

这里的关键不是把 contrast 单独做成一个新页面，而是：

- authoring 模式分开
- preview 主线共用
- provenance 主线共用

## 4. Panel 拆分方案

## 4.1 `SummaryAuthoringPanel`

职责：

- 承接 `summary` 主线
- 只暴露 `simple comparison` 允许的轻量配置
- 不承接显式 `reference/comparator`
- 不承接 `pairing / decision rule / margin`

当前建议包括：

- `method`
- `adjust`
- `report items`

### 为什么单独拆

因为 summary 的主对象是：

- 变量描述
- 简单 compare 增强

而不是比较请求本身。

## 4.2 `ContrastAuthoringPanel`

职责：

- 承接显式比较语义
- 围绕 `ContrastRequest` 做 authoring

当前建议包括：

- `compare strategy`
- `reference / comparator`
- `effect`
- `pairing`
- `subject`
- `success level`
- 后续再补 `decision rule`

### 为什么单独拆

因为 contrast 的主对象是：

- 比较请求
- 比较结果
- decision 语义

它和 summary 不是同一个 authoring 任务。

## 5. 状态与类型迁移建议

## 5.1 继续保留的状态

这些状态仍属于共享工作台：

- `profile`
- `rawDataset`
- `compileResponse`
- `renderResponse`
- `dslSource`
- `previewMode`
- `lastDslMutation`

## 5.2 建议新增/强化的状态

### `authoringMode`

当前建议正式对象化：

- `summary`
- `contrast`

它控制：

- 当前显示哪个 authoring panel
- 当前默认 DSL 骨架

### `ContrastLevelCandidate`

前端目前已开始使用结构化 compare 候选，建议正式保留：

- `value`
- `label`
- `recommended_control`
- `provenance`

## 5.3 类型迁移方向

当前 `DslAlgorithmSnapshot` 已承接：

- `compareStrategy`
- `referenceLevel`
- `comparatorLevels`
- `effectType`
- `pairing`
- `subjectVariable`
- `successLevel`

下一步建议：

- 不再把它只理解成“algorithm snapshot”
- 而是逐步演进成更明确的 `SummaryAuthoringSnapshot / ContrastAuthoringSnapshot`

但当前阶段先不强拆类型，避免一次性改动过大。

## 6. 文件级改造建议

## 6.1 继续保留

- `TableWorkbenchSurface.svelte`
  继续做状态编排与运行时协调
- `DslAuthoringPanel.svelte`
  继续作为源码与 AI 协作面板
- `PreviewDiagnosticsPanel.svelte`
  继续作为 preview / diagnostics / provenance 入口
- `workbenchRuntime.ts`
  继续承接 compile/render/profile 主线

## 6.2 重构/降级

- `AlgorithmWorkbenchPanel.svelte`
  逐步从“通用 authoring 面板”退为 contrast authoring 的内部复用组件，后续可继续拆细

## 6.3 新建

- `SummaryAuthoringPanel.svelte`
- `ContrastAuthoringPanel.svelte`

这两个 panel 是当前前端改造的关键落点。

## 7. 当前已推进到的阶段

本轮已完成：

- toolbar 增加 `Summary / Contrast` 模式切换
- `TableWorkbenchSurface` 改为按模式渲染 authoring panel
- `SummaryAuthoringPanel` 已落最小骨架
- `ContrastAuthoringPanel` 已从“技术可用骨架”推进到第一版 UIUX
- contrast 默认 demo DSL 已切换为可运行示例：
  - `contrast AGE by TRT01A`
  - `use ADSL`
  - `population ITTFL`
  - `compare strategy all_vs_control reference "Placebo"`
  - `effect difference`
  - `pairing unpaired`
  - `hypothesis superiority`
  - `alpha 0.05`
  - `sidedness two_sided`
  - `method auto`
  - `report contrast_basic`
  - `layout inline_contrast`
- contrast 面板新增了 `恢复 Contrast Demo` 动作，便于评审时直接回到可运行状态
- `reference/comparator` 候选不再只显示裸值，而是带：
  - `label`
  - `retained / recovered / catalog`
  - provenance 说明文案
  - control-like 推荐痕迹
- `Effect / Decision` 区块已接通：
  - `hypothesis`
  - `margin`
  - `alpha`
  - `sidedness`
  - 当前 comparison readiness 摘要卡
- `Compile 与 Preview` 区块已补 contrast 识别：
  - 显示当前编译块是 `Summary` 还是 `Contrast`
  - contrast 时展示 `Normalized Contrasts`
  - contrast 时展示 `Contrast Contracts`
  - 空态文案不再固定写成 summary-only

当前仍属于：

- 可运行、可演示的第一版 UI
- 仍不是最终视觉稿，`margin_lower / margin_upper` 这类等效双界值字段还未进入第一版表单
- 浏览器级 Playwright 截图验证仍受当前运行环境限制；本轮通过本地 dev server + 前后端测试链确认可用性

## 8. 推荐后续顺序

最顺的推进顺序是：

1. 继续把 `ContrastAuthoringPanel` 的 `Effect / Decision` 区块接上真正的 `margin / alpha / sidedness`
2. 把当前 demo 级 overview 升级成真正的 `request summary card`
3. 把 retained/recovered provenance 再推进到“来源解释 + lock/override 提示”
4. 最后再推进更强的 model-backed contrast authoring

## 8.1 第一版 UI 的组织方式

当前第一版 contrast authoring 已按 3 段组织：

1. `Comparison Setup`
   - `compare strategy`
   - `reference / comparator`
   - `pairing`
   - `subject`
2. `Effect / Decision Readiness`
  - `effect`
  - `hypothesis`
  - `margin`
  - `alpha`
  - `sidedness`
  - `success level`
  - 当前 comparison readiness 摘要
3. `Method / Report`
   - 继续复用现有 capability / adjust / report 主线

这套组织是刻意的：

- 前两段承接 contrast 自己的比较语义
- 第三段继续复用现有方法与 report 编排

这样可以在不破坏现有 capability 主线的前提下，先把 contrast 的 UIUX 主体做出来。

## 9. 当前结论

当前前端已经具备进入正式 contrast UI 改造的条件。

最优路径不是继续在 summary 面板上打补丁，而是：

- 同一工作台
- 双模式 authoring
- 共享 preview / provenance
- 拆 authoring panel

这样才能在不破坏当前主线的前提下，把 contrast 真正做成一条独立可扩展的前端主线。
