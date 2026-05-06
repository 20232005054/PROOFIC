# Stats Crate 分层

`crates/stats/` 统一放统计 executor、wasm facade 和共享统计 kernel。

按需加载的单位是 wasm package，不是单个 Rust 函数，也不是某个源文件。一个 `*-wasm` package 被浏览器加载后，包内多个 method key 会一起进入内存。因此包边界必须按“常用程度、依赖体积、内聚程度、耦合程度”来切。

## 当前包

```text
hypothesis-tests/
hypothesis-tests-wasm/
summary/
summary-wasm/
```

`hypothesis-tests` 放轻量、常用、依赖少的假设检验。当前包括：

- `ttest.one_sample`
- `ttest.independent`
- `ttest.welch`
- `ttest.paired`
- `binary.risk_difference`
- `binary.risk_ratio`
- `binary.odds_ratio`
- `binary.fisher_exact`
- `binary.chi_square`
- `binary.chi_square_yates`

这个包未来可以继续放同类轻量方法，例如非参数两组比较、基础列联表检验、相关性检验。二分类 responder contrast 的 RD/RR/OR 与 Fisher/Pearson/Yates 已归入这一层：它们只需要 2x2 计数，不需要模型设计矩阵，可以和 t-test 一起按 `stats-hypothesis-tests` wasm 包按需加载。当前 RD 输出 Wilson 组内 CI + Newcombe-style RD CI；RR/OR 输出 log scale CI；Fisher/chi-square/Yates 作为 p 值检验方法，不替代 effect estimate 和 CI。

不要把 ANCOVA、回归、LSMean、MMRM、生存分析放进这个包。带协变量的 logistic regression OR 应进入 `linear-models` 或后续单独的 `generalized-models` 包；Cox / HR 仍属于 `survival`。

`summary` 放 TableOut / FigureOut 共享的统计描述。当前包括：

- `summary.mean`
- `summary.mean_se`
- `summary.mean_ci`
- `summary.median_q1q3`
- `summary.count`

这个包采用 dimension-oriented observation 输入，不绑定 TableOut cell 或 FigureOut mark。TableOut planner 负责把 row/column/cell 需求转成 observation + result contract；FigureOut planner 负责把 x/series/facet/layer 需求转成 observation + dimensions。两者共享同一套 `ResultAtomBundle` 输出。

不要把 `lm`、`loess`、预测区间、LSMean/EMMean 放进 `summary`。这些属于模型/预测方法族，后续进入 `linear-models` 或更细的模型包。

## 预留包边界

```text
linear-models/
linear-models-wasm/
survival/
survival-wasm/
mixed-models/
mixed-models-wasm/
kernel/
```

- `linear-models`：ANCOVA、ANOVA、线性模型、contrast、LSMean/EMMean。
- `survival`：KM、log-rank、Cox、RMST。
- `mixed-models`：MMRM、LMM、GLMM。
- `kernel`：共享源码库，例如设计矩阵、对比矩阵、协方差、LSMean kernel。`kernel` 不直接作为浏览器 lazy-load package，而是被具体 wasm package 静态编译进去。

共享 kernel 要切细。浏览器端不能依赖 Rust crate 级动态链接；如果一个大 kernel 同时被多个 wasm package 依赖，它会被分别编进这些 wasm 包。
