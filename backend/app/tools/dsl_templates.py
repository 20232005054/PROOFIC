"""
DSL模板库 - 为每个Pattern提供DSL代码模板
"""

from typing import Dict

# Pattern DSL模板
DSL_TEMPLATES: Dict[str, str] = {
    "baseline_characteristics": """summary {variables} by {grouping}
  pattern baseline_characteristics
  use {dataset}
  population {population}
  title "{title}"
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
end""",
    
    "analysis_population_counts": """summary {variables} by {grouping}
  pattern analysis_population_counts
  use {dataset}
  title "{title}"
  layout group_plus_total_columns
end""",
    
    "visitwise_efficacy_summary": """summary {variables} by {grouping}
  pattern visitwise_efficacy_summary
  use {dataset}
  population {population}
  title "{title}"
  visit {visit}
  layout visit_rows_group_columns
  method summary.mean_ci
  report n, mean, sd
end""",
    
    "adverse_event_overview": """summary USUBJID by {grouping}
  pattern adverse_event_overview
  use {dataset}
  population {population}
  overview teae TRTEMFL = "Y"
  overview serious AESER = "Y"
  overview severe AESEV = "SEVERE"
  title "{title}"
  layout safety_overview_layout
end""",
    
    "ae_soc_pt_summary": """summary AESEQ by {grouping}, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use {dataset}
  population {population}
  where TRTEMFL = "Y"
  title "{title}"
end""",
    
    "all_vs_control_contrast": """contrast {variable} by {grouping}
  pattern all_vs_control_contrast
  use {dataset}
  population {population}
  title "{title}"
  compare all_vs_control reference "{reference}"
  method {method}
  report estimate, ci95, p_value
end""",
    
    "change_from_baseline_contrast": """contrast CHG by {grouping}
  pattern change_from_baseline_contrast
  use {dataset}
  population {population}
  title "{title}"
  compare all_vs_control reference "{reference}"
  method {method}
  report estimate, ci95, p_value
end""",
    
    "decision_contrast": """contrast {variable} by {grouping}
  pattern decision_contrast
  use {dataset}
  population {population}
  title "{title}"
  compare all_vs_control reference "{reference}"
  method {method}
  {decision_type} {direction} {margin}
  alpha {alpha}
  sidedness {sidedness}
end""",
    
    "ancova_effect_table": """model CHG ~ {grouping} + BASE
  pattern ancova_effect_table
  use {dataset}
  population {population}
  title "{title}"
  layout model_effect_layout
  report difference, ci95, p_value
end""",
    
    "model_lsmean_table": """model {variable} ~ {grouping} + BASE
  pattern model_lsmean_table
  use {dataset}
  population {population}
  title "{title}"
  layout model_lsmean_layout
  report lsmean, se, df, ci95, p_value
end""",
    
    "mixed_effect_visit_table": """model CHG ~ {grouping} + {visit} + {grouping}*{visit} + BASE
  pattern mixed_effect_visit_table
  use {dataset}
  population {population}
  subject USUBJID
  repeated {visit} within USUBJID covariance=ar1
  title "{title}"
  layout model_coefficient_layout
  report estimate, se, df, t_value, ci95, p_value
end""",
    
    "model_lsmean_contrast_table": """contrast CHG by {grouping}, {visit}
  pattern model_lsmean_contrast_table
  use {dataset}
  population {population}
  where {visit} = "{visit_value}"
  method mmrm.fit
  subject USUBJID
  repeated {visit} within USUBJID covariance=ar1
  adjust BASE
  response_visits exclude "Baseline"
  title "{title}"
  compare reference "{reference}" vs "{comparator}"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end""",
    
    "adverse_event_listing": """listing USUBJID+{grouping}+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER
  pattern adverse_event_listing
  use {dataset}
  population {population}
  where TRTEMFL = "Y"
  title "{title}"
  sort USUBJID+AESTDTC+AEDECOD
  group {grouping}
  layout subject_event_listing
end""",
    
    "subject_listing": """listing USUBJID+{grouping}+{variables}
  pattern subject_listing
  use {dataset}
  population {population}
  title "{title}"
  sort {grouping}+USUBJID
  group {grouping}
  layout grouped_listing
end""",
}


def get_template(pattern_key: str) -> str:
    """获取Pattern的DSL模板"""
    return DSL_TEMPLATES.get(pattern_key, "")


def fill_template(pattern_key: str, **kwargs) -> str:
    """
    填充模板
    
    Args:
        pattern_key: Pattern键
        **kwargs: 模板变量
        
    Returns:
        填充后的DSL代码
    """
    template = get_template(pattern_key)
    if not template:
        return ""
    
    try:
        return template.format(**kwargs)
    except KeyError as e:
        # 缺少必需的模板变量
        raise ValueError(f"Missing template variable: {e}")
