# Summary Simple Comparison 与 Contrast 共享内核架构

## 1. 目标

这份文档明确两件事：

1. `summary simple comparison` 与 `contrast` 到底是共用还是独立
2. 后续代码应如何组织，避免重复实现与语义漂移

结论先行：

- DSL / authoring：分开
- normalize intent / contract：分开
- 统计求值 kernel：尽量共用
- renderer / shell：分开

也就是说，不做“两套完全独立”，也不做“summary 直接套壳 contrast”。

## 2. 为什么不能直接共用一整套 Contrast

`summary` 和 `contrast` 的主对象不同。

`summary` 的主对象是：

- 描述统计
- 按变量类型展示结果
- 可选追加最轻量 comparison

`contrast` 的主对象是：

- 明确比较请求
- scope / reference / comparator
- effect / hypothesis / decision rule

如果让 `summary` 直接复用整套 `contrast` authoring：

- UI 会过重
- DSL 会越界
- 用户只想做 baseline table 时也要进入正式比较请求心智

因此：

- `summary` 必须保留自己的 DSL 和 authoring
- `contrast` 继续承接正式比较分析

## 3. 为什么也不能完全分成两套

如果 `summary` 和 `contrast` 各自维护一套连续型 / 分类 / 二分类统计逻辑，会带来三个问题：

1. 同一个 `chi_square`、`t_test`、`count_pct` 在两条链路上结果不一致
2. 规则修复要改两遍
3. provenance 与审计解释口径会漂移

所以底层统计能力应抽成共享 kernel。

## 4. 推荐分层

## 4.1 DSL 层

保持分开：

- `summary`
  - `stats continuous=...`
  - `stats categorical=...`
  - `stats binary=...`
  - `compare by ...`
- `contrast`
  - `compare strategy`
  - `reference/comparator`
  - `effect`
  - `method`
  - `report`

这里不共享。

## 4.2 Intent / Contract 层

保持分开：

- `NormalizedSummaryIntent`
  - 承接 summary 主句、stats policy、simple comparison policy
- `NormalizedContrastIntent`
  - 承接正式 comparison request

这里也不共享对象结构。

## 4.3 统计 kernel 层

尽量共用：

- 连续型描述统计
  - `n`
  - `mean`
  - `sd`
  - `median`
  - `q1/q3`
  - `min/max`
- 分类描述统计
  - `count`
  - `pct`
  - `count_pct`
- simple comparison 基础算子
  - continuous between-group
  - categorical / binary count-based test
  - trend

这里应抽成共享模块。

## 4.4 输出层

保持分开：

- summary renderer
  - 面向变量描述表
- contrast renderer
  - 面向 comparison result table / decision table

不能因为底层共享 kernel，就把输出结构混成一套。

## 5. 当前代码架构建议

建议形成下面结构：

```text
summary DSL -> normalize_summary -> summary renderer
                                  -> shared stat kernel

contrast DSL -> normalize_contrast -> contrast executor/provider
                                    -> shared stat kernel
```

当前第一步先做的是：

- 把连续型描述统计抽到共享 `stat_kernel`
- `summary` renderer 与 `contrast_raw_provider` 同步复用

这一步的意义是：

- 先统一底层数值统计逻辑
- 不急着把 summary compare 直接并到 contrast provider contract

## 6. Summary Comparison 后续应如何接

后续建议是：

1. `summary compare` 仍由 `NormalizedSummaryIntent.compare_policy` 驱动
2. compiler 根据变量类型，把 comparison request 路由到共享 kernel
3. kernel 返回统一的结果字段对象，例如：
   - `statistic`
   - `p_value`
   - `method`
4. summary renderer 再决定：
   - 是挂在变量行末尾
   - 还是展开成独立 comparison 列

也就是说：

- 共用“怎么算”
- 不共用“怎么 author”
- 不共用“怎么摆到表里”

## 7. Descriptive Statistics 与 Comparison 的边界

summary panel 后续应拆为两块：

1. `Descriptive Statistics`
   - 回写 `stats continuous=...`
   - 回写 `stats categorical=...`
   - 回写 `stats binary=...`

2. `Simple Comparison`
   - 回写 comparison policy
   - 配置结果列与方法规则

不要继续把这两件事都塞进 `report items`。

## 8. 当前执行批次

本批次先做：

- 文档冻结共享架构
- 新增共享 `stat_kernel`
- 先让 summary descriptive stats 与 contrast raw provider 站到同一套连续型统计基础上
- 补 summary fixture integration tests，覆盖扩展后的 `stats` 词表

下一批再做：

- `summary compare` 真实统计执行
- comparison policy DSL 扩展
- summary authoring UI 改回 `stats + compare policy`
