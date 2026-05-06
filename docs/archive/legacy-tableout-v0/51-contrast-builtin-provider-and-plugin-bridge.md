# Contrast Builtin Provider 与 Plugin Bridge

## 1. 文档目标

这份文档定义 `Contrast` 主线里统计求值层的近期实现策略。

它要解决 4 个问题：

1. `contrast executor` 什么时候应该继续用占位值，什么时候应该改用真实 raw-data 结果
2. builtin statistical provider 和未来正式统计 plugin 的边界在哪里
3. `decision narrative` 为什么应该留在 executor，而不是交给统计 provider / plugin
4. `trend strategy` 如何在 builtin provider 阶段支持显式 `score / dose score`，而不是只依赖 group domain 顺序

## 2. 一句话结论

当前阶段不先做“完整统计插件平台”。

当前建议是：

- 先做 `builtin raw-data provider`
- 它挂在现有 `plugin route` 后面
- executor 通过 `contrast provider registry` 选择 builtin provider
- `compiler / contract / shell / projection` 全部保持不变
- 只把 `estimate / ci / p / test_statistic` 从合成值替换为真实求值结果

也就是说：

`plugin contract` 先保留，`provider implementation` 先内置在 core。

## 3. 当前主线位置

当前 contrast 主线已经稳定为：

`DSL -> normalize -> compile contract -> plugin route -> executor -> shell -> HTML`

在这条链里：

- `Contrast Grammar`
  定义比较语义
- `CompiledContrastContract`
  冻结 compare strategy / decision binding / projection slots
- `plugin route`
  只决定“谁来算”
- `contrast provider registry`
  负责把 `plugin_key + contrast contract` 映射到具体 provider route
- `builtin raw-data provider`
  负责真实统计求值
- `contrast executor`
  负责把 provider 结果绑定回 slots，并生成 decision narrative

## 4. 为什么先做 builtin provider

如果现在直接做完整插件平台，会过早引入这些问题：

- 外部插件注册
- 运行时隔离
- capability manifest 版本兼容
- provider 生命周期
- 审计与分发

这些都不是当前最短主线的阻塞点。

当前真正阻塞主线的是：

- contrast 表壳已经成形
- decision binding 已成形
- 但单元格里的统计值还是合成 placeholder

所以更顺的路径是：

1. 先让 builtin provider 产出真实统计值
2. 再把 builtin provider 抽象成正式 plugin/provider contract

## 5. 当前架构边界

## 5.1 compiler 负责什么

compiler 负责：

- `compare strategy`
- `reference / comparator / time / pairing`
- `estimand`
- `decision binding`
- `report bundle`
- `shell binding`

compiler 不负责：

- 真正统计求值
- narrative 的最终文本数值替换

## 5.2 builtin provider 负责什么

builtin provider 负责：

- 读取 `csv_text`
- 应用 contrast filters
- 计算 `estimate / ci / p / test_statistic / se`
- 以统一 result field map 返回结果

它不负责：

- 决定表结构
- 决定 narrative 文案
- 决定 compare strategy 的布局

## 5.3 executor 负责什么

executor 负责：

- 请求 provider
- 拿到统一 result field map
- 按 projection slot 填值
- 用 `decision_binding + result fields` 生成最终 narrative

因此：

- provider 返回数字结果
- executor 返回表格文本结果

## 6. 为什么 decision narrative 不放进 provider

因为 narrative 是：

- 展示语义
- 结论语义
- 合同语义

而不是统计求值语义。

同一个 provider 输出：

- `ci_lower`
- `ci_upper`
- `margin`

可以被不同 renderer、不同 narrative template、不同语言环境复用。

如果 narrative 直接塞进 provider，会导致：

- provider 和表格布局耦合
- provider 和语言文案耦合
- provider 和 decision shell 耦合

所以正确边界应是：

- provider 返回字段
- executor 生成结论

## 7. 当前 builtin provider 的正式输入

当前已将 provider 输入正式对象化为 `ContrastProviderInput`。

当前 builtin provider 至少消费：

- `csv_text`
- `analysis_variable`
- `group_variable`
- `filters`
- `compare strategy`
- `reference / comparator`
- `time_ref / time_target`
- `pairing`
- `subject_id_variable`
- `binary_success_level`
- `score_variable`
- `method_name`

当前对象层最小字段包括：

- `analysis_variable`
- `group_variable`
- `effect_type`
- `compare_strategy`
- `pairing`
- `reference_level`
- `comparator_level`
- `time_variable`
- `time_ref`
- `time_target`
- `score_variable`
- `subject_id_variable`
- `binary_success_level`
- `filters`
- `decision_margin / decision_margin_lower / decision_margin_upper`
- `method_name`

