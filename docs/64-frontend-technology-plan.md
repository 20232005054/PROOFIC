# 前端技术路线与编辑器架构规划

## 目标

这份文档定义重构后的前端技术路线。

当前产品方向已经从单一 TableOut workbench，升级为：

```text
Markdown-first Report Composition System
  + TableOut engine
  + FigureOut engine
  + provenance / annotation / preview
```

因此前端选型不能只看页面框架，还要同时考虑：

- Markdown source 是否稳定
- AI 是否容易整篇和局部修改
- fenced block 是否能精确定位和运行
- 普通用户是否能通过即时 preview 和 block editor 使用系统
- 后续是否能支持批注、协作、富编辑和导出

结合 Proofic 产品定位，前端还必须区分两类核心工作区：

- `Fabric Workspace`
  给撰写报告、构建证据结构、调整模板和图表的人使用
- `Clarion Workspace`
  给审阅报告、理解结果、批注和推动修改闭环的人使用

这两者不是两个完全独立产品，而是同一套 report source / artifact / provenance 上的两种工作模式。

## 一句话结论

推荐第一阶段采用：

```text
React + TypeScript + Vite
CodeMirror 6 as Markdown source editor
Plotly for FigureOut interactive preview
Sidecar annotation store
```

Milkdown / Tiptap 可以作为第二阶段的视觉编辑层候选，但不应在第一阶段成为 source of truth。

Monaco 不建议作为 report editor。

## 0. Proofic 前端分层

Proofic 的产品结构是：

```text
Fabric -> 构建证据结构
Clarion -> 理解、解释、审阅证据
Review Loop -> Clarion feedback 回写 Fabric
```

前端应直接体现这条产品线。

## 0.1 Fabric Workspace

面向：

- 统计分析人员
- medical writer
- 报告撰写者
- 模板配置者

核心任务：

- 编辑 Markdown report source
- 编辑 `{tableout}` / `{figureout}` fenced block
- 选择 template / pattern
- 运行 block
- 查看 diagnostics
- 调整表、图、文字结构
- 接收 Clarion review feedback 并回写

典型界面：

```text
Markdown editor
  + block editor
  + dataset / template panel
  + preview
  + diagnostics
  + provenance inspector
```

## 0.2 Clarion Workspace

面向：

- 审阅者
- 医学负责人
- 临床团队
- 质量审查人员
- 非技术报告阅读者

核心任务：

- 阅读 rendered report
- 查看结果解释和 provenance
- 对段落、表格、图形、cell、mark 批注
- 提交修改建议
- 跟踪修改状态
- 比较不同 report revision

典型界面：

```text
Report reader
  + evidence/provenance drawer
  + annotation sidebar
  + review status
  + change request panel
  + revision comparison
```

Clarion 不直接暴露大段 Markdown 和 DSL，除非用户主动进入 source mode。

## 0.3 为什么不拆成两个前端 app

不建议第一阶段做两个完全独立 app。

原因：

- Fabric 和 Clarion 共享同一个 report document
- annotations / review requests 必须能定位到 source range 和 artifact id
- review loop 需要从 Clarion 直接创建 Fabric change request
- provenance / artifact / block index 不应复制两套

推荐做法：

```text
一个 report-web app
  -> /fabric
  -> /clarion
  -> shared report state / artifact cache / annotation store
```

这样代码边界清晰，但交互闭环不割裂。

## 1. 核心判断：Markdown source truth 不能丢

系统最重要的用户侧合同是：

```text
一份 Markdown report source
  + fenced executable blocks
  + 普通 Markdown 正文
```

原因：

- AI 容易整篇撰写
- AI 容易局部 patch
- 人能读懂源码
- fenced block 能按 engine 路由
- block id / source range / diagnostics 容易建立
- Git diff 和审计更自然

因此第一阶段必须坚持：

```text
Markdown text is the source of truth.
```

富编辑器可以存在，但只能是 Markdown 的 projection / editing surface。

## 2. “多加一层”的代价

可以在 Milkdown 或 Tiptap 后面再加一层纯 Markdown，但这不是免费抽象。

