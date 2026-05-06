# 前后端目录拆分原则

## 原则

目录设计必须服务新的 DSL-first 架构。

核心原则仍然是：

- 高内聚
- 低耦合
- 功能系统优先
- 后端集中核心逻辑
- 前端保持薄 authoring / preview 壳层

## 推荐总体目录

```text
repo/
  apps/
    web/
  crates/
    core/
    wasm/
  docs/
```

## 前端建议目录

```text
apps/web/src/
  features/
    dataset/
    authoring/
    preview/
    provenance/
    diagnostics/
    workbench/
  shared/
    contracts/
    ui/
```

## 前端职责边界

### `authoring`

只负责：

- DSL 编辑器
- 语法提示
- 错误定位
- 模板插入

不负责：

- 统计推断
- 表格计算
- provenance 拼装

### `dataset`

只负责：

- 导入数据
- 选择 demo 数据
- 展示 profiling 结果
- 展示变量 meta 和 semantic hints

不负责：

- 在前端本地做统计学类型判定
- 在前端本地做领域用途推断

### `preview`

只负责：

- 渲染后端返回的 HTML
- 监听 cell 点击
- 调用 provenance 展示

### `provenance`

只负责：

- drawer / panel
- provenance 数据展示
- 后续回放入口

### `workbench`

负责把 authoring、preview、provenance 串成一个工作台。

它不应成为第二个领域引擎。

## 后端建议目录

```text
crates/core/src/
  domain/
  semantics/
  profiling/
  dsl/
  intent/
  policy/
  compiler/
  execution/
  binding/
  render/
  provenance/
  audit/
  plugins/
  formats/
```

## 后端职责边界

### `dsl`

建议新增正式目录，收口：

- source document
- lexer / parser
- AST
- statement model
- source span

### `intent`

负责标准化后的意图对象，例如：

- `NormalizedSummaryIntent`
- `NormalizedContrastIntent`
- `NormalizedModelIntent`

### `compiler`

负责：

- AST -> normalized intent
- normalized intent -> table spec
- table spec -> execution plan

### `render`

负责：

- `RenderedHtmlTable`
- cell 标识输出
- HTML 内部语义钩子

这层不应只是一个简单字符串模板目录。

### `profiling`

建议新增正式目录，收口：

- dataset profile
- variable stat profile
- semantic hint generator
- metadata registry

## wasm 建议目录

```text
crates/wasm/src/
  facades/
  bridge/
  codecs/
```

`wasm` 只暴露粗粒度动作，例如：

- `compile_dsl`
- `render_preview`
- `inspect_cell_provenance`

不承载领域默认值。

## 不建议的方式

- 不建议在前端保留大块 `semantics` 或 `grammar` 主逻辑
- 不建议继续把 authoring 设计成零散表单集合
- 不建议让 preview 自己根据 JSON 重新组装整张表
- 不建议把 provenance 逻辑塞回 UI store

## 下一步目录调整建议

1. 在 `core` 中新增 `dsl/`
2. 在 `core` 中新增 `profiling/`
3. 在 `web` 中把 `dataset` 明确成数据理解面板
4. 在 `web` 中把 `authoring` 明确成 DSL editor
5. 在 `web` 中把 `preview` 明确成 HTML viewer
6. 在 `web` 中新增 `diagnostics`，专门承接后端返回的语法和语义错误