## 8. 当前 builtin provider 的正式输出

当前已将 provider 输出正式对象化为 `ContrastProviderOutput`。

它包括：

- `provider_key`
- `fields`
- `diagnostics`

其中 `fields` 统一输出为 result field map，字段名与 projection / decision contract 对齐：

- `n_ref`
- `n_cmp`
- `estimate_ref`
- `estimate_cmp`
- `estimate`
- `difference`
- `standard_error`
- `test_statistic`
- `p_value`
- `ci_lower`
- `ci_upper`
- `method`
- `margin`
- `margin_lower`
- `margin_upper`

注意：

- `decision`
  不由 provider 直接给
- `decision`
  由 executor 根据 `decision_binding + result fields` 生成

## 8.1 registry bridge 的当前实现

当前已新增 `contrast_provider_registry`，它是 builtin provider 与未来外部统计 plugin 之间的第一层桥。

当前职责：

- 根据 `CompiledContrastContract`
  解析 `provider_key / route_kind`
- 让 executor 先走 registry，再调用 builtin provider
- 保持 `ContrastProviderInput / ContrastProviderOutput` 不变

当前 registry 仍只返回 `builtin` route，但它已经把“谁来算”从 executor 内部硬编码里抽出来了。

本轮又向前推进了两格：

- `builtin_registry`
  先统一维护 core 内置 executable 的 execution registration contract
- `plugin_executor`
  和 `contrast_provider_registry`
  都复用同一份 builtin descriptor 映射
- registration contract 现在还会显式声明：
  - `route_kind`
  - `capability_version`
  - `input_schema_keys`
  - `diagnostics`

这样后续无论是：

- builtin statistical provider
- builtin model/plugin capability
- 外部统计 plugin registration

都不会再各自维护一份独立 `plugin_key -> family` 映射。

## 8.2 execution registration contract

当前 `builtin_registry` 已从“最小 key/family 映射”升级为更正式的 execution registration contract。

当前注册项至少包括：

- `key`
- `family`
- `route_kind`
- `registration_source`
- `capability_version`
- `compatibility_range`
- `input_schema_keys`
- `output_schema_keys`
- `diagnostics`

它的设计目的不是马上做完整外部 plugin 平台，而是先把下面这条边界固定下来：

- compiler / executor / provider 依赖稳定 registration contract
- builtin implementation 只是 registration 的一种 route
- 外部 plugin 以后也应注册到同一入口

这样后续扩到 plugin bridge 时，不需要再把：

- `plugin_key`
- `family`
- `schema`
- `version`
- `provider diagnostics`

分散在多个模块里各自维护。

这些字段的当前职责建议明确如下：

- `registration_source`
  说明注册项来自 `core builtin` 还是未来的 `external plugin`
- `capability_version`
  说明当前 executable contract 的版本
- `compatibility_range`
  说明它与宿主主线的兼容范围
- `input_schema_keys`
  说明 provider/executable 预期消费哪些输入槽位
- `output_schema_keys`
  说明 provider/executable 预期输出哪些字段
- `diagnostics`
  说明当前注册项的限制、缺口或迁移提示

这样后续即使接入外部统计 plugin，executor 也可以先消费 registration contract，再决定：

- 是否兼容
- 需要哪些输入
- 期待哪些输出
- 是否要向 UI/日志暴露额外提示

## 9. 当前已接入的 builtin 场景

## 9.1 连续型两组 raw-data 对比

当前已支持最小 continuous between-group provider：

- 从 raw rows 中提取 reference / comparator 两组
- 计算 group mean
- 计算 mean difference
- 计算近似 `SE / CI / p / test statistic`

当前定位是：

- 主线打通优先
- 先支撑 contrast preview / contract / narrative
- 不是最终高保真统计引擎

## 9.2 配对连续型 change provider

当前已新增最小 `paired continuous raw-data provider`。

当前行为：

- 优先消费显式 `subject <subject-id-var>`
- paired contrast 若未显式给出 subject
  compiler 会优先从 `DatasetSemanticProfile.subject_id_variable` 回填
- 只有在上述语义输入都缺省时
  才回退启发式识别常见 subject id 列
  如 `USUBJID / SUBJID / SUBJECT_ID / PATIENT_ID`
- 使用 `time ref / time target`
  在 subject 内形成 `target - ref`
- 若同时指定 reference / comparator
  则比较两组的 change

当前定位仍是：

- 优先支撑主线
- 先打通 paired contrast 表与 decision narrative
- 后续再补更严格的 paired test 选择与 DDF/SE 细节

## 9.3 binary effect provider

当前已新增最小 `binary effect raw-data provider`。

