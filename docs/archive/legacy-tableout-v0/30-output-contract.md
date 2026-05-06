# 输出与版式合同

## 当前新增主线

当前已经增加一条正式的后端 HTML 工作流。

对外兼容入口仍然是：

`compile_dsl -> render_html -> wasm -> web preview`

但其内部主线已经拆成：

`compile_shell -> render_shell_html -> execute_and_bind -> render_bound_table_html`

这意味着右侧 preview 面板不再以“前端本地拼装表结构”为目标，而是直接承接后端返回的 HTML 字符串。

## render_html 当前职责

当前 `render_html` 兼容入口已经承担：

- 接收 `CompileDslRequest`
- 接收 `DatasetSemanticProfile`
- 接收当前数据集的 `csv_text`
- 接收 `preview_mode`
- 在后端完成最小可用 summary 求值
- 在后端生成正式 HTML
- 在 HTML 中写入基础 `data-cell-id` 与 `data-provenance-key`

其中 `shell` 模式不再要求先完成值计算。

这条链路现在已经在 `core` 与 `wasm` 中打通。

## 当前限制

当前 `render_html` 已经不是纯结构预览，但也还不是最终完整版统计引擎。

当前更准确的定位是：

- 后端正式生成的最小 summary 结果表 HTML

当前已覆盖：

- `Continuous` 变量的 `mean_sd` / `median_q1q3`
- `Categorical` / `Binary` 变量的 `count_pct`
- `show total`
- 基础 `where` 过滤求值
- `cell_id -> provenance_index` 索引生成
- `default_resolution_trace`
- `execution_nodes`

但还没有覆盖：

- 完整 compare 统计推断
- 更复杂的缺失值展示规则
- 更细的 cell provenance payload

## 目标

这份文档定义 TableOut 的输出合同。

在新的架构下，输出合同的核心不是“前端如何拼 UI”，而是“后端如何把一次 DSL 执行稳定表达为可渲染结果”。

第一版重点是：

- 后端生成 HTML table
- HTML 内含 cell 级 provenance 钩子
- 前端只负责承载、点击和展示

## 总原则

1. 输出层不重新发明统计逻辑
2. HTML 结构由后端生成
3. provenance 与 HTML 同源输出
4. 前端不拼接最终表意结构

## 标准输出对象

建议把“HTML 结果”定义为正式对象，而不是一段裸字符串。

例如：

```json
{
  "table_id": "summary.demography.001",
  "title": "Table 1. Demography and Baseline Characteristics",
  "html": "<table>...</table>",
  "provenance_index": {
    "cell:r1c2": { "cell_id": "cell:r1c2" }
  },
  "diagnostics": [],
  "export_hints": {
    "format_family": "summary-table"
  }
}
```

## HTML 合同

### 后端必须输出

- 完整 `<table>` 结构
- 稳定 `cell_id`
- 供点击使用的 provenance 引用
- 标题、脚注、表头、表体的语义结构

### 前端必须只消费

- HTML 本体
- cell click 事件
- provenance index
- diagnostics

## Cell 钩子建议

每个可追溯 cell 建议带稳定属性，例如：

- `data-cell-id`
- `data-result-key`
- `data-prov-ref`

如果 provenance payload 需要内嵌在 HTML，可采用：

- `data-prov-ref` 指向独立索引
- 或隐藏的 JSON script 节点

第一版更建议 `HTML + provenance_index` 分离返回，这样更利于调试和审计。

## Preview Mode 合同补充

当前 preview 已经正式区分两种渲染态：

- `shell`
- `final`

它们共享同一份后端 HTML / layout / provenance 主线，不允许前端自行发明占位逻辑。

其中：

- `shell` 由 `compile_shell -> render_shell_html` 直接产生
- `final` 由 `execute_and_bind -> render_bound_table_html` 产生

## 为什么不把最终 HTML 语义交给前端

如果前端自己拼接：

- 统计与展示语义容易分叉
- provenance 更容易失真
- 多终端一致性更难保证
- AI 调度时难以复用

因此第一版明确以后端为 HTML 语义唯一来源。

## 格式扩展策略

### HTML

第一版唯一强交互输出。

### ASCII / DOCX / RTF

都应复用同一套：

- `TableSpec`
- `CellBinding`
- `RenderedHtmlTable` 的语义层

不允许各输出格式单独发明表头合并、脚注挂接和 provenance 组织逻辑。

## 对前端 UI 的约束

前端 preview 区域应当设计为：

- HTML 结果容器
- provenance drawer / popover
- diagnostics panel

不应设计为前端本地表格引擎。

## 下一步输出主线建议

1. 在 `core` 中定义 `RenderedHtmlTable` 结构体
2. 明确 `html` 与 `provenance_index` 的分离或嵌入规则
3. 让 `wasm` 只暴露这个正式对象
4. 让前端 preview 只渲染该对象，不做统计层组装
