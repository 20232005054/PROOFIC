# 统计策略层

## 目标

这份文档定义 TableOut 中与临床统计方法学直接相关的策略层，重点覆盖：

- `Estimand`
- `Intercurrent Event Strategy`
- `Missing Data Policy`
- `Sensitivity Analysis`

它们不是独立表型，但会直接影响 summary、contrast、model 的定义、执行和解释。

## 为什么必须单独成层

如果把这些内容散落在 intent、execution、footnote 或 UI 文案里，系统会出现三个问题：

1. 同一张表在不同页面里解释不一致
2. 缺失值和 estimand 的处理会被各模块各自发明
3. 审计链无法证明“为什么这张表回答的是这个临床问题”

所以它们必须成为正式合同，而不是散装参数。

## 在架构中的正式落点

这些策略不应直接挂在 plugin 上，也不应只留在 UI 表单里。

建议正式落在：

`Policy Orchestration Layer`

它位于：

- `DSL Normalize` 之后
- `ExecutionPlan` 之前

作用是把：

- DSL 的策略引用
- 项目级默认 policy profile
- 数据理解阶段的 policy hints

统一解析成执行可消费的 `ResolvedPolicyBundle`。

更完整的实现建议见 [策略编排架构](./32-policy-orchestration-architecture.md)。

## Estimand

### 定位

`Estimand` 用来定义表和分析真正回答的问题。

它不是“统计结果说明”，而是“目标定义”。

### 建议最小对象

```json
{
  "estimand_id": "efficacy_primary",
  "objective": "treatment effect on endpoint",
  "population": "target population",
  "variable": "endpoint",
  "intercurrent_events": ["treatment_discontinuation", "rescue_medication"],
  "strategy": "treatment_policy",
  "data_handling_method": "mmrm",
  "summary_measure": "difference in means",
  "sensitivity_family": "mi_then_pattern_mixture"
}
```

### 需要回答的问题

- 研究问题是什么
- 针对哪个人群
- 针对哪个 endpoint 或 parameter
- 遇到 intercurrent event 怎么解释
- 主要估计目标是什么

### 常见 Estimand 策略

#### 1. `treatment_policy`

- 尽量使用全部可得数据
- 受试者无论是否停药或换药，均按原始分组分析
- 常和 `MMRM`、`mixed effects`、`multiple imputation` 等方法配套

#### 2. `hypothetical`

- 假设 intercurrent event 没有发生
- 常用于回答“如果都持续治疗会怎样”
- 常和模型推断、插补、情景模拟配套

#### 3. `composite`

- 将 intercurrent event 本身并入终点定义
- 常用于明确事件发生即视为终点的一部分

#### 4. `principal stratum`

- 仅在特定潜在人群子集上定义 estimand
- 对人群与定义要求更严格

#### 5. `while on treatment`

- 只关注治疗期间的结果
- 常用于强调暴露期间的效应

### 策略与处理方法的绑定

不同 estimand 策略后面，可以绑定不同的数据处理方法。

建议文档中显式记录：

- `strategy`
- `default_data_handling_method`
- `allowed_alternative_methods`
- `sensitivity_methods`

例如：

- `treatment_policy` -> `MMRM / multiple imputation / pattern mixture`
- `hypothetical` -> `reference based imputation / model-based imputation`
- `composite` -> `event encoding / endpoint remapping`
- `principal stratum` -> `model-based / weighting / latent structure methods`
- `while on treatment` -> `censoring-aware analysis / truncation-based methods`

### Estimand 策略矩阵

下表不是实现清单，而是第一版策略设计的推荐默认矩阵。

| Strategy | 适用目标 | 常见处理方法 | 备注 |
| --- | --- | --- | --- |
| `treatment_policy` | 真实世界治疗效果，尽量保留全部可得数据 | `MMRM`, `MI`, `pattern mixture` | 最贴近“按原始分组分析” |
| `hypothetical` | 假设 intercurrent event 未发生时的效果 | `RBI`, `MI`, `model-based imputation` | 适合回答“如果继续治疗会怎样” |
| `composite` | 事件并入终点定义 | `event encoding`, `endpoint remapping` | 处理重点在终点重定义 |
| `principal stratum` | 特定潜在人群子集上的效应 | `model-based`, `weighting`, `latent class` | 方法要求更高，先预留合同位 |
| `while on treatment` | 治疗期间暴露效应 | `censoring-aware analysis`, `truncation`, `model-based` | 常和暴露窗口强绑定 |

### Estimand 策略的扩展字段

建议每个 estimand 至少保留下列可审计字段：

- `strategy`
- `default_method_family`
- `allowed_methods`
- `fallback_methods`
- `sensitivity_methods`
- `intercurrent_event_labels`
- `analysis_population_ref`
- `endpoint_ref`

这样后续点击 cell 时，除了看到结果，还能看到“结果是按哪种 estimand 策略与处理链算出来的”。

## Intercurrent Event Strategy

### 定位

这层定义在临床试验中，目标事件发生后该怎么处理。

### 常见策略方向

- treatment policy
- hypothetical
- composite
- principal stratum
- while on treatment

### 对系统的影响

- 会影响 summary / contrast / model 的结果含义
- 会影响审计说明
- 会影响 sensitivity analysis 的设计

## Missing Data Policy

### 定位

这层定义缺失值如何处理，以及缺失值对分析结果的影响范围。

### 建议至少区分两层

1. 缺失识别
   - 哪些变量缺失
   - 缺失是否结构性存在
   - 缺失发生在哪个分析阶段
