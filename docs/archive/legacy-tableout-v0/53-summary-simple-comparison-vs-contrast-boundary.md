# Summary Simple Comparison 与 Contrast 边界设计

## 1. 文档目标

这份文档定义 `summary` 与 `contrast` 在比较语义上的正式边界。

它要解决 4 个问题：

1. `summary` 到底应不应该继续保留 compare
2. 如果保留，应保留到什么程度
3. `contrast` 应接走哪些能力
4. 后续开发如何避免两条主线的重叠、复用冲突与语义漂移

## 2. 一句话结论

不建议把所有 compare 一次性都移交给 `contrast`。

更稳的方案是：

- `summary`
  只保留 `simple comparison`
- `contrast`
  承接所有显式比较语义

也就是说：

- `summary` 的主对象仍然是“描述结果”
- `contrast` 的主对象是“比较请求与比较结果”

## 3. 为什么不建议全部迁到 Contrast

因为大量临床常见场景只是：

- baseline table 最后一列 `P-value`
- demography 中的分类分布比较
- 简单连续变量两组比较

这些场景如果全部强制进入 `contrast`：

- authoring 会变重
- UI 会变复杂
- 用户会觉得“做个简单 compare 却要写完整 contrast”

所以 `summary` 仍应保留一条轻量 compare 通道。

## 4. 为什么也不能让 Summary 无限长大

因为一旦 `summary` 继续承接：

- `reference/comparator`
- `pairing`
- `time ref/time target`
- `estimand`
- `decision rule`
- `margin`

它就不再是 summary，而会变成第二套半残的 contrast grammar。

这会带来：

- DSL 边界混乱
- authoring UI 混乱
- compiler contract 混乱
- renderer/table shell 语义混乱

## 5. Summary 应保留什么

`summary + simple comparison` 只应保留：

- 描述统计
- 最轻量的一层 compare 增强
- 不显式 author `reference/comparator`
- 不显式 author `pairing`
- 不显式 author `time ref/time target`
- 不显式 author `decision rule`
- 最多只承接：
  - `p_value`
  - `method`
  - 少量简单 `difference`

典型场景：

- Table 1
- demographics
- baseline characteristics
- feature summary

## 6. Contrast 应接走什么

一旦出现下面任一特征，就应切到 `contrast`：

- 显式 `reference`
- 显式 `comparator`
- `all_vs_control`
- `pairwise`
- `trend`
- `paired`
- `time ref / time target`
- `effect + CI + p`
- `risk ratio / odds ratio / hazard ratio`
- `noninferiority / equivalence / superiority`
- 多 contrast 并列
- decision table

## 7. 开发上如何避免重叠

## 7.1 语义层分开

建议保持：

- `SummaryIntent`
  只面向描述结果和 simple comparison
- `ContrastRequest`
  面向显式比较语义

不要让 `SummaryIntent` 长出：

- `reference`
- `comparator`
- `pairing`
- `decision_rule`

## 7.2 统计执行层复用

底层统计模块可以复用：

- continuous unpaired
- paired continuous
- categorical
- binary effect
- trend

也就是说：

- summary simple comparison
  调共享 stats kernel
- contrast builtin provider
  也调共享 stats kernel

不要复制两套统计实现。

## 7.3 渲染层部分复用，部分分开

可复用：

- layout graph
- projection slots
- binding / provenance
- export 总线

应分开：

- summary shell
- contrast shell
- summary authoring panel
- contrast authoring panel

## 8. UI 命名建议

为了避免用户混淆，前端不建议出现两个都叫 compare/contrast 的入口。

推荐命名：

- `Summary`
  内含一个小区块叫 `Simple Comparison`
- `Contrast`
  独立模式

这样用户能清楚理解：

- `Summary`
  是汇总表与轻量比较
- `Contrast`
  是正式比较分析

## 9. 当前建议实施顺序

最稳的顺序是：

1. 先冻结 `summary simple comparison` 的边界
2. 清理 summary 中超出边界的 compare/contrast 语义
3. 把这些能力迁到 contrast
4. 底层统计模块继续统一复用
5. 前端做成 `Summary / Contrast` 双模式

## 10. 当前结论

当前最优方案不是：

- “所有 compare 都改成 contrast”

也不是：

- “summary 继续承接越来越多 contrast 语义”

而是：

- `summary` 保留 `simple comparison`
- `contrast` 承接正式比较语义

这是当前在 DSL 边界、前端 authoring、后端 contract 和统计执行层四个维度上，最稳也最可持续的方案。
