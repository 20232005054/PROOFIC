//! CanonicalTable + ResultAtomBundle 到 BoundTableV1 的稳定绑定层。
//!
//! 这层只处理语义投影和结果绑定，不承载分页、跨页、边框等版式细节。legacy 的
//! snapshot 经验保留下来，旧 TableLayoutGraph 的复杂渲染责任不进入这里。

use std::collections::BTreeMap;

use report_shared::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomComponent, ResultAtomDimension,
    ResultFamilyKind,
};
use serde::{Deserialize, Serialize};

use crate::canonical::{
    CanonicalTable, CellSlotSpec, DecisionDirection, DecisionRuleFamily, DecisionRuleRef,
    MetricSlotSpec, ProjectionRowHeaderLayout,
};
use crate::metric_format::{ci_metric_key_for_level, format_metric_atom, metric_format_spec};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundTableV1 {
    pub contract_version: String,
    pub table_id: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub row_header_label: String,
    pub display: BoundTableDisplayV1,
    pub column_header_layers: Vec<Vec<String>>,
    pub body_rows: Vec<BoundTableBodyRowV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundTableDisplayV1 {
    #[serde(default)]
    pub table_kind: BoundTableKindV1,
    pub row_header_layout: BoundTableRowHeaderLayoutV1,
    pub cell_alignment: BoundTableCellAlignmentV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundTableKindV1 {
    Summary,
    Listing,
}

impl Default for BoundTableKindV1 {
    fn default() -> Self {
        Self::Summary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundTableRowHeaderLayoutV1 {
    Inline,
    Cascade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundTableCellAlignmentV1 {
    Center,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundTableBodyRowV1 {
    pub row_id: String,
    pub row_depth: usize,
    pub row_headers: Vec<String>,
    pub values: Vec<BoundTableCellV1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundTableCellV1 {
    pub slot_id: String,
    pub metric_key: String,
    pub text: String,
    pub status: BoundTableCellStatus,
    #[serde(default, skip_serializing_if = "is_false")]
    pub masked: bool,
    pub atom_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundTableCellStatus {
    Bound,
    Missing,
}

pub fn bind_table(canonical: &CanonicalTable, bundles: &[ResultAtomBundle]) -> BoundTableV1 {
    if canonical.listing.is_some() {
        return bind_listing_table(canonical, bundles);
    }

    let columns = projection_columns(canonical);
    let atom_index = index_atoms(bundles);
    let row_labels = row_label_index(canonical);
    let slots_by_row = group_slots_by_row(&canonical.projection.cell_slots);
    let display = display(canonical);
    let body_rows = slots_by_row
        .into_iter()
        .map(|(row_path, slots)| {
            let row_headers = row_headers_for_path(&row_path, &row_labels, canonical);
            BoundTableBodyRowV1 {
                row_id: row_path.join("/"),
                row_depth: row_headers.len().saturating_sub(1),
                row_headers,
                values: columns
                    .iter()
                    .map(|column| {
                        bind_column_cell(&row_path, column, &slots, canonical, &atom_index)
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>();

    BoundTableV1 {
        contract_version: "bound_table.v1".to_string(),
        table_id: canonical.table_id.clone(),
        title: canonical
            .semantic
            .title
            .clone()
            .unwrap_or_else(|| canonical.table_id.clone()),
        subtitle: subtitle(canonical),
        notes: table_notes(canonical),
        row_header_label: row_header_label(canonical),
        display: display.clone(),
        column_header_layers: column_header_layers(canonical, &columns),
        body_rows: with_cascade_section_rows(body_rows, display, columns.len()),
    }
}

fn bind_listing_table(canonical: &CanonicalTable, bundles: &[ResultAtomBundle]) -> BoundTableV1 {
    let listing = canonical
        .listing
        .as_ref()
        .expect("listing checked by caller");
    let columns = listing.columns.clone();
    let atoms = bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .filter(|atom| atom.result_family == ResultFamilyKind::ListingValue)
        .collect::<Vec<_>>();
    let mut rows: BTreeMap<String, Vec<&ResultAtom>> = BTreeMap::new();
    let mut row_orders: BTreeMap<String, usize> = BTreeMap::new();
    let mut row_labels: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for atom in atoms {
        let record_id = dimension_value(&atom.dimensions, "listing_record_id")
            .unwrap_or(atom.atom_id.as_str())
            .to_string();
        let order = dimension_value(&atom.dimensions, "listing_order")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(usize::MAX);
        row_orders.entry(record_id.clone()).or_insert(order);
        row_labels
            .entry(record_id.clone())
            .or_insert_with(|| listing_row_headers(&atom.dimensions));
        rows.entry(record_id).or_default().push(atom);
    }

    let mut body_rows = rows
        .into_iter()
        .map(|(record_id, row_atoms)| {
            let row_headers = row_labels
                .remove(&record_id)
                .filter(|headers| !headers.is_empty())
                .unwrap_or_else(|| vec![record_id.clone()]);
            BoundTableBodyRowV1 {
                row_id: record_id.clone(),
                row_depth: row_headers.len().saturating_sub(1),
                row_headers,
                values: columns
                    .iter()
                    .map(|column| {
                        row_atoms
                            .iter()
                            .find(|atom| atom.metric_key == column.key)
                            .map(|atom| BoundTableCellV1 {
                                slot_id: format!("{record_id}:{}", column.key),
                                metric_key: column.key.clone(),
                                text: atom_value_text(&atom.value),
                                status: BoundTableCellStatus::Bound,
                                masked: atom_is_masked(atom),
                                atom_id: Some(atom.atom_id.clone()),
                            })
                            .unwrap_or_else(|| {
                                missing_cell(&format!("{record_id}:{}", column.key), &column.key)
                            })
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>();

    body_rows.sort_by_key(|row| row_orders.get(&row.row_id).copied().unwrap_or(usize::MAX));

    BoundTableV1 {
        contract_version: "bound_table.v1".to_string(),
        table_id: canonical.table_id.clone(),
        title: canonical
            .semantic
            .title
            .clone()
            .unwrap_or_else(|| canonical.table_id.clone()),
        subtitle: subtitle(canonical),
        notes: table_notes(canonical),
        row_header_label: if listing.group.is_empty() {
            "Record".to_string()
        } else {
            listing.group.join(" / ")
        },
        display: BoundTableDisplayV1 {
            table_kind: BoundTableKindV1::Listing,
            row_header_layout: if listing.group.is_empty() {
                BoundTableRowHeaderLayoutV1::Inline
            } else {
                BoundTableRowHeaderLayoutV1::Cascade
            },
            cell_alignment: BoundTableCellAlignmentV1::Center,
        },
        column_header_layers: vec![columns.iter().map(|column| column.label.clone()).collect()],
        body_rows,
    }
}

fn dimension_value<'a>(dimensions: &'a [ResultAtomDimension], key: &str) -> Option<&'a str> {
    dimensions
        .iter()
        .find(|dimension| dimension.key == key)
        .map(|dimension| dimension.value.as_str())
}

fn listing_row_headers(dimensions: &[ResultAtomDimension]) -> Vec<String> {
    dimensions
        .iter()
        .filter(|dimension| dimension.key.starts_with("listing_group:"))
        .map(|dimension| dimension.value.clone())
        .collect()
}

fn atom_value_text(value: &AtomValue) -> String {
    match value {
        AtomValue::Number(value) => value.to_string(),
        AtomValue::Text(value) => value.clone(),
        AtomValue::Bool(value) => value.to_string(),
        AtomValue::Missing => String::new(),
    }
}

fn display(canonical: &CanonicalTable) -> BoundTableDisplayV1 {
    let row_header_layout = canonical
        .projection
        .row_header_layout
        .map(|layout| match layout {
            ProjectionRowHeaderLayout::Inline => BoundTableRowHeaderLayoutV1::Inline,
            ProjectionRowHeaderLayout::Cascade => BoundTableRowHeaderLayoutV1::Cascade,
        })
        .unwrap_or_else(|| inferred_row_header_layout(canonical));

    BoundTableDisplayV1 {
        table_kind: BoundTableKindV1::Summary,
        row_header_layout,
        cell_alignment: BoundTableCellAlignmentV1::Center,
    }
}

fn inferred_row_header_layout(canonical: &CanonicalTable) -> BoundTableRowHeaderLayoutV1 {
    if canonical.projection.row_axes.len() > 1
        || canonical.projection.row_axes.iter().any(|axis| {
            axis.role == "system_organ_class"
                || axis.role == "preferred_term"
                || axis.role == "baseline_row"
        })
    {
        BoundTableRowHeaderLayoutV1::Cascade
    } else {
        BoundTableRowHeaderLayoutV1::Inline
    }
}

fn with_cascade_section_rows(
    rows: Vec<BoundTableBodyRowV1>,
    display: BoundTableDisplayV1,
    column_count: usize,
) -> Vec<BoundTableBodyRowV1> {
    if display.row_header_layout != BoundTableRowHeaderLayoutV1::Cascade {
        return rows;
    }

    let mut output = Vec::new();
    let mut seen_header_paths = std::collections::BTreeSet::new();
    for row in rows {
        for depth in 1..row.row_headers.len() {
            let prefix = row.row_headers[..depth].to_vec();
            let key = prefix.join("\u{1f}");
            if seen_header_paths.insert(key) {
                output.push(cascade_section_row(prefix, column_count));
            }
        }
        seen_header_paths.insert(row.row_headers.join("\u{1f}"));
        output.push(row);
    }
    output
}

fn cascade_section_row(row_headers: Vec<String>, column_count: usize) -> BoundTableBodyRowV1 {
    let row_id = format!("section:{}", row_headers.join("/"));
    BoundTableBodyRowV1 {
        row_depth: row_headers.len().saturating_sub(1),
        row_headers,
        values: (0..column_count)
            .map(|index| BoundTableCellV1 {
                slot_id: format!("{row_id}:section_cell:{index}"),
                metric_key: "section".to_string(),
                text: String::new(),
                status: BoundTableCellStatus::Bound,
                masked: false,
                atom_id: None,
            })
            .collect(),
        row_id,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectionColumn {
    column_path: Vec<String>,
    metric: MetricSlotSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecisionScale {
    Additive,
    Ratio,
}

#[derive(Debug, Clone, Copy)]
struct DecisionInterval {
    lower: f64,
    upper: f64,
    scale: DecisionScale,
}

fn projection_columns(canonical: &CanonicalTable) -> Vec<ProjectionColumn> {
    let metrics = canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter().cloned())
        .collect::<Vec<_>>();

    if canonical.projection.column_axes.is_empty() {
        return metrics
            .into_iter()
            .map(|metric| ProjectionColumn {
                column_path: vec!["metrics:primary".to_string(), metric.metric_key.clone()],
                metric,
            })
            .collect();
    }

    let metric_by_key = metrics
        .into_iter()
        .map(|metric| (metric.metric_key.clone(), metric))
        .collect::<BTreeMap<_, _>>();
    let mut columns = Vec::new();
    for slot in &canonical.projection.cell_slots {
        if columns
            .iter()
            .any(|column: &ProjectionColumn| column.column_path == slot.column_path)
        {
            continue;
        }
        if let Some(metric) = metric_by_key.get(&slot.metric_key) {
            columns.push(ProjectionColumn {
                column_path: slot.column_path.clone(),
                metric: metric.clone(),
            });
        }
    }
    columns
}

fn index_atoms(bundles: &[ResultAtomBundle]) -> BTreeMap<String, ResultAtom> {
    bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .map(|atom| {
            (
                atom_key(&atom.semantic_unit_id, &atom.metric_key, &atom.dimensions),
                atom.clone(),
            )
        })
        .collect()
}

fn row_label_index(canonical: &CanonicalTable) -> BTreeMap<String, String> {
    canonical
        .projection
        .row_axes
        .iter()
        .flat_map(|axis| {
            axis.members
                .iter()
                .map(|member| (member.member_id.clone(), member.label.clone()))
        })
        .collect()
}

fn column_label_index(canonical: &CanonicalTable) -> BTreeMap<String, String> {
    canonical
        .projection
        .column_axes
        .iter()
        .flat_map(|axis| {
            axis.members
                .iter()
                .map(|member| (member.member_id.clone(), member.label.clone()))
        })
        .collect()
}

fn group_slots_by_row(slots: &[CellSlotSpec]) -> Vec<(Vec<String>, Vec<CellSlotSpec>)> {
    let mut groups: Vec<(Vec<String>, Vec<CellSlotSpec>)> = Vec::new();
    for slot in slots {
        if let Some((_, existing_slots)) = groups
            .iter_mut()
            .find(|(row_path, _)| row_path == &slot.row_path)
        {
            existing_slots.push(slot.clone());
        } else {
            groups.push((slot.row_path.clone(), vec![slot.clone()]));
        }
    }
    groups
}

fn bind_column_cell(
    row_path: &[String],
    column: &ProjectionColumn,
    slots: &[CellSlotSpec],
    canonical: &CanonicalTable,
    atom_index: &BTreeMap<String, ResultAtom>,
) -> BoundTableCellV1 {
    let slot = slots
        .iter()
        .find(|slot| slot.column_path == column.column_path);

    let Some(slot) = slot else {
        return missing_cell(
            &format!("{}:{}", row_path.join("/"), column.metric.metric_key),
            &column.metric.metric_key,
        );
    };

    let atom = atom_index.get(&atom_key_for_slot(slot));
    let Some(atom) = atom else {
        if let Some(cell) = bind_decision_cell(slot, canonical, atom_index) {
            return cell;
        }
        return missing_cell(&slot.slot_id, &slot.metric_key);
    };

    match format_metric_atom(&slot.metric_key, atom) {
        Some(text) => BoundTableCellV1 {
            slot_id: slot.slot_id.clone(),
            metric_key: slot.metric_key.clone(),
            text,
            status: BoundTableCellStatus::Bound,
            masked: false,
            atom_id: Some(atom.atom_id.clone()),
        },
        None => missing_cell(&slot.slot_id, &slot.metric_key),
    }
}

fn bind_decision_cell(
    slot: &CellSlotSpec,
    canonical: &CanonicalTable,
    atom_index: &BTreeMap<String, ResultAtom>,
) -> Option<BoundTableCellV1> {
    let rule = canonical.semantic.decision_rules.first()?;
    let text = match slot.metric_key.as_str() {
        "margin" => decision_margin_text(rule.margin.as_deref(), canonical)?,
        "margin_lower" => decision_margin_text(rule.margin_lower.as_deref(), canonical)?,
        "margin_upper" => decision_margin_text(rule.margin_upper.as_deref(), canonical)?,
        "decision" => decision_text(rule, slot, canonical, atom_index)?,
        _ => return None,
    };

    Some(BoundTableCellV1 {
        slot_id: slot.slot_id.clone(),
        metric_key: slot.metric_key.clone(),
        text,
        status: BoundTableCellStatus::Bound,
        masked: false,
        atom_id: None,
    })
}

fn decision_text(
    rule: &DecisionRuleRef,
    slot: &CellSlotSpec,
    canonical: &CanonicalTable,
    atom_index: &BTreeMap<String, ResultAtom>,
) -> Option<String> {
    let interval = decision_interval(rule, slot, canonical, atom_index)?;

    let established = match rule.family {
        DecisionRuleFamily::Superiority => match rule.direction {
            Some(DecisionDirection::LowerBetter) => {
                let margin = parse_decision_margin(
                    rule.margin.as_deref(),
                    default_superiority_margin(interval.scale),
                    interval.scale,
                )?;
                interval.upper <= margin
            }
            _ => {
                let margin = parse_decision_margin(
                    rule.margin.as_deref(),
                    default_superiority_margin(interval.scale),
                    interval.scale,
                )?;
                interval.lower >= margin
            }
        },
        DecisionRuleFamily::NonInferiority => match rule.direction {
            Some(DecisionDirection::LowerBetter) => {
                let margin = parse_decision_margin(rule.margin.as_deref(), None, interval.scale)?;
                interval.upper <= margin
            }
            _ => {
                let margin = parse_decision_margin(rule.margin.as_deref(), None, interval.scale)?;
                interval.lower >= margin
            }
        },
        DecisionRuleFamily::Equivalence => {
            let margin_lower =
                parse_decision_margin(rule.margin_lower.as_deref(), None, interval.scale)?;
            let margin_upper =
                parse_decision_margin(rule.margin_upper.as_deref(), None, interval.scale)?;
            interval.lower >= margin_lower && interval.upper <= margin_upper
        }
    };

    let label = match rule.family {
        DecisionRuleFamily::Superiority => "Superiority",
        DecisionRuleFamily::NonInferiority => "Non-inferiority",
        DecisionRuleFamily::Equivalence => "Equivalence",
    };
    Some(if established {
        format!("{label} established")
    } else {
        format!("{label} not established")
    })
}

fn decision_interval(
    rule: &DecisionRuleRef,
    slot: &CellSlotSpec,
    canonical: &CanonicalTable,
    atom_index: &BTreeMap<String, ResultAtom>,
) -> Option<DecisionInterval> {
    let dimensions = slot_dimensions(slot);
    for metric_key in decision_ci_metric_candidates(rule, slot, canonical) {
        let Some(atom) = atom_index.get(&atom_key(
            &slot.expected_result.semantic_unit_id,
            &metric_key,
            &dimensions,
        )) else {
            continue;
        };
        let (lower, upper) = interval_bounds(&atom.components)?;
        return Some(DecisionInterval {
            lower,
            upper,
            scale: decision_scale_for_metric(&metric_key, canonical),
        });
    }
    None
}

fn decision_ci_metric_candidates(
    rule: &DecisionRuleRef,
    slot: &CellSlotSpec,
    canonical: &CanonicalTable,
) -> Vec<String> {
    let mut candidates = Vec::new();
    let projection_ci_metrics = canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter())
        .map(|metric| metric.metric_key.clone())
        .filter(|metric| {
            metric != &slot.metric_key
                && !metric.starts_with("reference_")
                && !metric.starts_with("comparator_")
                && (metric.starts_with("ci") || metric.ends_with("_ci95") || metric.contains("_ci"))
        })
        .collect::<Vec<_>>();
    candidates.extend(
        projection_ci_metrics
            .iter()
            .filter(|metric| !metric.starts_with("ci"))
            .cloned(),
    );
    candidates.extend(
        projection_ci_metrics
            .iter()
            .filter(|metric| metric.starts_with("ci"))
            .cloned(),
    );
    if let Some(metric) = rule
        .ci_level
        .as_deref()
        .and_then(|level| level.parse::<f64>().ok())
        .map(ci_metric_key_for_level)
    {
        candidates.push(metric);
    }
    candidates.push("ci95".to_string());
    candidates.extend(
        [
            "adjusted_risk_difference_ci95",
            "adjusted_risk_ratio_ci95",
            "odds_ratio_ci95",
            "risk_ratio_ci95",
            "hazard_ratio_ci95",
            "irr_ci95",
            "rmst_difference_ci95",
        ]
        .into_iter()
        .map(str::to_string),
    );
    candidates.dedup();
    candidates
}

fn decision_scale_for_metric(metric_key: &str, canonical: &CanonicalTable) -> DecisionScale {
    let key = metric_key.to_ascii_lowercase();
    if key.contains("risk_ratio")
        || key.contains("odds_ratio")
        || key.contains("hazard_ratio")
        || key.contains("irr")
        || primary_method_key(canonical)
            .as_deref()
            .is_some_and(|method| {
                matches!(
                    method,
                    "cox_ph.fit" | "binary.risk_ratio" | "binary.odds_ratio"
                )
            })
    {
        DecisionScale::Ratio
    } else {
        DecisionScale::Additive
    }
}

fn default_superiority_margin(scale: DecisionScale) -> Option<f64> {
    match scale {
        DecisionScale::Additive => Some(0.0),
        DecisionScale::Ratio => Some(1.0),
    }
}

fn interval_bounds(components: &[ResultAtomComponent]) -> Option<(f64, f64)> {
    let lower = component_number(components, "lower")?;
    let upper = component_number(components, "upper")?;
    Some((lower, upper))
}

fn component_number(components: &[ResultAtomComponent], key: &str) -> Option<f64> {
    components.iter().find_map(|component| {
        if component.key == key {
            match component.value {
                AtomValue::Number(value) => Some(value),
                _ => None,
            }
        } else {
            None
        }
    })
}

fn parse_margin(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok()
}

fn parse_decision_margin(
    value: Option<&str>,
    default: Option<f64>,
    scale: DecisionScale,
) -> Option<f64> {
    let margin = value.and_then(parse_margin).or(default)?;
    match scale {
        DecisionScale::Additive => Some(margin),
        // OR/RR/HR/IRR 的统计 CI 通常在 log 尺度构造，但展示和 SAP margin
        // 多以 exp 后的 ratio 给出；ratio margin 必须保持正值。DSL 早期会按
        // higher_better 把 margin 规范化成负数，这里按 ratio 语义恢复为正界值。
        DecisionScale::Ratio => {
            let ratio_margin = margin.abs();
            (ratio_margin > 0.0).then_some(ratio_margin)
        }
    }
}

fn decision_margin_text(value: Option<&str>, canonical: &CanonicalTable) -> Option<String> {
    let margin = parse_margin(value?)?;
    if inferred_decision_scale(canonical) == DecisionScale::Ratio {
        return Some(trim_margin(margin.abs()));
    }
    Some(value?.to_string())
}

fn inferred_decision_scale(canonical: &CanonicalTable) -> DecisionScale {
    if primary_method_key(canonical)
        .as_deref()
        .is_some_and(|method| {
            matches!(
                method,
                "cox_ph.fit" | "binary.risk_ratio" | "binary.odds_ratio"
            )
        })
    {
        return DecisionScale::Ratio;
    }
    let metrics = canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter())
        .map(|metric| metric.metric_key.as_str())
        .collect::<Vec<_>>();
    if metrics
        .iter()
        .any(|metric| metric.contains("risk_difference") || metric.contains("difference"))
    {
        return DecisionScale::Additive;
    }
    if canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter())
        .any(|metric| {
            decision_scale_for_metric(&metric.metric_key, canonical) == DecisionScale::Ratio
        })
    {
        DecisionScale::Ratio
    } else {
        DecisionScale::Additive
    }
}

fn trim_margin(value: f64) -> String {
    let formatted = format!("{value:.6}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn atom_key_for_slot(slot: &CellSlotSpec) -> String {
    atom_key(
        &slot.expected_result.semantic_unit_id,
        &slot.expected_result.metric_key,
        &slot_dimensions(slot),
    )
}

fn slot_dimensions(slot: &CellSlotSpec) -> Vec<ResultAtomDimension> {
    slot.expected_result
        .dimensions
        .iter()
        .map(|dimension| ResultAtomDimension {
            key: dimension.key.clone(),
            value: dimension.value.clone(),
        })
        .collect()
}

fn atom_key(
    semantic_unit_id: &str,
    metric_key: &str,
    dimensions: &[ResultAtomDimension],
) -> String {
    let mut dimensions = dimensions.to_vec();
    dimensions.sort_by(|left, right| left.key.cmp(&right.key).then(left.value.cmp(&right.value)));
    let dimension_key = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|");
    format!("{semantic_unit_id}::{dimension_key}::{metric_key}")
}

fn missing_cell(slot_id: &str, metric_key: &str) -> BoundTableCellV1 {
    BoundTableCellV1 {
        slot_id: slot_id.to_string(),
        metric_key: metric_key.to_string(),
        text: "Not bound".to_string(),
        status: BoundTableCellStatus::Missing,
        masked: false,
        atom_id: None,
    }
}

fn atom_is_masked(atom: &ResultAtom) -> bool {
    atom.components.iter().any(|component| {
        component.key == "mask" && matches!(component.value, AtomValue::Bool(true))
    })
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn row_headers_for_path(
    row_path: &[String],
    row_labels: &BTreeMap<String, String>,
    canonical: &CanonicalTable,
) -> Vec<String> {
    let labels = row_path
        .iter()
        .filter_map(|member_id| {
            row_header_label_for_member(member_id, row_path, row_labels, canonical)
        })
        .collect::<Vec<_>>();
    if labels.is_empty() {
        canonical
            .semantic
            .semantic_units
            .iter()
            .map(|unit| unit.label.clone())
            .collect()
    } else {
        labels
    }
}

fn row_header_label_for_member(
    member_id: &str,
    row_path: &[String],
    row_labels: &BTreeMap<String, String>,
    canonical: &CanonicalTable,
) -> Option<String> {
    if let Some(label) = row_labels.get(member_id) {
        return Some(label.clone());
    }

    if let Some(semantic_unit_id) = member_id.strip_prefix("semantic_unit:") {
        // `semantic_unit:*` 是内部 ResultAtom/provenance 锚点。baseline 行标目本身已经
        // 带有变量和统计量标签，展示层不应再把 technical id 或重复变量名渲染出来。
        if row_path
            .iter()
            .any(|member| member.starts_with("baseline_row:"))
        {
            return None;
        }
        return canonical
            .semantic
            .semantic_units
            .iter()
            .find(|unit| unit.semantic_unit_id == semantic_unit_id)
            .map(|unit| unit.label.clone());
    }

    Some(member_id.to_string())
}

fn row_header_label(canonical: &CanonicalTable) -> String {
    if has_comparison_rows(canonical) || has_contrast_metric_bundle(canonical) {
        "Comparison".to_string()
    } else {
        canonical
            .projection
            .row_axes
            .first()
            .and_then(|axis| axis.source_dimension.clone())
            .unwrap_or_else(|| "Statistic".to_string())
    }
}

fn column_header_layers(
    canonical: &CanonicalTable,
    columns: &[ProjectionColumn],
) -> Vec<Vec<String>> {
    if !canonical.projection.column_axes.is_empty() {
        let labels = column_label_index(canonical);
        let mut layers = (0..canonical.projection.column_axes.len())
            .map(|index| {
                columns
                    .iter()
                    .map(|column| {
                        column
                            .column_path
                            .get(index)
                            .and_then(|member_id| labels.get(member_id))
                            .cloned()
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        layers.push(
            columns
                .iter()
                .map(|column| metric_format_spec(&column.metric.metric_key).label)
                .collect(),
        );
        return layers;
    }

    if has_comparison_rows(canonical)
        || columns
            .iter()
            .any(|column| metric_has_bundle_group(&column.metric.metric_key))
    {
        vec![
            columns
                .iter()
                .map(|column| metric_column_group(&column.metric.metric_key))
                .collect(),
            columns
                .iter()
                .map(|column| metric_column_label(canonical, &column.metric.metric_key))
                .collect(),
        ]
    } else {
        vec![columns
            .iter()
            .map(|column| metric_format_spec(&column.metric.metric_key).label)
            .collect()]
    }
}

fn has_comparison_rows(canonical: &CanonicalTable) -> bool {
    canonical
        .projection
        .row_axes
        .iter()
        .any(|axis| axis.role == "comparison")
}

fn has_contrast_metric_bundle(canonical: &CanonicalTable) -> bool {
    canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter())
        .any(|metric| metric_has_bundle_group(&metric.metric_key))
}

fn metric_has_bundle_group(metric_key: &str) -> bool {
    metric_key.starts_with("reference_")
        || metric_key.starts_with("comparator_")
        || metric_key.starts_with("adjusted_")
        || metric_key.starts_with("ci")
        || matches!(metric_key, "difference" | "p_value" | "margin" | "decision")
}

fn metric_column_group(metric_key: &str) -> String {
    if metric_key.starts_with("reference_") {
        "Reference".to_string()
    } else if metric_key.starts_with("comparator_") {
        "Comparator".to_string()
    } else {
        "Contrast".to_string()
    }
}

fn metric_column_label(canonical: &CanonicalTable, metric_key: &str) -> String {
    match (primary_method_key(canonical).as_deref(), metric_key) {
        (_, "reference_event_pct" | "comparator_event_pct") => event_percent_label(canonical),
        (Some("binary.chi_square" | "binary.chi_square_yates"), "statistic") => {
            "Chi-square".to_string()
        }
        (Some("binary.risk_difference"), "estimate" | "difference") => {
            "Risk Difference".to_string()
        }
        (Some("binary.risk_ratio"), "estimate" | "difference") => "Risk Ratio".to_string(),
        (Some("binary.odds_ratio" | "logistic.fit"), "estimate" | "difference")
        | (Some("logistic.fit"), "odds_ratio") => "Odds Ratio".to_string(),
        (_, "difference") => "Estimate".to_string(),
        _ => metric_format_spec(metric_key).label,
    }
}

fn event_percent_label(canonical: &CanonicalTable) -> String {
    let target = canonical
        .semantic
        .semantic_units
        .iter()
        .find_map(|unit| {
            unit.analysis_variable
                .as_deref()
                .or(Some(unit.label.as_str()))
        })
        .unwrap_or_default()
        .to_ascii_uppercase();
    if target.contains("ORR") {
        "Responder (%)".to_string()
    } else if target.contains("DCR") {
        "Disease Control (%)".to_string()
    } else {
        "Event (%)".to_string()
    }
}

fn primary_method_key(canonical: &CanonicalTable) -> Option<String> {
    canonical
        .execution_plan
        .nodes
        .first()
        .map(|node| node.method_key.clone())
}

fn subtitle(canonical: &CanonicalTable) -> String {
    let row_axes = canonical
        .projection
        .row_axes
        .iter()
        .filter_map(|axis| {
            axis.source_dimension
                .as_deref()
                .or(Some(axis.role.as_str()))
        })
        .collect::<Vec<_>>();
    let row_axis = if row_axes.is_empty() {
        String::new()
    } else {
        format!(" by {}", row_axes.join(", "))
    };
    let scope = [&canonical.dataset, &canonical.population]
        .into_iter()
        .filter_map(|value| value.as_ref())
        .cloned()
        .collect::<Vec<_>>()
        .join(" / ");
    format!("{scope}{row_axis}")
}

fn table_notes(canonical: &CanonicalTable) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(note) = adjustment_note(canonical) {
        notes.push(note);
    }
    notes
}

fn adjustment_note(canonical: &CanonicalTable) -> Option<String> {
    let adjustment_variables = adjustment_variables(canonical);
    if adjustment_variables.is_empty() {
        None
    } else {
        Some(format!("Adjusted for {}.", adjustment_variables.join(", ")))
    }
}

fn adjustment_variables(canonical: &CanonicalTable) -> Vec<String> {
    let excluded = model_design_excluded_variables(canonical);
    let mut variables = Vec::new();
    for node in &canonical.execution_plan.nodes {
        let Some(contract) = node.result_contract.as_ref() else {
            continue;
        };
        if let Some(design) = contract.model_design.as_ref() {
            for predictor in &design.predictors {
                push_adjustment_variable(&mut variables, &excluded, &predictor.variable);
            }
        }
        if let Some(design) = contract.mmrm_design.as_ref() {
            let mut mmrm_excluded = excluded.clone();
            mmrm_excluded.insert(design.subject.clone());
            mmrm_excluded.insert(design.visit.clone());
            mmrm_excluded.insert(design.response.clone());
            for predictor in &design.fixed_effects {
                push_adjustment_variable(&mut variables, &mmrm_excluded, &predictor.variable);
            }
        }
    }
    variables
}

fn push_adjustment_variable(
    variables: &mut Vec<String>,
    excluded: &std::collections::BTreeSet<String>,
    variable: &str,
) {
    if variable.contains(':') || excluded.contains(variable) {
        return;
    }
    if !variables.iter().any(|existing| existing == variable) {
        variables.push(variable.to_string());
    }
}

fn model_design_excluded_variables(
    canonical: &CanonicalTable,
) -> std::collections::BTreeSet<String> {
    let mut excluded = canonical
        .semantic
        .analysis_variables
        .iter()
        .map(|variable| variable.name.clone())
        .chain(
            canonical
                .semantic
                .grouping_dimensions
                .iter()
                .map(|dimension| dimension.variable.clone()),
        )
        .chain(
            canonical
                .semantic
                .comparison_units
                .iter()
                .filter_map(|comparison| comparison.group_variable.clone()),
        )
        .collect::<std::collections::BTreeSet<_>>();
    for unit in &canonical.semantic.semantic_units {
        if let Some(variable) = unit.analysis_variable.as_ref() {
            excluded.insert(variable.clone());
        }
    }
    for node in &canonical.execution_plan.nodes {
        let Some(contract) = node.result_contract.as_ref() else {
            continue;
        };
        for request in &contract.lsmeans {
            for at in request.at.iter().chain(request.reference_at.iter()) {
                excluded.insert(at.variable.clone());
            }
        }
    }
    excluded
}
