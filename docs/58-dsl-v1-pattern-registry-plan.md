# DSL v1 与 Semantic / Projection Pattern 首批注册表规划

## 目标

这份文档从临床研究和临床试验的真实制表场景出发，收敛三件事：

1. `DSL v1` 应该长什么样
2. 第一批 `semantic pattern` 应如何定义
3. 第一批 `projection pattern` 应如何定义

本文是 `DSL v0.1 / v0.2 / v0.3` 之后的上位收敛稿。旧版本文档保留作为历史推演，新实现应逐步向本文描述的 v1 合同收束。

## 一句话结论

`DSL v1` 不应继续通过堆关键字来表达复杂表，而应采用：

```text
grammar kind + semantic pattern + 少量领域槽位 + projection preset + 明确 override
```

也就是说：

- `summary / contrast / model / listing` 负责表的主语法类型
- `pattern` 负责临床表意图
- `layout` 负责默认投影模式
- `stats / compare / method / report / show` 只做必要覆盖
- 复杂 axis 先留在内部 IR 和模板系统，不急着全部暴露给 DSL

## 1. 临床试验中的制表应用场景

临床研究和临床试验的表并不是任意表格。它们高度重复，且围绕几个固定问题展开。

## 1.1 研究对象是谁

典型表：

- baseline demographics
- baseline disease characteristics
- medical history
- analysis population counts
- eligibility / inclusion / exclusion listing

核心问题：

- 入组对象是否均衡
- 基线特征如何
- 哪些受试者进入哪些分析集

主要 grammar：

- `summary`
- `listing`

## 1.2 研究过程发生了什么

典型表：

- disposition summary
- discontinuation reason summary
- protocol deviation summary
- visit attendance / missing visit summary

核心问题：

- 受试者流转如何
- 中止和脱落原因如何
- 方案偏离如何

主要 grammar：

- `summary`
- `listing`

## 1.3 干预暴露如何

典型表：

- treatment exposure summary
- dose intensity summary
- compliance / adherence summary
- concomitant medication summary

核心问题：

- 实际接受了多少治疗
- 依从性如何
- 合并用药情况如何

主要 grammar：

- `summary`
- `listing`

## 1.4 安全性如何

典型表：

- adverse event overview
- AE by SOC/PT
- SAE summary
- treatment-related AE
- AE by severity
- lab descriptive summary
- lab shift table
- vital signs summary

核心问题：

- 安全性事件发生率如何
- 是否有严重或相关 AE
- 实验室指标是否发生临床意义变化

主要 grammar：

- `summary`
- `listing`
- 少量 `contrast`

## 1.5 有效性如何

典型表：

- primary endpoint summary
- change from baseline by visit
- responder analysis
- visit-specific treatment contrast
- subgroup effect table
- time-to-event analysis

核心问题：

- 终点是否改善
- 治疗组间差异如何
- 主要假设是否成立
- 亚组结果是否一致

主要 grammar：

- `summary`
- `contrast`
- `model`

## 1.6 模型和敏感性分析如何呈现

典型表：

- ANCOVA adjusted mean difference
- MMRM visit-specific LS mean
- logistic regression odds ratio
- Cox hazard ratio
- sensitivity analysis table

核心问题：

- 调整后估计值是多少
- 模型假设和协变量是什么
- 结论在敏感性分析下是否稳健

主要 grammar：

- `model`
- `contrast`

## 2. DSL v1 设计原则

## 2.1 保持一行一语句

继续保留现有方向：

- 人好读
- AI 好改
- parser 低歧义
- diagnostics 可以定位到行

## 2.2 block 仍然是核心单位

每张表一个 block：

```text
summary AGE+SEX by TRT01A
  ...
end
```

这个设计应继续保留。

## 2.3 新增 `pattern`，但不把 pattern 塞进 head

推荐：

```text
summary AGE+SEX by TRT01A
  pattern baseline_characteristics
end
```

不推荐：

```text
summary baseline_characteristics AGE+SEX by TRT01A
```

原因：

- head 应保持最短主意图
- pattern 是高层语义补充，可由模板或 AI 插入
- 未来 block head 不会无限膨胀

## 2.4 新增 `layout`，但只作为 projection preset

推荐：

```text
layout baseline_standard
```

它的语义是：

- 选择 projection pattern
- 不直接控制 HTML / RTF / XLSX
- 不绕过 Canonical Projection IR

## 2.5 暂不全面开放 axis DSL

第一版不要让用户写：

```text
columns visit AVISIT -> group TRT01A -> metric mean_sd,p_value
```

这种语法未来可以做，但不应作为 v1 必需能力。

原因：

- 大多数用户不想写低层 layout graph
- AI 写复杂 axis 更容易出错
- 模板和 projection pattern 能覆盖大多数高频需求

## 2.6 `summary` 必须收口

`summary` 只承接：

- 描述统计
- 简单内置 compare
- 不含明确 effect / reference / decision 的轻量比较

只要出现下面语义，就应切到 `contrast`：

- reference / comparator
- effect type
- CI / p-value 作为主结果
- non-inferiority / equivalence / superiority
- adjusted estimate

## 2.7 `model` 和 `listing` 应进入 v1 规划，但可以后实现

v1 DSL 设计必须为它们预留位置。

否则如果继续只按 `summary / contrast` 设计，后面会再次改大结构。

## 3. DSL v1 推荐关键字集合

## 3.1 block head 关键字

- `summary`
- `contrast`
- `model`
- `listing`
- `end`

## 3.2 通用配置句

- `use`
- `pattern`
- `layout`
- `population`
- `visit`
- `where`
- `title`
- `footnote`
- `show`

## 3.2.1 `where` 的 v1 子集

`where` 是数据筛选合同，不是展示过滤器。它必须进入 `CanonicalTable.semantic.filters`，并进入每个相关 `ExecutionNode.result_contract.filters`，由 executor request builder 按合同过滤数据行。

当前 v1 子集只开放简单谓词：

```tdsl
where TRTEMFL = "Y"
where AESER != "N"
```

设计约束：

- `=` 和 `==` 都归一为 `eq`
- `!=` 归一为 `ne`
- 字符串值允许加双引号
- 暂不支持 `and/or`、括号、`in (...)`、数值比较和函数调用
- 多条 `where` 语句按 AND 组合
- `population SAFFL` 仍保留为领域糖衣，后续可以归一为 `SAFFL = "Y"`，但不应在当前切片里隐式混合两套语义

这样可以先支撑 safety 表族的清晰口径，例如 TEAE / SAE / severe AE，而不把筛选逻辑藏在 Clarion 或 demo 数据里。

## 3.3 summary 专用配置句

- `stats`
- `ordinal`
- `compare`

其中 `compare` 在 summary 中只允许轻量开关：

```text
compare auto
compare by TRT01A
```

不建议 summary 再承接：

- `method`
- `adjust`
- `report`
- `effect`

## 3.4 contrast 专用配置句

- `compare`
- `paired`
- `effect`
- `method`
- `adjust`
- `report`
- `alpha`
- `sidedness`
- `superiority`
- `noninferiority`
- `non_inferiority`
- `equivalence`
- `success`

