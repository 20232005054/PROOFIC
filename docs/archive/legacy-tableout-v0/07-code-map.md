# 代码目录落点

## 目标

这份文档把 DSL-first 架构落到具体代码目录。

目标不是一次把所有文件都建完，而是先把核心职责边界定死，避免后续把业务逻辑重新冲回前端。

## 总体目录

```text
repo/
  apps/
    web/
  crates/
    core/
    wasm/
  docs/
```

## 前端目录落点

```text
apps/web/src/
  features/
    authoring/
    preview/
    provenance/
    diagnostics/
    workbench/
  shared/
    contracts/
    ui/
```

## 前端功能落点

- `features/authoring`
  - DSL 编辑器
  - 语法提示
  - 错误定位
  - 模板插入
- `features/preview`
  - HTML 结果容器
  - cell click 事件接线
- `features/provenance`
  - provenance drawer
  - provenance 详情视图
- `features/diagnostics`
  - 语法错误
  - 语义错误
  - 编译诊断
- `features/workbench`
  - 工作台布局
  - 请求编排
  - store 注入

前端不承载：

- 统计默认值推断
- 变量类型主判定
- 表格计算
- provenance 拼装

## 后端目录落点

```text
crates/core/src/
  domain/
  semantics/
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

## 后端功能落点

- `domain`
  - 基础领域对象
- `semantics`
  - `VariableCatalog`
  - `DatasetSemanticProfile`
  - `AnalysisSet`
- `dsl`
  - source document
  - AST
  - statement model
  - source span
- `intent`
  - `NormalizedSummaryIntent`
  - `NormalizedContrastIntent`
  - `NormalizedModelIntent`
- `policy`
  - summary 统计规则
  - comparison policy
  - estimand / missing data / sensitivity
- `compiler`
  - AST 标准化
  - intent 编译
  - execution plan 编译
- `execution`
  - 内建统计执行器
  - 插件执行调度
- `binding`
  - result to cell binding
  - scope mapping
- `render`
  - `RenderedHtmlTable`
  - HTML cell 钩子输出
  - 其他格式渲染
- `provenance`
  - `CellProvenance`
  - `ProvenanceIndex`
- `audit`
  - 审计包
  - 回放协议
- `plugins`
  - 插件注册
  - 插件 manifest
  - 插件执行与归一化
- `formats`
  - RTF / DOCX / ASCII 适配

## wasm 目录落点

```text
crates/wasm/src/
  facades/
  bridge/
  codecs/
```

## wasm 职责

- 暴露粗粒度工作流门面
- 负责 web 与 core 的桥接
- 负责 JSON / typed array 编解码
- 不复制 core 中的领域决策

## 当前第一版优先级

优先级最高的目录是：

1. `dsl`
2. `intent`
3. `compiler`
4. `execution`
5. `binding`
6. `render`
7. `provenance`

原因是这些目录直接决定：

- DSL 是否可稳定编译
- summary 主链是否可闭环
- HTML 是否能成为正式输出
- cell 是否能被正确追溯

## 下一步目录建议

1. 先在 `core` 中补 `dsl/`
2. 再在 `render/` 中引入正式输出对象
3. 再在 `wasm/facades/` 中定义统一工作流门面
4. 最后让 `web` 对齐成 DSL editor + HTML preview + provenance drawer
