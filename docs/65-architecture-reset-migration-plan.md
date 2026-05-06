# 架构重启与迁移策略

## 目标

这份文档定义从当前 TableOut 单引擎工程，迁移到 Markdown-first Report Composition System 的策略。

重点回答：

1. 是否应该在当前项目内新建前后端目录
2. 旧代码是原地改，还是复制/改造进新目录
3. 如何避免 AI 重构时只新增不删除，逐步堆成屎山
4. 外部 Rust 统计分析代码应如何进入系统

## 一句话结论

推荐采用：

```text
新目录重建主线
旧目录冻结为 legacy/reference
按白名单迁移可复用代码
迁移完成后删除旧路径
```

不推荐继续在旧目录里边改边堆。

也不推荐把外部统计分析代码直接复制进 `core` 主路径。应先作为：

```text
external reference / plugin-lab / vendor candidate
```

进入仓库，再按 plugin contract 分批改造。

## 1. 为什么不在旧目录上继续填

当前项目已经有可用沉淀：

- DSL lexer / parser / AST
- normalized intent
- contrast executor
- layout graph
- provenance
- wasm facade
- Svelte workbench

但这些沉淀都是围绕旧主线长出来的：

```text
TableOut single workbench
  -> DSL compile
  -> HTML preview
```

现在目标已经变成：

```text
Markdown-first report system
  -> tableout-core engine
  -> figureout-core engine
  -> report preview
  -> annotation / provenance
```

如果继续在旧目录上加：

- 新 report 层
- 新 frontend
- 新 FigureOut
- 新 Canonical IR
- 新 plugin contract

很容易出现：

- 新旧 parser 并存
- 新旧 compile response 并存
- 新旧 preview 并存
- 前端状态重复
- 旧字段长期兼容
- AI 继续“补洞式开发”

因此需要用新目录强制重新划边界。

## 2. 推荐迁移形态

## 2.1 新主线目录

后端推荐新目录：

```text
crates/
  report-shared/
  tableout-core/
  figureout-core/
  report-core/
  report-wasm/
```

其中：

```text
report-shared    共享基础 contract
tableout-core    TableOut DSL / CanonicalTable / table execution
figureout-core   FigureOut DSL / CanonicalFigure / RenderSpec
report-core      Markdown report composition / block routing / annotations
report-wasm      wasm facade
```

这里的 `report-wasm` 不是说只有 report 层需要 wasm。

更准确地说：

- `tableout-core` / `figureout-core` / `report-core` 是纯 Rust core crate
- wasm crate 是 browser-facing facade，只负责把 Rust core 暴露给前端
- core crate 本身不应该写 `wasm-bindgen` UI contract
- 一个 wasm facade 可以依赖多个 core crate，并把它们编译进同一个 wasm package

第一阶段保留一个 `report-wasm` 是为了减少工程启动复杂度。

但如果项目体积开始变大，不能长期只靠一个大 wasm 包。推荐从架构上预留可拆分的 wasm facade：

```text
crates/
  report-shared/
  tableout-core/
  figureout-core/
  report-core/
  report-wasm/       report composition / block index / shared facade
  tableout-wasm/     TableOut editor / compile / render facade
  figureout-wasm/    FigureOut editor / compile / render facade
```

推荐原则：

- `*-core` 放领域逻辑和可测试纯 Rust
- `*-wasm` 放浏览器 API、serde codec、wasm-bindgen wrapper
- wasm facade 可以拆，core crate 不为前端打包方式妥协
- 前端按 block 类型懒加载对应 wasm package

不推荐把 tableout / figureout 都塞进 `report-core`。

原因：

- TableOut 和 FigureOut 可以独立开发和测试
- 两套 DSL 不应共用一个 parser
- report-core 应只关心 fenced block 路由和 report composition
- 后续 FigureOut 可以作为相对独立子项目推进，但不需要未来复制合并

如果暂时不拆 crate，也至少应保持同样的模块边界。但从“避免旧代码污染新主线”的角度，推荐直接新 crate：

```text
crates/report-shared
crates/tableout-core
crates/figureout-core
crates/report-core
crates/report-wasm
```

前端推荐新目录：

```text
apps/report-web/
```

旧前端：

```text
apps/web/
```

冻结为 legacy reference。