`decision_contrast` 第一阶段只暴露最小判定语言，避免把 legacy 的 judge packet、layout 细节和 provider 文案泄漏到 DSL：

```text
contrast CHG by TRT01A
  pattern decision_contrast
  compare all_vs_control reference "Placebo"
  method ttest.independent
  non_inferiority higher_better 5
  alpha 0.025
  sidedness one_sided
end
```

规则：

- `superiority` 可不带 margin；也可写 `superiority higher_better 5` 或 `superiority lower_better 5`。
- `non_inferiority` / `noninferiority` 必须带方向和 margin，例如 `non_inferiority higher_better 5`。
- `equivalence 5` 表示 `[-5, 5]`；也可写 `equivalence lower 5 upper 5`。
- `alpha` 和 `sidedness` 进入 Canonical IR 的 decision rule 合同，不由统计 provider 私自解释。
- executor/provider 负责给 `estimate / ci95 / p_value` 等统计结果；margin 和 decision 由 Canonical rule + CI 派生，后续若要更复杂的多重性或层级检验，再扩展 decision rule，而不是扩 DSL 表面语法。

## 3.5 model 专用配置句

- `family`
- `method`
- `adjust`
- `subject`
- `repeated`
- `estimate`
- `report`
- `covariance`

## 3.6 listing 专用配置句

- `columns`
- `sort`
- `group`
- `mask`
- `limit`

`listing` 的重点是行级记录展示，不应承接统计计算语义。

## 4. DSL v1 示例

## 4.1 基线特征表

```tdsl
summary AGE+SEX+RACE+BMI by TRT01A
  pattern baseline_characteristics
  use ADSL
  population SAFFL
  stats continuous=mean_sd,median_q1q3,min_max
  stats categorical=count_pct
  show total,missing
  layout baseline_standard
  title "Demographics and Baseline Characteristics"
end
```

## 4.2 纵向疗效描述表

```tdsl
summary AVAL+CHG by TRT01A
  pattern visitwise_efficacy_summary
  use ADEFF
  population EFFFL
  visit AVISIT
  method summary.mean_ci
  report n, mean, ci95
  layout visit_rows_group_columns
  title "Endpoint Summary by Visit"
end
```

这里 `visit AVISIT` 表示访视作为结构维度，而不是过滤到某一个值。
当前 Rust 主线用 `method` 驱动 execution plan；`stats continuous=...` 暂时保留为未来 stat policy 语法，不作为已落地编译合同。

## 4.3 明确治疗组比较

```tdsl
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  visit AVISIT = "Week 12"
  compare all_vs_control reference "Placebo"
  effect difference
  method ancova
  adjust BASE
  report estimate,ci95,p_value
  layout descriptive_plus_inference
  title "Change from Baseline at Week 12"
end
```

## 4.4 ANCOVA 治疗效应表

`ancova_effect_table` 作为 model pattern 落地，不放在 summary。它使用线性模型 executor `lm.fit`，默认先显示 reference/comparator 两组的 adjusted summary（Group、N、LSMean 及 95% CI），再显示 treatment 项相对 reference 的 adjusted difference、CI、p 值和可选 decision。这样非劣/优效表先给组内上下文，再给组间判断；如果只想显示差值和决策，可以显式写 `report difference, ci95, p_value` 等裁剪列。

```tdsl
model CHG ~ TRT01A + BASE
  pattern ancova_effect_table
  use ADEFF
  population EFFFL
  layout model_effect_layout
  title "ANCOVA Treatment Effect"
end
```

`TRT01A` 必须是 treatment 变量，`BASE` 是协变量；编译器会要求公式右侧同时包含 treatment 和至少一个 covariate。用户可以省略 `method`，默认执行 `lm.fit`；写 `method lm.fit` 也可以。为了兼容临床写法，`method ancova` 在该 pattern 下会归一到 `lm.fit` 执行合同，但新示例优先省略 method。

边界决策：

- `model_lsmean_table` 只展示模型调整均值，不承载 non-inferiority / superiority / equivalence。
- `ancova_effect_table` 属于 model effect 视图；如果只写显式 `report difference, ci95, p_value`，这是合法的列裁剪，不应产生“缺少默认列”的诊断。
- 带 reference/comparator/contrast/margin/decision 的展示是 contrast/decision 叙事。后续 MMRM 的 `Drug A - Placebo @ Week 12` 应进入 LSMean contrast pattern，而不是继续扩展 `model_lsmean_table`。
- 表头层级按 metric 语义识别：`reference_*` 归入 Reference，`comparator_*` 归入 Comparator，`difference/ci95/p_value/margin/decision` 归入 Contrast；不依赖 row axis 名字必须叫 `comparison`。

### 4.4.1 模型 LSMean contrast

`model_lsmean_contrast_table` 使用 `contrast` 主语句，因为输出对象是 treatment LSMean 之间的比较，而不是模型系数或单组 LSMean。能力边界按 model-agnostic contract 组织：compiler 负责生成 reference / comparator / contrast 三类 LSMean request，前端 executor request builder 负责把 request 展开成对应模型的 design row，`lm.fit` 与 `mmrm.fit` executor 只消费统一的 `design_row + beta/vcov/df` 估计核。这样 ANCOVA 和 MMRM 共享同一套展示列、diagnostic 和 decision binding。

ANCOVA / `lm.fit` 第一版 DSL：

```tdsl
contrast CHG by TRT01A
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method lm.fit
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
```

MMRM 第一版 DSL：

```tdsl
contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  adjust BASE
  compare all_vs_control reference "Placebo"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
```

如果只展示一个明确 estimand，使用 visit filter 和显式 comparator：

```tdsl
contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  adjust BASE
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
```

response visit 口径可以显式控制：

```tdsl
response_visits post_baseline
response_visits exclude "Baseline"
response_visits include "Baseline"
```

编译规则：