这会形成：

```text
富编辑器 document model
  <-> Markdown source
  <-> ReportDocument IR
  <-> block artifacts
```

主要成本：

- 双向同步
- source range 维护
- fenced block round-trip
- AI patch 应该打到 JSON 还是 Markdown
- 用户编辑富文本后如何保留原始 fenced block 格式
- comments anchor 如何在 JSON / Markdown / artifact 之间重连
- 预览更新会不会滞后

结论：

- 能做
- 但不适合第一阶段做
- 第一阶段先让 Markdown source + preview + block editor 跑顺
- 第二阶段再加富编辑 projection

## 3. 编辑器选型

## 3.1 CodeMirror 6

推荐第一阶段主编辑器。

适合：

- Markdown source editing
- fenced block extraction
- source range tracking
- diagnostics underline
- inline widget / block toolbar
- AI patch preview
- DSL sublanguage highlighting

优势：

- Markdown 源文本是天然真相
- 与后端 parser / diagnostics / source span 容易对齐
- AI 修改文本最直接
- 可以通过 decorations 和 widgets 做块级体验

限制：

- 默认不是 WYSIWYG
- 普通非技术用户需要依赖右侧即时 preview 和 block editor

推荐第一阶段体验：

```text
左侧 CodeMirror Markdown source
右侧 rendered report preview
点击 preview block -> 定位 source range
点击 fenced block -> 打开 TableOut / FigureOut block editor
```

## 3.2 Milkdown

Milkdown 是 WYSIWYG Markdown editor，基于 ProseMirror / Remark / Y.js。

适合第二阶段评估。

优势：

- 更接近“用户看不懂 Markdown 也能编辑”的体验
- Markdown-native，比 Tiptap 更贴近当前主源路线
- 可通过插件扩展
- 支持协作基础设施方向

风险：

- fenced executable block 的 round-trip 需要深度定制
- source range 和 diagnostics 需要额外桥接
- AI patch 若打到 Markdown，还要同步回 ProseMirror model
- 如果打到 ProseMirror model，又会削弱 Markdown-first

建议：

- 不作为第一阶段主编辑器
- 第二阶段作为 visual Markdown editor candidate
- 只能作为 Markdown projection，不允许成为唯一真相

## 3.3 Tiptap

Tiptap 是很强的 headless rich-text editor，基于 ProseMirror。

适合：

- Notion-like block editing
- comments
- collaboration
- AI suggestion UI
- rich document editing

风险：

- 内部主模型是 JSON document tree
- 与 Markdown-first source truth 有天然拉扯
- 高级 AI / comments / collaboration / document history 有平台和付费功能
- 如果过早引入，系统会变成 JSON doc first，而不是 Markdown first

建议：

- 不作为第一阶段主编辑器
- 若未来重视高级富编辑和协作，可作为 paid/pro feature 候选
- 引入时必须约束为 Markdown projection / block UI，不得替代 Markdown source

## 3.4 Monaco

Monaco 是 VS Code 的浏览器代码编辑器。

适合：

- 单个 DSL block 的高级代码编辑
- autocomplete / hover / language service
- 类 IDE 的编辑体验

不适合：

- Markdown report authoring 主编辑器
- 块级写作体验
- 轻量 report workbench

原因：

- 偏代码 IDE
- 体积和集成复杂度较高
- report authoring 的 block UI、preview、comments 并不是它的强项

建议：

- 第一阶段不用
- 后续如果某些 DSL block 需要强 language service，可局部引入

## 4. 为什么选 React + Vite

推荐：

```text
React + TypeScript + Vite
```

原因：

- AI 对 React 生成更稳定
- 编辑器、Plotly、ProseMirror、Tiptap、Milkdown、CodeMirror 集成样例更多
- 复杂工作台状态更容易找到成熟方案
- Vite 足够轻，适合 wasm-heavy SPA
- 不需要 Next.js 的 SSR / routing / server boundary

不建议第一阶段用 Next.js：

- 系统主要是前端与 wasm 交互
- SEO 和 SSR 不是目标
- Next 会引入 client/server 边界，增加 AI 犯错面

