export const sampleReportSource = `Fabric 负责编辑 source、编译、执行统计和生成 ReportRunArtifact；Clarion 只负责审阅 artifact、diagnostics 和 provenance。

# Subject Disposition and Analysis Sets

## Analysis Population Counts

\`\`\`{tableout #tbl-population-counts}
summary SAFFL+ITTFL+EFFFL by TRT01A
  pattern analysis_population_counts
  use ADSL
  title "Analysis Population Counts"
  layout group_plus_total_columns
end
\`\`\`

## Disposition Summary

\`\`\`{tableout #tbl-disposition-summary}
summary USUBJID by TRT01A, EOSSTT / DCSREAS
  pattern disposition_summary
  use ADSL
  population SAFFL
  title "Disposition Summary"
  layout sectioned_category_rows
end
\`\`\`

## Subject Listing

\`\`\`{tableout #lst-subject}
listing USUBJID+TRT01A+AGE+SEX+RACE+REGION+SITEID
  pattern subject_listing
  use ADSL
  population SAFFL
  title "Subject Listing"
  sort TRT01A+USUBJID
  group TRT01A
  layout grouped_listing
end
\`\`\`

## Disposition Listing

\`\`\`{tableout #lst-disp}
listing USUBJID+TRT01A+EOSSTT+EOSDTC+DCSREAS
  pattern disposition_listing
  use ADSL
  population SAFFL
  title "Disposition Listing"
  sort TRT01A+USUBJID
  group TRT01A
  layout grouped_listing
end
\`\`\`

# Baseline Characteristics

## Demographics and Baseline Disease Characteristics

\`\`\`{tableout #tbl-baseline}
summary AGE + SEX + REGION by TRT01A
  pattern baseline_characteristics
  use ADEFF
  population EFFFL
  title "Baseline Characteristics"
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
end
\`\`\`

# Efficacy Tables

## Visitwise Observed Value and Change

\`\`\`{tableout #tbl-visit-aval}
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
\`\`\`

## Primary Week 12 Treatment Difference

\`\`\`{tableout #tbl-week12}
contrast CHG by TRT01A
  pattern all_vs_control_contrast
  use ADEFF
  population EFFFL
  title "Change from Baseline at Week 12"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  report estimate, ci95, p_value
end
\`\`\`

## Primary Week 12 Superiority Decision

\`\`\`{tableout #tbl-week12-superiority}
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
\`\`\`

## Week 12 Non-inferiority Sensitivity

\`\`\`{tableout #tbl-week12-noninferiority}
contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Week 12 Non-inferiority Sensitivity"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
\`\`\`

## Week 12 Equivalence Sensitivity

\`\`\`{tableout #tbl-week12-equivalence}
contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Week 12 Equivalence Sensitivity"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  equivalence 6
  alpha 0.05
  sidedness two_sided
end
\`\`\`

## ANCOVA Treatment Effect

\`\`\`{tableout #tbl-ancova-effect}
model CHG ~ TRT01A + BASE
  pattern ancova_effect_table
  use ADEFF
  population EFFFL
  title "ANCOVA Treatment Effect"
  layout model_effect_layout
  report difference, ci95, p_value
end
\`\`\`

## Linear Model Coefficients

\`\`\`{tableout #tbl-lm-base}
model CHG ~ BASE + TRT01A
  pattern model_coefficient_table
  use ADEFF
  population EFFFL
  title "Linear Model: Change from Baseline by Baseline and Treatment"
  layout model_coefficient_layout
  method lm.fit
  report estimate, se, ci95, t_value, p_value
end
\`\`\`

## MMRM Fixed Effects

MMRM demos explicitly use \`repeated AVISIT within USUBJID covariance=ar1\` to declare the repeated visit axis, subject id, and covariance structure.

\`\`\`{tableout #tbl-mmrm-fixed-effects}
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
\`\`\`

## ANCOVA LSMeans

\`\`\`{tableout #tbl-ancova-lsmeans}
model CHG ~ TRT01A + BASE
  pattern model_lsmean_table
  use ADEFF
  population EFFFL
  title "ANCOVA LSMeans"
  layout model_lsmean_layout
  report lsmean, se, df, ci95, p_value
end
\`\`\`

## ANCOVA Week 12 NI

\`\`\`{tableout #tbl-ancova-week12-ni}
contrast CHG by TRT01A
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method lm.fit
  adjust BASE
  title "ANCOVA Week 12 LSMean Difference: Non-inferiority"
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
\`\`\`

## MMRM LSMeans

\`\`\`{tableout #tbl-mmrm-lsmeans}
model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern model_lsmean_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  response_visits post_baseline
  title "MMRM LSMeans"
  layout model_lsmean_layout
  report lsmean, se, df, ci95, p_value
end
\`\`\`

## MMRM All Visits All-vs-control

\`\`\`{tableout #tbl-mmrm-all-visits-avc}
contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  adjust BASE
  response_visits post_baseline
  title "MMRM All Visits LSMean Difference: All-vs-control"
  compare all_vs_control reference "Placebo"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
\`\`\`

## MMRM Week 12 LSMean Contrast: Non-inferiority

\`\`\`{tableout #tbl-mmrm-week12-lsmean-ni}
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
\`\`\`

## MMRM Explicit Comparator

\`\`\`{tableout #tbl-mmrm-explicit-comparator}
contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=ar1
  adjust BASE
  response_visits post_baseline
  title "MMRM LSMean Difference: Drug A vs Placebo"
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
\`\`\`

## Logistic Model Coefficients

\`\`\`{tableout #tbl-logistic-response}
model RESP ~ BASE + TRT01A
  pattern model_coefficient_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Logistic Model: Week 12 Response by Baseline and Treatment"
  layout model_coefficient_layout
  method logistic.fit
  report beta, se, z_value, odds_ratio, odds_ratio_ci95, p_value
end
\`\`\`

# 配对比较的

## Week 12 Paired Descriptive Summary

\`\`\`{tableout #tbl-paired-week12-summary}
summary AVAL by TRT01A
  pattern paired_within_summary_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  title "Week 12 Paired Descriptive Summary"
  method summary.mean
  report n, mean_sd, median_q1q3, min_max
end
\`\`\`

## Week 12 Paired Descriptive + Inference

\`\`\`{tableout #tbl-paired-week12-desc-inf}
contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  title "Week 12 Paired Descriptive + Inference"
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
\`\`\`

## Multi-Timepoint Paired Descriptive + Inference

\`\`\`{tableout #tbl-paired-multi-timepoint}
contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs post_baseline
  response_visits post_baseline
  title "Multi-Timepoint Paired Change from Baseline"
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
\`\`\`

## Week 12 Baseline vs Post-baseline Paired Comparison

\`\`\`{tableout #tbl-paired-week12-wide}
contrast AVAL by TRT01A
  pattern paired_within_wide_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  subject USUBJID
  pair BASE vs AVAL
  title "Week 12 Paired Change from Baseline"
  method ttest.paired
  report estimate, ci90, p_value
end
\`\`\`

## Week 12 Baseline vs Post-baseline Long-format Paired Comparison

\`\`\`{tableout #tbl-paired-week12-long}
contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  title "Week 12 Paired Change from Baseline: Long Format"
  method ttest.paired
  report estimate, ci95, p_value
end
\`\`\`

## Week 12 Baseline vs Post-baseline Wilcoxon Signed-Rank

\`\`\`{tableout #tbl-paired-week12-wilcoxon}
contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  population EFFFL
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  title "Week 12 Wilcoxon Signed-Rank Change from Baseline"
  method wilcoxon.signed_rank
  report estimate, statistic, p_value
end
\`\`\`

# Binary Responder Contrast

## ORR Risk Difference: All-vs-Control

\`\`\`{tableout #tbl-binary-orr-rd-avc}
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
\`\`\`

## DCR Risk Difference: All-vs-Control

\`\`\`{tableout #tbl-binary-dcr-rd-avc}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "DCR Risk Difference: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR", "SD"
  effect risk_difference
  ci method wald
  test chi_square
  group_ci method Clopper-Pearson
  report estimate, ci95, p_value
end
\`\`\`

## ORR Risk Difference: Pairwise

\`\`\`{tableout #tbl-binary-orr-rd-pairwise}
contrast BOR by TRT01A
  pattern pairwise_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Pairwise Risk Difference: Best Overall Response"
  compare pairwise
  success values "CR", "PR"
  effect risk_difference
  ci method Miettinen-Nurminen
  test fisher
  report estimate, ci95, p_value
end
\`\`\`

## ORR Risk Ratio: All-vs-Control

\`\`\`{tableout #tbl-binary-orr-rr-avc}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Risk Ratio: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  effect risk_ratio
  ci method log-Wald
  test fisher
  report estimate, ci95, p_value
end
\`\`\`

## ORR Odds Ratio: Unadjusted 2x2

\`\`\`{tableout #tbl-binary-orr-or-avc}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Odds Ratio: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  effect odds_ratio
  ci method log-Wald
  test fisher
  report estimate, ci95, p_value
end
\`\`\`

## ORR Fisher Exact Test

\`\`\`{tableout #tbl-binary-orr-fisher-avc}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Fisher Exact Test: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  test fisher
  report p_value
end
\`\`\`

## ORR Pearson Chi-Square Test

\`\`\`{tableout #tbl-binary-orr-chisq-avc}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Pearson Chi-Square Test: Best Overall Response"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  test chi_square
  report statistic, p_value
end
\`\`\`

# Stratified Binary Contrast

## ORR Mantel-Haenszel Odds Ratio by Region and Baseline Severity

\`\`\`{tableout #tbl-binary-orr-mh-or-stratified}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "Stratified ORR Mantel-Haenszel Odds Ratio"
  compare all_vs_control reference "Drug B"
  strata REGION, BSEV
  success values "CR", "PR"
  effect odds_ratio
  ci method Mantel-Haenszel
  test CMH
  group_ci method Wilson
  report estimate, ci95, statistic, p_value
end
\`\`\`

## DCR Stratified Risk Difference by Region

\`\`\`{tableout #tbl-binary-dcr-mn-rd-stratified}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "Stratified DCR Risk Difference"
  compare all_vs_control reference "Drug B"
  strata REGION
  success values "CR", "PR", "SD"
  effect risk_difference
  ci method Miettinen-Nurminen
  test CMH
  group_ci method Clopper-Pearson
  report estimate, ci95, statistic, p_value
end
\`\`\`

## ORR Odds Ratio: Adjusted Logistic Contrast

\`\`\`{tableout #tbl-binary-orr-logistic-or}
contrast ORR by TRT01A
  pattern all_vs_control_contrast
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "ORR Adjusted Logistic Odds Ratio at Week 12"
  compare all_vs_control reference "Placebo"
  method logistic.fit
  adjust BASE
  report beta, se, z_value, odds_ratio, odds_ratio_ci95, p_value
end
\`\`\`

## ORR Adjusted Risk Difference: Marginal Standardization

\`\`\`{tableout #tbl-binary-orr-logistic-rd-marginal}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Adjusted Risk Difference via Marginal Standardization"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_difference
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_difference, adjusted_risk_difference_ci95, p_value
end
\`\`\`

## ORR Adjusted Risk Ratio: Marginal Standardization

\`\`\`{tableout #tbl-binary-orr-logistic-rr-marginal}
contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  title "ORR Adjusted Risk Ratio via Marginal Standardization"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_ratio
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_ratio, adjusted_risk_ratio_ci95, p_value
end
\`\`\`

# Time-to-Event Efficacy

## Time-to-Event Summary

\`\`\`{tableout #tbl-tte-summary}
summary AVAL by TRT01A
  pattern time_to_event_summary
  use ADTTE
  population SAFFL
  title "Time-to-Event Summary"
  event CNSR
  layout time_to_event_summary_layout
  method survival.km
  report n, event_n, followup_total, followup_mean, followup_median, median_survival, median_survival_ci95
end
\`\`\`

## Time-to-Event Log-rank Contrast

\`\`\`{tableout #tbl-tte-logrank}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "Time-to-Event Log-rank Contrast"
  event CNSR
  compare overall
  layout time_to_event_contrast_layout
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
\`\`\`

## Time-to-Event Control Comparisons

\`\`\`{tableout #tbl-tte-control-logrank}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "Time-to-Event Log-rank vs Placebo"
  event CNSR
  compare all_vs_control reference "Placebo"
  layout time_to_event_contrast_layout
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
\`\`\`

## Time-to-Event Pairwise Comparisons

\`\`\`{tableout #tbl-tte-pairwise-logrank}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "Time-to-Event Pairwise Log-rank"
  event CNSR
  compare pairwise
  layout time_to_event_contrast_layout
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
\`\`\`

## Cox PH Model Coefficients

\`\`\`{tableout #tbl-cox-ph}
model AVAL ~ TRT01A
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Model: Time-to-Event by Treatment"
  event CNSR
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

# Survival Analysis: Cox, RMST, and Weighted Log-rank

## Cox PH Model with PH Check

\`\`\`{tableout #tbl-surv-cox-ph}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Model with Proportional Hazards Check"
  event CNSR
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

## Cox PH Diagnostics

\`\`\`{tableout #tbl-surv-cox-ph-diagnostics}
model AVAL ~ TRT01A + AGE
  pattern cox_ph_diagnostics
  use ADTTE
  population SAFFL
  title "Cox PH Diagnostics"
  event CNSR
  layout model_diagnostics_layout
  method cox_ph.fit
  report ph_status, ph_p_value, ph_global_p_value
end
\`\`\`

# Cox 模型能力增强案例

## Ties Method: Efron / Breslow

\`\`\`{tableout #tbl-cox-ties-efron}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Model with Efron Ties"
  event CNSR
  ties efron
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

\`\`\`{tableout #tbl-cox-ties-breslow}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Model with Breslow Ties"
  event CNSR
  ties breslow
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

# Stratified Cox 分层案例

\`\`\`{tableout #tbl-cox-strata-site}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Stratified Cox PH Model by Site"
  event CNSR
  strata SITEID
  ties efron
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

# RMST tau 选择与报告备注案例

## Explicit Clinical Tau

\`\`\`{tableout #tbl-rmst-explicit-tau}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "RMST at Month 12"
  event CNSR
  tau 12
  compare all_vs_control reference "Placebo"
  layout time_to_event_contrast_layout
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
\`\`\`

## Default Tau from Follow-up

\`\`\`{tableout #tbl-rmst-default-tau}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "RMST with Default Tau"
  event CNSR
  compare all_vs_control reference "Placebo"
  layout time_to_event_contrast_layout
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
\`\`\`

## Tau Range Warning

\`\`\`{tableout #tbl-rmst-tau-warning}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "RMST Tau Range Warning Example"
  event CNSR
  tau 24
  compare all_vs_control reference "Placebo"
  layout time_to_event_contrast_layout
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
\`\`\`

## Robust Sandwich SE / Cluster

\`\`\`{tableout #tbl-cox-cluster-site}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Model with Site Cluster Robust SE"
  event CNSR
  cluster SITEID
  ties efron
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
\`\`\`

## Interaction Term for Subgroup Forest

\`\`\`{tableout #tbl-cox-interaction}
model AVAL ~ TRT01A * REGION + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "Cox PH Treatment by Region Interaction"
  event CNSR
  ties efron
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value, p_interaction
end
\`\`\`

## RMST Regression Model

\`\`\`{tableout #tbl-surv-rmst-regression}
model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  population SAFFL
  title "RMST Regression at Month 12"
  event CNSR
  tau 12
  layout model_coefficient_layout
  method rmst.regression.fit
  report estimate, se, ci95, z_value, p_value
end
\`\`\`

# Log-rank 细化案例

- \`weight fleming_harrington rho=0 gamma=1\` 输出方法名 \`FH(0,1)\`，并在表备注中标注 late emphasis。
- \`rho=1 gamma=0\` 表示 early emphasis；\`rho>0 gamma>0\` 表示 middle follow-up emphasis。
- \`strata SITEID\` 会在表备注中显示 strata 总数、有效 strata 数和 skipped strata 数；少于两个比较组的 strata 会被标记为无有效组内对比。

## Overall Log-rank

\`\`\`{tableout #tbl-surv-logrank-overall}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "Overall Log-rank Test"
  event CNSR
  compare overall
  layout time_to_event_contrast_layout
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, df, p_value
end
\`\`\`

## Stratified Weighted Log-rank

\`\`\`{tableout #tbl-surv-logrank-stratified-weighted}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "Stratified Late-weighted Log-rank Test"
  event CNSR
  strata SITEID
  weight fleming_harrington rho=0 gamma=1
  compare overall
  layout time_to_event_contrast_layout
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, df, p_value
end
\`\`\`

## RMST All-vs-Control Contrast

\`\`\`{tableout #tbl-surv-rmst-contrast}
contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  title "RMST Difference vs Placebo at Month 12"
  event CNSR
  tau 12
  compare all_vs_control reference "Placebo"
  layout time_to_event_contrast_layout
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
\`\`\`

# Safety Tables

## Adverse Event Overview

\`\`\`{tableout #tbl-ae-overview}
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
\`\`\`

## Treatment-Emergent Adverse Events by SOC/PT

\`\`\`{tableout #tbl-ae-soc-pt}
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  title "Adverse Events by SOC and Preferred Term"
end
\`\`\`

## Serious Adverse Events by SOC/PT

\`\`\`{tableout #tbl-sae-soc-pt}
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  where AESER = "Y"
  title "Serious Adverse Events by SOC and Preferred Term"
end
\`\`\`

# Listings

## Adverse Event Listing

\`\`\`{tableout #lst-ae}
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
\`\`\`

## Concomitant Medication Listing

\`\`\`{tableout #lst-cm}
listing USUBJID+TRT01A+CMDECOD+CMINDC+CMSTDTC+CMENDTC
  pattern conmed_listing
  use ADCM
  population SAFFL
  title "Concomitant Medication Listing"
  sort USUBJID+CMSTDTC+CMDECOD
  group TRT01A
  layout subject_event_listing
end
\`\`\`

## Laboratory Abnormality Listing

\`\`\`{tableout #lst-lb-abn}
listing USUBJID+TRT01A+AVISIT+PARAM+AVAL+AVALU+ANRIND
  pattern lab_abnormal_listing
  use ADLB
  population SAFFL
  where ANRIND != "NORMAL"
  title "Laboratory Abnormality Listing"
  sort USUBJID+AVISITN+PARAM
  group TRT01A
  layout subject_visit_record_listing
end
\`\`\`

## Protocol Deviation Listing

\`\`\`{tableout #lst-dv}
listing USUBJID+TRT01A+DVDECOD+DVTERM+DVSTDTC
  pattern protocol_deviation_listing
  use ADDV
  population SAFFL
  title "Protocol Deviation Listing"
  sort USUBJID+DVSTDTC+DVTERM
  group TRT01A
  layout subject_event_listing
end
\`\`\`

# Efficacy Figures

## Longitudinal Mean Profiles

\`\`\`{figureout #fig-profile-aval}
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  title "Mean Value Over Time"
  series TRT01A
  color TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
end
\`\`\`

\`\`\`{figureout #fig-profile-chg}
figure CHG by AVISIT
  pattern change_from_baseline_profile
  use ADEFF
  population EFFFL
  title "Mean Change Over Time"
  series TRT01A
  color TRT01A
  stat mean_ci
  layer ribbon ci95
  layer line
  layer point
  layer hline
end
\`\`\`

## Spaghetti Mean Profile

\`\`\`{figureout #fig-profile-chg-spaghetti-mean}
figure CHG by AVISIT
  pattern spaghetti_mean_profile
  use ADEFF
  population EFFFL
  title "Change from Baseline with Individual Profiles"
  series TRT01A
  color TRT01A
  layer ribbon ci95
  layer line
  layer point
  layer hline
end
\`\`\`

## Simple Scatter

\`\`\`{figureout #fig-scatter-simple}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline"
  stat identity
  layer point
end
\`\`\`

## Scatter Colored by Group

\`\`\`{figureout #fig-scatter-color}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline by Treatment"
  color TRT01A
  stat identity
  layer point
end
\`\`\`

## Scatter Shaped by Group

\`\`\`{figureout #fig-scatter-shape}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline by Sex"
  series SEX
  shape SEX
  stat identity
  layer point
end
\`\`\`

## Scatter Sized by Value

\`\`\`{figureout #fig-scatter-size}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Baseline-Sized Points"
  size BASE
  stat identity
  layer point
end
\`\`\`

## Scatter with Transparency

\`\`\`{figureout #fig-scatter-alpha}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Value-Mapped Transparency"
  color TRT01A
  alpha AVAL
  stat identity
  layer point
end
\`\`\`

## Scatter with Jitter

\`\`\`{figureout #fig-scatter-jitter}
figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Light Jitter"
  color TRT01A
  jitter 0.35
  stat identity
  layer point
end
\`\`\`

## Bland-Altman Method Agreement

\`\`\`{figureout #fig-method-bland-altman}
figure DIFF by MEAN
  pattern bland_altman_plot
  use ADMETHOD
  population EFFFL
  title "Method Agreement: Central Lab vs Point-of-Care"
  reference METHOD_A
  comparator METHOD_B
  method difference
  layer point
end
\`\`\`

## Linear Regression Fit

\`\`\`{figureout #fig-regression-linear-fit}
figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Linear Fit"
  method linear
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## LOESS Fit

\`\`\`{figureout #fig-regression-loess-fit}
figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with LOESS Fit"
  method loess
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## Continuous Endpoint Smooth Fit

\`\`\`{figureout #fig-spline-overall-smooth-fit}
figure CHG by BASE
  pattern smooth_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Overall Spline Smooth"
  method spline
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## Grouped Spline Smooth Fit

\`\`\`{figureout #fig-spline-smooth-fit}
figure CHG by BASE
  pattern smooth_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change by Baseline with Spline Smooth"
  method spline
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## Exposure Response Curve

\`\`\`{figureout #fig-exposure-response-curve}
figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  title "Exposure-Response Change with Spline Smooth"
  method spline
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## Grouped Exposure Response Curve

\`\`\`{figureout #fig-exposure-response-curve-grouped}
figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  title "Exposure-Response Change by Biomarker Group"
  method spline
  series BMRKGRP
  color BMRKGRP
  layer point
  layer ribbon ci95
  layer line
end
\`\`\`

## Distribution Check

\`\`\`{figureout #fig-box-jitter-chg}
figure CHG by TRT01A
  pattern box_jitter_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Change Distribution with Jittered Subjects"
  color TRT01A
  layer box
  layer point
end
\`\`\`

\`\`\`{figureout #fig-boxplot-chg}
figure CHG by TRT01A
  pattern boxplot_by_group
  use ADEFF
  population EFFFL
  title "Week 12 Change Distribution"
  stat box_summary
  layer box
  layer point
end
\`\`\`

## Mean CI Dot Plot

\`\`\`{figureout #fig-mean-ci-dot-chg}
figure CHG by TRT01A
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Week 12 Mean Change with 95% CI"
  color TRT01A
  stat mean_ci
  layer point
  layer errorbar ci95
end
\`\`\`

## Model Estimate CI Dot Plot

\`\`\`{figureout #fig-adjusted-mean-ci-dot}
figure estimate by TRT01A
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "ANCOVA Adjusted Mean Change with 95% CI"
  color TRT01A
  model CHG ~ BASE + TRT01A
  stat adjusted_mean_ci
  layer point
  layer errorbar ci95
end
\`\`\`

\`\`\`{figureout #fig-model-estimate-ci-dot}
figure estimate by model_term
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "ANCOVA Coefficient Estimates with 95% CI"
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
end
\`\`\`

## Laboratory Shift Plot

\`\`\`{figureout #fig-lab-alt-shift-plot}
figure BASEGR by WORSTGR
  pattern shift_plot
  use ADLB
  population SAFFL
  where PARAMCD = "ALT"
  title "ALT Toxicity Grade Shift from Baseline"
  response LBTOXGR
  facet TRT01A
  layer tile
  layer text
end
\`\`\`

## Oncology Response

\`\`\`{figureout #fig-oncology-waterfall}
figure PCHG by USUBJID
  pattern waterfall_plot
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  title "Best Percent Change Waterfall Plot"
  color BOR
  sort y ascending
  layer bar
  layer hline y=-30
  layer hline y=20
end
\`\`\`

\`\`\`{figureout #fig-oncology-spider}
figure PCHG by ADY
  pattern spider_plot
  use ADTUMOR
  population EFFFL
  where PARAMCD = "TLPCHG"
  title "Tumor Response Spider Plot"
  series USUBJID
  color BOR
  layer line
  layer point
  layer hline y=-30
  layer hline y=20
end
\`\`\`

\`\`\`{figureout #fig-oncology-responder-bar}
figure USUBJID by TRT01A
  pattern responder_bar
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  title "Responder Rate by Treatment"
  response BOR
  series ENDPOINT
  layer grouped_bar
end
\`\`\`

\`\`\`{figureout #fig-oncology-stacked-response}
figure USUBJID by TRT01A
  pattern stacked_response_bar
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  title "Best Overall Response Distribution"
  response BOR
  color BOR
  layer stacked_bar
end
\`\`\`

\`\`\`{figureout #fig-oncology-response-over-time}
figure USUBJID by AVISIT
  pattern categorical_response_over_time
  use ADTUMOR
  population EFFFL
  where PARAMCD = "TLPCHG"
  title "Tumor Response Category Over Time"
  response RESPCAT
  color RESPCAT
  facet TRT01A
  layer stacked_bar
end
\`\`\`

\`\`\`{figureout #fig-oncology-swimmer}
figure AENDY by USUBJID
  pattern swimmer_plot_time_ready
  use ADSWIM
  population EFFFL
  title "Subject Treatment and Response Timeline"
  start ASTDY
  event EVENT
  response BOR
  color BOR
  layer segment
  layer point
end
\`\`\`

## Inference Forest Plots

\`\`\`{figureout #fig-forest-week12}
figure estimate by comparison_id
  pattern forest_plot_from_table
  use ADINFER
  title "Treatment Effect Forest Plot"
  stat inference_ci
  layer point
  layer errorbar ci95
end
\`\`\`

\`\`\`{figureout #fig-forest-adinfer-data}
figure estimate by comparison_id
  pattern forest_plot_from_table
  use ADINFER
  title "Subgroup Effect Forest Plot from ADINFER"
  stat inference_ci
  layer point
  layer errorbar ci95
  layer vline x=0
end
\`\`\`

\`\`\`{figureout #fig-subgroup-or-forest}
figure odds_ratio by comparison_id
  pattern forest_plot_from_table
  use ADINFEROR
  title "Subgroup Response Odds Ratio Forest Plot"
  stat inference_ci
  overall exclude
  layer point
  layer errorbar odds_ratio_ci95
  layer vline x=1
end
\`\`\`

## Forest Plots from Existing Models

\`\`\`{figureout #fig-lm-coef-forest}
figure estimate by model_term
  pattern forest_plot_from_model
  from #tbl-lm-base
  title "Linear Model Coefficient Forest Plot"
  stat model_ci
  layer point
  layer errorbar ci95
  layer vline x=0
end
\`\`\`

\`\`\`{figureout #fig-logistic-or-forest}
figure odds_ratio by model_term
  pattern forest_plot_from_model
  from #tbl-logistic-response
  title "Logistic Model Odds Ratio Forest Plot"
  stat model_ci
  layer point
  layer errorbar odds_ratio_ci95
  layer vline x=1
end
\`\`\`

## Forest Plots with Model Execution

\`\`\`{figureout #fig-lm-direct-forest}
figure estimate by model_term
  pattern forest_plot_with_lm
  use ADEFF
  population EFFFL
  title "Linear Model Forest Plot from Raw Data"
  model CHG ~ BASE + TRT01A * SEX
  stat model_ci
  layer point
  layer errorbar ci95
  layer vline x=0
end
\`\`\`

\`\`\`{figureout #fig-logistic-direct-forest}
figure odds_ratio by model_term
  pattern forest_plot_with_logistic
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  title "Logistic OR Forest Plot from Raw Data"
  model RESP ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar odds_ratio_ci95
  layer vline x=1
end
\`\`\`

# Time-to-Event Figures

## Kaplan-Meier Curve

\`\`\`{figureout #fig-km-pfs}
figure survival by AVAL
  pattern km_curve
  use ADTTE
  population SAFFL
  title "Kaplan-Meier Curve"
  event CNSR
  series TRT01A
  color TRT01A
  stat km_survival
  layer ribbon ci95
  layer step
  layer censor
  panel risk_table times=0,5,10,15,20
end
\`\`\`

## Cox PH Forest Plot

\`\`\`{figureout #fig-cox-hr-forest}
figure hazard_ratio by model_term
  pattern forest_plot_with_cox
  use ADTTE
  population SAFFL
  title "Cox PH Hazard Ratio Forest Plot"
  event CNSR
  model AVAL ~ TRT01A
  stat model_ci
  layer point
  layer errorbar hazard_ratio_ci95
  layer vline x=1
end
\`\`\`

## Cox PH Schoenfeld Residual Diagnostic

\`\`\`{figureout #fig-cox-ph-schoenfeld}
figure schoenfeld_residual by log_time
  pattern cox_ph_diagnostic_plot
  from #tbl-surv-cox-ph
  title "Cox PH Schoenfeld Residual Diagnostic"
  term TRT01A
  layer point
  layer smooth
end
\`\`\`

# Pharmacokinetics Figures

## Subject Profiles

\`\`\`{figureout #fig-pk-conc-time}
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  title "Subject Concentration-Time Profiles"
  color TRT01A
  layer line
  layer point
end
\`\`\`

## Mean Profile

\`\`\`{figureout #fig-pk-mean-conc-time}
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  title "Mean Concentration-Time Profile"
  series TRT01A
  layer line
  layer point
end
\`\`\`

## Subject Profiles with Mean Overlay

\`\`\`{figureout #fig-pk-spaghetti-mean-conc-time}
figure AVAL by TIME
  pattern spaghetti_mean_profile
  use ADPK
  population PKFL
  title "Concentration-Time Profiles with Mean Overlay"
  series TRT01A
  color TRT01A
  layer ribbon ci95
  layer line
  layer point
end
\`\`\`

## BE Subject-Period Profiles

\`\`\`{figureout #fig-pkbe-subject-period}
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPKBE
  population PKFL
  title "BE Subject-Period Concentration-Time Profiles"
  series PERIOD
  color FORMULATION
  facet USUBJID
  layer line
  layer point
end
\`\`\`

## BE Formulation by Period Profiles

\`\`\`{figureout #fig-pkbe-formulation-period}
figure AVAL by TIME
  pattern concentration_time_profile
  use ADPKBE
  population PKFL
  title "BE Concentration-Time Profiles by Formulation and Period"
  series USUBJID
  color TRTSEQ
  facet FORMULATION by PERIOD
  layer line
  layer point
end
\`\`\`

# Pattern Projection Demos

## Summary Nested Category Rows

\`\`\`{tableout #demo-summary-nested-category}
summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  population SAFFL
  where TRTEMFL = "Y"
  title "Demo: AE SOC/PT Nested Category Rows"
  layout nested_category_rows
end
\`\`\`
`;