- `TRT01A` 是 treatment，`AVISIT` 是 visit；`repeated` 中的 visit 优先于 `by` 第二维。
- 默认模型项为 `TRT + VISIT + TRT:VISIT`。额外协变量必须通过 `adjust` 显式声明，例如 `adjust BASE`；执行合同中交互项统一用冒号，避免前端 design row 展开和 executor beta 列顺序不一致。
- `compare all_vs_control reference "Placebo"` 会展开所有非 reference treatment；`compare reference "Placebo" vs "Drug A"` 只生成指定 comparator。
- `where AVISIT = "Week 12"` 对 MMRM LSMean contrast 是 estimand 限定：只生成 `Drug A vs Placebo @ Week 12` 的行和 LSMean request，但不会裁掉 MMRM fit 的其他 visit 数据。MMRM 拟合仍需要多访视数据，否则无法估计 visit/interaction 结构。
- 对 change-from-baseline 类 MMRM，`Baseline` 是协变量上下文而不是 post-baseline estimand。默认 `response_visits post_baseline`：compiler 生成 MMRM 执行合同时自动追加 `AVISIT != "Baseline"` 的 fit 过滤，并且 all-visits LSMean contrast 不生成 Baseline comparison 行，避免 `CHG=0` 的零方差 baseline visit 破坏 UN covariance 优化。
- `response_visits exclude "Baseline"` 是显式排除；`response_visits include "Baseline"` 会覆盖默认 post-baseline 规则，保留 Baseline response row 和 Baseline comparison 行，适用于 SAP 明确要求把 baseline visit 纳入 response 模型的场景。
- `mmrm_design.response_visit_policy` 是执行合同的一等字段；fit filter 与 LSMean estimand row 必须从同一 policy 派生，避免展示行和拟合数据口径分叉。
- 每个 active comparator × active visit 生成一个 comparison 行，例如 `Drug A vs Placebo @ Week 12`。
- 每个 comparison 生成三个 LSMean kernel request：reference、comparator、contrast。contrast request 的 design row 是 comparator design row 减 reference design row，用同一套 beta/vcov 计算 `difference / ci95 / p_value`。
- reference / comparator 的组内估计列显示为 `LSMean (95% CI)`，不再使用泛化的 `Value (95% CI)`。
- executor skip 必须进入结构化 diagnostic，不只停留在节点 message；Clarion/ReportRunArtifact 应能把未执行原因作为审阅线索展示。
- decision 仍由 BoundTable 使用 contrast CI 和 margin 绑定，不由 executor 直接产出。

## 4.5 MMRM 模型表

```tdsl
model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern mixed_effect_visit_table
  use ADEFF
  population EFFFL
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  report estimate,se,df,t_value,ci95,p_value
  layout model_coefficient_layout
  title "MMRM Fixed Effects"
end
```

第一阶段 MMRM 只进入 model coefficient 表，输出固定效应项的 `estimate / se / df / t_value / ci95 / p_value`。这里不做 visit-specific contrast；`mixed_effect_visit_table` 默认执行 `mmrm.fit`，并通过 `subject` 与 `repeated ... covariance=...` 生成 `mmrm_design` 执行合同。LSMean 由 `model_lsmean_table` 使用同一个 model estimate kernel 产出。

## 4.6 模型 LSMean 表

`model_lsmean_table` 是模型调整均值的独立 pattern，不进入 summary，也不提前承担 pairwise contrast。第一版规则：

- ANCOVA / `lm.fit`：按 treatment level 自动生成 LSMean estimand。
- MMRM / `mmrm.fit`：按 treatment × visit level 自动生成 LSMean estimand。
- 连续协变量默认取过滤后 observed mean。
- 结果通过 `ExecutionResultContract.lsmeans` 进入 fit executor；executor 在同一次 beta / vcov / df 基础上产出 `lsmean` atoms。

```tdsl
model CHG ~ TRT01A + BASE
  pattern model_lsmean_table
  use ADEFF
  population EFFFL
  report lsmean, se, df, ci95, p_value
  layout model_lsmean_layout
end
```

```tdsl
model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern model_lsmean_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  report lsmean, se, df, ci95, p_value
  layout model_lsmean_layout
end
```

## 4.7 AE listing

```tdsl
listing USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER
  pattern adverse_event_listing
  use ADAE
  population SAFFL
  where TRTEMFL == "Y"
  sort USUBJID+AESTDTC+AEDECOD
  layout subject_record_listing
  title "Adverse Event Listing"
end
```

## 5. Semantic Pattern 字段定义

每个 semantic pattern 应作为正式 registry 资产管理。

推荐字段：

```rust
SemanticPatternSpec {
    key,
    label,
    grammar_kind,
    clinical_domain,
    description,
    required_slots,
    optional_slots,
    dataset_expectations,
    default_projection_pattern,
    compatible_projection_patterns,
    default_stat_policy,
    default_execution_policy,
    default_report_items,
    validation_rules,
    dsl_examples,
    template_affinity,
    maturity,
}
```

字段说明：

- `key`
  稳定机器名，例如 `baseline_characteristics`
- `label`
  人类显示名
- `grammar_kind`
  `summary / contrast / model / listing`
- `clinical_domain`
  `demography / disposition / safety / efficacy / exposure / lab / general`
- `required_slots`
  必需语义槽位，例如 analysis variables、group variable、endpoint、subject
- `optional_slots`
  可选槽位，例如 visit、population、subgroup、total
- `dataset_expectations`
  常见数据集和变量角色预期
- `default_projection_pattern`
  默认投影模式
- `compatible_projection_patterns`
  允许用户切换的投影模式
- `default_stat_policy`
  默认描述统计策略
- `default_execution_policy`
  默认执行策略或 plugin hint
- `default_report_items`
  默认输出项
- `validation_rules`
  pattern 级校验规则
- `dsl_examples`
  用于文档、AI few-shot 和测试
- `template_affinity`
  是否适合成为 table template
- `maturity`
  `draft / stable / deprecated`

## 6. 第一批 Semantic Pattern 清单

第一批不追求覆盖所有 TFL，而要优先覆盖高频、边界清晰、能帮助 DSL 和模板系统稳定的表型。

## 6.1 Summary Patterns

| key | 临床用途 | 必需槽位 | 默认 projection | 优先级 |
| --- | --- | --- | --- | --- |
| `baseline_characteristics` | 基线人口学和疾病特征 | variables, treatment | `baseline_standard_layout` | P0 |
| `analysis_population_counts` | 分析集人数 | population flags, treatment | `group_plus_total_columns` | P0 |
| `disposition_summary` | 受试者流转和中止原因 | disposition category, treatment | `sectioned_category_rows` | P0 |
| `visitwise_efficacy_summary` | 疗效终点按访视描述 | endpoint, visit, treatment | `visit_rows_group_columns` | P0 |
| `adverse_event_overview` | AE 总览 | ADAE common flags, treatment | `safety_overview_layout` | P0 |
| `ae_soc_pt_summary` | SOC/PT 分层 AE 频数 | SOC, PT, treatment | `nested_category_rows` | P0 |

命名决策：`adverse_event_summary` 过于宽泛，容易和 AE overview、SAE、related AE、severity summary 混淆。正式 DSL key 收敛为 `ae_soc_pt_summary`；实现可短期保留 `adverse_event_summary` 作为 deprecated alias，但文档、AI 示例和新建 block 都必须使用 `ae_soc_pt_summary`。
| `lab_descriptive_summary` | 实验室指标描述统计 | lab test, value, visit, treatment | `visit_nested_rows` | P1 |
| `lab_shift_summary` | 实验室 shift table | baseline grade, postbaseline grade | `shift_matrix_layout` | P1 |
| `exposure_summary` | 暴露量、疗程、依从性 | exposure variables, treatment | `sectioned_variable_rows` | P1 |
| `conmed_summary` | 合并用药分类汇总 | medication class, treatment | `nested_category_rows` | P1 |
| `protocol_deviation_summary` | 方案偏离汇总 | deviation category, treatment | `sectioned_category_rows` | P1 |
| `subgroup_summary` | 亚组内描述统计 | subgroup, variables, treatment | `subgroup_nested_rows` | P2 |

## 6.2 Contrast Patterns

