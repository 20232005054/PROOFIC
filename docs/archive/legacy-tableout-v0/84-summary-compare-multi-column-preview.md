# Summary Compare 多列预览改造

## 背景

此前 `summary` 的 `compare_columns` 虽然已经进入 DSL，但渲染层仍把 comparison 结果压成一个 `Compare` 单元格：

- `statistic`
- `p_value`
- `method`

三者只是决定单元格内部字符串的拼接顺序，而不是真正的列标目。这会带来两个问题：

1. authoring 面板表达的是“结果列”，但 preview 实际呈现的是“一个 compare 列里的拼接文本”，心智不一致。
2. 后续如果要对 Statistics / P-value / Method 做单独控制、导出或样式处理，结构层没有独立列，扩展会很重。

## 本次改动

本次把 `summary compare` 从“单列拼接”升级为“真实多列”：

- `compare_columns statistic, p_value, method`
  现在控制的是 compare 结果列的真实列顺序。
- preview 表头会展开为：
  - 顶层：`Compare`
  - 叶子列：`Statistics` / `P-value` / `Method`
- 每个 compare 结果分别进入独立 binding，而不再合并成一个 cell 文本。

例如：

```tdsl
summary AGE+SEX by TRT01A
  compare
  compare_columns statistic, p_value, method
end
```

预览列会变成：

- `A`
- `B`
- `Total`
- `Statistics`
- `P-value`
- `Method`

顶层分组标题统一落成：

- `Between-Group Comparison`

而不是旧的：

- `A`
- `B`
- `Total`
- `Compare`

## 结果键约定

原来是单个 compare 结果键，例如：

- `summary.compare.AGE`
- `summary.compare.SEX.Male`

现在拆成按列输出：

- `summary.compare.AGE.statistic`
- `summary.compare.AGE.p_value`
- `summary.compare.AGE.method`

分类 level 也是同样规则：

- `summary.compare.SEX.Male.statistic`
- `summary.compare.SEX.Male.p_value`
- `summary.compare.SEX.Male.method`

## 渲染规则

- `statistic` 保留统计量标签，例如 `z=-0.178`
- `p_value` 只显示值，例如 `0.8589` 或 `<0.0001`
- `method` 只显示方法名，例如 `wilcoxon`

这里不再给 `p_value` 和 `method` 追加 `p=`、`method=` 前缀，避免列标题和单元格内容重复表达同一层语义。

## 贯穿影响

这次改动虽然没有新增 DSL 关键字，但改变了 `compare_columns` 的正式语义，因此需要贯穿：

- render layout graph
- shell preview
- execute bindings result key
- snapshot fixture
- wasm 前端产物

## 测试

已补和已更新：

- `crates/core/tests/summary_compare_execution_suite.rs`
- `crates/core/tests/summary_render_fixture_suite.rs`
- `crates/core/tests/fixtures/summary_render/simple_comparison_auto/expected.snapshot.json`

这样可以保证：

1. compare 结果按列单独产出 binding。
2. preview 表头和 body snapshot 与 DSL 语义一致。
