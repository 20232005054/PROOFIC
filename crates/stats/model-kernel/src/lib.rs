//! 共享模型估计 kernel。
//!
//! 这个 crate 只放跨 OLS / MMRM / GLM 可复用的估计层逻辑，避免各方法包复制
//! LSMean、contrast、CI 和基本线性代数。具体拟合算法仍留在各自方法包内。

use report_shared::{AtomValue, ResultAtomComponent, ResultAtomDimension};
#[cfg(feature = "distributions")]
use report_shared::{Diagnostic, DiagnosticSeverity, ResultAtom, ResultFamilyKind};
use serde::{Deserialize, Serialize};
#[cfg(feature = "distributions")]
use statrs::distribution::{ContinuousCDF, StudentsT};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LsMeanRequest {
    pub lsmean_id: String,
    pub label: String,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
    pub design_row: Vec<f64>,
    #[serde(default)]
    pub output_prefix: Option<String>,
    #[serde(default)]
    pub group_label: Option<String>,
    #[serde(default)]
    pub sample_size: Option<usize>,
    #[serde(default)]
    pub provenance_refs: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelKernelView<'a> {
    pub beta: &'a [f64],
    pub covariance: &'a [Vec<f64>],
    pub ci_level: f64,
}

#[derive(Debug, Clone)]
pub struct LsMeanResult {
    pub request: LsMeanRequest,
    pub estimate: f64,
    pub se: f64,
    pub df: Option<f64>,
    pub t_value: Option<f64>,
    pub p_value: Option<f64>,
    pub ci_low: f64,
    pub ci_high: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OlsQrSolution {
    pub beta: Vec<f64>,
    pub covariance_unscaled: Vec<Vec<f64>>,
    pub rank: usize,
    pub condition_estimate: Option<f64>,
    pub scale_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesignMatrixAudit {
    pub total_observations: usize,
    pub complete_observations: usize,
    pub parameter_count: usize,
    pub rank: usize,
    pub constant_terms: Vec<String>,
    pub duplicate_terms: Vec<String>,
    pub collinear_terms: Vec<String>,
}

impl DesignMatrixAudit {
    pub fn dropped_observations(&self) -> usize {
        self.total_observations
            .saturating_sub(self.complete_observations)
    }

    pub fn compact_singular_note(&self) -> String {
        // 只生成一句短注释；调用方决定是否放入用户可见诊断。
        let mut parts = vec![format!(
            "complete n={}, p={}, dropped={}, rank={}",
            self.complete_observations,
            self.parameter_count,
            self.dropped_observations(),
            self.rank
        )];
        if !self.constant_terms.is_empty() {
            parts.push(format!(
                "constant: {}",
                limited_list(&self.constant_terms, 4)
            ));
        }
        if !self.duplicate_terms.is_empty() {
            parts.push(format!(
                "duplicate: {}",
                limited_list(&self.duplicate_terms, 3)
            ));
        }
        if self.rank < self.parameter_count && !self.collinear_terms.is_empty() {
            parts.push(format!(
                "collinear: {}",
                limited_list(&self.collinear_terms, 5)
            ));
        }
        format!(" ({})", parts.join("; "))
    }
}

#[cfg(feature = "distributions")]
pub fn atoms_for_lsmeans<F>(
    semantic_unit_id: &str,
    metrics: &[String],
    kernel: ModelKernelView<'_>,
    requests: &[LsMeanRequest],
    mut df_resolver: F,
) -> (Vec<ResultAtom>, Vec<Diagnostic>)
where
    F: FnMut(&[f64]) -> Option<f64>,
{
    let mut atoms = Vec::new();
    let mut diagnostics = Vec::new();
    for request in requests {
        let lsmean = match estimate_lsmean(kernel, request, &mut df_resolver) {
            Ok(lsmean) => lsmean,
            Err(error) => {
                diagnostics.push(lsmean_diagnostic(
                    &request.lsmean_id,
                    &error,
                    kernel,
                    request,
                ));
                continue;
            }
        };
        atoms.extend(metrics.iter().filter_map(move |metric| {
            if lsmean.request.output_prefix.is_some()
                && !is_prefixed_lsmean_metric(metric, lsmean.request.output_prefix.as_deref())
            {
                return None;
            }
            let dimensions = if lsmean.request.dimensions.is_empty() {
                vec![ResultAtomDimension {
                    key: "lsmean".to_string(),
                    value: lsmean.request.lsmean_id.clone(),
                }]
            } else {
                lsmean.request.dimensions.clone()
            };
            let (value, components) = match metric.as_str() {
                "lsmean" | "estimate" | "difference" => {
                    (AtomValue::Number(lsmean.estimate), Vec::new())
                }
                "reference_group"
                    if lsmean.request.output_prefix.as_deref() == Some("reference") =>
                {
                    (
                        AtomValue::Text(
                            lsmean
                                .request
                                .group_label
                                .clone()
                                .unwrap_or_else(|| lsmean.request.label.clone()),
                        ),
                        Vec::new(),
                    )
                }
                "comparator_group"
                    if lsmean.request.output_prefix.as_deref() == Some("comparator") =>
                {
                    (
                        AtomValue::Text(
                            lsmean
                                .request
                                .group_label
                                .clone()
                                .unwrap_or_else(|| lsmean.request.label.clone()),
                        ),
                        Vec::new(),
                    )
                }
                "reference_n" if lsmean.request.output_prefix.as_deref() == Some("reference") => {
                    optional_number(lsmean.request.sample_size.map(|value| value as f64))
                }
                "comparator_n" if lsmean.request.output_prefix.as_deref() == Some("comparator") => {
                    optional_number(lsmean.request.sample_size.map(|value| value as f64))
                }
                "reference_value_ci95"
                    if lsmean.request.output_prefix.as_deref() == Some("reference") =>
                {
                    (
                        AtomValue::Number(lsmean.estimate),
                        interval_components(lsmean.ci_low, lsmean.ci_high),
                    )
                }
                "comparator_value_ci95"
                    if lsmean.request.output_prefix.as_deref() == Some("comparator") =>
                {
                    (
                        AtomValue::Number(lsmean.estimate),
                        interval_components(lsmean.ci_low, lsmean.ci_high),
                    )
                }
                "se" => (AtomValue::Number(lsmean.se), Vec::new()),
                "df" => optional_number(lsmean.df),
                "t_value" => optional_number(lsmean.t_value),
                "p_value" => optional_number(lsmean.p_value),
                metric if ci_level_from_metric_key(metric).is_some() => (
                    AtomValue::Missing,
                    interval_components_for_metric(metric, lsmean.estimate, lsmean.se, lsmean.df),
                ),
                _ => return None,
            };
            Some(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::ModelEstimate,
                value,
                components,
                unit: None,
                dimensions,
                provenance_refs: lsmean.request.provenance_refs.clone(),
            })
        }));
    }
    (atoms, diagnostics)
}

#[cfg(feature = "distributions")]
pub fn estimate_lsmean<F>(
    kernel: ModelKernelView<'_>,
    request: &LsMeanRequest,
    df_resolver: &mut F,
) -> Result<LsMeanResult, String>
where
    F: FnMut(&[f64]) -> Option<f64>,
{
    if request.design_row.len() != kernel.beta.len()
        || kernel.covariance.len() != kernel.beta.len()
        || kernel
            .covariance
            .iter()
            .any(|row| row.len() != kernel.beta.len())
    {
        return Err("LSMean design row does not match model coefficient dimensions".to_string());
    }
    let estimate = dot(&request.design_row, kernel.beta);
    let covariance_times_row = mat_vec_mul(kernel.covariance, &request.design_row);
    let variance = dot(&request.design_row, &covariance_times_row).max(0.0);
    let se = variance.sqrt();
    let df = df_resolver(&request.design_row);
    let (t_value, p_value, ci_low, ci_high) = if let Some(df) = df {
        let t_dist = StudentsT::new(0.0, 1.0, df).map_err(|error| error.to_string())?;
        let t_crit = t_dist.inverse_cdf(1.0 - (1.0 - kernel.ci_level) / 2.0);
        let t_value = if se > 0.0 { estimate / se } else { 0.0 };
        (
            Some(t_value),
            Some(2.0 * (1.0 - t_dist.cdf(t_value.abs()))),
            estimate - t_crit * se,
            estimate + t_crit * se,
        )
    } else {
        (None, None, estimate, estimate)
    };
    Ok(LsMeanResult {
        request: request.clone(),
        estimate,
        se,
        df,
        t_value,
        p_value,
        ci_low,
        ci_high,
    })
}

#[cfg(feature = "distributions")]
pub fn is_prefixed_lsmean_metric(metric: &str, output_prefix: Option<&str>) -> bool {
    if output_prefix == Some("contrast") && ci_level_from_metric_key(metric).is_some() {
        return true;
    }
    matches!(
        (output_prefix, metric),
        (Some("reference"), "reference_group")
            | (Some("reference"), "reference_n")
            | (Some("reference"), "reference_value_ci95")
            | (Some("comparator"), "comparator_group")
            | (Some("comparator"), "comparator_n")
            | (Some("comparator"), "comparator_value_ci95")
            | (Some("contrast"), "difference")
            | (Some("contrast"), "estimate")
            | (Some("contrast"), "se")
            | (Some("contrast"), "df")
            | (Some("contrast"), "t_value")
            | (Some("contrast"), "p_value")
            | (Some("contrast"), "ci95")
    )
}

#[cfg(feature = "distributions")]
pub fn interval_components_for_metric(
    metric_key: &str,
    estimate: f64,
    se: f64,
    df: Option<f64>,
) -> Vec<ResultAtomComponent> {
    let Some(level) = ci_level_from_metric_key(metric_key) else {
        return Vec::new();
    };
    let Some(df) = df else {
        return interval_components(estimate, estimate);
    };
    let Ok(distribution) = StudentsT::new(0.0, 1.0, df) else {
        return interval_components(estimate, estimate);
    };
    let alpha = 1.0 - level;
    let critical = distribution.inverse_cdf(1.0 - alpha / 2.0);
    interval_components(estimate - critical * se, estimate + critical * se)
}

#[cfg(feature = "distributions")]
pub fn ci_level_from_metric_key(metric_key: &str) -> Option<f64> {
    match metric_key {
        "ci90" => Some(0.90),
        "ci95" | "estimate_ci95" | "difference_ci95" => Some(0.95),
        "ci99" => Some(0.99),
        _ => metric_key
            .strip_prefix("ci")
            .and_then(|suffix| suffix.parse::<f64>().ok())
            .filter(|value| *value > 0.0 && *value < 100.0)
            .map(|value| value / 100.0),
    }
}

pub fn quadratic_form(vector: &[f64], matrix: &[Vec<f64>]) -> f64 {
    let product = mat_vec_mul(matrix, vector);
    dot(vector, &product)
}

pub fn solve_ols_qr(x: &[Vec<f64>], y: &[f64], p: usize) -> Option<OlsQrSolution> {
    let n = y.len();
    let raw_columns = (0..p)
        .map(|col| x.iter().map(|row| row[col]).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let mut pivots = (0..p).collect::<Vec<_>>();
    let initial_norms = raw_columns
        .iter()
        .map(|column| dot(column, column).sqrt())
        .collect::<Vec<_>>();
    let max_initial_norm = initial_norms.iter().copied().fold(0.0_f64, f64::max);
    if max_initial_norm <= f64::EPSILON {
        return None;
    }

    let mut columns = raw_columns
        .into_iter()
        .zip(initial_norms.iter())
        .map(|(column, norm)| {
            if *norm <= f64::EPSILON {
                column
            } else {
                column.into_iter().map(|value| value / norm).collect()
            }
        })
        .collect::<Vec<Vec<f64>>>();
    let mut current_norms = columns
        .iter()
        .map(|column| dot(column, column).sqrt())
        .collect::<Vec<_>>();
    let mut q = vec![vec![0.0; n]; p];
    let mut r = vec![vec![0.0; p]; p];
    let rank_tolerance = 1.0e-10;
    let mut rank = 0usize;

    for k in 0..p {
        let pivot = (k..p).max_by(|&left, &right| {
            current_norms[left]
                .partial_cmp(&current_norms[right])
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if pivot != k {
            columns.swap(k, pivot);
            current_norms.swap(k, pivot);
            pivots.swap(k, pivot);
            for row in r.iter_mut().take(k) {
                row.swap(k, pivot);
            }
        }

        let norm = dot(&columns[k], &columns[k]).sqrt();
        if norm <= rank_tolerance {
            break;
        }
        r[k][k] = norm;
        for row in 0..n {
            q[k][row] = columns[k][row] / norm;
        }

        for j in (k + 1)..p {
            let projection = dot(&q[k], &columns[j]);
            r[k][j] = projection;
            for row in 0..n {
                columns[j][row] -= projection * q[k][row];
            }
            current_norms[j] = dot(&columns[j], &columns[j]).sqrt();
        }
        rank += 1;
    }

    if rank < p {
        return None;
    }

    let q_ty = q
        .iter()
        .take(p)
        .map(|column| dot(column, y))
        .collect::<Vec<_>>();
    let beta_pivoted = solve_upper_triangular(&r, &q_ty, p)?;
    let mut beta = vec![0.0; p];
    for (pivoted_index, original_index) in pivots.iter().copied().enumerate() {
        beta[original_index] = beta_pivoted[pivoted_index] / initial_norms[original_index];
    }

    let r_inverse = invert_upper_triangular(&r, p)?;
    let mut covariance_pivoted = vec![vec![0.0; p]; p];
    for i in 0..p {
        for j in 0..p {
            covariance_pivoted[i][j] = (0..p).map(|k| r_inverse[i][k] * r_inverse[j][k]).sum();
        }
    }
    let mut covariance_unscaled = vec![vec![0.0; p]; p];
    for i in 0..p {
        for j in 0..p {
            let row = pivots[i];
            let col = pivots[j];
            covariance_unscaled[row][col] =
                covariance_pivoted[i][j] / (initial_norms[row] * initial_norms[col]);
        }
    }

    Some(OlsQrSolution {
        beta,
        covariance_unscaled,
        rank,
        condition_estimate: qr_condition_estimate(&r, p),
        scale_ratio: column_scale_ratio(&initial_norms),
    })
}

pub fn design_matrix_audit(
    total_observations: usize,
    complete_observations: usize,
    parameter_count: usize,
    terms: &[String],
    x: &[Vec<f64>],
) -> DesignMatrixAudit {
    let constant_terms = constant_terms(terms, x);
    let duplicate_terms = duplicate_terms(terms, x);
    let (rank, non_pivots) = matrix_rank_and_non_pivots(x, parameter_count);
    let collinear_terms = non_pivots
        .into_iter()
        .filter_map(|index| terms.get(index))
        .filter(|term| term.as_str() != "Intercept")
        .cloned()
        .collect::<Vec<_>>();
    DesignMatrixAudit {
        total_observations,
        complete_observations,
        parameter_count,
        rank,
        constant_terms,
        duplicate_terms,
        collinear_terms,
    }
}

pub fn invert(mut matrix: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut inverse = vec![vec![0.0; n]; n];
    for (index, row) in inverse.iter_mut().enumerate() {
        row[index] = 1.0;
    }

    for col in 0..n {
        let pivot = (col..n).max_by(|&left, &right| {
            matrix[left][col]
                .abs()
                .partial_cmp(&matrix[right][col].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if matrix[pivot][col].abs() < 1e-12 {
            return None;
        }
        matrix.swap(col, pivot);
        inverse.swap(col, pivot);
        let scale = matrix[col][col];
        for value in &mut matrix[col] {
            *value /= scale;
        }
        for value in &mut inverse[col] {
            *value /= scale;
        }
        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = matrix[row][col];
            for j in 0..n {
                matrix[row][j] -= factor * matrix[col][j];
                inverse[row][j] -= factor * inverse[col][j];
            }
        }
    }
    Some(inverse)
}

pub fn mat_vec_mul(matrix: &[Vec<f64>], values: &[f64]) -> Vec<f64> {
    matrix.iter().map(|row| dot(row, values)).collect()
}

pub fn dot(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| left * right)
        .sum()
}

pub fn interval_components(lower: f64, upper: f64) -> Vec<ResultAtomComponent> {
    vec![
        ResultAtomComponent {
            key: "lower".to_string(),
            value: AtomValue::Number(lower),
            label: None,
        },
        ResultAtomComponent {
            key: "upper".to_string(),
            value: AtomValue::Number(upper),
            label: None,
        },
    ]
}

pub fn optional_number(value: Option<f64>) -> (AtomValue, Vec<ResultAtomComponent>) {
    match value {
        Some(value) if value.is_finite() => (AtomValue::Number(value), Vec::new()),
        _ => (AtomValue::Missing, Vec::new()),
    }
}

pub fn atom_id(
    semantic_unit_id: &str,
    metric_key: &str,
    dimensions: &[ResultAtomDimension],
) -> String {
    let dimension_key = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join(":");
    format!("{semantic_unit_id}:{dimension_key}:{metric_key}")
}

#[cfg(feature = "distributions")]
fn lsmean_diagnostic(
    lsmean_id: &str,
    error: &str,
    kernel: ModelKernelView<'_>,
    request: &LsMeanRequest,
) -> Diagnostic {
    Diagnostic {
        severity: DiagnosticSeverity::Warning,
        code: "stats.lsmean.skipped".to_string(),
        message: format!(
            "LSMean request `{lsmean_id}` skipped: {error}; design_row_len={}, beta_len={}, covariance_rows={}",
            request.design_row.len(),
            kernel.beta.len(),
            kernel.covariance.len()
        ),
        span: None,
    }
}

fn solve_upper_triangular(r: &[Vec<f64>], values: &[f64], p: usize) -> Option<Vec<f64>> {
    let mut out = vec![0.0; p];
    for i in (0..p).rev() {
        let diagonal = r[i][i];
        if diagonal.abs() < 1.0e-12 {
            return None;
        }
        let tail = ((i + 1)..p).map(|j| r[i][j] * out[j]).sum::<f64>();
        out[i] = (values[i] - tail) / diagonal;
    }
    Some(out)
}

fn invert_upper_triangular(r: &[Vec<f64>], p: usize) -> Option<Vec<Vec<f64>>> {
    let mut inverse = vec![vec![0.0; p]; p];
    for col in 0..p {
        let mut unit = vec![0.0; p];
        unit[col] = 1.0;
        let solution = solve_upper_triangular(r, &unit, p)?;
        for row in 0..p {
            inverse[row][col] = solution[row];
        }
    }
    Some(inverse)
}

fn qr_condition_estimate(r: &[Vec<f64>], p: usize) -> Option<f64> {
    let diagonals = (0..p).map(|index| r[index][index].abs());
    let (min_diagonal, max_diagonal) = diagonals
        .filter(|value| *value > 0.0)
        .fold((f64::INFINITY, 0.0_f64), |(min_value, max_value), value| {
            (min_value.min(value), max_value.max(value))
        });
    (min_diagonal.is_finite() && min_diagonal > 0.0).then_some(max_diagonal / min_diagonal)
}

fn column_scale_ratio(norms: &[f64]) -> Option<f64> {
    let (min_norm, max_norm) = norms
        .iter()
        .copied()
        .filter(|value| *value > 0.0)
        .fold((f64::INFINITY, 0.0_f64), |(min_value, max_value), value| {
            (min_value.min(value), max_value.max(value))
        });
    (min_norm.is_finite() && min_norm > 0.0).then_some(max_norm / min_norm)
}

fn constant_terms(terms: &[String], x: &[Vec<f64>]) -> Vec<String> {
    if x.is_empty() {
        return Vec::new();
    }
    (0..terms.len())
        .filter_map(|col| {
            let term = terms.get(col)?;
            if term == "Intercept" {
                return None;
            }
            let first = *x.first()?.get(col)?;
            let is_constant = x.iter().all(|row| {
                row.get(col)
                    .is_some_and(|value| (value - first).abs() < 1e-10)
            });
            if !is_constant {
                return None;
            }
            if first.abs() < 1e-10 {
                Some(format!("{term}=all_zero"))
            } else {
                Some(format!("{term}=constant"))
            }
        })
        .collect()
}

fn duplicate_terms(terms: &[String], x: &[Vec<f64>]) -> Vec<String> {
    let mut duplicates = Vec::new();
    for left in 0..terms.len() {
        for right in (left + 1)..terms.len() {
            let same = x.iter().all(|row| {
                let Some(left_value) = row.get(left) else {
                    return false;
                };
                let Some(right_value) = row.get(right) else {
                    return false;
                };
                (left_value - right_value).abs() < 1e-10
            });
            if same {
                duplicates.push(format!("{}={}", terms[right], terms[left]));
            }
        }
    }
    duplicates
}

fn matrix_rank_and_non_pivots(x: &[Vec<f64>], parameter_count: usize) -> (usize, Vec<usize>) {
    let mut matrix = x.to_vec();
    let mut rank = 0usize;
    let mut pivot_cols = vec![false; parameter_count];
    for col in 0..parameter_count {
        let Some(pivot) = (rank..matrix.len()).max_by(|&left, &right| {
            matrix[left][col]
                .abs()
                .partial_cmp(&matrix[right][col].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            continue;
        };
        if matrix[pivot][col].abs() < 1e-10 {
            continue;
        }
        matrix.swap(rank, pivot);
        let scale = matrix[rank][col];
        for value in &mut matrix[rank] {
            *value /= scale;
        }
        for row in 0..matrix.len() {
            if row == rank {
                continue;
            }
            let factor = matrix[row][col];
            for item in col..parameter_count {
                matrix[row][item] -= factor * matrix[rank][item];
            }
        }
        pivot_cols[col] = true;
        rank += 1;
        if rank == matrix.len() {
            break;
        }
    }
    let non_pivots = pivot_cols
        .iter()
        .enumerate()
        .filter_map(|(index, is_pivot)| (!is_pivot).then_some(index))
        .collect();
    (rank, non_pivots)
}

fn limited_list(values: &[String], limit: usize) -> String {
    let mut items = values.iter().take(limit).cloned().collect::<Vec<_>>();
    if values.len() > limit {
        items.push(format!("+{}", values.len() - limit));
    }
    items.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_ols_qr_recovers_simple_line() {
        let x = vec![
            vec![1.0, 0.0],
            vec![1.0, 1.0],
            vec![1.0, 2.0],
            vec![1.0, 3.0],
        ];
        let y = vec![1.0, 3.0, 5.0, 7.0];
        let solution = solve_ols_qr(&x, &y, 2).expect("full-rank QR solution");

        assert!((solution.beta[0] - 1.0).abs() < 1.0e-10);
        assert!((solution.beta[1] - 2.0).abs() < 1.0e-10);
        assert_eq!(solution.rank, 2);
        assert!(solution.condition_estimate.is_some());
    }

    #[test]
    fn design_matrix_audit_reports_compact_singularity_clues() {
        let terms = vec![
            "Intercept".to_string(),
            "ARM=A".to_string(),
            "ARM=B".to_string(),
            "ZERO".to_string(),
        ];
        let x = vec![
            vec![1.0, 1.0, 1.0, 0.0],
            vec![1.0, 0.0, 0.0, 0.0],
            vec![1.0, 1.0, 1.0, 0.0],
        ];
        let audit = design_matrix_audit(5, x.len(), terms.len(), &terms, &x);
        let note = audit.compact_singular_note();

        assert!(audit.rank < terms.len());
        assert!(note.contains("complete n=3"));
        assert!(note.contains("dropped=2"));
        assert!(note.contains("ZERO=all_zero"));
        assert!(note.contains("ARM=B=ARM=A"));
    }
}
