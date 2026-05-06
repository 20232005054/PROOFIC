//! FigureOut pattern registry 资产。
//!
//! Figure pattern 是图形 authoring、compiler validation、默认 layer/stat 注入和前端面板的共享合同。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePatternSpec {
    pub key: String,
    pub label: String,
    pub clinical_domain: String,
    pub description: String,
    pub required_slots: Vec<String>,
    pub optional_slots: Vec<String>,
    pub dataset_expectations: Vec<String>,
    pub default_stat: Option<String>,
    pub default_layers: Vec<String>,
    pub allowed_layers: Vec<String>,
    pub default_layout: String,
    pub compatible_layouts: Vec<String>,
    pub validation_rules: FigurePatternValidationRules,
    pub dsl_examples: Vec<String>,
    pub template_affinity: String,
    pub maturity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePatternValidationRules {
    pub requires_series: bool,
}

pub fn figure_pattern_registry() -> Vec<FigurePatternSpec> {
    vec![
        FigurePatternSpec {
            key: "longitudinal_profile".to_string(),
            label: "Longitudinal Profile".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "纵向均值趋势图，当前作为 mean_profile_plot 的兼容产品别名。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["series", "population", "facet"]),
            dataset_expectations: strings(&["ADEFF"]),
            default_stat: Some("mean_ci".to_string()),
            default_layers: strings(&["ribbon", "line", "point"]),
            allowed_layers: strings(&["ribbon", "line", "point", "hline"]),
            default_layout: "line_with_ci_band".to_string(),
            compatible_layouts: strings(&["line_with_ci_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure CHG by AVISIT\n  pattern longitudinal_profile\n  use ADEFF\n  series TRT01A\n  stat mean_ci\n  layer line\n  layer point\n  layer ribbon ci95\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "spaghetti_mean_profile".to_string(),
            label: "Spaghetti + Mean Profile".to_string(),
            clinical_domain: "general".to_string(),
            description: "个体 spaghetti 轨迹叠加粗均值线和 CI；适用于连续 endpoint visit profile 与 PK concentration-time profile。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["series", "color", "population", "facet"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADPK"]),
            default_stat: Some("identity_mean_ci".to_string()),
            default_layers: strings(&["ribbon", "line", "point"]),
            allowed_layers: strings(&["ribbon", "line", "point", "errorbar", "hline"]),
            default_layout: "spaghetti_mean_profile".to_string(),
            compatible_layouts: strings(&["line_with_ci_band", "concentration_time_profile"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure CHG by AVISIT\n  pattern spaghetti_mean_profile\n  use ADEFF\n  population EFFFL\n  series TRT01A\n  color TRT01A\n  layer ribbon ci95\n  layer line\n  layer point\nend",
                "figure AVAL by TIME\n  pattern spaghetti_mean_profile\n  use ADPK\n  population PKFL\n  series TRT01A\n  color TRT01A\n  layer ribbon ci95\n  layer line\n  layer point\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "mean_profile_plot".to_string(),
            label: "Mean Profile Plot".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "均值随访视变化图。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["series", "population", "facet"]),
            dataset_expectations: strings(&["ADEFF", "ADLB"]),
            default_stat: Some("mean_ci".to_string()),
            default_layers: strings(&["ribbon", "line", "point"]),
            allowed_layers: strings(&["ribbon", "line", "point", "hline"]),
            default_layout: "line_with_ci_band".to_string(),
            compatible_layouts: strings(&["line_with_ci_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure AVAL by AVISIT\n  pattern mean_profile_plot\n  use ADEFF\n  series TRT01A\n  stat mean_ci\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "change_from_baseline_profile".to_string(),
            label: "Change from Baseline Profile".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "CHG 随访视变化图。".to_string(),
            required_slots: strings(&["change", "visit"]),
            optional_slots: strings(&["series", "population", "reference_line"]),
            dataset_expectations: strings(&["ADEFF"]),
            default_stat: Some("mean_ci".to_string()),
            default_layers: strings(&["ribbon", "line", "point", "hline"]),
            allowed_layers: strings(&["ribbon", "line", "point", "hline"]),
            default_layout: "line_with_ci_band".to_string(),
            compatible_layouts: strings(&["line_with_ci_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure CHG by AVISIT\n  pattern change_from_baseline_profile\n  use ADEFF\n  series TRT01A\n  stat mean_ci\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "km_curve".to_string(),
            label: "Kaplan-Meier Curve".to_string(),
            clinical_domain: "survival".to_string(),
            description: "Kaplan-Meier 生存曲线；支持 step curve、Greenwood CI、censor marks 和 risk table panel。".to_string(),
            required_slots: strings(&["time", "event"]),
            optional_slots: strings(&["series", "population", "risk_table"]),
            dataset_expectations: strings(&["ADTTE"]),
            default_stat: Some("km_survival".to_string()),
            default_layers: strings(&["step", "censor"]),
            allowed_layers: strings(&["step", "censor", "ribbon", "band", "risk_table"]),
            default_layout: "km_curve".to_string(),
            compatible_layouts: strings(&["km_curve", "km_with_risk_table"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure survival by AVAL\n  pattern km_curve\n  use ADTTE\n  event CNSR\n  series TRT01A\n  stat km_survival\n  layer ribbon ci95\n  layer step\n  layer censor\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "boxplot_by_group".to_string(),
            label: "Boxplot by Group".to_string(),
            clinical_domain: "safety".to_string(),
            description: "按组展示连续变量分布的箱线图。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["population", "facet", "jitter_points"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADVS"]),
            default_stat: Some("box_summary".to_string()),
            default_layers: strings(&["box"]),
            allowed_layers: strings(&["box", "point"]),
            default_layout: "boxplot".to_string(),
            compatible_layouts: strings(&["boxplot"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by TRT01A\n  pattern boxplot_by_group\n  use ADEFF\n  stat box_summary\n  layer box\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "box_jitter_plot".to_string(),
            label: "Box + Jitter Plot".to_string(),
            clinical_domain: "general".to_string(),
            description: "连续 endpoint 的分组箱线图叠加 subject-level jitter points，用于同时查看总体分布和个体值。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["population", "color", "facet", "jitter"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADVS"]),
            default_stat: Some("box_summary".to_string()),
            default_layers: strings(&["box", "point"]),
            allowed_layers: strings(&["box", "point"]),
            default_layout: "boxplot".to_string(),
            compatible_layouts: strings(&["boxplot"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by TRT01A\n  pattern box_jitter_plot\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  color TRT01A\n  layer box\n  layer point\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "estimate_ci_plot".to_string(),
            label: "Estimate with CI Dot Plot".to_string(),
            clinical_domain: "general".to_string(),
            description: "均值、比例或模型估计值的 point + confidence interval 图；v1 支持 summary.mean_ci、模型系数 CI 和校正后组均值 CI。".to_string(),
            required_slots: strings(&["y", "x"]),
            optional_slots: strings(&["population", "series", "color", "facet"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADVS", "ADPRO"]),
            default_stat: Some("mean_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "hline"]),
            default_layout: "dot_ci".to_string(),
            compatible_layouts: strings(&["dot_ci", "mean_profile"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by TRT01A\n  pattern estimate_ci_plot\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  stat mean_ci\n  layer point\n  layer errorbar ci95\nend",
                "figure estimate by model_term\n  pattern estimate_ci_plot\n  use ADEFF\n  population EFFFL\n  model CHG ~ BASE + TRT01A\n  stat model_ci\n  layer point\n  layer errorbar ci95\nend",
                "figure estimate by TRT01A\n  pattern estimate_ci_plot\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  model CHG ~ BASE + TRT01A\n  stat adjusted_mean_ci\n  layer point\n  layer errorbar ci95\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "forest_plot_from_table".to_string(),
            label: "Forest Plot from Table".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "从预计算效应数据集生成推断 atoms 后绘制估计值和区间图。".to_string(),
            required_slots: strings(&["estimate", "comparison"]),
            optional_slots: strings(&["population", "facet"]),
            dataset_expectations: strings(&["ADINFER"]),
            default_stat: Some("inference_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "vline"]),
            default_layout: "forest_with_ci".to_string(),
            compatible_layouts: strings(&["forest_with_ci"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure estimate by comparison_id\n  pattern forest_plot_from_table\n  use ADINFER\n  stat inference_ci\n  layer point\n  layer errorbar ci95\n  layer vline x=0\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "forest_plot_from_model".to_string(),
            label: "Forest Plot from Model".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "消费同一 report run 中 model block 的 ResultAtomBundle 绘制 forest plot。".to_string(),
            required_slots: strings(&["estimate", "row_dimension", "from"]),
            optional_slots: strings(&["facet"]),
            dataset_expectations: Vec::new(),
            default_stat: Some("model_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "vline"]),
            default_layout: "forest_with_ci".to_string(),
            compatible_layouts: strings(&["forest_with_ci"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure estimate by model_term\n  pattern forest_plot_from_model\n  from #tbl-lm-base\n  stat model_ci\n  layer point\n  layer errorbar ci95\n  layer vline x=0\nend",
                "figure odds_ratio by model_term\n  pattern forest_plot_from_model\n  from #tbl-logistic-response\n  stat model_ci\n  layer point\n  layer errorbar odds_ratio_ci95\n  layer vline x=1\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "forest_plot_with_lm".to_string(),
            label: "Forest Plot with Linear Model".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "从原始数据执行 lm.fit 并绘制模型项 estimate 和 95% CI。".to_string(),
            required_slots: strings(&["model", "estimate", "model_term"]),
            optional_slots: strings(&["population", "filter"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADSL"]),
            default_stat: Some("model_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "vline"]),
            default_layout: "forest_with_ci".to_string(),
            compatible_layouts: strings(&["forest_with_ci"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure estimate by model_term\n  pattern forest_plot_with_lm\n  use ADEFF\n  model CHG ~ BASE + TRT01A\n  stat model_ci\n  layer point\n  layer errorbar ci95\n  layer vline x=0\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "forest_plot_with_logistic".to_string(),
            label: "Forest Plot with Logistic Model".to_string(),
            clinical_domain: "efficacy".to_string(),
            description: "从原始数据执行 logistic.fit 并绘制模型项 OR 和 OR 95% CI。".to_string(),
            required_slots: strings(&["model", "odds_ratio", "model_term"]),
            optional_slots: strings(&["population", "filter"]),
            dataset_expectations: strings(&["ADEFF", "ADSL"]),
            default_stat: Some("model_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "vline"]),
            default_layout: "forest_with_ci".to_string(),
            compatible_layouts: strings(&["forest_with_ci"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure odds_ratio by model_term\n  pattern forest_plot_with_logistic\n  use ADEFF\n  where AVISIT = \"Week 12\"\n  model RESP ~ BASE + TRT01A\n  stat model_ci\n  layer point\n  layer errorbar odds_ratio_ci95\n  layer vline x=1\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "forest_plot_with_cox".to_string(),
            label: "Forest Plot with Cox PH Model".to_string(),
            clinical_domain: "survival".to_string(),
            description: "从原始 TTE 数据执行 Cox PH 并绘制模型项 HR 和 HR 95% CI。".to_string(),
            required_slots: strings(&["model", "hazard_ratio", "model_term", "event"]),
            optional_slots: strings(&["population", "filter"]),
            dataset_expectations: strings(&["ADTTE"]),
            default_stat: Some("model_ci".to_string()),
            default_layers: strings(&["point", "errorbar"]),
            allowed_layers: strings(&["point", "errorbar", "vline"]),
            default_layout: "forest_with_ci".to_string(),
            compatible_layouts: strings(&["forest_with_ci"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure hazard_ratio by model_term\n  pattern forest_plot_with_cox\n  use ADTTE\n  population SAFFL\n  event CNSR\n  model AVAL ~ TRT01A\n  stat model_ci\n  layer point\n  layer errorbar hazard_ratio_ci95\n  layer vline x=1\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "cox_ph_diagnostic_plot".to_string(),
            label: "Cox PH Diagnostic Plot".to_string(),
            clinical_domain: "survival".to_string(),
            description: "从 Cox PH 结果绘制 Schoenfeld residual 与 log(time) 的诊断散点/平滑图。".to_string(),
            required_slots: strings(&["schoenfeld_residual", "log_time", "term"]),
            optional_slots: strings(&["source_result", "population"]),
            dataset_expectations: strings(&["ADTTE"]),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["point", "smooth"]),
            allowed_layers: strings(&["point", "smooth"]),
            default_layout: "scatter_with_smooth".to_string(),
            compatible_layouts: strings(&["scatter_with_smooth"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure schoenfeld_residual by log_time\n  pattern cox_ph_diagnostic_plot\n  from #tbl-cox-ph\n  term TRT01A\n  layer point\n  layer smooth\nend",
            ]),
            template_affinity: "medium".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "concentration_time_profile".to_string(),
            label: "Concentration-Time Profile".to_string(),
            clinical_domain: "pharmacokinetics".to_string(),
            description: "PK 浓度-时间曲线；默认展示 subject-level raw profiles，显式 stat mean_ci 时展示均值和区间。".to_string(),
            required_slots: strings(&["concentration", "time"]),
            optional_slots: strings(&["series", "population", "facet"]),
            dataset_expectations: strings(&["ADPK", "ADPKBE"]),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["line", "point"]),
            allowed_layers: strings(&["line", "point", "errorbar", "ribbon"]),
            default_layout: "concentration_time_profile".to_string(),
            compatible_layouts: strings(&["concentration_time_profile"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure AVAL by TIME\n  pattern concentration_time_profile\n  use ADPK\n  population PKFL\n  color TRT01A\n  layer line\n  layer point\nend",
                "figure AVAL by TIME\n  pattern concentration_time_profile\n  use ADPKBE\n  population PKFL\n  series USUBJID+PERIOD\n  color TRT01A\n  layer line\n  layer point\nend",
                "figure AVAL by TIME\n  pattern concentration_time_profile\n  use ADPK\n  population PKFL\n  series TRT01A\n  stat mean_ci\n  layer line\n  layer point\n  layer errorbar ci95\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "waterfall_plot".to_string(),
            label: "Waterfall Plot".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "肿瘤研究常用的最佳百分比变化瀑布图；v1 使用 identity atoms、排序后的受试者横轴、bar 和响应阈值参考线。".to_string(),
            required_slots: strings(&["change", "subject"]),
            optional_slots: strings(&["population", "color", "reference_line"]),
            dataset_expectations: strings(&["ADTUMOR"]),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["bar"]),
            allowed_layers: strings(&["bar", "hline"]),
            default_layout: "waterfall_standard".to_string(),
            compatible_layouts: strings(&["waterfall_standard"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure PCHG by USUBJID\n  pattern waterfall_plot\n  use ADTUMOR\n  population EFFFL\n  color BOR\n  sort y ascending\n  layer bar\n  layer hline y=-30\n  layer hline y=20\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "spider_plot".to_string(),
            label: "Spider Plot".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "肿瘤研究常用的个体靶病灶百分比变化随时间曲线；v1 使用 identity atoms、按受试者成线，并支持 response/progression 阈值线。".to_string(),
            required_slots: strings(&["change", "time", "subject"]),
            optional_slots: strings(&["population", "color", "reference_line"]),
            dataset_expectations: strings(&["ADTUMOR", "ADRS"]),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["line", "point"]),
            allowed_layers: strings(&["line", "point", "hline"]),
            default_layout: "tumor_response_profile".to_string(),
            compatible_layouts: strings(&["tumor_response_profile", "spider_standard"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure PCHG by ADY\n  pattern spider_plot\n  use ADTUMOR\n  population EFFFL\n  where PARAMCD = \"TLPCHG\"\n  series USUBJID\n  color BOR\n  layer line\n  layer point\n  layer hline y=-30\n  layer hline y=20\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "responder_bar".to_string(),
            label: "Responder Bar".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "按治疗组展示 ORR/DCR 等响应率的 grouped bar 图；v1 默认以 subject 为分析单位从 BOR 聚合百分比。".to_string(),
            required_slots: strings(&["subject", "group"]),
            optional_slots: strings(&["population", "response", "color"]),
            dataset_expectations: strings(&["ADTUMOR", "ADRS"]),
            default_stat: Some("response_summary".to_string()),
            default_layers: strings(&["grouped_bar"]),
            allowed_layers: strings(&["bar", "grouped_bar", "hline"]),
            default_layout: "responder_bar".to_string(),
            compatible_layouts: strings(&["responder_bar"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: true,
            },
            dsl_examples: strings(&[
                "figure USUBJID by TRT01A\n  pattern responder_bar\n  use ADTUMOR\n  population EFFFL\n  where PARAMCD = \"BPC\"\n  response BOR\n  series ENDPOINT\n  layer grouped_bar\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "stacked_response_bar".to_string(),
            label: "Stacked Response Bar".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "按治疗组展示 BOR/response category 构成的 stacked bar 图；v1 默认以 subject 为分析单位从 BOR 聚合百分比。".to_string(),
            required_slots: strings(&["subject", "group"]),
            optional_slots: strings(&["population", "response", "color"]),
            dataset_expectations: strings(&["ADTUMOR", "ADRS"]),
            default_stat: Some("response_summary".to_string()),
            default_layers: strings(&["stacked_bar"]),
            allowed_layers: strings(&["stacked_bar", "bar", "hline"]),
            default_layout: "stacked_response_bar".to_string(),
            compatible_layouts: strings(&["stacked_response_bar"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure USUBJID by TRT01A\n  pattern stacked_response_bar\n  use ADTUMOR\n  population EFFFL\n  where PARAMCD = \"BPC\"\n  response BOR\n  color BOR\n  layer stacked_bar\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "categorical_response_over_time".to_string(),
            label: "Categorical Response Over Time".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "按 visit/time 和治疗组展示 ORR/BOR、等级改善、CTCAE grade shift 或 PRO responder category 的 stacked percent bar。".to_string(),
            required_slots: strings(&["subject", "time", "response"]),
            optional_slots: strings(&["population", "color", "facet"]),
            dataset_expectations: strings(&["ADTUMOR", "ADRS", "ADAE", "ADPRO"]),
            default_stat: Some("response_summary".to_string()),
            default_layers: strings(&["stacked_bar"]),
            allowed_layers: strings(&["stacked_bar", "bar", "hline"]),
            default_layout: "categorical_response_over_time".to_string(),
            compatible_layouts: strings(&["categorical_response_over_time", "stacked_response_bar"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure USUBJID by AVISIT\n  pattern categorical_response_over_time\n  use ADTUMOR\n  population EFFFL\n  where PARAMCD = \"TLPCHG\"\n  response RESPCAT\n  color RESPCAT\n  facet TRT01A\n  layer stacked_bar\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "shift_plot".to_string(),
            label: "Shift Plot".to_string(),
            clinical_domain: "safety".to_string(),
            description: "实验室异常、CTCAE grade 或其他有序分类等级的 baseline grade vs worst post-baseline grade 矩阵热图；v1 从 subject-level long data 计算 categorical matrix summary。".to_string(),
            required_slots: strings(&["subject", "baseline_grade", "postbaseline_grade"]),
            optional_slots: strings(&["population", "response", "facet"]),
            dataset_expectations: strings(&["ADLB", "ADAE", "ADVS"]),
            default_stat: Some("shift_summary".to_string()),
            default_layers: strings(&["tile", "text"]),
            allowed_layers: strings(&["tile", "text"]),
            default_layout: "shift_heatmap".to_string(),
            compatible_layouts: strings(&["shift_heatmap"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure BASEGR by WORSTGR\n  pattern shift_plot\n  use ADLB\n  population SAFFL\n  where PARAMCD = \"ALT\"\n  response LBTOXGR\n  facet TRT01A\n  layer tile\n  layer text\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "swimmer_plot_time_ready".to_string(),
            label: "Swimmer Plot (Time Ready)".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "消费已经整理好的 subject-level timeline 表，直接绘制治疗/随访时间段、ongoing 箭头和 response/progression/death 等事件 marker。".to_string(),
            required_slots: strings(&["duration", "subject"]),
            optional_slots: strings(&["start", "event", "response", "color", "population"]),
            dataset_expectations: strings(&["ADSWIM", "SUBJTIMELINE"]),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["segment", "point"]),
            allowed_layers: strings(&["segment", "point", "vline"]),
            default_layout: "swimmer_timeline".to_string(),
            compatible_layouts: strings(&["swimmer_timeline"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure AENDY by USUBJID\n  pattern swimmer_plot_time_ready\n  use ADSWIM\n  population EFFFL\n  start ASTDY\n  event EVENT\n  response BOR\n  color BOR\n  layer segment\n  layer point\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "swimmer_plot".to_string(),
            label: "Swimmer Plot".to_string(),
            clinical_domain: "oncology".to_string(),
            description: "从 ADSL/ADRS/ADTTE/EX 等临床域组装 subject-level timeline 后绘制 swimmer plot；这是后续复杂 assembly pattern。".to_string(),
            required_slots: strings(&["subject"]),
            optional_slots: strings(&["treatment", "response", "progression", "death", "ongoing"]),
            dataset_expectations: strings(&["ADSL", "ADRS", "ADTTE", "ADEX"]),
            default_stat: None,
            default_layers: strings(&["segment", "point"]),
            allowed_layers: strings(&["segment", "point", "vline"]),
            default_layout: "swimmer_timeline".to_string(),
            compatible_layouts: strings(&["swimmer_timeline"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure by USUBJID\n  pattern swimmer_plot\n  use ADSL\n  population EFFFL\n  treatment from ADSL start TRTSDY end TRTEDY ongoing ONTRTFL\n  response from ADRS time ADY value BOR\n  progression from ADTTE time AVAL event CNSR=0\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "planned".to_string(),
        },
        FigurePatternSpec {
            key: "correlation_scatter".to_string(),
            label: "Correlation Scatter".to_string(),
            clinical_domain: "general".to_string(),
            description: "两变量关系散点图。".to_string(),
            required_slots: strings(&["x", "y"]),
            optional_slots: strings(&[
                "series", "color", "shape", "size", "alpha", "jitter", "smooth",
            ]),
            dataset_expectations: Vec::new(),
            default_stat: Some("identity".to_string()),
            default_layers: strings(&["point"]),
            allowed_layers: strings(&["point", "smooth"]),
            default_layout: "scatter_with_smooth".to_string(),
            compatible_layouts: strings(&["scatter_with_smooth"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure AVAL by BASE\n  pattern correlation_scatter\n  use ADEFF\n  stat identity\n  layer point\nend",
                "figure CHG by BASE\n  pattern correlation_scatter\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  color TRT01A\n  stat identity\n  layer point\nend",
                "figure CHG by BASE\n  pattern correlation_scatter\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  series SEX\n  shape SEX\n  stat identity\n  layer point\nend",
                "figure CHG by BASE\n  pattern correlation_scatter\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  size BASE\n  alpha 0.55\n  jitter 0.25\n  stat identity\n  layer point\nend",
            ]),
            template_affinity: "medium".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "bland_altman_plot".to_string(),
            label: "Bland-Altman Plot".to_string(),
            clinical_domain: "diagnostics".to_string(),
            description: "方法学/一致性研究常用图：两种测量方法的差值对均值散点，并显示 bias 和 95% limits of agreement。v1 默认 difference = comparator - reference，预留 ratio/log-ratio 语义。".to_string(),
            required_slots: strings(&["reference", "comparator"]),
            optional_slots: strings(&["subject", "population", "facet", "method"]),
            dataset_expectations: strings(&["ADMETHOD", "ADLB", "ADVS"]),
            default_stat: Some("bland_altman".to_string()),
            default_layers: strings(&["point"]),
            allowed_layers: strings(&["point", "hline"]),
            default_layout: "bland_altman_standard".to_string(),
            compatible_layouts: strings(&["bland_altman_standard"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure DIFF by MEAN\n  pattern bland_altman_plot\n  use ADMETHOD\n  population EFFFL\n  reference METHOD_A\n  comparator METHOD_B\n  method difference\n  layer point\nend",
            ]),
            template_affinity: "medium".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "regression_fit_plot".to_string(),
            label: "Regression Fit Plot".to_string(),
            clinical_domain: "general".to_string(),
            description: "散点图叠加模型拟合线和 95% CI band；v1 支持线性 OLS、LOESS 和 spline smoother。".to_string(),
            required_slots: strings(&["x", "y"]),
            optional_slots: strings(&["population", "color", "fit"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADPK"]),
            default_stat: Some("regression_fit".to_string()),
            default_layers: strings(&["point", "ribbon", "line"]),
            allowed_layers: strings(&["point", "ribbon", "line"]),
            default_layout: "scatter_with_fit_band".to_string(),
            compatible_layouts: strings(&["scatter_with_fit_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by BASE\n  pattern regression_fit_plot\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  layer point\n  layer ribbon ci95\n  layer line\nend",
            ]),
            template_affinity: "high".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "smooth_fit_plot".to_string(),
            label: "Smooth Fit Plot".to_string(),
            clinical_domain: "general".to_string(),
            description: "散点图叠加轻量 spline smooth 和 95% CI band；用于探索性连续变量趋势。".to_string(),
            required_slots: strings(&["x", "y"]),
            optional_slots: strings(&["population", "series", "color"]),
            dataset_expectations: strings(&["ADEFF", "ADLB", "ADEX"]),
            default_stat: Some("regression_fit".to_string()),
            default_layers: strings(&["point", "ribbon", "line"]),
            allowed_layers: strings(&["point", "ribbon", "line"]),
            default_layout: "scatter_with_fit_band".to_string(),
            compatible_layouts: strings(&["scatter_with_fit_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by BASE\n  pattern smooth_fit_plot\n  use ADEFF\n  population EFFFL\n  where AVISIT = \"Week 12\"\n  method spline\n  series TRT01A\n  color TRT01A\n  layer point\n  layer ribbon ci95\n  layer line\nend",
            ]),
            template_affinity: "medium".to_string(),
            maturity: "draft".to_string(),
        },
        FigurePatternSpec {
            key: "dose_response_curve".to_string(),
            label: "Dose/Exposure-Response Curve".to_string(),
            clinical_domain: "clinical pharmacology".to_string(),
            description: "连续 exposure/dose 与连续 response endpoint 的散点和平滑响应曲线；v1 使用 spline.fit，后续可接 Emax。".to_string(),
            required_slots: strings(&["x", "y"]),
            optional_slots: strings(&["population", "color", "series"]),
            dataset_expectations: strings(&["ADEXRESP", "ADEX", "ADPC", "ADEFF"]),
            default_stat: Some("regression_fit".to_string()),
            default_layers: strings(&["point", "ribbon", "line"]),
            allowed_layers: strings(&["point", "ribbon", "line"]),
            default_layout: "scatter_with_fit_band".to_string(),
            compatible_layouts: strings(&["scatter_with_fit_band"]),
            validation_rules: FigurePatternValidationRules {
                requires_series: false,
            },
            dsl_examples: strings(&[
                "figure CHG by EXPOSURE\n  pattern dose_response_curve\n  use ADEXRESP\n  population EFFFL\n  method spline\n  layer point\n  layer ribbon ci95\n  layer line\nend",
                "figure CHG by EXPOSURE\n  pattern dose_response_curve\n  use ADEXRESP\n  population EFFFL\n  method spline\n  series BMRKGRP\n  color BMRKGRP\n  layer point\n  layer ribbon ci95\n  layer line\nend",
            ]),
            template_affinity: "medium".to_string(),
            maturity: "draft".to_string(),
        },
    ]
}

pub fn figure_pattern_by_key(key: &str) -> Option<FigurePatternSpec> {
    figure_pattern_registry()
        .into_iter()
        .find(|pattern| pattern.key == key)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_serializable_and_lookupable() {
        let registry = figure_pattern_registry();
        assert!(registry.iter().any(|pattern| pattern.key == "km_curve"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "boxplot_by_group"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "forest_plot_from_table"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "forest_plot_from_model"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "concentration_time_profile"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "waterfall_plot"));
        assert!(registry.iter().any(|pattern| pattern.key == "spider_plot"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "responder_bar"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "stacked_response_bar"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "categorical_response_over_time"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "swimmer_plot_time_ready"));
        assert!(registry.iter().any(|pattern| pattern.key == "swimmer_plot"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "regression_fit_plot"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "smooth_fit_plot"));
        assert!(registry
            .iter()
            .any(|pattern| pattern.key == "dose_response_curve"));

        let json = serde_json::to_string(&registry).expect("registry should serialize");
        assert!(json.contains("default_layers"));

        let pattern = figure_pattern_by_key("longitudinal_profile")
            .expect("longitudinal profile should be registered");
        assert_eq!(pattern.default_stat.as_deref(), Some("mean_ci"));
    }
}