## 5. React Compiler 的位置

React Compiler 是 build-time 优化器。

它的作用是：

- 自动优化 React component / hook
- 减少手写 `useMemo / useCallback / React.memo`
- 降低 AI 在性能优化上写错 memo 的概率

它不能替代：

- 状态边界设计
- source truth 设计
- block artifact cache
- provenance model

建议：

- 可以在 React 工程稳定后启用
- 不把它作为架构核心
- 仍然需要清晰的数据流和 store 边界

## 6. 前端状态分层

推荐状态分四类：

## 6.1 Source State

负责：

- Markdown source
- current selection
- source ranges
- unsaved changes

建议由 CodeMirror + lightweight store 管理。

## 6.2 Compile / Artifact State

负责：

- block index
- diagnostics
- table artifacts
- figure artifacts
- render status

建议用 TanStack Query 管理异步请求和缓存。

## 6.2.1 Wasm Loading State

项目体积会逐步变大，不能默认把所有 Rust 能力和图形依赖一次性加载。

前端应把 wasm 当成可按需加载的 engine package：

```text
report-wasm
  report source / block index / annotation anchor / composition

tableout-wasm
  TableOut DSL compile / table artifact / table inspector

figureout-wasm
  FigureOut DSL compile / render spec / figure inspector
```

第一阶段可以只有 `report-wasm`，但前端代码结构必须预留 lazy loader，避免以后从一个大 wasm 包拆分时大改。

推荐加载策略：

```text
应用启动
  -> load React shell
  -> lazy load report-wasm only when opening a report

Fabric 打开 table block
  -> lazy load tableout-wasm

Fabric 打开 figure block
  -> lazy load figureout-wasm
  -> lazy load Plotly chunk only when interactive figure preview is needed

Clarion 审阅报告
  -> load report artifact reader
  -> 不加载 TableOut / FigureOut editor wasm
  -> 只有查看 provenance 或重新渲染 block 时才加载对应 engine
```

推荐设置独立模块：

```text
features/wasm-loader/
  engines/
    reportEngine.ts
    tableoutEngine.ts
    figureoutEngine.ts
  state/
  errors/
```

所有 feature 通过 `wasm-loader` 调 engine，不允许组件中散落 `import()` wasm package。

## 6.3 UI State

负责：

- active block
- selected preview element
- opened inspector
- pane layout
- editor mode

建议用 Zustand 或 Jotai。

## 6.4 Annotation State

负责：

- comments
- review notes
- anchors
- resolution status

建议 sidecar store，不写入 Markdown 主文档。

## 6.5 Review Loop State

负责：

- review requests
- suggested changes
- source patch proposals
- accepted / rejected / resolved 状态
- feedback 与 block / artifact / annotation 的关联

Review Loop 不应直接修改 Markdown。

推荐流程：

```text
Clarion annotation / change request
  -> review-loop state
  -> Fabric shows proposed patch
  -> author accepts / edits / rejects
  -> Markdown source updates
  -> block recompiles
  -> Clarion shows resolved revision
```

这条链路是 Proofic 区别于静态报告工具的关键。

## 7. 前端目录建议

推荐重构后的目录：

```text
apps/report-web/src/
  app/
    App.tsx
    providers/
    routes/

  features/
    fabric-workspace/
      components/
      state/
      services/

    clarion-workspace/
      reader/
      review-panel/
      evidence-drawer/
      revision-compare/
      state/
      services/

    markdown-editor/
      components/
      codemirror/
      block-widgets/
      diagnostics/
      source-map/

    report-preview/
      components/
      artifact-renderers/
      selection/

    block-index/
      parser/
      types/
      services/

    tableout/
      editor/
      preview/
      inspector/
      services/
      types/

    figureout/
      editor/
      preview/
      plotly-adapter/
      services/
      types/

    annotations/
      components/
      anchors/
      store/

    review-loop/
      components/
      patch-preview/
      requests/
      store/
      services/

    wasm-loader/
      engines/
      state/
      errors/

    plugin-loader/
      registry/
      executors/
      state/
      errors/

    dataset/
      import/
      profile/
      registry/

    provenance/
      components/
      services/

    diagnostics/
      components/
      types/

  shared/
    api/
    contracts/
    ui/
    state/
    utils/
```

