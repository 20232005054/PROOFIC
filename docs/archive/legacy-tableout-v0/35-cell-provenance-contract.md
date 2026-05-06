# Cell Provenance 合同

## 当前接入状态

当前 provenance 已经从“HTML 钩子模式”升级为“payload 索引模式”：

- HTML 内部使用 `data-cell-id`
- HTML 内部使用 `data-provenance-key`
- `render_html` 同时返回 `provenance_index`
- 前端点击单元格后按 `cell_id` 读取真实 provenance payload

也就是说，当前已经打通：

`后端 HTML + provenance_index -> 前端点击事件 -> Drawer payload 展示`

## 目标

这份文档定义 TableOut 在新架构下的 cell provenance 合同。

核心原则只有一句：

cell provenance 必须由后端和 HTML 结果同源生成，前端只负责查看，不负责拼装。

## 需要回答的问题

点击任意 cell 后，系统至少要回答：

1. 这条结果来自哪个 DSL 文档与哪条语句
2. 这条结果来自哪个数据集与子集
3. 用了哪些变量
4. 采用了哪些默认规则或显式规则
5. 走了哪个算法或插件
6. 结果如何绑定到这个 cell

## 当前结构

```json
{
  "cell_id": "cell:r3c4",
  "dsl_ref": {
    "document_id": "dsl:summary:001",
    "statement_refs": ["stmt:main:1", "stmt:stats:2", "stmt:compare:3"]
  },
  "result_key": "summary.age.trt01a.arm_a.mean_sd",
  "dataset_ref": {
    "dataset_name": "ADSL",
    "subset": "population: ITTFL == \"Y\" AND visit: AVISIT == \"Baseline\" AND where: SAFFL == \"Y\""
  },
  "filter_refs": [
    {
      "source_kind": "population",
      "expression": "population: ITTFL == \"Y\"",
      "statement_ref": "stmt:summary:population"
    },
    {
      "source_kind": "visit",
      "expression": "visit: AVISIT == \"Baseline\"",
      "statement_ref": "stmt:summary:visit"
    },
    {
      "source_kind": "where",
      "expression": "where: SAFFL == \"Y\"",
      "statement_ref": "stmt:summary:where"
    }
  ],
  "variable_refs": ["AGE", "TRT01A"],
  "rule_refs": {
    "summary_kind": "continuous",
    "metrics": ["mean_sd"],
    "compare": "auto",
    "rule_origin": ["default.continuous.mean_sd", "explicit.compare.auto"]
  },
  "default_resolution_trace": [
    {
      "field": "stats.continuous",
      "resolved_value": "mean_sd",
      "origin": "defaulted",
      "reason": "continuous 变量未显式指定指标，系统补入默认统计描述。",
      "source": "summary-normalization-v0.1.stats.continuous"
    }
  ],
  "execution_nodes": [
    {
      "node_id": "node.render.summary",
      "stage": "summarize",
      "label": "Summary Aggregation",
      "engine": "builtin.summary.renderer",
      "detail": "按 TRT01A 分组，对目标变量执行分层汇总。"
    }
  ],
  "binding_ref": {
    "row_path": ["AGE", "Mean (SD)"],
    "column_path": ["TRT01A", "Arm A"],
    "page_path": []
  }
}
```

## 新增要求：必须可追溯到 DSL

在新的 DSL-first 架构下，cell provenance 不能只追到数据和算法，还必须追到 DSL 语句来源。

至少要能回答：

- 来自哪份 DSL 文档
- 来自主句还是配置句
- 哪些默认值是自动补出来的

## 当前 drawer 已展示

- `cell_id`
- `result_key`
- `dataset_name`
- `subset`
- `variable_refs`
- `summary_kind`
- `metrics`
- `compare`
- `rule_origin`
- `DSL statement refs`
- `row_path`
- `column_path`
- `default_resolution_trace`
- `execution_nodes`

## 当前 UI 展示原则

drawer 现在不再堆成长列表，而是按重要性分块：

### 1. 顶部摘要

- 当前 cell
- result key
- dataset / subset
- variables / metrics / compare

### 2. Binding 区

使用表格展示：

- row path
- column path
- page path

### 3. Filter Sources

使用表格展示：

- source kind
- expression
- statement ref

这样当一个 cell 同时受 `population`、`visit`、`where` 影响时，drawer 能把三条条件并列展示出来。

### 4. Default Resolution Trace

使用表格展示：

- field
- resolved value
- origin
- reason
- source

### 5. Execution Nodes

使用表格展示：

- stage
- label
- engine
- detail

## 展示分层

### 1. 快照层

展示给用户的第一层摘要建议包括：

- DSL 语句来源
- 数据集 / 分析集
- 变量
- 方法
- 绑定坐标

### 2. 细节层

展开后可展示：

- 默认值补全过程
- 插件版本
- 参数
- result key
- 生成时间

### 3. 调试层

后续可增加：

- 关联的 normalized intent 片段
- 执行计划节点
- 回放入口

## 嵌入方式建议

当前建议：

- HTML cell 上只放稳定 `data-cell-id`
- 详细 provenance 放在独立 `provenance_index`
- 前端点击 cell 后按 `cell_id` 读取详情

这样 HTML 更干净，也方便后续导出与调试。

## 合同原则

1. provenance 不能靠前端临时状态补齐
2. provenance 必须覆盖 DSL 来源和默认规则来源
3. provenance 必须能进入审计包
4. provenance 必须能回放到同一执行上下文

## 下一步建议

1. 继续把 provenance 接到执行计划和插件版本
2. 再把默认值补全过程拆成更细粒度字段
3. 再把 provenance drawer 接入完整回放入口