| key | 临床用途 | 必需槽位 | 默认 projection | 优先级 |
| --- | --- | --- | --- | --- |
| `simple_group_contrast` | 简单组间比较 | endpoint, group | `contrast_default_layout` | P0 |
| `change_from_baseline_contrast` | 改变量组间比较 | endpoint/change, baseline, group | `descriptive_plus_inference_columns` | P0 |
| `all_vs_control_contrast` | 多组相对对照 | endpoint, reference, comparators | `contrast_bundle_columns` | P0 |
| `pairwise_contrast` | 多组两两比较 | endpoint, group | `contrast_bundle_columns` | P0 |
| `visit_specific_contrast` | 每个访视的治疗差异 | endpoint, visit, group | `visit_specific_contrast_layout` | P0 |
| `responder_contrast` | 应答率比较 | response flag, success level, group | `binary_effect_layout` | P1 |
| `time_to_event_contrast` | 生存或事件时间比较 | time, event, group | `survival_effect_layout` | P1 |
| `paired_time_contrast` | 组内前后比较 | endpoint, paired dimension | `paired_contrast_layout` | P1 |
| `subgroup_effect_contrast` | 亚组 treatment effect | endpoint, subgroup, group | `subgroup_forest_table_layout` | P1 |
| `decision_contrast` | 优效、非劣、等效判定 | endpoint, margin, alpha | `decision_contrast_layout` | P1 |

### 6.2.1 二分类 Responder Contrast 实现口径

二分类 responder contrast 面向 ORR、DCR、缓解率、事件率等 0/1、Y/N 或临床分类终点。DSL 表面语法保持简短，但 responder 定义、effect CI 和 p 值检验必须分开表达：

```text
contrast BOR by TRT01A
  use ADTUMOR
  population ITTFL
  compare all_vs_control reference "Placebo"
  success values "CR", "PR"
  effect risk_difference
  ci method newcombe
  test fisher
  group_ci method Wilson
end
```

实现原则：

- `success level` / `success values` 是 responder 定义的一部分，必须优先显式 author；profile 的 positive value 只能做 UI 推荐，不能替代 confirmatory DSL。ORR 可写 `success values "CR", "PR"`，DCR 可写 `success values "CR", "PR", "SD"`。
- `effect` 只表达效应量类型，当前支持 `risk_difference`、`risk_ratio`、`odds_ratio`。旧的 `method binary.risk_difference` 仍可解析为执行插件，但新 authoring 优先写 `effect ...`。
- `ci method` 只表达 effect CI 口径。RD 当前支持 `newcombe`、`miettinen_nurminen`、`wald`；RR/OR 当前支持 `log-Wald`，`exact` / `score` 作为后续扩展保留 DSL 槽位。
- `test` 只表达 p 值检验，当前支持 `fisher`、`chi_square`、`yates` / `chi_square_yates`、`wald`。卡方、Yates、Fisher 不应再被解释为 effect CI 方法。
- `group_ci method` 只表达 reference/comparator 单组 rate CI，当前支持 `Wilson`、`Clopper-Pearson`、`Wald`。
- `strata REGION, BSEV` 表达分层二分类比较，分层变量进入 `ExecutionResultContract.binary_strata`，前端 request builder 负责生成每层 2x2 计数；executor 同时接收总体 2x2 与分层 2x2。
- `method logistic.fit` 可以用于二分类 contrast 表达调整 OR：DSL 仍写作 `contrast response by treatment`，用 `adjust BASE, AGE` 声明校正变量；表体只展示 treatment vs reference 的 comparison 行，Intercept 与校正变量系数不进入表体，校正变量在表下注释中说明。
- `method logistic.fit` 也可以和 `standardize marginal` 组合输出 adjusted risk difference / adjusted risk ratio。模型在 logit scale 拟合，但 effect 通过 marginal standardization 回到风险尺度：对分析集每个受试者分别设为 reference 和 comparator treatment，保留原协变量分布，平均预测概率后计算 RD/RR；CI 第一版使用 delta method。
- `compare all_vs_control` 和 `compare pairwise` 在 compiler 阶段 fan-out 成标准 reference-vs-comparator comparison rows，render 层只消费统一 contract。
- Cox 回归不属于 responder flag contrast；生存或 time-to-event 终点继续使用 `time_to_event_contrast` / `cox_effect_table`，避免把 event-time 与二分类响应率混在同一个 pattern。

二分类比较方法表：

| DSL 写法 | 主要用途 | Effect | CI 口径 | P 值/检验 | 当前状态 |
| --- | --- | --- | --- | --- | --- |
| `effect risk_difference` + `ci method newcombe` | ORR/DCR 等确认性或展示型风险差 | risk difference | Wilson 组内 CI + Newcombe-style RD CI | 由 `test` 决定 | 已迁入 `stats-hypothesis-tests`；可用于 `decision_contrast` |
| `effect risk_difference` + `ci method miettinen_nurminen` | SAP 指定 MN RD CI | risk difference | score/MN 槽位，当前与 score/Newcombe 近似共用 kernel | 由 `test` 决定 | DSL 与 contract 已落地；数值 kernel 后续可替换 |
| `effect risk_difference` + `ci method wald` | 探索性、与既有 SAP 对齐 | risk difference | Wald CI | 由 `test` 决定 | 已迁入 `stats-hypothesis-tests`；不推荐默认使用 |
| `effect risk_ratio` / `effect odds_ratio` + `ci method log-Wald` | responder RR/OR 展示或探索 | risk ratio / odds ratio | log scale CI，零格 0.5 continuity correction | 由 `test` 决定 | 已迁入 `stats-hypothesis-tests`；decision 暂不绑定 |
| `test fisher` | 小样本、稀疏格、极端率 p 值 | 不改变 effect | 不改变 effect CI | Fisher exact two-sided | 已迁入 `stats-hypothesis-tests` |
| `test chi_square` / `test yates` | 2x2 分布检验 | 不改变 effect | 不改变 effect CI | Pearson chi-square / Yates correction | 已迁入 `stats-hypothesis-tests` |
| `strata ...` + `test CMH` | 分层 2x2 检验 | 不改变 effect 类型 | 不改变 effect CI 选择 | Cochran-Mantel-Haenszel | 已迁入 `stats-hypothesis-tests` |
| `effect odds_ratio` / `risk_ratio` + `ci method Mantel-Haenszel` | 分层 OR/RR | Mantel-Haenszel OR/RR | MH 点估计 + log-Wald CI 近似 | 由 `test` 决定，通常 `CMH` | 已迁入 `stats-hypothesis-tests` |
| `effect risk_difference` + `ci method Miettinen-Nurminen` + `strata ...` | 分层 RD | 加权 RD | MN 槽位，当前使用分层加权 Wald 近似 | 由 `test` 决定，通常 `CMH` | DSL 与 contract 已落地；严格 stratified MN kernel 后续替换 |
| `group_ci method Wilson` / `Clopper-Pearson` / `Wald` | 单组 responder rate CI | 单组 rate | Wilson、Clopper-Pearson 或 Wald | 不影响 p 值 | 已迁入 `stats-hypothesis-tests` |
| `logistic.fit` | 协变量调整 OR | adjusted odds ratio | model-based Wald CI | Wald z test | 已支持 contrast 表达；用 `adjust` 声明校正变量 |
| `logistic.fit` + `standardize marginal` | 协变量调整风险尺度效应 | adjusted RD / adjusted RR | marginal standardization + delta method CI | delta method z test | 已支持；推荐用于临床沟通 RD/RR |