2. 缺失处理
   - complete case
   - single imputation
   - multiple imputation
   - model-based handling
   - last observation carried forward
   - worst observation carried forward
   - reference based imputation
   - jump-to-reference
   - copy reference
   - baseline observation carried forward

### 第一版建议优先级

第一版先把以下方法作为正式支持对象：

1. `LOCF`
2. `WOCF`
3. `Reference Based Imputation`

随后再扩展：

- `J2R`
- `CIR`
- `BICR`
- `MI`
- `pattern mixture`
- `selection model`

### Missing Data 方法矩阵

下表用于把方法、适用场景和第一版定位收成统一合同。

| Method | 典型用途 | 第一版定位 | 审计关注点 |
| --- | --- | --- | --- |
| `LOCF` | 用最近一次观测值补缺 | 首批支持 | 需要标记补值来源和截断点 |
| `WOCF` | 用最差观测值补缺 | 首批支持 | 需要明确“最差”的定义域 |
| `Reference Based Imputation` | 按参考组轨迹补缺 | 首批支持 | 需要记录参考组和参考轨迹 |
| `J2R` | 停药后回到参考组轨迹 | 后续扩展 | 常用于 hypothetical 场景 |
| `CIR` | 持续参考组轨迹 | 后续扩展 | 需和参考组定义联动 |
| `BICR` | 与基线参考组相关的插补 | 后续扩展 | 适合更复杂的纵向情景 |
| `MI` | 多重插补 | 后续扩展 | 需要保留每次插补版本 |
| `pattern mixture` | 以缺失模式分层建模 | 后续扩展 | 需保留模式定义和模型版本 |
| `selection model` | 缺失机制建模 | 后续扩展 | 适合更强假设的模型化处理 |

### 方法选择的建议规则

1. `LOCF` 和 `WOCF` 可以作为早期默认兜底和审计对照
2. `Reference Based Imputation` 作为第一版重点方法，应优先和 `hypothetical` 类 estimand 配套
3. `MI`、`pattern mixture`、`selection model` 应作为后续模型能力增强，不要在第一版把入口做得过重
4. 每种方法都应明确：
   - 输入变量
   - 缺失触发点
   - 参考轨迹或参考组
   - 结果汇总口径
   - 敏感性分析位置

### 建议的政策字段

```json
{
  "missing_data_policy_id": "primary_mi_policy",
  "trigger_variables": ["endpoint", "covariate"],
  "method_family": "reference_based_imputation",
  "default_method": "j2r",
  "fallback_method": "locf",
  "sensitivity_methods": ["worst_case", "best_case"]
}
```

### 对系统的影响

- 会影响执行器
- 会影响模型和比较的结论解释
- 会影响敏感性分析和审计说明

## Sensitivity Analysis

### 定位

敏感性分析不是主结果本身，而是用来验证主结论在不同假设下是否稳健。

### 系统里要支持的内容

- sensitivity family
- sensitivity scenario
- assumption variant
- output comparison

### 建议原则

- 主分析和敏感性分析共用同一套审计链
- 主分析与敏感性分析的结果要能并列呈现
- 敏感性分析不能覆盖主分析的定义，只能补充解释

## 对三条主线的影响

### Summary

- 需要记录 summary 的目标和缺失策略
- 轻量比较也要知道自己是否受 estimand 约束

#### Summary 的推荐字段

- `summary_strategy`
- `comparison_mode`
- `estimand_strategy`
- `missing_data_policy_id`
- `analysis_population_ref`

#### Summary 的执行映射

- 主要执行器：`Aggregation` core executor
- 简单比较插件：`summary_simple_comparison`
- 策略影响：
  - `estimand_strategy`
  - `missing_data_policy_id`
  - `analysis_population_ref`

### Contrast

- 必须明确比较的 estimand
- 必须明确 intercurrent event 和缺失策略
- 决策规则要和 estimand 一起解释

#### Contrast 的推荐字段

- `contrast_request_id`
- `reference_group`
- `comparator_group`
- `estimand_strategy`
- `intercurrent_event_strategy`
- `missing_data_policy_id`
- `decision_rule`

#### Contrast 的执行映射

- 主要执行器：`Contrast` core executor
- 需要插件时：
  - 简单比较可复用 `summary_simple_comparison`
  - 回归型对比可走 `ancova` / `anova` / `logistic_regression`
- 策略影响：
  - `estimand_strategy`
  - `intercurrent_event_strategy`
  - `missing_data_policy_id`
  - `decision_rule`

### Model

- 必须明确模型对应的目标估计量
- 必须明确缺失值与协变量处理策略
- 必须能回溯敏感性分析版本

#### Model 的推荐字段

- `model_family`
- `estimand_strategy`
- `covariate_list`
- `missing_data_policy_id`
- `sensitivity_family`
- `plugin_ref`

#### Model 的执行映射

- 主要执行器：`Model` core executor
- 常见插件：
  - `ancova`
  - `linear_regression`
  - `logistic_regression`
  - `cox_regression`
  - `mixed_effects`
- 策略影响：
  - `estimand_strategy`
  - `missing_data_policy_id`
  - `sensitivity_family`
  - `plugin_ref`

## 对目录拆分的要求

这层建议在代码上独立成模块，不和一般 authoring UI 混写。

推荐位置：

- 前端：`features/statistical-policy/`
- 后端：`core/semantics/` + `core/execution/` 之间的策略合同模块