当前支持：

- `risk_difference`
- `risk_ratio`
- `odds_ratio`

当前 provider 会返回：

- `n_ref / n_cmp`
- `estimate_ref / estimate_cmp`
- `estimate`
- `ratio` 或 `estimate`
- `ci_lower / ci_upper`
- `p_value / test_statistic`

- 优先消费显式 `success level "<value>"`
- 缺省时才回退值模式识别：

- `0 / 1`
- `Y / N`
- `YES / NO`
- `TRUE / FALSE`
- `RESPONDER / NONRESPONDER`

## 9.4 categorical distribution provider

当前已新增最小 `categorical distribution provider`。

当前行为：

- 对 reference / comparator 两组做分布列联
- 返回 `chi_square / p_value / df / method`

当前它更适合承接：

- distribution comparison
- baseline / demography 中的 categorical contrast

如果需要 category-specific effect，应优先转到 binary/responder contrast。

## 9.5 trend strategy

当前 `compare strategy trend` 已接入 builtin provider。

当前行为：

- 若有 `score <var>`
  使用该 numeric variable 作为趋势 score
- 若无 `score`
  退回 `group domain order`

当前 trend provider 计算：

- trend slope estimate
- standard error
- test statistic
- p-value
- CI

默认 method route 为：

- `trend_test`

默认 report bundle 为：

- `trend_basic`

默认 slots 为：

- `estimate`
- `test_statistic`
- `p_value`
- `method`

## 10. `score` authoring 的设计意图

`trend` 最容易出问题的地方不是表壳，而是“顺序”。

如果只依赖 group domain 顺序，会有几个风险：

- 导入顺序不稳定
- placebo / low / medium / high 的顺序不一定可靠
- dose group label 可能是字符串，不能直接代表数值

所以当前先引入最小 authoring：

```text
score DOSE
```

这表示：

- `DOSE` 是数据中的显式 numeric score variable
- trend provider 优先使用 `DOSE`

后续如果需要更强控制，再补：

- manual score map
- ordered coefficient vector

## 11. provider contract 对 plugin bridge 的意义

本轮把 provider input/output 正式对象化之后，后续演进路径已经更清楚：

- 当前 builtin provider
  直接消费 `ContrastProviderInput`
- 未来外部统计 plugin
  也应消费等价输入
- 当前 builtin provider
  直接返回 `ContrastProviderOutput`
- 未来 plugin bridge
  也应返回等价输出

这意味着后续迁移时：

- `executor`
  不需要重写
- `decision narrative`
  不需要重写
- `shell / projection slots`
  不需要重写

真正变化的只会是：

- provider implementation
- provider registration / plugin loading

这里的关键边界是：

- provider contract 只承接统计求值输入/输出
- executor 继续承接 narrative 与 decision formatter
- shell 继续承接表结构与 projection

这意味着后续如果接外部统计 plugin：

- compiler 仍产出同一份 `CompiledContrastContract`
- registry 只把 route 从 `builtin` 切到 `plugin`
- provider output 仍回到同一份 `ContrastProviderOutput`
- executor / shell / narrative 不需要改写

## 12. 当前实现的现实边界

当前 builtin provider 还不是最终统计层。

当前仍有这些边界：

- 连续型两组比较已先行接入
- trend 已接入
- paired continuous 已接入
- binary effect / categorical distribution 已接入
- model-based contrast 仍未接真实拟合
- survival / 更高保真统计细节仍属于下一步

因此当前阶段更准确的说法是：

`contrast executor 已经可以消费真实 raw-data statistical fields，但 provider 覆盖面仍是 v1。`

## 13. 推荐下一步顺序

最自然的推进顺序是：

1. 继续补 `success level / subject / score` 的 authoring 与语义回填覆盖面
2. 再补更高保真统计细节与更多方法族
3. 随后把 builtin provider 注册与未来 plugin registration 对齐
4. 最后再把 builtin provider 和外部统计 plugin 收口到同一条 bridge

## 14. 当前结论

当前主线选择是正确的：

- 先做 builtin provider
- 不先做完整插件平台
- 让真实统计值进入 contrast executor

同时，前端 contrast authoring 也已经开始从“直接改 DSL 文本”为主，推进到“基于标准化意图和 profile 候选做 autofill”为主：

- `compare strategy`
- `effect type`
- `pairing`
- `subject`
- `success level`

这条主线的意义在于：

- authoring 端不再主要依赖手敲源码
- 但最终仍然写回清晰、简洁、可审计的 DSL
- 让 narrative 基于真实结果字段生成

这样能保证：

- 架构边界清楚
- 不破坏既有 contract
- 后续迁移到正式 plugin 体系时，代价最小
