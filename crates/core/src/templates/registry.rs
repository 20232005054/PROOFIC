use crate::dsl::ast::SourceSpan;
use crate::dsl::normalize::ValueOrigin;
use crate::intent::common::{ValueWithOrigin, VariableRef};
use crate::intent::normalized_summary_intent::{
    AxisKind, AxisLayerSourceKind, AxisLayerSpec, AxisMappingRule, AxisMappingSourceKind, AxisSpec,
    AxisSpecProducerKind, AxisSpecSourcePlan,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryTemplatePreset {
    pub name: &'static str,
    pub description: &'static str,
    pub row_axis_spec: AxisSpec,
    pub column_axis_spec: AxisSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryTemplatePresetRegistry {
    pub presets: Vec<SummaryTemplatePreset>,
}

impl SummaryTemplatePresetRegistry {
    pub fn default_registry() -> Self {
        Self {
            presets: vec![
                baseline_template_preset(),
                longitudinal_efficacy_template_preset(),
            ],
        }
    }
}

pub fn get_summary_template_preset(name: &str) -> Option<SummaryTemplatePreset> {
    SummaryTemplatePresetRegistry::default_registry()
        .presets
        .into_iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name))
}

// 这里先只建 registry 骨架和两个最小 preset，占住模板入口。
// 真正的 DSL 语法糖、模板参数覆盖、模板到 NormalizedSummaryIntent 的融合逻辑后续再接入 normalize。
fn baseline_template_preset() -> SummaryTemplatePreset {
    SummaryTemplatePreset {
        name: "baseline",
        description: "基线特征表默认结构：行按变量/level，列按治疗组。",
        row_axis_spec: AxisSpec {
            axis: AxisKind::Row,
            layers: vec![AxisLayerSpec {
                role: "variable".to_string(),
                source: ValueOrigin::Derived,
                source_kind: AxisLayerSourceKind::VariableList,
                variable: None,
                values: None,
                measure_bundle: None,
                label: None,
                display_mode: Some("variable_or_level".to_string()),
                span: SourceSpan::default(),
            }],
            source_plan: AxisSpecSourcePlan {
                producer: AxisSpecProducerKind::TemplatePreset,
                template_name: Some("baseline".to_string()),
                mapping_rules: vec![AxisMappingRule {
                    source_kind: AxisMappingSourceKind::Template,
                    source_ref: Some("template:baseline".to_string()),
                    target_role: "variable".to_string(),
                    notes: "模板默认按变量展开行轴，再由变量类型决定是否继续展开 level。"
                        .to_string(),
                }],
            },
            origin: ValueOrigin::Derived,
            span: SourceSpan::default(),
        },
        column_axis_spec: AxisSpec {
            axis: AxisKind::Column,
            layers: vec![AxisLayerSpec {
                role: "group".to_string(),
                source: ValueOrigin::Derived,
                source_kind: AxisLayerSourceKind::VariableLevels,
                variable: Some(VariableRef {
                    value: "TRT01A".to_string(),
                    span: SourceSpan::default(),
                }),
                values: None,
                measure_bundle: None,
                label: Some("Treatment Arm".to_string()),
                display_mode: Some("level".to_string()),
                span: SourceSpan::default(),
            }],
            source_plan: AxisSpecSourcePlan {
                producer: AxisSpecProducerKind::TemplatePreset,
                template_name: Some("baseline".to_string()),
                mapping_rules: vec![AxisMappingRule {
                    source_kind: AxisMappingSourceKind::Template,
                    source_ref: Some("template:baseline".to_string()),
                    target_role: "group".to_string(),
                    notes: "模板默认按治疗组变量展开列轴。真正变量绑定后续由 normalize 叠加覆盖。"
                        .to_string(),
                }],
            },
            origin: ValueOrigin::Derived,
            span: SourceSpan::default(),
        },
    }
}

