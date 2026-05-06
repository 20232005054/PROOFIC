use std::collections::{BTreeSet, HashMap};

use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, StudentsT};

use crate::mixed_effects::inference::{self, SatterthwaiteEval};
use crate::mixed_effects::optimizer::{self, ObjectiveValue};
use crate::mixed_effects::output::{build_lmm_result, missing_rows_warning};
use crate::mixed_effects::preprocess::{PreparedFixedEffect, PreparedLmmData};
use crate::mixed_effects::types::{
    CovParamRow, EffectTestRow, FitStatRow, FixedEffectRow, LmmConfig, ModelResult,
};

pub fn fit_lmm(prepared: PreparedLmmData, config: &LmmConfig) -> Result<ModelResult, String> {
    validate_lmm_data(&prepared)?;

    let formula = build_lmm_formula(config, &prepared.model_terms);
    let grouping = build_grouping_info(&prepared.group);
    let fixed_design = build_fixed_effect_design(&prepared)?;
    let random_design = build_random_effect_design(&prepared, &grouping);
    let fit = optimize_lmm(
        &fixed_design.x,
        &fixed_design.y,
        &random_design.z,
        &grouping.grouped_rows,
        random_design.effects_per_group,
        random_design.effect_names.clone(),
        config.reml.unwrap_or(true),
    )?;

    let mut warnings = Vec::new();
    if let Some(warning) = missing_rows_warning(prepared.n_total_rows, prepared.n_used_rows) {
        warnings.push(warning);
    }
    warnings.extend(build_lmm_warnings(&fit));

    let fixed_effects = build_fixed_effect_rows(
        &fixed_design.terms,
        &fit.beta,
        &fit.beta_cov,
        &fit.denominator_df,
    )?;
    let effect_tests = build_effect_test_rows(&fixed_design.effect_groups, &fit);
    let covariance_parameters = build_covariance_parameter_rows(&fit);
    let fit_statistics = build_fit_statistics(&prepared, &grouping.grouped_rows, &fit);

    Ok(build_lmm_result(
        formula,
        prepared.n_used_rows,
        grouping.grouped_rows.len(),
        fixed_effects,
        effect_tests,
        covariance_parameters,
        fit_statistics,
        warnings,
        Some(build_lmm_summary(&prepared, &prepared.model_terms, &fit)),
    ))
}

struct FixedEffectDesign {
    x: DMatrix<f64>,
    y: DVector<f64>,
    terms: Vec<String>,
    effect_groups: Vec<(String, Vec<usize>)>,
}

struct GroupingInfo {
    grouped_rows: Vec<Vec<usize>>,
    row_to_group: Vec<usize>,
}

struct RandomEffectDesign {
    z: DMatrix<f64>,
    effect_names: Vec<String>,
    effects_per_group: usize,
}

struct LmmFit {
    beta: Vec<f64>,
    beta_cov: DMatrix<f64>,
    random_effect_names: Vec<String>,
    random_effect_covariance: DMatrix<f64>,
    sigma_e2: f64,
    log_likelihood: f64,
    aic: f64,
    bic: f64,
    residual_df: f64,
    denominator_df: Vec<f64>,
    satterthwaite_fallback_terms: usize,
    iterations: usize,
    final_step: f64,
    converged: bool,
    objective: f64,
    reml: bool,
}

#[derive(Clone)]
struct ObjectiveEval {
    objective: f64,
    beta: DVector<f64>,
    beta_cov: DMatrix<f64>,
    random_effect_covariance: DMatrix<f64>,
    sigma_e2: f64,
}

impl ObjectiveValue for ObjectiveEval {
    fn objective_value(&self) -> f64 {
        self.objective
    }
}

impl SatterthwaiteEval for ObjectiveEval {
    fn objective_value(&self) -> f64 {
        self.objective
    }

    fn beta_covariance(&self) -> &DMatrix<f64> {
        &self.beta_cov
    }
}

struct GroupBlockEval {
    x: DMatrix<f64>,
    y: DVector<f64>,
    sigma_inv: DMatrix<f64>,
    log_det: f64,
}

#[derive(Clone)]
struct EncodedEffect {
    labels: Vec<String>,
    columns: Vec<Vec<f64>>,
}