分层二分类案例：

```text
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Drug B"
  strata REGION, BSEV
  success values "CR", "PR"
  effect odds_ratio
  ci method Mantel-Haenszel
  test CMH
  group_ci method Wilson
  report estimate, ci95, statistic, p_value
end
```

Adjusted logistic marginal standardization 案例：

```text
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_difference
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_difference, adjusted_risk_difference_ci95, p_value
end
```

Firth logistic、exact logistic / penalized logistic、profile likelihood CI 都是 confirmatory responder analysis 中常见的稳定性能力，尤其用于小样本、稀疏格或 separation。它们不应复用 `standardize marginal`，而应作为 logistic fit 的估计方法和 CI 方法继续扩展，例如 `fit firth` / `ci method profile_likelihood`。当前主线先落地风险尺度 adjusted RD/RR；Firth/profile likelihood 后续需要引入 penalized likelihood 优化和 profile CI 搜索，不能只改 DSL 名称。

# 7. Binary decision binding

Decision binding 的核心约束是 effect CI 和 margin 必须在同一判定尺度上解释。系统实现上不再把所有 decision 都当作 additive difference：绑定层会优先从 CI metric、projection metric 和执行方法推断尺度，RD / difference / RMST difference 使用 additive scale，RR / OR / HR / IRR 使用 ratio scale。ratio CI 虽然常在 log scale 上构造，但表内展示和 SAP margin 通常以 exp 后的 ratio 给出，因此判定时比较 ratio CI 与正的 ratio margin，避免把 RD 的负界值混到 OR/RR/HR 中。

表下注释标准动作：

- 任何由 model design / MMRM design 产出的调整型表，只要存在非 endpoint、非 treatment/group、非 visit、非 subject、非 LSMean `at` 变量的模型协变量，BoundTable 都自动生成表下注释：`Adjusted for BASE, REGION.`。
- 这个规则不由前端重复推断；前端只渲染 BoundTable 的 `notes`。统计语义统一在 binding 层根据 canonical execution contract 生成。
- treatment/group、visit、subject、interaction term 不进入 `Adjusted for ...` 注释；这些属于设计结构或估计目标，不是协变量调整说明。
- logistic adjusted OR、marginal standardized adjusted RD/RR、ANCOVA LSMean contrast、MMRM LSMean contrast、Cox/RMST 回归等共用同一规则。没有调整协变量时不显示空注释。

判定规则：

- RD / difference：`superiority higher_better` 默认比较 lower CI 是否大于 0；`non_inferiority higher_better <margin>` 比较 lower CI 是否大于负向非劣界值；`lower_better` 对称使用 upper CI 对正向界值；`equivalence` 要求 CI 落入 `[margin_lower, margin_upper]`。
- RR / OR / HR / IRR：无效值为 1。`superiority higher_better` 默认比较 lower CI 是否大于 1；`superiority lower_better` 比较 upper CI 是否小于 1；`non_inferiority higher_better <margin>` 比较 lower CI 是否大于 ratio margin，例如 `RR > 0.8`；`non_inferiority lower_better <margin>` 比较 upper CI 是否小于 ratio margin，例如 `HR < 1.25`。
- ratio margin 必须为正值。早期 DSL parser 会对 `higher_better` margin 做 additive 方向规范化，binding 层在识别为 ratio scale 后会恢复为正的 ratio bound，并在 margin cell 中展示正值。
- 当前 `binary.risk_difference` 已产出 `estimate / ci95 / p_value`，因此可被 decision binding 消费；示例：

```text
contrast ORR by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  compare all_vs_control reference "Placebo"
  method binary.risk_difference
  superiority higher_better 0
  alpha 0.05
end
```

Adjusted logistic contrast 临床案例：

```text
contrast BOR by TRT01A
  pattern decision_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Standard of care"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION, ECOG
  effect risk_ratio
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_ratio, adjusted_risk_ratio_ci95, p_value
  non_inferiority higher_better 0.8
  alpha 0.025
  sidedness one_sided
end
```

这个例子用于“新方案 ORR 不应明显低于标准治疗”的确认性表。模型仍用 logistic regression 调整基线严重程度、地区和 ECOG，但通过 marginal standardization 回到临床可读的 adjusted response risk；decision 不看 additive RD，而是用 adjusted RR 的 CI 下界对 0.8 的 ratio 非劣界值判定。

同一规则也适用于 Cox HR：

```text
model AVAL ~ TRT01A
  pattern model_coefficient_table
  use ADTTE
  event CNSR
  method cox_ph.fit
  report hazard_ratio, hazard_ratio_ci95, margin, decision
  non_inferiority lower_better 1.25
end
```

这里 `lower_better` 表示 HR 越小越好；非劣判定比较 HR CI 上界是否小于 1.25，而不是把 1.25 当作 additive margin。

- 卡方、校正卡方、Fisher 更适合作为 `p_value` 检验方法；它们本身不替代 RD/RR/OR 的 effect estimate 与 CI。临床表通常需要同时报告 responder count/rate、effect estimate、CI 和 p-value。

# 8. Missing / non-responder imputation

ORR / DCR responder contrast 的 missing 处理不能全部塞进二分类小 executor。这里要分成两层：

- endpoint-level binary counting policy：决定 responder flag、denominator 和缺失 response 如何计数。`missing as non-responder` 与 `observed cases` 属于这一层，可以先在 responder 小模块落地。
- estimand / sensitivity policy：决定 intercurrent event、tipping point、delta adjustment、reference-based imputation、scenario family 和多场景比较。它们跨 ORR、DCR、连续终点、TTE、PRO 都会复用，必须由 policy / estimand / sensitivity 层建模，再把场景展开成多个执行请求，不能让 binary executor 私自发明语义。

近期可落地的二分类 DSL：

```text
contrast ORR by TRT01A
  pattern decision_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Placebo"
  success values "CR", "PR"
  denominator population
  missing response non_responder
  effect risk_difference
  ci method newcombe
  test fisher
end
```

```text
contrast ORR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  compare all_vs_control reference "Placebo"
  success values "CR", "PR"
  denominator observed_cases
  missing response exclude
  effect risk_ratio
  ci method log-Wald
end
```

语义约定：

- `denominator population`：分母来自 population/filter 后的分析集 subject。缺失 response 是否计入 non-responder 由 `missing response ...` 决定；confirmatory ORR 常用 `missing response non_responder`。
- `denominator observed_cases`：分母只包含有可判定 response 的 subject；`missing response exclude` 是唯一合理搭配。它适合探索性或数据展示，不应默认替代 confirmatory estimand。
- `missing response non_responder`：缺失、不足以判定或未评估 response 计为失败；executor 必须同时输出 responder n、denominator、missing n，表下注释或 context 说明 missing policy。
- `missing response exclude`：缺失 response 不进入分母；executor 同样要输出 excluded/missing n，避免 observed-case 结果被误读成全分析集结果。