fn longitudinal_efficacy_template_preset() -> SummaryTemplatePreset {
    SummaryTemplatePreset {
        name: "longitudinal_efficacy",
        description: "纵向疗效表默认结构：列按 visit/group/measure，行按 endpoint。",
        row_axis_spec: AxisSpec {
            axis: AxisKind::Row,
            layers: vec![AxisLayerSpec {
                role: "endpoint".to_string(),
                source: ValueOrigin::Derived,
                source_kind: AxisLayerSourceKind::VariableList,
                variable: None,
                values: None,
                measure_bundle: None,
                label: Some("Endpoint".to_string()),
                display_mode: Some("variable".to_string()),
                span: SourceSpan::default(),
            }],
            source_plan: AxisSpecSourcePlan {
                producer: AxisSpecProducerKind::TemplatePreset,
                template_name: Some("longitudinal_efficacy".to_string()),
                mapping_rules: vec![AxisMappingRule {
                    source_kind: AxisMappingSourceKind::Template,
                    source_ref: Some("template:longitudinal_efficacy".to_string()),
                    target_role: "endpoint".to_string(),
                    notes: "模板默认把疗效终点集合作为行轴。".to_string(),
                }],
            },
            origin: ValueOrigin::Derived,
            span: SourceSpan::default(),
        },
        column_axis_spec: AxisSpec {
            axis: AxisKind::Column,
            layers: vec![
                AxisLayerSpec {
                    role: "visit".to_string(),
                    source: ValueOrigin::Derived,
                    source_kind: AxisLayerSourceKind::VariableLevels,
                    variable: Some(VariableRef {
                        value: "AVISIT".to_string(),
                        span: SourceSpan::default(),
                    }),
                    values: None,
                    measure_bundle: None,
                    label: Some("Visit".to_string()),
                    display_mode: Some("level".to_string()),
                    span: SourceSpan::default(),
                },
                AxisLayerSpec {
                    role: "group".to_string(),
                    source: ValueOrigin::Derived,
                    source_kind: AxisLayerSourceKind::VariableLevels,
                    variable: Some(VariableRef {
                        value: "TRT01A".to_string(),
                        span: SourceSpan::default(),
                    }),
                    values: None,
                    measure_bundle: None,
                    label: Some("Treatment Arm".to_string()),
                    display_mode: Some("level".to_string()),
                    span: SourceSpan::default(),
                },
                AxisLayerSpec {
                    role: "measure".to_string(),
                    source: ValueOrigin::Derived,
                    source_kind: AxisLayerSourceKind::MeasureBundle,
                    variable: None,
                    values: None,
                    measure_bundle: Some(vec![
                        "estimate".to_string(),
                        "ci95".to_string(),
                        "pvalue".to_string(),
                    ]),
                    label: Some("Measure".to_string()),
                    display_mode: Some("leaf".to_string()),
                    span: SourceSpan::default(),
                },
            ],
            source_plan: AxisSpecSourcePlan {
                producer: AxisSpecProducerKind::TemplatePreset,
                template_name: Some("longitudinal_efficacy".to_string()),
                mapping_rules: vec![
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::Template,
                        source_ref: Some("template:longitudinal_efficacy".to_string()),
                        target_role: "visit".to_string(),
                        notes: "模板默认把 visit 放在列轴第一层。".to_string(),
                    },
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::Template,
                        source_ref: Some("template:longitudinal_efficacy".to_string()),
                        target_role: "group".to_string(),
                        notes: "模板默认把治疗组放在列轴第二层。".to_string(),
                    },
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::Template,
                        source_ref: Some("template:longitudinal_efficacy".to_string()),
                        target_role: "measure".to_string(),
                        notes: "模板默认把 estimate / ci95 / pvalue 作为 measure 叶层。"
                            .to_string(),
                    },
                ],
            },
            origin: ValueOrigin::Derived,
            span: SourceSpan::default(),
        },
    }
}

#[allow(dead_code)]
fn _template_ref_example(name: &str) -> ValueWithOrigin<String> {
    ValueWithOrigin {
        value: name.to_string(),
        origin: ValueOrigin::Derived,
        span: SourceSpan::default(),
    }
}
