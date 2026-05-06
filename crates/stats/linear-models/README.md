# stats/linear-models

预留给线性模型方法族。

建议 method key：

- `ancova.main`
- `anova.one_way`
- `lm.fit`
- `lm.predict`
- `loess.smooth`
- `loess.predict`
- `lsmean.estimate`
- `contrast.linear`

这个包会和 LSMean/EMMean、设计矩阵、对比矩阵、协方差估计强耦合，不应和轻量 t-test 放在同一个 wasm 包。

FigureOut 里的拟合线、平滑线、均值置信区间外的预测区间，后续也应优先落在这里或从这里拆出的模型预测包：

- `lm.fit` / `lm.predict`：线性趋势、拟合均值、置信区间、预测区间
- `loess.smooth` / `loess.predict`：局部平滑趋势和置信带

这些方法可以被 FigureOut 渲染为 line/ribbon，也可以被 TableOut 绑定为模型系数表、预测表或模型摘要表。不要在 FigureOut 内部单独实现一套模型计算。
