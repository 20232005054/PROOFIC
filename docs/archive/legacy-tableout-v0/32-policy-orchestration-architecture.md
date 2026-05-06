# 策略编排架构

## 目标

这份文档定义下面这些临床统计策略如何进入 TableOut 主链：

- `Estimand`
- `Intercurrent Event Strategy`
- `Missing Data Policy`
- `Sensitivity Analysis`

重点不是再解释这些概念本身，而是回答：

- 在哪个环节实现
- 由谁实现
- 如何和 DSL、profiling、plugin、audit、provenance 发生关系

## 总体结论

这些能力不应作为“执行前临时插个参数”的附属模块，而应被设计成：

`Policy Orchestration Layer`

它位于：

- `数据理解层` 之后
- `DSL 标准化` 之后
- `ExecutionPlan` 之前

也就是：

```text
Raw Data
  -> Profiling / Metadata
  -> DSL Parse
  -> DSL Normalize
  -> Policy Resolve
  -> Execution Plan
  -> Plugin / Built-in Execution
  -> Binding / Render / Audit
```

## 为什么必须单独成层

如果把这些策略散落到不同位置，会出现四类问题：

1. DSL 写得很短，但默认值来源不可解释
2. 插件各自实现缺失值和 estimand，结果口径不一致
3. provenance 只能说明“怎么算的”，不能说明“为什么这样定义”
4. 同一张表换个入口就可能得到不同策略

所以这层必须是统一编排层，而不是插件参数碎片。

## 最佳环节落点

## 1. Profiling / Metadata 阶段

这里不做最终策略决策，但要做策略准备。

### 负责输出

- 分析集候选
- population flag 候选
- treatment variable 候选
- visit / timepoint 候选
- endpoint / covariate 候选
- 缺失模式摘要
- intercurrent event 候选事件变量

### 作用

这一步提供“策略选择素材”，但不决定最终策略。

也就是说 profiling 输出的是：

- `semantic hints`
- `policy hints`

不是最终的 estimand。

## 2. DSL 阶段

DSL 不应承担全部方法学细节，但要预留策略引用位。

### 建议关系

DSL 分两层表达：

#### A. 轻量主句层

继续保持极简：

```text
summary AGE+SEX by TRT01A
end
```

#### B. 策略引用层

允许按需追加轻量策略语句：

```text
policy estimand=efficacy_primary
policy missing=primary_rbi
policy sensitivity=mi_supportive
```

或：

```text
policy profile=default_baseline_summary
```

### 关键原则

DSL 不负责完整展开策略对象。

DSL 只负责：

- 引用策略
- 局部覆写策略
- 明确本次表是否走默认策略

完整策略定义应当存在 metadata / policy registry 中。

## 3. Normalize 阶段

这是第一层真正把策略带入主链的地方。

### 这里要做什么

- 把 DSL 中的策略引用解析成正式 policy ref
- 如果 DSL 未写策略，则按 grammar + data hints + registry 选择默认策略
- 给每个策略字段标 `explicit/defaulted/derived`

### 输出对象建议

```text
NormalizedSummaryIntent
  + PolicySelection
```

或直接：

```text
NormalizedSummaryIntent {
  ...
  policy_binding: PolicyBinding
}
```

## 4. Policy Resolve 阶段

这是最关键的新阶段。

它不属于 lexer/parser，也不属于 plugin。

### 负责内容

- 解析 `estimand_id`
- 解析 `missing_data_policy_id`
- 解析 `intercurrent_event_strategy`
- 解析 `sensitivity_family`
- 检查这些策略之间是否兼容
- 基于表型选择允许的方法族
- 生成 execution 可消费的 `ResolvedPolicyBundle`

### 输出对象建议

```text
ResolvedPolicyBundle {
  estimand: ResolvedEstimand
  intercurrent_event: ResolvedIntercurrentEventStrategy
  missing_data: ResolvedMissingDataPolicy
  sensitivity: Vec<ResolvedSensitivityScenario>
  span_map: PolicySourceMap
}
```

## 5. ExecutionPlan 阶段

策略不应在执行器里临时猜测，而应在 plan 阶段被翻译成正式执行节点。

### 正确做法

`ExecutionPlan` 应该显式包含 policy node，例如：

