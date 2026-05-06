# Proofic DSL 真实示例库

本文档包含从Proofic项目中提取的真实DSL示例，用于DSL生成Agent的Few-shot学习。

## 1. 基线特征表 (Baseline Characteristics)

### Pattern: baseline_characteristics

```tdsl
summary AGE + SEX + REGION by TRT01A
  pattern baseline_characteristics
  use ADEFF
  population EFFFL
  title "Baseline Characteristics"
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
end
```

**关键要素：**
- 使用 `summary` 语法
- 变量用 `+` 连接
- `by TRT01A` 表示按治疗组分组
- 必须指定 `use` (数据集)
- 必须指定 `population` (人群)
- `stats` 定义统计量

---

## 2. 分析人群计数 (Analysis Population Counts)

### Pattern: analysis_population_counts

```tdsl
summary SAFFL+ITTFL+EFFFL by TRT01A
  pattern analysis_population_counts
  use ADSL
  title "Analysis Population Counts"
  layout group_plus_total_columns
end
```

**关键要素：**
- 人群标志变量（SAFFL, ITTFL, EFFFL）
- 数据集通常是 ADSL
- layout 指定投影模式

---

## 3. 访视疗效汇总 (Visitwise Efficacy Summary)

### Pattern: visitwise_efficacy_summary

```tdsl
summary AVAL + CHG by TRT01A
  pattern visitwise_efficacy_summary
  use ADEFF
  population EFFFL
  title "Observed Value and Change by Visit"
  visit AVISIT
  layout visit_rows_group_columns
  row_header inline
  method summary.mean_ci
  report n, mean
end
```

**关键要素：**
- `visit AVISIT` 指定访视维度
- `method` 指定统计方法
- `report` 指定输出项

---

## 4. 治疗组对比 (Treatment Contrast)

### Pattern: all_vs_control_contrast

```tdsl
contrast CHG by TRT01A
  pattern all_vs_control_contrast
  use ADEFF
  population EFFFL
  title "Change from Baseline at Week 12"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  report estimate, ci95, p_value
end
```

**关键要素：**
- 使用 `contrast` 语法（不是summary）
- `compare all_vs_control reference "Placebo"` 指定对照组
- `method` 指定统计检验方法
- `report` 包含 estimate, ci95, p_value

---

## 5. 优效性判定 (Superiority Decision)

### Pattern: decision_contrast

```tdsl
contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Week 12 Superiority Decision"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  superiority lower_better 0
  alpha 0.025
  sidedness one_sided
end
```

**关键要素：**
- `superiority lower_better 0` 定义优效性判定
- `alpha` 和 `sidedness` 定义显著性水平

---

## 6. ANCOVA治疗效应 (ANCOVA Treatment Effect)

### Pattern: ancova_effect_table

```tdsl
model CHG ~ TRT01A + BASE
  pattern ancova_effect_table
  use ADEFF
  population EFFFL
  title "ANCOVA Treatment Effect"
  layout model_effect_layout
  report difference, ci95, p_value
end
```

**关键要素：**
- 使用 `model` 语法（不是summary或contrast）
- 公式格式：`CHG ~ TRT01A + BASE`
- BASE 是协变量

---

## 7. MMRM固定效应 (MMRM Fixed Effects)

### Pattern: mixed_effect_visit_table

```tdsl
model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern mixed_effect_visit_table
  use ADEFF
  population EFFFL
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  title "MMRM Fixed Effects"
  layout model_coefficient_layout
  report estimate, se, df, t_value, ci95, p_value
end
```

**关键要素：**
- `subject USUBJID` 指定受试者ID
- `repeated AVISIT within USUBJID covariance=ar1` 定义重复测量结构
- 交互项用 `*` 表示

---

## 8. MMRM LSMean对比 (MMRM LSMean Contrast)

### Pattern: model_lsmean_contrast_table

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
  response_visits exclude "Baseline"
  title "MMRM Week 12 LSMean Difference: Non-inferiority"
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
```

**关键要素：**
- `where AVISIT = "Week 12"` 过滤特定访视
- `adjust BASE` 指定协变量
- `response_visits exclude "Baseline"` 排除基线

---

## 9. 不良事件概览 (Adverse Event Overview)

### Pattern: adverse_event_overview

```tdsl
summary USUBJID by TRT01A
  pattern adverse_event_overview
  use ADAE
  population SAFFL
  overview teae TRTEMFL = "Y"
  overview serious AESER = "Y"
  overview severe AESEV = "SEVERE"
  overview related RELGR1 = "Y"
  title "Adverse Event Overview"
  layout safety_overview_layout
end
```

**关键要素：**
- `overview` 定义不同类型的AE
- 数据集是 ADAE
- 人群通常是 SAFFL

---

## 10. AE按SOC/PT汇总 (AE by SOC/PT)

### Pattern: ae_soc_pt_summary

```tdsl
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  title "Adverse Events by SOC and Preferred Term"
end
```

**关键要素：**
- 多层分组：`by TRT01A, AEBODSYS, AEDECOD`
- `where` 过滤治疗期AE

---

## 11. 二分类应答率对比 (Binary Responder Contrast)

### Pattern: all_vs_control_contrast (binary)

```tdsl
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Risk Difference: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  effect risk_difference
  ci method newcombe
  test fisher
  group_ci method Wilson
  report estimate, ci95, p_value
end
```

**关键要素：**
- `success values "CR", "PR"` 定义应答标准
- `effect risk_difference` 指定效应量类型
- `ci method` 和 `test` 分别指定CI和检验方法

---

## 12. Listing (清单)

### Pattern: adverse_event_listing

```tdsl
listing USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER
  pattern adverse_event_listing
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  title "Adverse Event Listing"
  sort USUBJID+AESTDTC+AEDECOD
  group TRT01A
  layout subject_event_listing
end
```

**关键要素：**
- 使用 `listing` 语法
- 变量用 `+` 连接
- `sort` 指定排序
- `group` 指定分组

---

## 关键语法规则总结

### 1. 四种主要语法类型
- `summary` - 描述性统计
- `contrast` - 组间对比
- `model` - 模型分析
- `listing` - 数据清单

### 2. 必需元素
- `use` - 数据集名称（ADSL, ADEFF, ADAE等）
- `title` - 表格标题
- `pattern` - Pattern类型

### 3. 常用可选元素
- `population` - 分析人群
- `where` - 数据过滤
- `visit` - 访视维度
- `layout` - 投影模式
- `method` - 统计方法
- `report` - 输出项

### 4. 变量命名规则
- 使用CDISC标准变量名（大写）
- 治疗组：TRT01A, TRT01P, TRTPN
- 人群标志：SAFFL, ITTFL, EFFFL
- 访视：AVISIT, AVISITN
- 受试者：USUBJID

### 5. 数据集映射
- ADSL - 受试者级数据（人口统计、处置）
- ADEFF - 疗效数据
- ADAE - 不良事件
- ADLB - 实验室数据
- ADVS - 生命体征
- ADTTE - 生存数据
- ADTUMOR - 肿瘤评估

### 6. 语法特点
- 一行一语句
- 使用 `end` 结束block
- 字符串值用双引号
- 变量用 `+` 连接
- 公式用 `~` 和 `+` 表示
