use std::collections::{BTreeSet, HashMap};

use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, StudentsT};

use crate::mixed_effects::inference::{self, SatterthwaiteEval};
use crate::mixed_effects::optimizer::{self, ObjectiveValue};
use crate::mixed_effects::output::{
    build_mmrm_result, missing_rows_warning, unsupported_feature_warning,
};
use crate::mixed_effects::preprocess::{PreparedFixedEffect, PreparedMmrmData};
use crate::mixed_effects::types::{
    CovParamRow, CovarianceMatrixDisplay, CovarianceType, EffectTestRow, EstimandDfWorkspace,
    FitStatRow, FixedEffectRow, MmrmConfig, ModelResult,
};

pub fn fit_mmrm(prepared: PreparedMmrmData, config: &MmrmConfig) -> Result<ModelResult, String> {
    validate_mmrm_data(&prepared)?;

    let requested_covariance = config.covariance.clone().unwrap_or(CovarianceType::Cs);
    let covariance_model = select_supported_covariance(&requested_covariance);
    let formula = build_mmrm_formula(config, covariance_model, &prepared.model_terms);
    let subject_rows = build_grouped_rows(&prepared.subject);
    let visit_levels = collect_levels(&prepared.visit);
    let visit_index = build_level_index(&visit_levels);
    let visit_index_by_row = prepared
        .visit
        .iter()
        .map(|visit| visit_index[visit.as_str()])
        .collect::<Vec<_>>();
    let design = build_mmrm_fixed_effect_design(&prepared, config, &prepared.model_terms)?;
    let fit = optimize_mmrm(
        &design.x,
        &design.y,
        &subject_rows,
        &visit_index_by_row,
        &visit_levels,
        covariance_model,
        config.reml.unwrap_or(true),
    )?;

    let mut warnings = Vec::new();
    if let Some(warning) = missing_rows_warning(prepared.n_total_rows, prepared.n_used_rows) {
        warnings.push(warning);
    }
    if !matches!(
        requested_covariance,
        CovarianceType::Cs | CovarianceType::Ar1 | CovarianceType::Un
    ) {
        warnings.push(unsupported_feature_warning(
            "Requested covariance structure; MMRM currently supports only CS, AR1, and UN",
        ));
    }
    warnings.extend(build_mmrm_warnings(&fit));

    let fixed_effects =
        build_fixed_effect_rows(&design.terms, &fit.beta, &fit.beta_cov, &fit.denominator_df)?;
    let effect_tests = build_effect_test_rows(&design.effect_groups, &fit);
    let covariance_parameters = build_covariance_parameter_rows(&fit, &visit_levels);
    let fit_statistics = build_fit_statistics(&prepared, &subject_rows, &fit);

    Ok(build_mmrm_result(
        formula,
        prepared.n_used_rows,
        subject_rows.len(),
        fixed_effects,
        effect_tests,
        covariance_parameters,
        Some(build_covariance_matrix_display(
            &fit.covariance_matrix,
            &visit_levels,
        )),
        design.terms.clone(),
        fit.beta.clone(),
        dmatrix_to_rows(&fit.beta_cov),
        fit.denominator_df.clone(),
        fit.estimand_df_workspace.clone(),
        fit_statistics,
        warnings,
        Some(build_mmrm_summary(&prepared, &prepared.model_terms, &fit)),
    ))
}