```text
ExecutionPlan
  -> population selection
  -> missing handling
  -> intercurrent event handling
  -> core analysis
  -> supportive sensitivity branches
```

### 这样做的好处

- 插件收到的是明确策略，不再自己猜
- 同一策略能在不同 plugin 上复用
- audit 和 provenance 可以引用 plan 节点

## 6. Plugin 阶段

插件只负责“算”，不负责定义临床问题。

### 插件应接收什么

插件收到的应该是：

- 已解析的分析数据输入
- 已解析的 policy bundle
- 已标准化的算法参数

### 插件不应负责什么

- 自己解释 estimand
- 自己选择缺失值策略默认值
- 自己创建 sensitivity family

### 插件职责

- 声明自己支持哪些策略族
- 声明不支持哪些策略组合
- 按统一 contract 返回结果和诊断

## 7. Audit / Provenance 阶段

策略必须进入 audit 和 provenance，而且不是摘要文本，而是结构化引用。

### 审计包至少要记录

- `policy_binding`
- `resolved_policy_bundle`
- `policy registry version`
- `default resolution trace`

### cell provenance 至少要记录

- 该 cell 受哪个 estimand 约束
- 走了哪个 missing data policy
- 是否来自 primary analysis 还是 sensitivity branch
- 这些策略是显式写的还是系统补的

## 策略与 DSL 的最佳关系

我建议采用：

`DSL 引用策略，Policy Registry 定义策略，Policy Resolver 实例化策略`

这是三层关系，不要合并。

## 为什么不要把完整策略写进 DSL

如果把完整 estimand / missing policy 全写进 DSL：

- 语法会迅速膨胀
- AI 更容易生成看似完整但内部矛盾的长文本
- 同一策略难复用
- 版本治理会很差

所以 DSL 最适合：

- `引用`
- `选择`
- `局部覆写`

不适合承载完整政策定义库。

## 推荐对象分层

建议正式区分下面几层对象。

### 1. Policy Registry Objects

稳定存储的策略定义：

- `EstimandDefinition`
- `MissingDataPolicyDefinition`
- `IntercurrentEventStrategyDefinition`
- `SensitivityScenarioDefinition`

### 2. Policy Binding Objects

DSL / UI 当前选择了什么：

- `PolicyBinding`
- `PolicyRef`
- `PolicyOverride`

### 3. Resolved Policy Objects

真正进入执行计划的对象：

- `ResolvedPolicyBundle`
- `ResolvedSensitivityBranch`

## 推荐默认策略机制

默认策略不应硬编码在多个执行器里。

建议放在：

- `policy registry`
- `policy resolver`

### 默认值来源顺序建议

1. DSL 显式声明
2. 项目级 policy profile
3. grammar 默认规则
4. data hints 推断
5. 系统兜底默认

每一步都必须留下 resolution trace。

## 与 summary / contrast / model 的关系

## Summary

summary 第一版通常只需要轻量接入：

- analysis population
- missing data policy
- 可选 estimand profile

这里的重点不是过重的方法学定义，而是让 summary 的默认值也可审计。

## Contrast

contrast 是 policy orchestration 的重点区域。

它应显式依赖：

- estimand
- intercurrent event strategy
- missing data policy
- decision rule

## Model

model 是策略和执行耦合最强的区域。

它应在 plan 阶段把策略翻译成：

- 数据处理节点
- 模型家族选择约束
- sensitivity branch

## 先实现什么

从工程顺序看，建议这样推进。

### Phase A：先做 registry 和 binding

先有：

- `policy registry`
- `policy binding`
- `policy resolver skeleton`

### Phase B：先接 summary

先让 summary 支持：

- analysis population
- missing data policy ref
- optional estimand profile ref

### Phase C：再接 contrast / model

等 `ResolvedPolicyBundle` 稳定后，再往 contrast / model 深化。

### Phase D：最后接 sensitivity branch execution

真正多分支执行和结果并排展示，放在后一步。

## 最佳架构结论

这部分最好的总体设计不是“再加几个策略模块”，而是：

在 DSL compiler 和 execution 之间正式加入 `Policy Orchestration Layer`。

这样整套系统才会真正具备临床试验分析所需的方法学骨架，而不是只有制表骨架。
