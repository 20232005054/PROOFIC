# Contrast RenderedTableSnapshot 与 Fixture 测试体系

## 1. 文档目标

这份文档定义 `contrast` 当前阶段的渲染测试主线，目标是把测试靶标从：

- 只看 `compile`
- 只看 `contract`
- 只看零散 HTML

推进到更稳定的：

- `DSL -> RenderedTableSnapshot`

并在此基础上建立一套可自动化运行的 `contrast render fixture suite`。

## 2. 一句话结论

当前最适合做 `contrast` 回归测试的靶标，不是原始 HTML，而是一个比 HTML 更轻、比 layout graph 更接近用户可见结果的稳定对象：

- `RenderedTableSnapshot`

它应承接：

- 表标题
- block kind
- context items
- 列头层
- 行头
- body values

这样既能验证 DSL 语义和最终表输出的对应关系，又能避免 HTML 包裹标签、样式 class、provenance 属性对快照稳定性的干扰。

## 3. 为什么不是直接用 HTML

直接测 HTML 有两个问题：

1. HTML 对样式、包裹节点和属性顺序更敏感
2. 我们当前 preview HTML 里同时承载：
   - table
   - context
   - provenance attributes
   - preview mode wrapper

这会让测试在“结构没变、但 HTML 细节变化”时过于脆弱。

因此当前建议：

- HTML 继续保留为展示与 smoke-test 靶标
- `RenderedTableSnapshot` 作为主回归靶标

## 4. `RenderedTableSnapshot` 的定位

`RenderedTableSnapshot` 是：

- 从 `TableSpec / ShellSpec / bindings / layout_graph` 导出的轻量结果对象
- 面向测试和 AI judging 的稳定中间层

它不是：

- provenance contract
- export plan
- HTML DOM

## 5. 建议结构

建议最小字段如下：

```json
{
  "table_id": "contrast.age.trt01a",
  "title": "Contrast AGE by TRT01A",
  "dataset_name": "ADSL",
  "block_kind": "contrast",
  "context": [
    { "label": "Method", "value": "auto" },
    { "label": "Compare Strategy", "value": "All vs Control" }
  ],
  "column_header_layers": [
    ["ENDPOINT", "Estimate", "95% CI", "P Value", "Decision"]
  ],
  "body_rows": [
    {
      "row_headers": ["Low Dose vs Placebo"],
      "values": ["-0.206", "[-3.556, 3.145]", "0.9043", "Superiority not established"]
    }
  ]
}
```

## 6. 为什么它适合 DSL 语义验证

用这个对象可以直接回答：

1. 某条 DSL 是否 fan-out 成了正确的比较成员行
2. 某个 `report bundle` 是否投影成了正确列位
3. `decision_contrast` 是否真的出现了 `Decision` 列
4. `all_vs_control` 是否错误投成了 group 列头
5. `equivalence` 是否真的出现 `margin_lower / margin_upper`

也就是说，它正好覆盖“DSL 语义是否正确落到了表结构上”这个核心问题。

## 7. Fixture 目录建议

当前建议固定为：

```text
crates/core/tests/fixtures/contrast_render/
  <case_id>/
    dsl.tdsl
    dataset.csv
    expected.snapshot.json
```

说明：

- `dsl.tdsl`
  当前测试的 DSL
- `dataset.csv`
  当前 case 的最小数据
- `expected.snapshot.json`
  期望的 `RenderedTableSnapshot`

后续如果要加 AI semantic judge，可以再补：

- `expectation.md`

## 8. 自动化运行方式

这一套测试应支持“一条命令跑完”。

当前建议统一命令：

```bash
cargo test -p tableout-core contrast_render_fixture_suite
```

后续如果要把这套 packet 接到真实的 AI semantic judge，推荐先走一个更克制的过渡路径：

1. 先做本地 prompt exporter
2. 再做 CLI 审阅入口
3. 最后才接真实模型调用

也就是说，当前文档已经把“AI semantic judge runner”作为后续路径冻结，但当前阶段仍以：

- deterministic snapshot
- deterministic judge packet

为主。

这样后续每加一条 grammar / shell / report bundle，只要补一个 fixture case，就能进入统一回归主线。

## 9. 第一批推荐 case

建议先固定以下 case：

1. `all_vs_control + contrast_basic + inline_contrast`
2. `all_vs_control + decision_contrast + superiority`
3. `pairwise + contrast_basic`
4. `trend + trend_basic`
5. `non_inferiority + margin`
6. `equivalence + margin_lower / margin_upper`
7. `binary_effect + success level`

当前第一轮实现可先落前 2 个。

当前已落地的第一批 case：

1. `all_vs_control_inline_basic`
2. `all_vs_control_decision_superiority`
3. `pairwise_inline_basic`
4. `trend_basic`
5. `trend_basic_with_explicit_score`
6. `non_inferiority_decision`
7. `equivalence_decision`

其中 `trend_basic_with_explicit_score` 专门用于锁住：

- `score <var>` authoring 语义
- `trend_basic` 的完整列位投影
- `score` 对趋势结果的实际影响

## 10. AI 在这套测试里的角色

AI 不应替代 deterministic snapshot，而应作为第二层判断器。

推荐顺序：

1. 先断言 `RenderedTableSnapshot`
2. 再把 snapshot 交给 AI 做语义评审

当前第一步实现已经补了一个稳定的中间对象：

- `RenderedTableSemanticJudgePacket`

它包含：

- `dsl_source`
- `expectation`
- `RenderedTableSnapshot`

也就是说，AI 后续不需要直接看 HTML，而是只需要消费：

- DSL
- 期望说明
- 轻量表快照

这能显著降低 HTML 包装细节对 AI 判断的干扰。

AI 更适合判断：

- fan-out 是否合理
- shell 是否选对
- decision rule 是否投影完整
- 表意是否符合临床比较语义

## 11. 当前实施顺序

建议按下面顺序推进：

1. 先实现 `RenderedTableSnapshot` 导出
2. 再落 `contrast render fixture suite`
3. 固定一条统一命令
4. 再补 `RenderedTableSemanticJudgePacket`
5. 后续接真实 AI semantic judge

## 12. 当前结论

`RenderedTableSnapshot` 是当前最合适的 contrast render 测试靶标。

它能稳定承接：

- DSL 语义
- shell 投影
- 结果列位
- 最终用户可见表结构

因此，当前测试主线应正式推进到：

- `DSL -> RenderedTableSnapshot -> fixture regression`

而不是继续停留在“只测 compile contract”。