fn validate_lmm_data(prepared: &PreparedLmmData) -> Result<(), String> {
    if prepared.y.len() < 4 {
        return Err("LMM fit error: at least 4 complete observations are required".to_string());
    }

    if prepared.group.iter().collect::<BTreeSet<_>>().len() < 2 {
        return Err("LMM fit error: at least 2 groups are required".to_string());
    }

    Ok(())
}

fn build_lmm_formula(config: &LmmConfig, model_terms: &[String]) -> String {
    let random_term = match config
        .random_slope
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        Some(slope) => format!("(1 + {} | {})", slope, config.group),
        None => format!("(1 | {})", config.group),
    };

    format!(
        "{} ~ {} + {}",
        config.response,
        model_terms.join(" + "),
        random_term
    )
}

fn build_grouping_info(groups: &[String]) -> GroupingInfo {
    let mut grouped_rows = Vec::<Vec<usize>>::new();
    let mut index = HashMap::<&str, usize>::new();
    let mut row_to_group = Vec::with_capacity(groups.len());

    for (row, group) in groups.iter().enumerate() {
        let group_idx = if let Some(pos) = index.get(group.as_str()) {
            grouped_rows[*pos].push(row);
            *pos
        } else {
            let pos = grouped_rows.len();
            grouped_rows.push(vec![row]);
            index.insert(group.as_str(), pos);
            pos
        };
        row_to_group.push(group_idx);
    }

    GroupingInfo {
        grouped_rows,
        row_to_group,
    }
}

fn lookup_lmm_effect(
    prepared: &PreparedLmmData,
    name: &str,
) -> Result<PreparedFixedEffect, String> {
    prepared
        .fixed_effects
        .iter()
        .find_map(|effect| match effect {
            PreparedFixedEffect::Numeric {
                name: effect_name,
                values,
            } if effect_name == name => Some(PreparedFixedEffect::Numeric {
                name: effect_name.clone(),
                values: values.clone(),
            }),
            PreparedFixedEffect::Categorical {
                name: effect_name,
                values,
            } if effect_name == name => Some(PreparedFixedEffect::Categorical {
                name: effect_name.clone(),
                values: values.clone(),
            }),
            _ => None,
        })
        .ok_or_else(|| format!("LMM design error: term variable not found: {name}"))
}