## 2.2 旧目录定位

旧目录不再继续作为主开发路径。

推荐标记：

```text
apps/web/                legacy frontend reference
crates/core/             legacy engine reference until migrated
crates/wasm/             legacy wasm reference until migrated
```

迁移期间可以保留运行能力，但不继续在旧目录加新架构功能。

## 3. 复制/改造策略

你提出的“需要时从旧前后端文件夹 copy 文件或 function 进新目录”是合理的。

但要加硬规则。

## 3.1 允许复制的条件

只有满足下面条件才复制：

- 目标模块边界已定义
- 新路径已有 owner
- 复制后立即改造成新 contract
- 不保留旧字段兼容
- 有测试或 fixture 覆盖

例如可以迁移：

- source span 类型
- diagnostics model
- lexer token 设计
- layout graph 经验
- provenance id 思路
- wasm facade 编解码模式

## 3.2 不允许复制的内容

不建议直接复制：

- 旧 frontend component tree
- 大型 Svelte workbench 状态
- 旧 compile response 原样结构
- 混合 summary/contrast 的临时 contract
- 已经偏 renderer 的对象当 canonical IR

这些只能作为参考，不应原样搬迁。

## 3.3 迁移方式

推荐不是 copy whole file，而是：

```text
read old file
extract useful concept
write new module against v1 contract
delete copied transitional glue
```

如果确实要复制文件，应在同一个任务里完成：

- rename
- contract rewrite
- dead code removal
- test update

## 4. 防止 AI 堆屎山的工程规则

## 4.1 每次迁移必须有 delete list

迁移任务必须同时写：

```text
Add
Move
Rewrite
Delete
Keep as reference
```

不能只写 Add。

## 4.2 不允许长期双主线

例如：

- 旧 compile response 和新 compile response 不能长期都作为主合同
- 旧 Svelte workbench 和新 React workbench 不能同时继续扩功能
- 旧 DSL printer 和新 DSL printer 不能都输出正式语法

可以短期并存，但必须有退役条件。

## 4.3 新模块必须先定义 contract

AI 最容易在缺少 contract 时堆实现。

因此新模块顺序应是：

```text
types / contract
fixtures
compiler stub
implementation
delete old route
```

## 4.4 Legacy import 禁止规则

新主线不应随意 import legacy 模块。

推荐规则：

```text
report-shared 不 import legacy internals
tableout-core 不 import crates/core legacy internals
figureout-core 不 import crates/core legacy internals
report-core 不 import crates/core legacy internals
report-web 不 import apps/web internals
```

如果必须复用，先搬到：

```text
report-shared/
```

再由新旧路径共同引用，或直接迁移后删除旧引用。

## 5. 外部 Rust 统计分析代码如何处理

你有一整套 Rust 统计分析代码，可以改造成 plugin。这是高价值资产，但不建议直接复制进 `core` 主路径。

原因：

- 外部代码很可能有自己的数据模型
- 错误处理、依赖、输入输出合同可能不同
- 直接混入 core 会污染主 contract
- 后续 plugin boundary 会变模糊

## 5.1 推荐放置方式

第一阶段放到：

```text
external/
  stat-rust-reference/
```

或：

```text
crates/plugin-lab/
  stat-reference/
```

如果版权和依赖允许，也可以作为 git submodule / subtree / vendor reference。

推荐命名：

```text
crates/plugin-lab/
  legacy-stats/
```

其中 `plugin-lab` 表示：

- 可编译实验区
- 不属于稳定 core contract
- 用来逐步包成正式 plugin

## 5.2 什么时候复制进正式系统

只有当某个统计能力已经被正式 plugin contract 包住，才进入正式 engine。

路径：

```text
external rust stats
  -> plugin-lab adapter
  -> ResultAtom contract
  -> tableout-core / figureout-core engine consumption
```

## 5.3 plugin 改造原则

每个 plugin 必须输出统一 result atoms，而不是私有结构直达 renderer。

推荐接口思路：

```text
PluginInput
  dataset scope
  variables
  grouping
  method params
  policy bundle

PluginOutput
  result atoms
  diagnostics
  provenance refs
```

不允许：

- plugin 直接生成 HTML
- plugin 直接生成 Plotly spec
- plugin 直接生成 table cell
- plugin 绕过 CanonicalTable / CanonicalFigure