不建议在二分类模块直接实现的内容：

- `tipping point`：本质是 scenario generator，不是单次二分类计数。它需要定义缺失 subject 在各 treatment arm 的响应概率、delta 网格、判定边界和结论翻转点，输出应是 scenario comparison table / plot。
- `sensitivity`：应作为 sensitivity family，统一描述 primary / sensitivity scenario、方法差异、排序、结论一致性。binary responder 只是其中一种 endpoint adapter。
- `intercurrent event strategy`：需要映射 treatment discontinuation、new anti-cancer therapy、death before assessment、rescue medication 等 ICE 到 treatment-policy / hypothetical / composite / while-on-treatment / principal-stratum 等策略。它属于 estimand 层，不能简化成 missing flag。

建议的系统分层：

- DSL/Canonical 增加轻量字段：`binary_denominator_policy`、`binary_missing_response_policy`。这两个字段进入 `ExecutionResultContract`，由 binary executor 消费。
- Policy 层保留扩展点：`estimand_policy_ref`、`intercurrent_event_strategy_ref`、`sensitivity_scenario_ref`。这些字段不直接改变单个 binary executor，而是在 orchestration 层展开场景。
- BoundTable 标准注释：当 binary missing policy 存在时，表下注释显示 `Missing response counted as non-responder.` 或 `Observed cases only; missing response excluded from denominator.`，并优先显示 missing/excluded n。
- Scenario 表不复用普通 `decision_contrast` 单表语义；应进入 `sensitivity_model_table` / `scenario_comparison_layout`，否则 primary result 与 sensitivity result 会混在同一个判定口径里。

实现顺序：

1. 先落地 `denominator population|observed_cases` 与 `missing response non_responder|exclude`，覆盖 ORR/DCR 的 primary / observed-case 两类常见表。
2. 再把 binary executor 的输出补齐为 responder n、denominator、missing n、excluded n、rate、effect、CI、p 值。
3. 最后设计 sensitivity/ICE scenario contract，让 tipping point 和 intercurrent event strategy 通过 policy orchestration 生成多个 binary request，而不是修改二分类统计核。

## 6.3 Model Patterns

| key | 临床用途 | 必需槽位 | 默认 projection | 优先级 |
| --- | --- | --- | --- | --- |
| `ancova_effect_table` | 调整后均值差 | response, treatment, covariates | `model_effect_layout` | P0 |
| `mixed_effect_visit_table` | MMRM 固定效应模型表 | response, visit, subject, treatment | `model_coefficient_layout` | P0 |
| `model_lsmean_table` | 模型调整均值 | response, model, treatment/visit | `model_lsmean_layout` | P0 |
| `logistic_effect_table` | 二分类终点模型 | response, treatment, covariates | `odds_ratio_layout` | P1 |
| `cox_effect_table` | 生存模型 HR | time, event, treatment | `hazard_ratio_layout` | P1 |
| `model_coefficient_table` | 通用模型系数表 | formula, terms | `model_coefficient_layout` | P2 |
| `sensitivity_model_table` | 敏感性分析结果 | model, scenario | `scenario_comparison_layout` | P2 |

## 6.4 Listing Patterns

| key | 临床用途 | 必需槽位 | 默认 projection | 优先级 |
| --- | --- | --- | --- | --- |
| `subject_listing` | 通用受试者清单 | subject id, columns | `subject_record_listing` | P0 |
| `adverse_event_listing` | AE 明细 | subject id, AE terms, dates | `subject_event_listing` | P0 |
| `conmed_listing` | 合并用药明细 | subject id, medication, dates | `subject_event_listing` | P1 |
| `lab_abnormal_listing` | 异常实验室明细 | subject id, lab test, result | `subject_visit_record_listing` | P1 |
| `protocol_deviation_listing` | 方案偏离明细 | subject id, deviation | `subject_event_listing` | P1 |
| `disposition_listing` | 受试者流转明细 | subject id, status, dates | `subject_record_listing` | P1 |

## 7. Projection Pattern 字段定义

Projection pattern 应作为内部 registry 管理，但可以通过 `layout` 语句选择。

推荐字段：

```rust
ProjectionPatternSpec {
    key,
    label,
    family,
    description,
    supported_grammar_kinds,
    row_axis_template,
    column_axis_template,
    page_axis_template,
    metric_bundle_template,
    section_policy,
    total_policy,
    reference_policy,
    cell_slot_policy,
    compatible_semantic_patterns,
    override_points,
    export_constraints,
    maturity,
}
```

字段说明：

- `family`
  `row_layout / column_layout / matrix / listing / composite`
- `row_axis_template`
  行轴模板，不是最终 axis graph
- `column_axis_template`
  列轴模板
- `page_axis_template`
  分页或分面模板
- `metric_bundle_template`
  指标束展开规则
- `section_policy`
  section header、缩进、重复标签处理
- `total_policy`
  total 列或 total 行位置
- `reference_policy`
  reference / comparator 显示方式
- `cell_slot_policy`
  cell 与 result atom 的绑定槽位规则
- `override_points`
  允许 DSL 或 UI 覆盖的安全点
- `export_constraints`
  RTF / DOCX / XLSX 的限制

## 8. 第一批 Projection Pattern 清单

## 8.1 Summary Projection Patterns

| key | 适用 | 行轴 | 列轴 | 用途 |
| --- | --- | --- | --- | --- |
| `baseline_standard_layout` | baseline summary | section -> variable -> category/stat | treatment -> total? | 基线特征表 |
| `group_plus_total_columns` | population / count summary | category/stat | treatment -> total | 人数汇总 |
| `sectioned_category_rows` | disposition / PD | section -> category | treatment -> total? | 分类原因汇总 |
| `nested_category_rows` | AE / conmed | high-level term -> low-level term | treatment -> total? | SOC/PT 或分层分类 |
| `visit_rows_group_columns` | visitwise efficacy | variable -> visit -> stat | treatment -> metric | 访视纵向展开，治疗组横向比较 |
| `visit_nested_rows` | lab / vitals | visit -> variable/stat | treatment | 访视纵向展开 |
| `shift_matrix_layout` | lab shift | baseline grade | postbaseline grade -> treatment | shift table |
| `safety_overview_layout` | AE overview | derived safety overview item | treatment -> total? | 安全性总览 |

`safety_overview_layout` 不要求源数据存在 `AEOVIEW` 这类合成列。正式写法保持为 `summary USUBJID by TRT01A`，但必须显式声明每个总览行的变量谓词：

```tdsl
summary USUBJID by TRT01A
  pattern adverse_event_overview
  use ADAE
  population SAFFL
  overview teae TRTEMFL = "Y"
  overview serious AESER = "Y"
  overview severe AESEV = "SEVERE"
  overview related RELGR1 = "Y"
  layout safety_overview_layout
end
```