## 7.1 Workspace 边界

`fabric-workspace` 可以 import：

- markdown-editor
- block-index
- tableout
- figureout
- report-preview
- diagnostics
- provenance
- review-loop

`clarion-workspace` 可以 import：

- report-preview
- annotations
- provenance
- review-loop
- diagnostics summary

`clarion-workspace` 不应直接依赖：

- CodeMirror internals
- TableOut DSL editor internals
- FigureOut DSL editor internals

如果 Clarion 需要提出修改，应通过 `review-loop` 生成 change request，而不是直接改 source。

## 7.2 共享域模块

下面这些模块必须独立于 Fabric / Clarion：

- `block-index`
- `report-preview`
- `annotations`
- `review-loop`
- `provenance`
- `diagnostics`
- `shared/contracts`

这些是交互闭环的公共基础。

`wasm-loader` 也必须独立于 Fabric / Clarion。Fabric、Clarion、TableOut、FigureOut 都可以请求 engine，但不能直接控制 wasm package 初始化细节。

`plugin-loader` 负责根据 plugin key / method / pattern 选择统计 executor。它可以调用 `wasm-loader` 加载对应 wasm package，但 TableOut / FigureOut editor 不应直接 import 某个统计 wasm。

## 8. 核心前端数据流

推荐主链：

```text
Markdown source
  -> block extraction
  -> block index
  -> compile selected/all blocks via wasm
  -> artifacts
  -> report preview
  -> selection / annotation / inspector
```

用户操作：

```text
Edit Markdown
  -> update source state
  -> re-extract blocks
  -> debounce compile
  -> update preview
```

点击 preview：

```text
preview element
  -> artifact id / block id / element id
  -> locate source range
  -> open block editor or provenance inspector
```

Clarion 批注：

```text
Reviewer selects paragraph / table cell / figure mark
  -> creates annotation anchored to source/block/artifact
  -> optionally creates change request
  -> Fabric sees pending feedback
```

Review Loop：

```text
Fabric opens change request
  -> sees linked annotation and artifact context
  -> AI or author proposes Markdown patch
  -> patch preview
  -> accept / edit / reject
  -> recompile affected blocks
  -> resolve request
```

AI 修改：

```text
AI patch Markdown source
  -> show diff
  -> apply text patch
  -> re-extract / recompile
```

## 9. 即时 Preview 策略

普通用户看不懂 Markdown，因此即时 preview 是核心能力。

第一阶段推荐 split view：

```text
左：Markdown source + block widgets
右：report preview
```

块级体验：

- fenced block 顶部显示 run / edit / preview / comment
- block diagnostics inline 展示
- block artifact 在右侧对应位置展示
- 点击 artifact 可回到 source block

后续可以增加 focused mode：

```text
只显示 preview + 当前 block editor
隐藏 Markdown source
```

但 source 仍然是 Markdown。

## 9.1 Clarion Preview 策略

Clarion 的 preview 不是 authoring preview，而是 evidence reader。

应强调：

- 清晰阅读
- 批注
- provenance
- revision status
- change request
- source 隐藏

Clarion preview 必须保留 artifact element id。

例如：

- paragraph id
- table block id
- table cell id
- figure block id
- figure mark id
- caption id

这些 id 是 annotation 和 review loop 的锚点。

### 9.1.1 Clarion 长报告阅读模式

Clarion 面向真实报告审阅时，不能只提供全文长滚动。报告章节、图表和 provenance 增多后，全文模式会让读者迷失当前位置，也会挤占 Fabric / Clarion 双 workspace 下的横向空间。

当前阅读层采用三种模式：

- 全文：显示完整 section flow，适合快速搜索和全局检查。
- H1 分页：以 H1 section 作为阅读页；点击目录中的 H2/H3 时，切换到所属 H1 页并滚动到目标 section。
- H2 分页：以 H2 section 作为阅读页；H3 作为页内锚点；H1 只在存在直接内容时保留为轻量上下文页，避免内容丢失。