## 5.4 什么时候只作为参考

如果外部统计代码暂时不方便改造，可以只放：

```text
reference/
```

不纳入 workspace 编译。

适合：

- 代码量大
- 依赖复杂
- 还没决定 plugin contract
- 只是给 AI/开发者参考算法实现

但正式调用前必须搬进 `plugin-lab` 并建立 adapter。

## 6. 推荐的新工程结构

## 6.1 顶层

```text
repo/
  apps/
    report-web/
    web/                 legacy

  crates/
    report-shared/
    tableout-core/
    figureout-core/
    report-core/
    report-wasm/
    tableout-wasm/       optional when wasm bundle must split
    figureout-wasm/      optional when wasm bundle must split
    plugin-lab/
    core/                legacy
    wasm/                legacy

  external/
    stat-rust-reference/ optional

  docs/
```

## 6.2 report-shared

```text
crates/report-shared/src/
  diagnostics/
  source_span/
  provenance/
  semantics/
  profiling/
  registry/
  result_atom/
  dataset/
  filters/
  formats/
```

`report-shared` 只能放无 engine 偏向的稳定基础合同。

不应放：

- TableOut 专属 AST
- FigureOut 专属 layer
- renderer-specific spec
- UI 状态

## 6.3 tableout-core

```text
crates/tableout-core/src/
  dsl/
  intent/
  canonical/
  compiler/
  execution/
  projection/
  render/
  plugins/
```

职责：

- TableOut DSL parser / printer
- CanonicalTable
- ResultAtom 绑定
- table projection / layout
- table artifact

## 6.4 figureout-core

```text
crates/figureout-core/src/
  dsl/
  canonical/
  compiler/
  execution/
  render_spec/
  renderers/
    plotly/
    svg_static/
  patterns/
```

职责：

- FigureOut DSL parser / printer
- CanonicalFigure
- RenderSpec
- figure pattern registry
- Plotly adapter
- 后续 SVG/static renderer

## 6.5 report-core

```text
crates/report-core/src/
  markdown/
  block_index/
  composition/
  annotations/
  routing/
  artifacts/
  export/
```

职责：

- Markdown report source parsing
- fenced block extraction
- block id / source range
- `{tableout}` 路由到 `tableout-core`
- `{figureout}` 路由到 `figureout-core`
- report-level artifacts / annotations / composition

不负责：

- table DSL parsing
- figure DSL parsing
- statistical execution internals
- renderer-specific plot logic

## 6.6 report-wasm

```text
crates/report-wasm/src/
  facades/
  bridge/
  codecs/
```

职责：

- browser wasm API
- compile report
- compile selected block
- render artifact
- inspect provenance

定位：

- 适合做 report-level API
- 适合启动阶段统一暴露最小能力
- 不应长期无限吸收 TableOut / FigureOut 的全部重型能力

如果 wasm 包体积、初始化时间、FigureOut 依赖或统计插件依赖开始变重，应拆出专门 wasm facade。

## 6.6.1 可拆分 wasm facade

推荐预留：

```text
crates/tableout-wasm/src/
  facades/
    compile_table.rs
    edit_table.rs
    render_table.rs
  codecs/
  lib.rs

crates/figureout-wasm/src/
  facades/
    compile_figure.rs
    render_plotly_spec.rs
    inspect_figure.rs
  codecs/
  lib.rs
```

职责：

- `tableout-wasm` 只服务 `{tableout}` block
- `figureout-wasm` 只服务 `{figureout}` block
- `report-wasm` 只服务 report source、block index、annotation anchor、artifact composition

这样前端可以做到：

```text
打开报告
  -> load report-web shell
  -> load report-wasm for block index

点击或运行 table block
  -> dynamic import tableout-wasm

点击或运行 figure block
  -> dynamic import figureout-wasm
  -> dynamic import plotly renderer chunk if needed

打开审阅视图
  -> 不加载 tableout editor / figureout editor wasm
  -> 只加载 artifact reader 和 annotation / provenance 能力
```

第一阶段可以只建 `report-wasm`，但目录和前端 loader 不要写死“所有能力都从 report-wasm 来”。

如果现在就希望避免后续重构，可以一开始就新建三个 wasm facade：

