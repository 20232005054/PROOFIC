# stats-summary

`stats-summary` 是 TableOut / FigureOut 共享的统计描述方法包。

包边界：

- 放轻量、常用、低依赖的描述统计：`summary.mean`、`summary.mean_se`、`summary.mean_ci`、`summary.median_q1q3`、`summary.count`
- 不放模型、平滑、预测和 LSMean；`lm / loess / prediction interval` 后续进入 `linear-models`
- 输入采用 dimension-oriented observation，不绑定表格 cell 或图形 mark
- 输出统一进入 `ResultAtomBundle`，由 TableOut/FigureOut 各自绑定到 cell 或 layer