layout 在 projection 中派生固定行项目：任意 TEAE、任意 SAE、任意 severe AE、任意 related AE；执行层只读取 `overview` 规则里声明的变量。`serious`、`severe`、`related` 默认叠加 `teae` 规则作为基础口径。同一个 item 可以写多行，执行时按 OR 处理，例如 severe 可按 `AESEV = "SEVERE"` 或多个 `AETOXGR = "3"/"4"/"5"` 映射。缺少 `overview teae/serious/severe/related` 会产生编译错误，避免把变量假设藏在执行端。这样 AE overview 的行定义归 pattern 管，源变量映射归 DSL 管；SOC/PT 明细仍由 `ae_soc_pt_summary` + `where TRTEMFL = "Y"` 管。

## 8.2 Contrast Projection Patterns

| key | 适用 | 行轴 | 列轴 | 用途 |
| --- | --- | --- | --- | --- |
| `contrast_default_layout` | simple contrast | endpoint/stat | group + inference metrics | 简单比较 |
| `descriptive_plus_inference_columns` | change contrast | endpoint/stat | descriptives + estimate/CI/p | 描述和推断并列 |
| `contrast_bundle_columns` | all-vs-control / pairwise | comparison unit | estimate/CI/p/decision | 多比较并列 |
| `visit_specific_contrast_layout` | visit contrast | visit -> endpoint | estimate/CI/p | 每访视比较 |
| `binary_effect_layout` | responder | response level/stat | count/pct/effect/CI/p | 二分类效应 |
| `survival_effect_layout` | TTE | endpoint/stat | median/event/HR/CI/p | 生存分析 |
| `paired_contrast_layout` | paired | paired level/comparison | estimate/CI/p | 组内配对 |
| `subgroup_forest_table_layout` | subgroup effect | subgroup -> level | n/effect/CI/p | forest table 数据表 |
| `decision_contrast_layout` | NI/EQ/superiority | comparison | estimate/CI/margin/conclusion | 决策表 |

## 8.3 Model Projection Patterns

| key | 适用 | 行轴 | 列轴 | 用途 |
| --- | --- | --- | --- | --- |
| `model_effect_layout` | ANCOVA / GLM | effect/comparison | estimate/SE/CI/p | 调整后效应 |
| `visit_specific_model_effect` | MMRM | visit -> comparison | LS mean/diff/CI/p | 访视模型效应 |
| `odds_ratio_layout` | logistic | term/comparison | OR/CI/p | OR 表 |
| `hazard_ratio_layout` | Cox | term/comparison | HR/CI/p | HR 表 |
| `model_coefficient_layout` | generic model | term | estimate/SE/stat/p | 系数表 |
| `scenario_comparison_layout` | sensitivity | scenario -> effect | estimate/CI/p/conclusion | 敏感性对照 |

## 8.4 Listing Projection Patterns

| key | 适用 | 行轴 | 列轴 | 用途 |
| --- | --- | --- | --- | --- |
| `subject_record_listing` | subject-level listing | subject | selected columns | ADSL 类清单 |
| `subject_event_listing` | event listing | subject -> event order | selected columns | AE/CM/PD 明细 |
| `subject_visit_record_listing` | visit listing | subject -> visit -> record | selected columns | lab/vital 明细 |
| `grouped_listing` | grouped listing | group -> subject -> record | selected columns | 分组清单 |

## 9. Pattern 与 DSL 的互相影响

## 9.1 `pattern` 语句应进入正式 DSL

没有 `pattern`，系统只能从变量和语句推断表意图。

这会导致：

- AI 生成不稳定
- 模板定位不清楚
- workbench 不知道打开哪种编辑面板

所以建议 `pattern` 成为 v1 正式语句。

## 9.2 `layout` 应继续存在，但语义收窄

`layout` 只选择 projection pattern，不承担统计或领域意图。

例如：

```tdsl
pattern baseline_characteristics
layout baseline_standard
```

这两句含义不同：

- `pattern` 表示这张表是什么
- `layout` 表示这张表怎么摆

## 9.3 `visit` 需要双模式

原 v0.2 的 `visit AVISIT = "Baseline"` 是过滤语义。

v1 还需要支持结构维度语义：

```tdsl
visit AVISIT
```

含义：

- 将 `AVISIT` 作为 visit dimension
- 是否放行还是放列由 pattern / layout 决定

## 9.4 `population` 仍保持领域糖衣

推荐继续：

```tdsl
population SAFFL
```

默认归一为：

```text
SAFFL == preferred_positive_value
```

preferred value 来自 project metadata / profile。

## 9.5 `summary` 应删去过重算法语句

当前代码里 summary 已经存在 `method / adjust / report` 等历史扩张。

v1 建议：

- parser 可以短期兼容
- printer 不再输出
- workbench 不再作为 summary 主编辑项
- 新语义迁移到 contrast/model

## 10. 推荐实施顺序

## 10.1 先冻结 v1 文档合同

先不急着改 parser。

先冻结：

- 关键字集合
- semantic pattern 字典
- projection pattern 字典
- summary / contrast / model / listing 边界

## 10.2 再做 registry 数据结构

新增：

```text
crates/core/src/registry/
  semantic_pattern.rs
  projection_pattern.rs
  mod.rs
```

或：

```text
crates/core/src/grammar/pattern.rs
crates/core/src/grammar/projection.rs
```

推荐前者，因为这些对象会被模板、compiler、workbench 共同使用，不只是 grammar 模块私有。

## 10.3 再扩 DSL parser

新增：

- `pattern`
- `footnote`
- `listing`
- `model`

调整：

- `visit` 支持无值维度模式
- summary 的旧算法语句进入 deprecated path

## 10.4 最后接 workbench

workbench 应根据 `pattern` 打开对应编辑面板。

例如：

- baseline pattern 打开变量分组、stats、total、missing
- contrast pattern 打开 reference/comparator、effect、report
- listing pattern 打开 columns、sort、mask

## 11. 是否要推倒重做

建议不要做“空仓重写”，但要做“核心合同重定义后的分层替换”。

理由：

- 现有 parser、normalize、shell、render、fixture 已经沉淀了很多真实问题
- 现有 workbench 已经验证了 DSL-first 的交互方向
- 直接重写容易丢失这些反馈
- 但现有 DSL 和 compiler 合同确实需要 v1 收敛

推荐策略：

```text
保留仓库和可用链路
  -> 冻结 v1 DSL / pattern / IR 文档
  -> 新增 registry 与 canonical IR
  -> compiler 输出逐步切到新 IR
  -> printer 只输出 v1 canonical DSL
  -> 旧 summary 过重语句逐步删除
```

这本质上是“架构重启”，不是“项目重写”。

## 结论

当前阶段的最佳路线是：

1. `DSL v1` 以 `pattern` 和 `layout` 为核心增强点
2. `summary` 主动收口，复杂比较转入 `contrast / model`
3. `listing` 进入正式规划，先做清单类最小语法
4. `semantic pattern` 作为产品语义资产建设
5. `projection pattern` 作为 Canonical Projection IR 的入口建设
6. 系统不空仓重写，但要以 v1 合同为目标分层替换