fn collect_levels(values: &[String]) -> Vec<String> {
    values
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn build_level_index(levels: &[String]) -> HashMap<&str, usize> {
    let mut map = HashMap::new();
    for (i, level) in levels.iter().enumerate() {
        map.insert(level.as_str(), i);
    }
    map
}

fn encode_lmm_main_effect(effect: &PreparedFixedEffect, n: usize) -> EncodedEffect {
    match effect {
        PreparedFixedEffect::Numeric { name, values } => EncodedEffect {
            labels: vec![name.clone()],
            columns: vec![values.clone()],
        },
        PreparedFixedEffect::Categorical { name, values } => {
            let levels = collect_levels(values);
            let mut columns = Vec::new();
            let mut labels = Vec::new();
            let level_index = build_level_index(&levels);

            for level in levels.iter().skip(1) {
                columns.push(vec![0.0; n]);
                labels.push(format!("{name}[{level}]"));
            }

            for i in 0..n {
                let level_idx = level_index[values[i].as_str()];
                if level_idx > 0 {
                    columns[level_idx - 1][i] = 1.0;
                }
            }

            EncodedEffect { labels, columns }
        }
    }
}

fn build_lmm_interaction_effect(
    lhs_name: &str,
    rhs_name: &str,
    lhs: &EncodedEffect,
    rhs: &EncodedEffect,
    n: usize,
) -> Result<EncodedEffect, String> {
    if lhs.columns.is_empty() || rhs.columns.is_empty() {
        return Ok(EncodedEffect {
            labels: Vec::new(),
            columns: Vec::new(),
        });
    }

    let mut labels = Vec::new();
    let mut columns = Vec::new();

    for (lhs_idx, lhs_col) in lhs.columns.iter().enumerate() {
        for (rhs_idx, rhs_col) in rhs.columns.iter().enumerate() {
            let mut interaction = vec![0.0; n];
            for i in 0..n {
                interaction[i] = lhs_col[i] * rhs_col[i];
            }
            labels.push(format!("{}:{}", lhs.labels[lhs_idx], rhs.labels[rhs_idx]));
            columns.push(interaction);
        }
    }

    if labels.is_empty() {
        return Err(format!(
            "LMM design error: interaction '{lhs_name}:{rhs_name}' produced no columns"
        ));
    }

    Ok(EncodedEffect { labels, columns })
}

fn build_fixed_effect_design(prepared: &PreparedLmmData) -> Result<FixedEffectDesign, String> {
    let n = prepared.y.len();
    let mut column_data = vec![vec![1.0; n]];
    let mut terms = vec!["Intercept".to_string()];
    let mut effect_groups = Vec::new();
    let mut encoded_cache = HashMap::<String, EncodedEffect>::new();

    for model_term in &prepared.model_terms {
        let encoded = if model_term.contains(':') {
            let parts = model_term
                .split(':')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() != 2 {
                return Err(format!(
                    "LMM design error: only two-way interactions are supported, got '{model_term}'"
                ));
            }

            let lhs = if let Some(effect) = encoded_cache.get(parts[0]) {
                effect.clone()
            } else {
                let effect = encode_lmm_main_effect(&lookup_lmm_effect(prepared, parts[0])?, n);
                encoded_cache.insert(parts[0].to_string(), effect.clone());
                effect
            };
            let rhs = if let Some(effect) = encoded_cache.get(parts[1]) {
                effect.clone()
            } else {
                let effect = encode_lmm_main_effect(&lookup_lmm_effect(prepared, parts[1])?, n);
                encoded_cache.insert(parts[1].to_string(), effect.clone());
                effect
            };

            build_lmm_interaction_effect(parts[0], parts[1], &lhs, &rhs, n)?
        } else if let Some(effect) = encoded_cache.get(model_term) {
            effect.clone()
        } else {
            let effect = encode_lmm_main_effect(&lookup_lmm_effect(prepared, model_term)?, n);
            encoded_cache.insert(model_term.clone(), effect.clone());
            effect
        };

        let start_col = column_data.len();
        for label in &encoded.labels {
            terms.push(label.clone());
        }
        for column in encoded.columns {
            column_data.push(column);
        }
        let end_col = column_data.len();
        if end_col > start_col {
            effect_groups.push((model_term.clone(), (start_col..end_col).collect()));
        }
    }

    let mut x = DMatrix::<f64>::zeros(n, column_data.len());
    for (col_idx, column) in column_data.iter().enumerate() {
        for (row_idx, value) in column.iter().enumerate() {
            x[(row_idx, col_idx)] = *value;
        }
    }
    let y = DVector::from_vec(prepared.y.clone());

    if x.nrows() <= x.ncols() {
        return Err(format!(
            "LMM fit error: need more observations than fixed-effect columns (n={}, p={})",
            x.nrows(),
            x.ncols()
        ));
    }

    Ok(FixedEffectDesign {
        x,
        y,
        terms,
        effect_groups,
    })
}

fn build_random_effect_design(
    prepared: &PreparedLmmData,
    grouping: &GroupingInfo,
) -> RandomEffectDesign {
    let n = prepared.y.len();
    let effects_per_group = 1 + prepared.random_effect_names.len();
    let q = grouping.grouped_rows.len() * effects_per_group;
    let mut z = DMatrix::<f64>::zeros(n, q);
    let mut effect_names = vec!["Intercept".to_string()];
    effect_names.extend(prepared.random_effect_names.iter().cloned());

    for row in 0..n {
        let base = grouping.row_to_group[row] * effects_per_group;
        z[(row, base)] = 1.0;
        for (j, value) in prepared.random_effects[row].iter().enumerate() {
            z[(row, base + 1 + j)] = *value;
        }
    }

    RandomEffectDesign {
        z,
        effect_names,
        effects_per_group,
    }
}

fn optimize_lmm(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    z: &DMatrix<f64>,
    grouped_rows: &[Vec<usize>],
    effects_per_group: usize,
    random_effect_names: Vec<String>,
    reml: bool,
) -> Result<LmmFit, String> {
    let y_mean = y.iter().sum::<f64>() / y.len() as f64;
    let y_var = y
        .iter()
        .map(|value| {
            let d = value - y_mean;
            d * d
        })
        .sum::<f64>()
        / (y.len().saturating_sub(1).max(1) as f64);
    let base_sd = (0.5 * y_var.max(1e-6)).sqrt().max(1e-3);

    let theta_len = effects_per_group * (effects_per_group + 1) / 2;
    let initial_eta = initial_eta(theta_len, effects_per_group, base_sd);
    let optimized = optimizer::nelder_mead_optimize(
        &initial_eta,
        |eta| evaluate_objective(x, y, z, grouped_rows, effects_per_group, eta, reml),
        penalty_eval,
        250,
        1e-4,
    );

    let n = x.nrows() as f64;
    let p = x.ncols() as f64;
    let param_count = (theta_len + 1) as f64 + p;
    let log_likelihood = -optimized.best_eval.objective;
    let aic = 2.0 * param_count - 2.0 * log_likelihood;
    let bic = param_count * n.ln() - 2.0 * log_likelihood;
    let residual_df = (x.nrows().saturating_sub(x.ncols())) as f64;

    if optimized.best_eval.beta.nrows() == 0 {
        return Err(
            "LMM fit error: optimizer failed to find a valid covariance parameter set".to_string(),
        );
    }

    let mut inference_objective =
        |eta: &[f64]| evaluate_objective(x, y, z, grouped_rows, effects_per_group, eta, reml);
    let satterthwaite = inference::compute_satterthwaite(
        &optimized.best_eta,
        residual_df,
        &mut inference_objective,
    );
    let denominator_df = if satterthwaite.dfs.is_empty() {
        vec![residual_df; x.ncols()]
    } else {
        satterthwaite.dfs
    };

    Ok(LmmFit {
        beta: optimized.best_eval.beta.iter().copied().collect(),
        beta_cov: optimized.best_eval.beta_cov,
        random_effect_names,
        random_effect_covariance: optimized.best_eval.random_effect_covariance,
        sigma_e2: optimized.best_eval.sigma_e2,
        log_likelihood,
        aic,
        bic,
        residual_df,
        denominator_df,
        satterthwaite_fallback_terms: satterthwaite.fallback_terms,
        iterations: optimized.iterations,
        final_step: optimized.simplex_diameter,
        converged: optimized.converged,
        objective: optimized.best_eval.objective,
        reml,
    })
}

fn initial_eta(theta_len: usize, effects_per_group: usize, base_sd: f64) -> Vec<f64> {
    let mut eta = Vec::with_capacity(theta_len + 1);
    for i in 0..effects_per_group {
        for j in 0..=i {
            if i == j {
                eta.push(base_sd.ln());
            } else {
                eta.push(0.0);
            }
        }
    }
    eta.push(base_sd.ln());
    eta
}

fn penalty_eval() -> ObjectiveEval {
    ObjectiveEval {
        objective: f64::MAX / 4.0,
        beta: DVector::zeros(0),
        beta_cov: DMatrix::zeros(0, 0),
        random_effect_covariance: DMatrix::zeros(0, 0),
        sigma_e2: f64::NAN,
    }
}

fn evaluate_objective(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    z: &DMatrix<f64>,
    grouped_rows: &[Vec<usize>],
    effects_per_group: usize,
    eta: &[f64],
    reml: bool,
) -> Result<ObjectiveEval, String> {
    let (random_effect_covariance, sigma_e2) = covariance_from_eta(eta, effects_per_group)?;
    let blocks = build_group_blocks(
        x,
        y,
        z,
        grouped_rows,
        effects_per_group,
        &random_effect_covariance,
        sigma_e2,
    )?;

    let p = x.ncols();
    let mut xt_vinv_x = DMatrix::<f64>::zeros(p, p);
    let mut xt_vinv_y = DVector::<f64>::zeros(p);
    let mut log_det_v = 0.0_f64;

    for block in &blocks {
        xt_vinv_x += block.x.transpose() * &block.sigma_inv * &block.x;
        xt_vinv_y += block.x.transpose() * &block.sigma_inv * &block.y;
        log_det_v += block.log_det;
    }

    let beta_cov = xt_vinv_x
        .clone()
        .try_inverse()
        .ok_or_else(|| "LMM fit error: failed to invert X'V^-1X".to_string())?;
    let beta = &beta_cov * xt_vinv_y;

    let mut quad_form = 0.0_f64;
    for block in &blocks {
        let residual = &block.y - &block.x * &beta;
        let value = residual.transpose() * &block.sigma_inv * residual;
        quad_form += value[(0, 0)];
    }

    let n = x.nrows() as f64;
    let p_f = x.ncols() as f64;
    let objective = if reml {
        let det_xt_vinv_x = xt_vinv_x.clone().lu().determinant();
        if !det_xt_vinv_x.is_finite() || det_xt_vinv_x <= 0.0 {
            return Err("LMM fit error: non-positive determinant in REML step".to_string());
        }
        0.5 * ((n - p_f) * (2.0 * std::f64::consts::PI).ln()
            + log_det_v
            + det_xt_vinv_x.ln()
            + quad_form)
    } else {
        0.5 * (n * (2.0 * std::f64::consts::PI).ln() + log_det_v + quad_form)
    };

    Ok(ObjectiveEval {
        objective,
        beta,
        beta_cov,
        random_effect_covariance,
        sigma_e2,
    })
}

fn covariance_from_eta(
    eta: &[f64],
    effects_per_group: usize,
) -> Result<(DMatrix<f64>, f64), String> {
    let theta_len = effects_per_group * (effects_per_group + 1) / 2;
    if eta.len() != theta_len + 1 {
        return Err("LMM fit error: invalid theta parameter length".to_string());
    }

    let mut l = DMatrix::<f64>::zeros(effects_per_group, effects_per_group);
    let mut idx = 0;
    for i in 0..effects_per_group {
        for j in 0..=i {
            l[(i, j)] = if i == j {
                eta[idx].exp().max(1e-8)
            } else {
                eta[idx]
            };
            idx += 1;
        }
    }

    let sigma_e2 = eta[theta_len].exp().max(1e-10);
    Ok((&l * l.transpose(), sigma_e2))
}

fn build_group_blocks(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    z: &DMatrix<f64>,
    grouped_rows: &[Vec<usize>],
    effects_per_group: usize,
    random_effect_covariance: &DMatrix<f64>,
    sigma_e2: f64,
) -> Result<Vec<GroupBlockEval>, String> {
    let mut blocks = Vec::with_capacity(grouped_rows.len());

    for (group_idx, rows) in grouped_rows.iter().enumerate() {
        let x_i = select_rows_matrix(x, rows);
        let y_i = select_rows_vector(y, rows);
        let z_i = select_group_block(z, rows, group_idx, effects_per_group);
        let mut sigma_i = &z_i * random_effect_covariance * z_i.transpose();
        for i in 0..sigma_i.nrows() {
            sigma_i[(i, i)] += sigma_e2;
        }

        let det = sigma_i.clone().lu().determinant();
        if !det.is_finite() || det <= 0.0 {
            return Err("LMM fit error: non-positive covariance determinant".to_string());
        }
        let sigma_inv = sigma_i
            .try_inverse()
            .ok_or_else(|| "LMM fit error: group covariance block is singular".to_string())?;

        blocks.push(GroupBlockEval {
            x: x_i,
            y: y_i,
            sigma_inv,
            log_det: det.ln(),
        });
    }

    Ok(blocks)
}

fn select_rows_matrix(matrix: &DMatrix<f64>, rows: &[usize]) -> DMatrix<f64> {
    let mut out = DMatrix::<f64>::zeros(rows.len(), matrix.ncols());
    for (i, &row) in rows.iter().enumerate() {
        for col in 0..matrix.ncols() {
            out[(i, col)] = matrix[(row, col)];
        }
    }
    out
}

fn select_rows_vector(vector: &DVector<f64>, rows: &[usize]) -> DVector<f64> {
    DVector::from_iterator(rows.len(), rows.iter().map(|&row| vector[row]))
}

fn select_group_block(
    z: &DMatrix<f64>,
    rows: &[usize],
    group_idx: usize,
    effects_per_group: usize,
) -> DMatrix<f64> {
    let mut out = DMatrix::<f64>::zeros(rows.len(), effects_per_group);
    let base = group_idx * effects_per_group;
    for (i, &row) in rows.iter().enumerate() {
        for col in 0..effects_per_group {
            out[(i, col)] = z[(row, base + col)];
        }
    }
    out
}

fn build_fixed_effect_rows(
    terms: &[String],
    beta: &[f64],
    beta_cov: &DMatrix<f64>,
    denominator_df: &[f64],
) -> Result<Vec<FixedEffectRow>, String> {
    if terms.len() != beta.len() || beta_cov.nrows() != beta.len() || beta_cov.ncols() != beta.len()
    {
        return Err("LMM fit error: fixed-effect dimensions do not match".to_string());
    }
    if denominator_df.len() != beta.len() {
        return Err("LMM fit error: denominator df dimensions do not match".to_string());
    }

    let rows = terms
        .iter()
        .enumerate()
        .map(|(i, term)| -> Result<FixedEffectRow, String> {
            let df = denominator_df[i].max(1.0);
            let t_dist = StudentsT::new(0.0, 1.0, df)
                .map_err(|e| format!("LMM fit error: failed to create t distribution: {e}"))?;
            let t_crit = t_dist.inverse_cdf(0.975);
            let variance = beta_cov[(i, i)].max(0.0);
            let std_error = variance.sqrt();
            let t_value = if std_error > 0.0 {
                beta[i] / std_error
            } else {
                0.0
            };
            let p_value = 2.0 * (1.0 - t_dist.cdf(t_value.abs()));

            Ok(FixedEffectRow {
                term: term.clone(),
                estimate: beta[i],
                std_error: Some(std_error),
                df: Some(df),
                t_value: Some(t_value),
                p_value: Some(p_value),
                ci_lower: Some(beta[i] - t_crit * std_error),
                ci_upper: Some(beta[i] + t_crit * std_error),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn build_covariance_parameter_rows(fit: &LmmFit) -> Vec<CovParamRow> {
    let mut rows = Vec::new();
    rows.push(CovParamRow {
        name: "random_intercept_variance".to_string(),
        estimate: fit.random_effect_covariance[(0, 0)],
    });

    for idx in 1..fit.random_effect_names.len() {
        rows.push(CovParamRow {
            name: format!("random_slope_variance[{}]", fit.random_effect_names[idx]),
            estimate: fit.random_effect_covariance[(idx, idx)],
        });
    }

    for i in 1..fit.random_effect_names.len() {
        for j in 0..i {
            let covariance = fit.random_effect_covariance[(i, j)];
            rows.push(CovParamRow {
                name: format!(
                    "random_effect_covariance[{},{}]",
                    fit.random_effect_names[i], fit.random_effect_names[j]
                ),
                estimate: covariance,
            });

            let denom = fit.random_effect_covariance[(i, i)].sqrt()
                * fit.random_effect_covariance[(j, j)].sqrt();
            rows.push(CovParamRow {
                name: format!(
                    "random_effect_correlation[{},{}]",
                    fit.random_effect_names[i], fit.random_effect_names[j]
                ),
                estimate: if denom > 0.0 {
                    covariance / denom
                } else {
                    f64::NAN
                },
            });
        }
    }

    rows.push(CovParamRow {
        name: "residual_variance".to_string(),
        estimate: fit.sigma_e2,
    });

    if fit.random_effect_names.len() == 1 {
        rows.push(CovParamRow {
            name: "icc".to_string(),
            estimate: fit.random_effect_covariance[(0, 0)]
                / (fit.random_effect_covariance[(0, 0)] + fit.sigma_e2),
        });
    }

    rows
}

fn build_effect_test_rows(
    effect_groups: &[(String, Vec<usize>)],
    fit: &LmmFit,
) -> Vec<EffectTestRow> {
    inference::compute_wald_effect_tests(
        &fit.beta,
        &fit.beta_cov,
        &fit.denominator_df,
        effect_groups,
    )
    .into_iter()
    .map(|row| EffectTestRow {
        effect: row.effect,
        num_df: Some(row.num_df),
        den_df: Some(row.den_df),
        f_value: Some(row.f_value),
        p_value: Some(row.p_value),
    })
    .collect()
}

fn build_fit_statistics(
    prepared: &PreparedLmmData,
    grouped_rows: &[Vec<usize>],
    fit: &LmmFit,
) -> Vec<FitStatRow> {
    let mut rows = vec![
        FitStatRow {
            metric: if fit.reml {
                "restricted_log_likelihood"
            } else {
                "log_likelihood"
            }
            .to_string(),
            value: fit.log_likelihood,
        },
        FitStatRow {
            metric: "aic".to_string(),
            value: fit.aic,
        },
        FitStatRow {
            metric: "bic".to_string(),
            value: fit.bic,
        },
        FitStatRow {
            metric: "residual_df".to_string(),
            value: fit.residual_df,
        },
        FitStatRow {
            metric: "satterthwaite_fallback_terms".to_string(),
            value: fit.satterthwaite_fallback_terms as f64,
        },
        FitStatRow {
            metric: "optimizer_iterations".to_string(),
            value: fit.iterations as f64,
        },
        FitStatRow {
            metric: "optimizer_final_step".to_string(),
            value: fit.final_step,
        },
        FitStatRow {
            metric: "optimizer_objective".to_string(),
            value: fit.objective,
        },
        FitStatRow {
            metric: "converged".to_string(),
            value: if fit.converged { 1.0 } else { 0.0 },
        },
        FitStatRow {
            metric: "n_groups".to_string(),
            value: grouped_rows.len() as f64,
        },
        FitStatRow {
            metric: "mean_group_size".to_string(),
            value: prepared.n_used_rows as f64 / grouped_rows.len() as f64,
        },
        FitStatRow {
            metric: "min_group_size".to_string(),
            value: grouped_rows
                .iter()
                .map(|rows| rows.len())
                .min()
                .unwrap_or(0) as f64,
        },
        FitStatRow {
            metric: "max_group_size".to_string(),
            value: grouped_rows
                .iter()
                .map(|rows| rows.len())
                .max()
                .unwrap_or(0) as f64,
        },
        FitStatRow {
            metric: "random_effects_per_group".to_string(),
            value: fit.random_effect_names.len() as f64,
        },
        FitStatRow {
            metric: "residual_variance".to_string(),
            value: fit.sigma_e2,
        },
    ];

    for idx in 0..fit.random_effect_names.len() {
        rows.push(FitStatRow {
            metric: format!("random_effect_diag[{}]", fit.random_effect_names[idx]),
            value: fit.random_effect_covariance[(idx, idx)],
        });
    }

    if fit.random_effect_names.len() == 1 {
        rows.push(FitStatRow {
            metric: "icc".to_string(),
            value: fit.random_effect_covariance[(0, 0)]
                / (fit.random_effect_covariance[(0, 0)] + fit.sigma_e2),
        });
        rows.push(FitStatRow {
            metric: "total_variance".to_string(),
            value: fit.random_effect_covariance[(0, 0)] + fit.sigma_e2,
        });
    }

    rows
}

fn build_lmm_warnings(fit: &LmmFit) -> Vec<String> {
    let mut warnings = Vec::new();

    if !fit.converged {
        warnings.push(
            "LMM optimizer stopped before reaching the convergence threshold; inspect results carefully"
                .to_string(),
        );
    }

    for idx in 0..fit.random_effect_names.len() {
        if fit.random_effect_covariance[(idx, idx)] < 1e-8 {
            warnings.push(format!(
                "Estimated random-effect variance for '{}' is near zero; the model may be close to a simpler random-effects structure",
                fit.random_effect_names[idx]
            ));
        }
    }

    if fit.sigma_e2 < 1e-8 {
        warnings.push(
            "Estimated residual variance is near zero; the model may be overfit or numerically unstable"
                .to_string(),
        );
    }

    if fit.satterthwaite_fallback_terms > 0 {
        warnings.push(format!(
            "Satterthwaite approximation fell back to residual df for {} fixed-effect term(s)",
            fit.satterthwaite_fallback_terms
        ));
    }

    warnings
}

fn build_lmm_summary(prepared: &PreparedLmmData, terms: &[String], fit: &LmmFit) -> String {
    let random_effect_summary = fit
        .random_effect_names
        .iter()
        .enumerate()
        .map(|(idx, name)| format!("{name} var={:.6}", fit.random_effect_covariance[(idx, idx)]))
        .collect::<Vec<_>>()
        .join(", ");

    format!(
        "LMM v2 (generic random-effects block) {}.\nObservations used: {}\nFixed-effect terms: {}\nRandom effects per group: {}\n{}\nResidual variance: {:.6}\n{}: {:.6}\nOptimizer iterations: {}\nFinal step size: {:.6}",
        if fit.converged {
            "converged"
        } else {
            "reached iteration/step limit"
        },
        prepared.n_used_rows,
        terms.len(),
        fit.random_effect_names.len(),
        random_effect_summary,
        fit.sigma_e2,
        if fit.reml {
            "Restricted log-likelihood"
        } else {
            "Log-likelihood"
        },
        fit.log_likelihood,
        fit.iterations,
        fit.final_step
    )
}