实现边界：

- report artifact tree 仍保留完整层级，目录继续使用树结构。
- reader body 使用扁平 section flow，分页只是在扁平流上做可见区间切片。
- Opening 是报告开头节点，视觉上与 H1 同级，不作为正文外壳包裹后续章节。
- section / artifact id 必须稳定保留，目录跳转、批注、provenance 和 review loop 都依赖这些锚点。
- 页脚翻页只切换 reader page，不修改 artifact 数据，不影响 Fabric source。

## 10. 富编辑器后置策略

第二阶段如需富编辑体验，推荐顺序：

1. 先试 Milkdown
2. 再评估 Tiptap
3. Monaco 只作为 DSL block editor 候选

引入条件：

- Markdown round-trip 可控
- fenced executable block 不丢失
- source range 可重建
- AI patch 仍可作用于 Markdown
- comments anchor 能跨 Markdown / visual editor / artifact 重连

如果这些条件不满足，不应引入富编辑器作为主编辑器。

## 11. UI / UX 原则

这是专业临床报告工作台，不是营销页。

界面应偏：

- 高密度
- 扫描友好
- 稳定
- 工作流清晰
- 左中右 pane 可调整
- preview 与 source 双向定位

避免：

- 大面积卡片式 landing 风格
- 过度装饰
- 前端本地推断表图语义
- 把 report preview 做成不可定位的静态 HTML

## 11.1 Fabric Workspace 当前 UI 约定

Fabric 是写作和结构化 authoring 的入口，界面应优先保障可读性、定位感和 block 编辑效率。

当前实现采用以下约定：

- 编辑器使用浅色高对比主题，避免黑底低对比文本影响长时间阅读。
- Fabric 顶部保留 compile 主动作，并把状态、block 数和 diagnostics 数量做成可扫描状态条。
- Report Source 与 Pattern Controls 分成左右 pane；source 保持 Markdown truth，pattern controls 只通过 registry / manifest / block contract 修改 DSL。
- Pattern Controls 展示的是轻量能力与参数，不直接承担插件执行、HTML 排版或 artifact 渲染。
- 表单、chip、状态提示统一使用小半径、低装饰、高密度样式，适配临床报告工作台的重复操作场景。

这个约定来自插件生命周期里的边界原则：插件负责计算，UI 负责读取轻量 manifest / registry 并生成稳定输入，最终 artifact 仍由统一 binding / render 链路消费。

## 12. 实施顺序

## 12.1 Phase 1：React + CodeMirror skeleton

完成：

- React + Vite scaffold
- Fabric Workspace skeleton
- Clarion Workspace skeleton
- CodeMirror Markdown editor
- fenced block extraction
- block index
- preview placeholder

## 12.2 Phase 2：TableOut block runner

完成：

- `{tableout}` block route
- TableOut DSL compile via wasm
- table artifact preview
- diagnostics mapping

## 12.3 Phase 3：FigureOut block runner

完成：

- `{figureout}` block route
- FigureOut DSL compile placeholder
- Plotly preview adapter
- figure artifact selection

## 12.4 Phase 4：Annotations and provenance

完成：

- sidecar annotations
- source / block / artifact anchors
- provenance inspector
- Clarion annotation sidebar

## 12.5 Phase 5：Review Loop

完成：

- change request model
- patch preview
- Fabric accept / reject / revise
- affected block recompile
- Clarion resolved state

## 12.6 Phase 6：Visual editing experiment

评估：

- Milkdown visual Markdown editor
- Tiptap rich block editor
- 是否保留 Markdown source as truth

## 13. 结论

当前最稳路线：

```text
React + TypeScript + Vite
CodeMirror 6 first
Markdown source as truth
即时 preview 解决非技术用户体验
Fabric / Clarion 双 workspace
Review Loop 作为共享模块
Milkdown / Tiptap 后置评估
Monaco 不做 report editor
```

这条路线能控制第一阶段复杂度，同时不封死后续富编辑、评论、协作和 AI 写作体验。