## 12. 2026-04-29 listing 落地设计

本次实现把 listing 纳入 TableOut 主链路，而不是放进 FigureOut。原因是临床研究里的 listing 是行级记录清单，核心语义是 subject/event/visit record projection，不是图形 layer/stat。FigureOut 可继续消费 summary/contrast/model 结果做图，但 listing 的事实来源应是 `CanonicalTable.listing`。

新增 DSL 约定：

```tdsl
listing USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER
  pattern adverse_event_listing
  use ADAE
  population SAFFL
  where TRTEMFL == "Y"
  sort USUBJID+AESTDTC+AEDECOD
  group TRT01A
  mask SUBJINIT
  limit 200
  layout subject_event_listing
  title "Adverse Event Listing"
end
```

语义规则：

- `listing` 主语句的 target 是 columns 简写；`columns` 语句可显式覆盖 columns。
- `sort` 支持 `+`、逗号或空白分隔；字段名前加 `-` 表示降序。
- `group` 是展示分段维度，不承担统计分组。
- `mask` 是列级脱敏声明，当前 canonical 标注 `masked = true`，浏览器内置 executor 输出 `Masked`。
- `limit` 是正整数，用于预览或大清单保护；正式导出分页策略后应进入 renderer/export 层。

打通路径：

- parser 输出 `TableDslDocument.listing`。
- compiler 输出 `CanonicalTable.listing`，并为 listing 自动加入 `table.listing` builtin execution node。
- browser executor 从 dataset rows 生成 `listing_value` atoms。
- `bind_table` 对 listing canonical 走专用绑定，按 `listing_record_id / listing_order / listing_group:*` 维度生成 BoundTableV1。

已注册 P0/P1 listing semantic patterns：

- `subject_listing`
- `adverse_event_listing`
- `conmed_listing`
- `lab_abnormal_listing`
- `protocol_deviation_listing`
- `disposition_listing`

已注册 listing projection patterns：

- `subject_record_listing`
- `subject_event_listing`
- `subject_visit_record_listing`
- `grouped_listing`

## 12.1 listing 示例和回归覆盖

2026-04-29 后续补齐了 listing 示例层级：

- core fixture DSL：`crates/tableout-core/tests/fixtures/canonical_listing/*/dsl.tdsl`
- canonical 回归：`canonical_listing_fixture_suite` 覆盖 6 个 P0/P1 semantic pattern 的 pattern、projection、columns、sort 和 `table.listing` execution node。
- bound 回归：同一 suite 覆盖 `subject_record_listing` 和带 `group` 的 `subject_event_listing` 绑定输出。
- demo report：`apps/report-web/src/features/report-preview/sampleReport.ts` 增加 AE listing block，可走浏览器内置 `table.listing` executor。
- demo dataset：`ADAE` 增加 `AESTDTC / AEENDTC`，让 AE listing 能用临床常见日期列，而不是只用 study day。

## 12.2 listing 预览和执行语义

2026-04-29 继续补齐 listing 专用预览与执行语义：

- `BoundTableDisplayV1.table_kind = listing`，Clarion 可区分 summary table 与 listing table。
- `BoundTableCellV1.masked` 标记 masked cells；masked atom 通过 `components[{ key = "mask", value = true }]` 传递 provenance 信号。
- Clarion listing table 使用横向滚动、sticky header、sticky row/group header、单元格截断和 hover tooltip，适配 AE/CM/LB 等宽清单。
- `table.listing` executor 使用 stable sort：按 `sort` 字段比较，完全相等时保留原 dataset 行序。
- missing sort value 统一排在非 missing 之后。
- `limit` 明确作为 preview default；前端控件接管后不再产生 preview limit diagnostic。
- Clarion 自动检测 listing artifact，并提供 `25 / 50 / 100 / All` 预览行数控件；该控件覆盖 DSL `limit`，因此用户不需要修改 source 就能切换预览规模。
- `group` 只进入 `listing_group:*` 维度并驱动展示分段，不进入统计 execution contract。

## 12.3 demo listing 覆盖

2026-04-29 继续补齐前端默认报告的 listing demos，每个 P0/P1 listing pattern 都有可执行示例：

- `subject_listing`：使用 `ADSL`，展示 subject-level demographic/disposition-ready columns，按 treatment 分组。
- `adverse_event_listing`：使用 `ADAE`，展示 AE SOC/PT/date/severity/seriousness。
- `conmed_listing`：新增 `ADCM` demo dataset，展示 medication、indication、start/end date。
- `lab_abnormal_listing`：新增 `ADLB` demo dataset，使用 `where ANRIND != "NORMAL"` 只显示异常实验室记录，按 subject/visit/test 排序。
- `protocol_deviation_listing`：新增 `ADDV` demo dataset，展示 deviation category、term、date。
- `disposition_listing`：复用 `ADSL` disposition columns，展示 completion/discontinuation status、date、reason。

这轮补齐后，listing demo 的覆盖从“registry 示例 + AE 单例”扩展为“默认编辑器报告中 6 类 listing 全部可预览”。当前发现的功能强化点已经合入：

- listing 行数选择从 DSL 固定 `limit` 转为 Clarion 控件。
- preview limit diagnostic 移除，避免用户有控件后仍看到截断 warning。
- listing 表内控件放在表格标题区右上角。

## 12.4 listing authoring、空值和列标签

2026-04-29 继续补齐 listing 从作者输入到预览表头的细节：

- authoring 面板按 `grammar_kind=listing` 切换表单，不再把 listing 当 summary 编辑。listing block 暴露 `layout / columns / sort / group / mask`，隐藏 `method / report`。
- 插入 listing block 时按 semantic pattern 生成临床常用默认 columns 和 sort，例如 AE listing 默认 `USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER`，CM/LB/DV/DS 也有各自可运行骨架。
- 更新已有 block 时，若 pattern 切到 listing，会把首句改为 `listing <columns>`，写入 listing 专用配置句，并删除 summary 专用的 `method / report`，避免一个 block 里出现两套语义。
- 空值策略保持简单：dataset 原始值为 `null/undefined` 时，executor 产出 missing atom，绑定层显示为空白；只有 cell slot 完全没有绑定结果时才显示 `Not bound`。这样区分“数据本来为空”和“执行/绑定缺失”。
- column label 优先来自 dataset profile；demo profile 会给常用 ADaM/SDTM 风格变量补充临床可读 label。若 profile 没有 label，compiler 使用内置 common label fallback，最后才退回 `label_from_key`。
- listing mask 仍按列级策略处理，被 mask 的列显示 `Masked` 并带 `masked-cell` 样式；mask 不改变源 dataset，也不改变 sort/group/filter。
- authoring 的 `Sort` 输入框提示 `-FIELD` 降序语法，避免多字段排序能力只停留在 parser 支持层。
- Clarion listing 预览将 `group` 渲染为 section row，section header 横跨所有列；记录行左侧 group 占位列收窄，避免重复显示同一 group 值。