```text
crates/report-wasm/
crates/tableout-wasm/
crates/figureout-wasm/
```

其中 `tableout-wasm` / `figureout-wasm` 可以先是空 facade 或 smoke API。

## 6.7 report-web

```text
apps/report-web/src/
  app/
  features/
    fabric-workspace/
    clarion-workspace/
    markdown-editor/
    block-index/
    report-preview/
    tableout/
    figureout/
    annotations/
    review-loop/
    dataset/
    provenance/
    diagnostics/
    wasm-loader/
    plugin-loader/
  shared/
```

`wasm-loader` 负责统一管理：

- wasm package dynamic import
- 初始化状态
- 版本信息
- 加载错误
- worker 通信
- lazy cache

不要让每个 feature 自己散乱 `import()` wasm。

`plugin-loader` 负责统一管理统计方法 executor：

- 读取轻量 manifest registry
- 根据 method / plugin key / loading hint 选择 executor
- 通过 `wasm-loader` 加载对应 wasm package
- 返回统一 ResultAtom / diagnostics / provenance

不要让 TableOut / FigureOut 的 UI 组件直接 import 某个统计插件 wasm。

推荐目录：

```text
apps/report-web/src/features/plugin-loader/
  registry/
  executors/
  state/
  errors/
```

## 7. 迁移顺序

## 7.1 Phase 0：冻结旧主线

- 不再向 `apps/web` 增加新架构功能
- 不再向旧 compile response 增加长期字段
- 只允许 bugfix 和参考

## 7.2 Phase 1：建立新 workspace

- 新建 `apps/report-web`
- 新建 `crates/report-shared`
- 新建 `crates/tableout-core`
- 新建 `crates/figureout-core`
- 新建 `crates/report-core`
- 新建 `crates/report-wasm`
- 如果决定从第一天控制包体积，同时新建 `crates/tableout-wasm` 和 `crates/figureout-wasm` 空 facade
- 新建空 contract 和 smoke tests

## 7.3 Phase 2：迁移 shared contracts

优先迁移：

- diagnostics
- source span
- provenance refs
- dataset/profile contracts
- result atom

这些进入 `report-shared`。

## 7.4 Phase 3：TableOut v1 最小链

迁移/重写：

- table DSL parser
- CanonicalTable
- ResultAtom
- HTML artifact
- wasm compile/render facade

这些进入 `tableout-core`。调用路径是：

```text
report-core 负责 block routing
report-wasm 或 tableout-wasm 负责 browser facade
```

## 7.5 Phase 4：Markdown block runner

实现：

- Markdown fenced block extraction
- `{tableout}` route
- block index
- source range
- preview artifact

## 7.6 Phase 5：FigureOut v1 skeleton

实现：

- figure DSL parser
- CanonicalFigure
- RenderSpec
- Plotly adapter placeholder

这些进入 `figureout-core`。调用路径是：

```text
report-core 负责 block routing
report-wasm 或 figureout-wasm 负责 browser facade
```

## 7.7 Phase 6：删除旧路径

当新路径覆盖关键能力后：

- 删除或归档旧 Svelte workbench
- 删除旧 compile response 主链
- 删除旧临时 summary/contrast authoring glue

## 8. 决策建议

建议你现在就采用：

```text
新目录重建
旧目录冻结
白名单迁移
core 五 crate 分层：report-shared / tableout-core / figureout-core / report-core / report-wasm
可选 wasm facade：tableout-wasm / figureout-wasm
外部统计代码进 plugin-lab / external reference
迁移任务必须带 delete list
```

这样既能利用旧代码经验，又能防止 AI 持续在旧结构上补丁式堆叠。

## 结论

你的直觉是对的。

在当前历史负担小、目标架构已经发生变化的阶段，最稳的办法不是原地微调，而是：

```text
新建 report-shared / tableout-core / figureout-core / report-core / report-wasm / report-web 主线
预留或同步新建 tableout-wasm / figureout-wasm 按需加载 facade
从旧 TableOut 代码中提取可复用思想和少量实现
不长期兼容旧路径
外部 Rust 统计代码先作为 plugin-lab/reference 管理
```

这会比继续在旧前后端目录里堆新功能更干净，也更适合 AI 参与开发。