fn dmatrix_to_rows(matrix: &DMatrix<f64>) -> Vec<Vec<f64>> {
    (0..matrix.nrows())
        .map(|row| {
            (0..matrix.ncols())
                .map(|column| matrix[(row, column)])
                .collect()
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SupportedCovariance {
    Cs,
    Ar1,
    Un,
}

struct MmrmDesign {
    x: DMatrix<f64>,
    y: DVector<f64>,
    terms: Vec<String>,
    effect_groups: Vec<(String, Vec<usize>)>,
}

#[derive(Clone)]
struct EncodedEffect {
    labels: Vec<String>,
    columns: Vec<Vec<f64>>,
}

struct MmrmFit {
    beta: Vec<f64>,
    beta_cov: DMatrix<f64>,
    covariance_model: SupportedCovariance,
    covariance_matrix: DMatrix<f64>,
    log_likelihood: f64,
    aic: f64,
    bic: f64,
    residual_df: f64,
    denominator_df: Vec<f64>,
    estimand_df_workspace: Option<EstimandDfWorkspace>,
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
    covariance_matrix: DMatrix<f64>,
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

fn validate_mmrm_data(prepared: &PreparedMmrmData) -> Result<(), String> {
    if prepared.y.len() < 6 {
        return Err("MMRM fit error: at least 6 complete observations are required".to_string());
    }

    if prepared.subject.iter().collect::<BTreeSet<_>>().len() < 2 {
        return Err("MMRM fit error: at least 2 subjects are required".to_string());
    }

    if prepared.visit.iter().collect::<BTreeSet<_>>().len() < 2 {
        return Err("MMRM fit error: at least 2 visit levels are required".to_string());
    }

    Ok(())
}

fn select_supported_covariance(covariance: &CovarianceType) -> SupportedCovariance {
    match covariance {
        CovarianceType::Cs => SupportedCovariance::Cs,
        CovarianceType::Ar1 => SupportedCovariance::Ar1,
        CovarianceType::Un => SupportedCovariance::Un,
        CovarianceType::Toep => SupportedCovariance::Cs,
    }
}

fn build_mmrm_formula(
    config: &MmrmConfig,
    _covariance_model: SupportedCovariance,
    fixed_terms: &[String],
) -> String {
    format!(
        "{} ~ {} + ({} | {})",
        config.response,
        fixed_terms.join(" + "),
        config.visit,
        config.subject
    )
}

fn build_grouped_rows(subjects: &[String]) -> Vec<Vec<usize>> {
    let mut grouped = Vec::<Vec<usize>>::new();
    let mut index = HashMap::<&str, usize>::new();

    for (row, subject) in subjects.iter().enumerate() {
        if let Some(pos) = index.get(subject.as_str()) {
            grouped[*pos].push(row);
        } else {
            let pos = grouped.len();
            grouped.push(vec![row]);
            index.insert(subject.as_str(), pos);
        }
    }

    grouped
}

fn collect_levels(values: &[String]) -> Vec<String> {
    let mut levels = Vec::new();
    for value in values {
        if !levels.iter().any(|level| level == value) {
            levels.push(value.clone());
        }
    }
    levels
}

fn build_level_index(levels: &[String]) -> HashMap<&str, usize> {
    let mut map = HashMap::new();
    for (i, level) in levels.iter().enumerate() {
        map.insert(level.as_str(), i);
    }
    map
}

fn lookup_mmrm_effect<'a>(
    prepared: &'a PreparedMmrmData,
    config: &MmrmConfig,
    name: &str,
) -> Result<PreparedFixedEffect, String> {
    if name == config.visit {
        return Ok(PreparedFixedEffect::Categorical {
            name: name.to_string(),
            values: prepared.visit.clone(),
        });
    }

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
        .ok_or_else(|| format!("MMRM design error: term variable not found: {name}"))
}

fn encode_mmrm_main_effect(effect: &PreparedFixedEffect, n: usize) -> EncodedEffect {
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

fn build_mmrm_interaction_effect(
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
            "MMRM design error: interaction '{lhs_name}:{rhs_name}' produced no columns"
        ));
    }

    Ok(EncodedEffect { labels, columns })
}

fn build_mmrm_fixed_effect_design(
    prepared: &PreparedMmrmData,
    config: &MmrmConfig,
    model_terms: &[String],
) -> Result<MmrmDesign, String> {
    let n = prepared.y.len();
    let mut column_data = vec![vec![1.0; n]];
    let mut terms = vec!["Intercept".to_string()];
    let mut effect_groups = Vec::new();
    let mut encoded_cache = HashMap::<String, EncodedEffect>::new();

    for model_term in model_terms {
        let encoded = if model_term.contains(':') {
            let parts = model_term
                .split(':')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() != 2 {
                return Err(format!(
                    "MMRM design error: only two-way interactions are supported, got '{model_term}'"
                ));
            }

            let lhs = if let Some(effect) = encoded_cache.get(parts[0]) {
                effect.clone()
            } else {
                let effect =
                    encode_mmrm_main_effect(&lookup_mmrm_effect(prepared, config, parts[0])?, n);
                encoded_cache.insert(parts[0].to_string(), effect.clone());
                effect
            };
            let rhs = if let Some(effect) = encoded_cache.get(parts[1]) {
                effect.clone()
            } else {
                let effect =
                    encode_mmrm_main_effect(&lookup_mmrm_effect(prepared, config, parts[1])?, n);
                encoded_cache.insert(parts[1].to_string(), effect.clone());
                effect
            };

            build_mmrm_interaction_effect(parts[0], parts[1], &lhs, &rhs, n)?
        } else {
            if let Some(effect) = encoded_cache.get(model_term) {
                effect.clone()
            } else {
                let effect =
                    encode_mmrm_main_effect(&lookup_mmrm_effect(prepared, config, model_term)?, n);
                encoded_cache.insert(model_term.clone(), effect.clone());
                effect
            }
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

    let total_cols = column_data.len();
    let mut x = DMatrix::<f64>::zeros(n, total_cols);
    for (col_idx, column) in column_data.iter().enumerate() {
        for (row_idx, value) in column.iter().enumerate() {
            x[(row_idx, col_idx)] = *value;
        }
    }

    if x.nrows() <= x.ncols() {
        return Err(format!(
            "MMRM fit error: need more observations than fixed-effect columns (n={}, p={})",
            x.nrows(),
            x.ncols()
        ));
    }

    Ok(MmrmDesign {
        x,
        y: DVector::from_vec(prepared.y.clone()),
        terms,
        effect_groups,
    })
}

fn optimize_mmrm(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    subject_rows: &[Vec<usize>],
    visit_index_by_row: &[usize],
    visit_levels: &[String],
    covariance_model: SupportedCovariance,
    reml: bool,
) -> Result<MmrmFit, String> {
    let y_mean = y.iter().sum::<f64>() / y.len() as f64;
    let y_var = y
        .iter()
        .map(|value| {
            let d = value - y_mean;
            d * d
        })
        .sum::<f64>()
        / (y.len().saturating_sub(1).max(1) as f64);
    let base_var = y_var.max(1e-6);

    let empirical_covariance = estimate_empirical_visit_covariance(
        y,
        subject_rows,
        visit_index_by_row,
        visit_levels.len(),
    );
    let initial_eta = initial_eta(
        covariance_model,
        visit_levels.len(),
        base_var,
        empirical_covariance.as_ref(),
    );
    let restart_etas = build_restart_etas(covariance_model, &initial_eta, base_var);
    let mut best_optimized = None;
    let mut total_iterations = 0usize;

    for restart_eta in restart_etas {
        let optimized = if matches!(covariance_model, SupportedCovariance::Un) {
            optimizer::bfgs_optimize(
                &restart_eta,
                |eta| {
                    evaluate_mmrm_objective(
                        x,
                        y,
                        subject_rows,
                        visit_index_by_row,
                        visit_levels.len(),
                        covariance_model,
                        eta,
                        reml,
                    )
                },
                penalty_eval,
                160,
                1e-4,
            )
        } else {
            optimizer::nelder_mead_optimize(
                &restart_eta,
                |eta| {
                    evaluate_mmrm_objective(
                        x,
                        y,
                        subject_rows,
                        visit_index_by_row,
                        visit_levels.len(),
                        covariance_model,
                        eta,
                        reml,
                    )
                },
                penalty_eval,
                220,
                1e-4,
            )
        };
        total_iterations += optimized.iterations;

        let replace_best = best_optimized
            .as_ref()
            .map(|current: &optimizer::NelderMeadResult<ObjectiveEval>| {
                optimized.best_eval.objective < current.best_eval.objective
            })
            .unwrap_or(true);
        if replace_best {
            best_optimized = Some(optimized);
        }
    }

    let mut optimized = best_optimized
        .ok_or_else(|| "MMRM fit error: optimizer failed to evaluate any restart".to_string())?;
    optimized.iterations = total_iterations;

    if optimized.best_eval.beta.nrows() == 0 {
        return Err(
            "MMRM fit error: optimizer failed to find a valid covariance parameter set".to_string(),
        );
    }

    let covariance_matrix = optimized.best_eval.covariance_matrix.clone();
    let param_count =
        covariance_parameter_count(covariance_model, visit_levels.len()) as f64 + x.ncols() as f64;
    let n = x.nrows() as f64;
    let log_likelihood = -optimized.best_eval.objective;
    let aic = 2.0 * param_count - 2.0 * log_likelihood;
    let bic = param_count * n.ln() - 2.0 * log_likelihood;
    let residual_df = (x.nrows().saturating_sub(x.ncols())) as f64;

    let mut inference_objective = |eta: &[f64]| {
        evaluate_mmrm_objective(
            x,
            y,
            subject_rows,
            visit_index_by_row,
            visit_levels.len(),
            covariance_model,
            eta,
            reml,
        )
    };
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
    let estimand_df_workspace = satterthwaite
        .workspace
        .as_ref()
        .map(estimation_workspace_to_contract);

    Ok(MmrmFit {
        beta: optimized.best_eval.beta.iter().copied().collect(),
        beta_cov: optimized.best_eval.beta_cov,
        covariance_model,
        covariance_matrix,
        log_likelihood,
        aic,
        bic,
        residual_df,
        denominator_df,
        estimand_df_workspace,
        satterthwaite_fallback_terms: satterthwaite.fallback_terms,
        iterations: optimized.iterations,
        final_step: optimized.simplex_diameter,
        converged: optimized.converged,
        objective: optimized.best_eval.objective,
        reml,
    })
}

fn estimation_workspace_to_contract(
    workspace: &inference::SatterthwaiteWorkspace,
) -> EstimandDfWorkspace {
    EstimandDfWorkspace {
        parameter_covariance: dmatrix_to_rows(&workspace.parameter_covariance),
        beta_covariance_gradients: workspace
            .beta_covariance_gradients
            .iter()
            .map(dmatrix_to_rows)
            .collect(),
        residual_df: workspace.residual_df,
    }
}

fn build_restart_etas(
    covariance_model: SupportedCovariance,
    initial_eta: &[f64],
    base_var: f64,
) -> Vec<Vec<f64>> {
    if !matches!(covariance_model, SupportedCovariance::Un) {
        return vec![initial_eta.to_vec()];
    }

    let log_scale = base_var.max(1e-6).ln();
    let mut restarts = vec![initial_eta.to_vec()];

    let mut diag_up = initial_eta.to_vec();
    for (idx, value) in diag_up.iter_mut().enumerate() {
        if is_un_diagonal_eta_index(idx) {
            *value += 0.25;
        }
    }
    restarts.push(diag_up);

    let mut diag_down = initial_eta.to_vec();
    for (idx, value) in diag_down.iter_mut().enumerate() {
        if is_un_diagonal_eta_index(idx) {
            *value -= 0.25;
        }
    }
    restarts.push(diag_down);

    let mut off_diag_pos = initial_eta.to_vec();
    for (idx, value) in off_diag_pos.iter_mut().enumerate() {
        if !is_un_diagonal_eta_index(idx) {
            *value += 0.15 * (1.0 + log_scale.abs().min(2.0));
        }
    }
    restarts.push(off_diag_pos);

    let mut off_diag_neg = initial_eta.to_vec();
    for (idx, value) in off_diag_neg.iter_mut().enumerate() {
        if !is_un_diagonal_eta_index(idx) {
            *value -= 0.15 * (1.0 + log_scale.abs().min(2.0));
        }
    }
    restarts.push(off_diag_neg);

    let mut mixed = initial_eta.to_vec();
    for (idx, value) in mixed.iter_mut().enumerate() {
        if is_un_diagonal_eta_index(idx) {
            *value += 0.15;
        } else {
            *value *= 0.5;
        }
    }
    restarts.push(mixed);

    restarts
}

fn is_un_diagonal_eta_index(idx: usize) -> bool {
    let mut triangular = 0usize;
    let mut step = 1usize;
    while triangular <= idx {
        if triangular == idx {
            return true;
        }
        triangular += step;
        step += 1;
    }
    false
}

fn initial_eta(
    covariance_model: SupportedCovariance,
    n_visits: usize,
    base_var: f64,
    empirical_covariance: Option<&DMatrix<f64>>,
) -> Vec<f64> {
    match covariance_model {
        SupportedCovariance::Cs => {
            if let Some(covariance) = empirical_covariance {
                let variance = average_diagonal(covariance).max(1e-6);
                let off_diagonal = average_off_diagonal(covariance);
                let between = off_diagonal.max(1e-6);
                let within = (variance - between).max(1e-6);
                vec![between.ln(), within.ln()]
            } else {
                vec![(0.5 * base_var).ln(), (0.5 * base_var).ln()]
            }
        }
        SupportedCovariance::Ar1 => {
            if let Some(covariance) = empirical_covariance {
                let variance = average_diagonal(covariance).max(1e-6);
                let rho = if covariance.nrows() >= 2 && variance > 0.0 {
                    (average_adjacent_off_diagonal(covariance) / variance).clamp(-0.95, 0.95)
                } else {
                    0.0
                };
                vec![variance.ln(), rho.atanh()]
            } else {
                vec![base_var.ln(), 0.0]
            }
        }
        SupportedCovariance::Un => {
            if let Some(covariance) = empirical_covariance {
                if let Some(stabilized) = stabilize_positive_definite(covariance.clone()) {
                    if let Some(cholesky) = stabilized.cholesky() {
                        let l = cholesky.l();
                        let mut eta = Vec::new();
                        for i in 0..n_visits {
                            eta.push(l[(i, i)].max(1e-8).ln());
                            for j in 0..i {
                                eta.push(l[(i, j)]);
                            }
                        }
                        return eta;
                    }
                }
            }

            let mut eta = Vec::new();
            for i in 0..n_visits {
                eta.push((0.5 * base_var).ln());
                for _ in 0..i {
                    eta.push(0.0);
                }
            }
            eta
        }
    }
}

fn estimate_empirical_visit_covariance(
    y: &DVector<f64>,
    subject_rows: &[Vec<usize>],
    visit_index_by_row: &[usize],
    n_visits: usize,
) -> Option<DMatrix<f64>> {
    if n_visits == 0 {
        return None;
    }

    let mut visit_sum = vec![0.0; n_visits];
    let mut visit_count = vec![0usize; n_visits];
    for row in 0..y.nrows() {
        let visit = visit_index_by_row[row];
        visit_sum[visit] += y[row];
        visit_count[visit] += 1;
    }

    let visit_mean = visit_sum
        .iter()
        .zip(visit_count.iter())
        .map(|(sum, count)| {
            if *count > 0 {
                *sum / *count as f64
            } else {
                0.0
            }
        })
        .collect::<Vec<_>>();

    let mut covariance = DMatrix::<f64>::zeros(n_visits, n_visits);
    let mut pair_count = DMatrix::<f64>::zeros(n_visits, n_visits);

    for rows in subject_rows {
        let mut residual_by_visit = vec![None; n_visits];
        for &row in rows {
            let visit = visit_index_by_row[row];
            residual_by_visit[visit] = Some(y[row] - visit_mean[visit]);
        }

        for i in 0..n_visits {
            let Some(residual_i) = residual_by_visit[i] else {
                continue;
            };
            for j in 0..n_visits {
                let Some(residual_j) = residual_by_visit[j] else {
                    continue;
                };
                covariance[(i, j)] += residual_i * residual_j;
                pair_count[(i, j)] += 1.0;
            }
        }
    }

    for i in 0..n_visits {
        for j in 0..n_visits {
            let count = pair_count[(i, j)];
            if count > 1.0 {
                covariance[(i, j)] /= count - 1.0;
            } else if i == j {
                covariance[(i, j)] = base_variance_fallback(&visit_count, i);
            } else {
                covariance[(i, j)] = 0.0;
            }
        }
    }

    Some(symmetrize(covariance))
}

fn base_variance_fallback(visit_count: &[usize], visit_idx: usize) -> f64 {
    if visit_count.get(visit_idx).copied().unwrap_or(0) > 1 {
        1.0
    } else {
        1e-3
    }
}

fn symmetrize(matrix: DMatrix<f64>) -> DMatrix<f64> {
    let n = matrix.nrows();
    let mut out = matrix;
    for i in 0..n {
        for j in 0..i {
            let mean = 0.5 * (out[(i, j)] + out[(j, i)]);
            out[(i, j)] = mean;
            out[(j, i)] = mean;
        }
    }
    out
}

fn stabilize_positive_definite(mut matrix: DMatrix<f64>) -> Option<DMatrix<f64>> {
    for i in 0..matrix.nrows() {
        matrix[(i, i)] = matrix[(i, i)].max(1e-6);
    }

    for ridge in [0.0_f64, 1e-8, 1e-6, 1e-4, 1e-2, 1e-1] {
        let mut candidate = matrix.clone();
        if ridge > 0.0 {
            for i in 0..candidate.nrows() {
                candidate[(i, i)] += ridge;
            }
        }
        if candidate.clone().cholesky().is_some() {
            return Some(candidate);
        }
    }
    None
}

fn average_diagonal(matrix: &DMatrix<f64>) -> f64 {
    if matrix.nrows() == 0 {
        return 0.0;
    }
    (0..matrix.nrows()).map(|i| matrix[(i, i)]).sum::<f64>() / matrix.nrows() as f64
}

fn average_adjacent_off_diagonal(matrix: &DMatrix<f64>) -> f64 {
    if matrix.nrows() < 2 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut count = 0.0;
    for i in 0..(matrix.nrows() - 1) {
        sum += matrix[(i, i + 1)];
        count += 1.0;
    }
    sum / count
}

fn covariance_parameter_count(covariance_model: SupportedCovariance, n_visits: usize) -> usize {
    match covariance_model {
        SupportedCovariance::Cs => 2,
        SupportedCovariance::Ar1 => 2,
        SupportedCovariance::Un => n_visits * (n_visits + 1) / 2,
    }
}

fn build_covariance_matrix(
    covariance_model: SupportedCovariance,
    n_visits: usize,
    eta: &[f64],
) -> Result<DMatrix<f64>, String> {
    match covariance_model {
        SupportedCovariance::Cs => {
            if eta.len() != 2 {
                return Err(
                    "MMRM fit error: CS covariance requires exactly 2 parameters".to_string(),
                );
            }
            let sigma_subject2 = eta[0].exp().max(1e-10);
            let sigma_residual2 = eta[1].exp().max(1e-10);
            let mut sigma = DMatrix::<f64>::from_element(n_visits, n_visits, sigma_subject2);
            for i in 0..n_visits {
                sigma[(i, i)] += sigma_residual2;
            }
            Ok(sigma)
        }
        SupportedCovariance::Ar1 => {
            if eta.len() != 2 {
                return Err(
                    "MMRM fit error: AR1 covariance requires exactly 2 parameters".to_string(),
                );
            }
            let sigma2 = eta[0].exp().max(1e-10);
            let rho = eta[1].tanh();
            let mut sigma = DMatrix::<f64>::zeros(n_visits, n_visits);
            for i in 0..n_visits {
                for j in 0..n_visits {
                    let lag = (i as isize - j as isize).unsigned_abs() as i32;
                    sigma[(i, j)] = sigma2 * rho.powi(lag);
                }
            }
            Ok(sigma)
        }
        SupportedCovariance::Un => {
            let expected = n_visits * (n_visits + 1) / 2;
            if eta.len() != expected {
                return Err("MMRM fit error: UN covariance parameter length is invalid".to_string());
            }

            let mut l = DMatrix::<f64>::zeros(n_visits, n_visits);
            let mut k = 0;
            for i in 0..n_visits {
                l[(i, i)] = eta[k].exp().max(1e-8);
                k += 1;
                for j in 0..i {
                    l[(i, j)] = eta[k];
                    k += 1;
                }
            }
            Ok(&l * l.transpose())
        }
    }
}

fn evaluate_mmrm_objective(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    subject_rows: &[Vec<usize>],
    visit_index_by_row: &[usize],
    n_visits: usize,
    covariance_model: SupportedCovariance,
    eta: &[f64],
    reml: bool,
) -> Result<ObjectiveEval, String> {
    let covariance_matrix = build_covariance_matrix(covariance_model, n_visits, eta)?;
    let p = x.ncols();
    let mut xt_vinv_x = DMatrix::<f64>::zeros(p, p);
    let mut xt_vinv_y = DVector::<f64>::zeros(p);
    let mut log_det_v = 0.0_f64;

    for rows in subject_rows {
        let (x_i, y_i, sigma_i) = subject_block(x, y, rows, visit_index_by_row, &covariance_matrix);
        let sigma_chol = sigma_i
            .clone()
            .cholesky()
            .ok_or_else(|| "MMRM fit error: subject covariance block is singular".to_string())?;
        let sigma_inv_x = sigma_chol.solve(&x_i);
        let sigma_inv_y = sigma_chol.solve(&y_i);

        xt_vinv_x += x_i.transpose() * &sigma_inv_x;
        xt_vinv_y += x_i.transpose() * sigma_inv_y;
        log_det_v += log_det_from_cholesky(&sigma_chol)?;
    }

    let xt_vinv_x_chol = xt_vinv_x
        .clone()
        .cholesky()
        .ok_or_else(|| "MMRM fit error: failed to factorize X'V^-1X".to_string())?;
    let beta = xt_vinv_x_chol.solve(&xt_vinv_y);
    let beta_cov = xt_vinv_x_chol.inverse();

    let mut quad_form = 0.0_f64;
    for rows in subject_rows {
        let (x_i, y_i, sigma_i) = subject_block(x, y, rows, visit_index_by_row, &covariance_matrix);
        let sigma_chol = sigma_i
            .clone()
            .cholesky()
            .ok_or_else(|| "MMRM fit error: subject covariance block is singular".to_string())?;
        let residual_i = y_i - x_i * &beta;
        let sigma_inv_residual = sigma_chol.solve(&residual_i);
        let value = residual_i.transpose() * sigma_inv_residual;
        quad_form += value[(0, 0)];
    }

    let n = x.nrows() as f64;
    let p_f = x.ncols() as f64;
    let objective = if reml {
        0.5 * ((n - p_f) * (2.0 * std::f64::consts::PI).ln()
            + log_det_v
            + log_det_from_cholesky(&xt_vinv_x_chol)?
            + quad_form)
    } else {
        0.5 * (n * (2.0 * std::f64::consts::PI).ln() + log_det_v + quad_form)
    };

    Ok(ObjectiveEval {
        objective,
        beta,
        beta_cov,
        covariance_matrix,
    })
}

fn log_det_from_cholesky(
    cholesky: &nalgebra::linalg::Cholesky<f64, nalgebra::Dyn>,
) -> Result<f64, String> {
    let log_det = cholesky
        .l()
        .diagonal()
        .iter()
        .try_fold(0.0_f64, |acc, diagonal| {
            if !diagonal.is_finite() || *diagonal <= 0.0 {
                Err("MMRM fit error: non-positive covariance determinant".to_string())
            } else {
                Ok(acc + 2.0 * diagonal.ln())
            }
        })?;
    Ok(log_det)
}

fn penalty_eval() -> ObjectiveEval {
    ObjectiveEval {
        objective: f64::MAX / 4.0,
        beta: DVector::zeros(0),
        beta_cov: DMatrix::zeros(0, 0),
        covariance_matrix: DMatrix::zeros(0, 0),
    }
}

fn subject_block(
    x: &DMatrix<f64>,
    y: &DVector<f64>,
    rows: &[usize],
    visit_index_by_row: &[usize],
    covariance_matrix: &DMatrix<f64>,
) -> (DMatrix<f64>, DVector<f64>, DMatrix<f64>) {
    let m = rows.len();
    let p = x.ncols();
    let mut x_i = DMatrix::<f64>::zeros(m, p);
    let mut y_i = DVector::<f64>::zeros(m);
    let mut sigma_i = DMatrix::<f64>::zeros(m, m);

    for (local_i, &row_i) in rows.iter().enumerate() {
        y_i[local_i] = y[row_i];
        for col in 0..p {
            x_i[(local_i, col)] = x[(row_i, col)];
        }

        for (local_j, &row_j) in rows.iter().enumerate() {
            sigma_i[(local_i, local_j)] =
                covariance_matrix[(visit_index_by_row[row_i], visit_index_by_row[row_j])];
        }
    }

    (x_i, y_i, sigma_i)
}

fn build_fixed_effect_rows(
    terms: &[String],
    beta: &[f64],
    beta_cov: &DMatrix<f64>,
    denominator_df: &[f64],
) -> Result<Vec<FixedEffectRow>, String> {
    if terms.len() != beta.len() || beta_cov.nrows() != beta.len() || beta_cov.ncols() != beta.len()
    {
        return Err("MMRM fit error: fixed-effect dimensions do not match".to_string());
    }
    if denominator_df.len() != beta.len() {
        return Err("MMRM fit error: denominator df dimensions do not match".to_string());
    }

    let rows = terms
        .iter()
        .enumerate()
        .map(|(i, term)| -> Result<FixedEffectRow, String> {
            let df = denominator_df[i].max(1.0);
            let t_dist = StudentsT::new(0.0, 1.0, df)
                .map_err(|e| format!("MMRM fit error: failed to create t distribution: {e}"))?;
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

fn build_covariance_parameter_rows(fit: &MmrmFit, visit_levels: &[String]) -> Vec<CovParamRow> {
    match fit.covariance_model {
        SupportedCovariance::Cs => {
            let sigma_subject2 = average_off_diagonal(&fit.covariance_matrix).max(0.0);
            let sigma_residual2 = (fit.covariance_matrix[(0, 0)] - sigma_subject2).max(0.0);
            let correlation = sigma_subject2 / (sigma_subject2 + sigma_residual2);
            vec![
                CovParamRow {
                    name: "cs_between_subject_variance".to_string(),
                    estimate: sigma_subject2,
                },
                CovParamRow {
                    name: "cs_within_subject_variance".to_string(),
                    estimate: sigma_residual2,
                },
                CovParamRow {
                    name: "cs_correlation".to_string(),
                    estimate: correlation,
                },
            ]
        }
        SupportedCovariance::Ar1 => {
            let variance = fit.covariance_matrix[(0, 0)].max(0.0);
            let rho = if fit.covariance_matrix.nrows() >= 2 && variance > 0.0 {
                fit.covariance_matrix[(0, 1)] / variance
            } else {
                0.0
            };
            vec![
                CovParamRow {
                    name: "ar1_variance".to_string(),
                    estimate: variance,
                },
                CovParamRow {
                    name: "ar1_rho".to_string(),
                    estimate: rho,
                },
            ]
        }
        SupportedCovariance::Un => {
            let mut rows = Vec::new();
            for i in 0..visit_levels.len() {
                for j in 0..=i {
                    rows.push(CovParamRow {
                        name: format!("un[{},{}]", visit_levels[i], visit_levels[j]),
                        estimate: fit.covariance_matrix[(i, j)],
                    });
                }
            }
            rows
        }
    }
}

fn build_covariance_matrix_display(
    covariance_matrix: &DMatrix<f64>,
    visit_levels: &[String],
) -> CovarianceMatrixDisplay {
    let values = (0..covariance_matrix.nrows())
        .map(|i| {
            (0..covariance_matrix.ncols())
                .map(|j| covariance_matrix[(i, j)])
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    CovarianceMatrixDisplay {
        labels: visit_levels.to_vec(),
        values,
    }
}

fn build_effect_test_rows(
    effect_groups: &[(String, Vec<usize>)],
    fit: &MmrmFit,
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

fn average_off_diagonal(matrix: &DMatrix<f64>) -> f64 {
    if matrix.nrows() < 2 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut count = 0.0;
    for i in 0..matrix.nrows() {
        for j in 0..matrix.ncols() {
            if i != j {
                sum += matrix[(i, j)];
                count += 1.0;
            }
        }
    }
    sum / count
}

fn build_fit_statistics(
    prepared: &PreparedMmrmData,
    subject_rows: &[Vec<usize>],
    fit: &MmrmFit,
) -> Vec<FitStatRow> {
    let correlation = match fit.covariance_model {
        SupportedCovariance::Cs => {
            let sigma_subject2 = average_off_diagonal(&fit.covariance_matrix).max(0.0);
            let sigma_residual2 = (fit.covariance_matrix[(0, 0)] - sigma_subject2).max(0.0);
            sigma_subject2 / (sigma_subject2 + sigma_residual2)
        }
        SupportedCovariance::Ar1 => {
            let variance = fit.covariance_matrix[(0, 0)].max(0.0);
            if fit.covariance_matrix.nrows() >= 2 && variance > 0.0 {
                fit.covariance_matrix[(0, 1)] / variance
            } else {
                f64::NAN
            }
        }
        SupportedCovariance::Un => f64::NAN,
    };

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
            metric: "n_subjects".to_string(),
            value: subject_rows.len() as f64,
        },
        FitStatRow {
            metric: "mean_subject_visits".to_string(),
            value: prepared.n_used_rows as f64 / subject_rows.len() as f64,
        },
        FitStatRow {
            metric: "min_subject_visits".to_string(),
            value: subject_rows
                .iter()
                .map(|rows| rows.len())
                .min()
                .unwrap_or(0) as f64,
        },
        FitStatRow {
            metric: "max_subject_visits".to_string(),
            value: subject_rows
                .iter()
                .map(|rows| rows.len())
                .max()
                .unwrap_or(0) as f64,
        },
    ];

    match fit.covariance_model {
        SupportedCovariance::Cs => rows.push(FitStatRow {
            metric: "cs_correlation".to_string(),
            value: correlation,
        }),
        SupportedCovariance::Ar1 => rows.push(FitStatRow {
            metric: "ar1_rho".to_string(),
            value: correlation,
        }),
        SupportedCovariance::Un => rows.push(FitStatRow {
            metric: "un_trace".to_string(),
            value: (0..fit.covariance_matrix.nrows())
                .map(|i| fit.covariance_matrix[(i, i)])
                .sum(),
        }),
    }

    rows
}

fn build_mmrm_warnings(fit: &MmrmFit) -> Vec<String> {
    let mut warnings = Vec::new();
    if !fit.converged {
        warnings.push(
            "MMRM optimizer stopped before reaching the convergence threshold; inspect results carefully"
                .to_string(),
        );
    }

    let min_diag = (0..fit.covariance_matrix.nrows())
        .map(|i| fit.covariance_matrix[(i, i)])
        .fold(f64::INFINITY, f64::min);
    if min_diag < 1e-8 {
        warnings.push(
            "One or more covariance diagonal terms are near zero; the covariance fit may be unstable"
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

fn build_mmrm_summary(prepared: &PreparedMmrmData, terms: &[String], fit: &MmrmFit) -> String {
    let covariance_label = match fit.covariance_model {
        SupportedCovariance::Cs => "compound symmetry",
        SupportedCovariance::Ar1 => "ar(1)",
        SupportedCovariance::Un => "unstructured",
    };

    format!(
        "MMRM v1 ({}) {}.\nObservations used: {}\nFixed-effect terms: {}\n{}: {:.6}\nOptimizer iterations: {}\nFinal step size: {:.6}",
        covariance_label,
        if fit.converged {
            "converged"
        } else {
            "reached iteration/step limit"
        },
        prepared.n_used_rows,
        terms.len(),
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
