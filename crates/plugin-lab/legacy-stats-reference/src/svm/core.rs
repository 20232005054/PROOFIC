use super::{
    ClassificationSvmKind, RegressionSvmKind, SvmClassificationCrossValidationFoldResult,
    SvmClassificationCrossValidationResult, SvmClassificationPredictionResult,
    SvmClassificationResult, SvmKernelKind, SvmRegressionCrossValidationFoldResult,
    SvmRegressionCrossValidationResult, SvmRegressionPredictionResult, SvmRegressionResult,
    SvmResolvedConfig, SvmTrainConfig,
};
use libsvm_rs::predict::{predict, predict_probability, predict_values};
use libsvm_rs::train::svm_train;
use libsvm_rs::{set_quiet, KernelType, SvmNode, SvmParameter, SvmProblem, SvmType};
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_DEGREE: i32 = 3;
const DEFAULT_COEF0: f64 = 0.0;
const DEFAULT_C: f64 = 1.0;
const DEFAULT_NU: f64 = 0.5;
const DEFAULT_EPS: f64 = 1e-3;
const DEFAULT_P: f64 = 0.1;
const DEFAULT_SHRINKING: bool = true;
const DEFAULT_PROBABILITY: bool = false;

fn build_problem(y: &[f64], x: &[f64], n: usize, m: usize) -> Result<SvmProblem, String> {
    if y.len() != n {
        return Err(format!("y length mismatch: expected {n}, got {}", y.len()));
    }
    if x.len() != n * m {
        return Err(format!("x length mismatch: expected {}, got {}", n * m, x.len()));
    }
    if n == 0 {
        return Err("at least one row is required".to_string());
    }
    if m == 0 {
        return Err("at least one feature is required".to_string());
    }

    let mut instances = Vec::with_capacity(n);
    for row in 0..n {
        let mut nodes = Vec::new();
        let start = row * m;
        for col in 0..m {
            let value = x[start + col];
            if !value.is_finite() {
                return Err(format!("x contains non-finite value at row {}, col {}", row, col));
            }
            if value != 0.0 {
                nodes.push(SvmNode {
                    index: (col + 1) as i32,
                    value,
                });
            }
        }
        instances.push(nodes);
    }

    Ok(SvmProblem {
        labels: y.to_vec(),
        instances,
    })
}

fn build_problem_from_indices(
    y: &[f64],
    x: &[f64],
    m: usize,
    indices: &[usize],
) -> Result<SvmProblem, String> {
    let mut y_subset = Vec::with_capacity(indices.len());
    let mut x_subset = Vec::with_capacity(indices.len() * m);

    for &row_idx in indices {
        if row_idx >= y.len() {
            return Err(format!(
                "row index out of bounds while building fold: {row_idx} >= {}",
                y.len()
            ));
        }
        y_subset.push(y[row_idx]);
        let start = row_idx * m;
        let end = start + m;
        if end > x.len() {
            return Err(format!(
                "row index out of bounds for x while building fold: row {row_idx}"
            ));
        }
        x_subset.extend_from_slice(&x[start..end]);
    }

    build_problem(&y_subset, &x_subset, indices.len(), m)
}

fn classification_labels(y: &[u32]) -> Result<Vec<usize>, String> {
    if y.is_empty() {
        return Err("classification target is empty".to_string());
    }
    let labels: BTreeSet<usize> = y.iter().map(|value| *value as usize).collect();
    if labels.len() < 2 {
        return Err("classification requires at least two distinct classes".to_string());
    }
    Ok(labels.into_iter().collect())
}

fn resolve_classification_config(
    svm_kind: ClassificationSvmKind,
    config: &SvmTrainConfig,
    m: usize,
) -> Result<SvmResolvedConfig, String> {
    let resolved =
        resolve_shared_config(config, m, config.probability.unwrap_or(DEFAULT_PROBABILITY))?;

    if resolved.c <= 0.0 {
        return Err("C must be > 0".to_string());
    }
    if !(0.0 < resolved.nu && resolved.nu <= 1.0) {
        return Err("nu must be in (0, 1]".to_string());
    }
    if matches!(svm_kind, ClassificationSvmKind::NuSvc)
        && !(0.0 < resolved.nu && resolved.nu < 1.0)
    {
        return Err("nu_svc requires nu to be in (0, 1)".to_string());
    }

    Ok(resolved)
}

fn resolve_regression_config(
    svm_kind: RegressionSvmKind,
    config: &SvmTrainConfig,
    m: usize,
) -> Result<SvmResolvedConfig, String> {
    let mut resolved = resolve_shared_config(config, m, false)?;

    if resolved.c <= 0.0 {
        return Err("C must be > 0".to_string());
    }
    if !(0.0 < resolved.nu && resolved.nu <= 1.0) {
        return Err("nu must be in (0, 1]".to_string());
    }
    if resolved.eps <= 0.0 {
        return Err("termination epsilon must be > 0".to_string());
    }

    if matches!(svm_kind, RegressionSvmKind::EpsilonSvr) {
        let p = config.p.unwrap_or(DEFAULT_P);
        if p < 0.0 || !p.is_finite() {
            return Err("epsilon-SVR requires p >= 0".to_string());
        }
        resolved.p = Some(p);
    } else {
        resolved.p = None;
    }

    Ok(resolved)
}

fn resolve_shared_config(
    config: &SvmTrainConfig,
    m: usize,
    probability: bool,
) -> Result<SvmResolvedConfig, String> {
    if m == 0 {
        return Err("at least one feature is required".to_string());
    }

    let degree = config.degree.unwrap_or(DEFAULT_DEGREE);
    if degree < 1 {
        return Err("degree must be >= 1".to_string());
    }

    let gamma = match config.kernel {
        SvmKernelKind::Linear => None,
        _ => {
            let resolved = config.gamma.unwrap_or(1.0 / m as f64);
            if !resolved.is_finite() || resolved <= 0.0 {
                return Err("gamma must be > 0 for non-linear kernels".to_string());
            }
            Some(resolved)
        }
    };

    let coef0 = config.coef0.unwrap_or(DEFAULT_COEF0);
    if !coef0.is_finite() {
        return Err("coef0 must be finite".to_string());
    }

    let c = config.c.unwrap_or(DEFAULT_C);
    if !c.is_finite() {
        return Err("C must be finite".to_string());
    }

    let nu = config.nu.unwrap_or(DEFAULT_NU);
    if !nu.is_finite() {
        return Err("nu must be finite".to_string());
    }

    let eps = config.eps.unwrap_or(DEFAULT_EPS);
    if !eps.is_finite() {
        return Err("termination epsilon must be finite".to_string());
    }

    Ok(SvmResolvedConfig {
        kernel_type: kernel_name(config.kernel).to_string(),
        degree,
        gamma,
        coef0,
        c,
        nu,
        eps,
        p: config.p,
        shrinking: config.shrinking.unwrap_or(DEFAULT_SHRINKING),
        probability,
    })
}

fn build_param_for_classification(
    svm_kind: ClassificationSvmKind,
    resolved: &SvmResolvedConfig,
) -> SvmParameter {
    let mut param = SvmParameter::default();
    param.svm_type = match svm_kind {
        ClassificationSvmKind::CSvc => SvmType::CSvc,
        ClassificationSvmKind::NuSvc => SvmType::NuSvc,
    };
    apply_resolved_param_config(&mut param, resolved);
    param.c = resolved.c;
    param.nu = resolved.nu;
    param
}

fn build_param_for_regression(
    svm_kind: RegressionSvmKind,
    resolved: &SvmResolvedConfig,
) -> SvmParameter {
    let mut param = SvmParameter::default();
    param.svm_type = match svm_kind {
        RegressionSvmKind::EpsilonSvr => SvmType::EpsilonSvr,
        RegressionSvmKind::NuSvr => SvmType::NuSvr,
    };
    apply_resolved_param_config(&mut param, resolved);
    param.c = resolved.c;
    param.nu = resolved.nu;
    param.p = resolved.p.unwrap_or(DEFAULT_P);
    param
}

fn apply_resolved_param_config(param: &mut SvmParameter, resolved: &SvmResolvedConfig) {
    param.kernel_type = match resolved.kernel_type.as_str() {
        "linear" => KernelType::Linear,
        "polynomial" => KernelType::Polynomial,
        "rbf" => KernelType::Rbf,
        "sigmoid" => KernelType::Sigmoid,
        _ => KernelType::Linear,
    };
    param.degree = resolved.degree;
    if let Some(gamma) = resolved.gamma {
        param.gamma = gamma;
    }
    param.coef0 = resolved.coef0;
    param.eps = resolved.eps;
    param.shrinking = resolved.shrinking;
    param.probability = resolved.probability;
}

fn support_vector_count<T>(items: &[T]) -> usize {
    items.len()
}

fn class_labels_from_problem(problem: &SvmProblem) -> Vec<usize> {
    problem
        .labels
        .iter()
        .map(|value| *value as usize)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn classification_result_from_model(
    problem: &SvmProblem,
    svm_type: ClassificationSvmKind,
    resolved: &SvmResolvedConfig,
) -> SvmClassificationResult {
    set_quiet(true);
    let param = build_param_for_classification(svm_type, resolved);
    let model = svm_train(problem, &param);
    let nr_pairs = model.nr_class * (model.nr_class - 1) / 2;

    let mut predicted_labels = Vec::with_capacity(problem.instances.len());
    let mut decision_values = Vec::with_capacity(problem.instances.len());
    let mut probabilities = if resolved.probability {
        Some(Vec::with_capacity(problem.instances.len()))
    } else {
        None
    };

    for instance in &problem.instances {
        let mut row_decision_values = vec![0.0; nr_pairs];
        let predicted = predict_values(&model, instance, &mut row_decision_values);
        predicted_labels.push(predicted as usize);
        decision_values.push(row_decision_values);

        if let Some(prob_rows) = probabilities.as_mut() {
            let row_probabilities = predict_probability(&model, instance)
                .map(|(_, probs)| probs)
                .unwrap_or_default();
            prob_rows.push(row_probabilities);
        }
    }

    let correct = predicted_labels
        .iter()
        .zip(problem.labels.iter())
        .filter(|(pred, actual)| (**pred as f64 - **actual).abs() < 1e-10)
        .count();

    SvmClassificationResult {
        svm_type: svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        class_labels: class_labels_from_problem(problem),
        predicted_labels,
        decision_values,
        probabilities,
        accuracy: correct as f64 / problem.labels.len() as f64,
        support_vector_count: support_vector_count(&model.sv),
        resolved_config: resolved.clone(),
    }
}

fn classification_prediction_result_from_model(
    train_problem: &SvmProblem,
    x_test: &[f64],
    n_test: usize,
    m: usize,
    svm_type: ClassificationSvmKind,
    resolved: &SvmResolvedConfig,
) -> Result<SvmClassificationPredictionResult, String> {
    if x_test.len() != n_test * m {
        return Err(format!(
            "x_test length mismatch: expected {}, got {}",
            n_test * m,
            x_test.len()
        ));
    }

    set_quiet(true);
    let param = build_param_for_classification(svm_type, resolved);
    let model = svm_train(train_problem, &param);
    let nr_pairs = model.nr_class * (model.nr_class - 1) / 2;
    let test_instances = build_problem(&vec![0.0; n_test], x_test, n_test, m)?.instances;

    let mut predicted_labels = Vec::with_capacity(n_test);
    let mut decision_values = Vec::with_capacity(n_test);
    let mut probabilities = if resolved.probability {
        Some(Vec::with_capacity(n_test))
    } else {
        None
    };

    for instance in &test_instances {
        let mut row_decision_values = vec![0.0; nr_pairs];
        let predicted = predict_values(&model, instance, &mut row_decision_values);
        predicted_labels.push(predicted as usize);
        decision_values.push(row_decision_values);

        if let Some(prob_rows) = probabilities.as_mut() {
            let row_probabilities = predict_probability(&model, instance)
                .map(|(_, probs)| probs)
                .unwrap_or_default();
            prob_rows.push(row_probabilities);
        }
    }

    Ok(SvmClassificationPredictionResult {
        svm_type: svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        class_labels: class_labels_from_problem(train_problem),
        predicted_labels,
        decision_values,
        probabilities,
        support_vector_count: support_vector_count(&model.sv),
        resolved_config: resolved.clone(),
    })
}

fn regression_metrics(y_true: &[f64], y_pred: &[f64]) -> (f64, f64, f64, f64) {
    let n = y_true.len() as f64;
    let mean_y = y_true.iter().sum::<f64>() / n;

    let mut mae = 0.0;
    let mut mse = 0.0;
    let mut ss_tot = 0.0;
    let mut ss_res = 0.0;

    for (actual, pred) in y_true.iter().zip(y_pred.iter()) {
        let diff = actual - pred;
        mae += diff.abs();
        mse += diff * diff;
        ss_res += diff * diff;
        let centered = actual - mean_y;
        ss_tot += centered * centered;
    }

    mae /= n;
    mse /= n;
    let rmse = mse.sqrt();
    let r2 = if ss_tot > 0.0 {
        1.0 - ss_res / ss_tot
    } else {
        0.0
    };

    (mae, mse, rmse, r2)
}

fn regression_result_from_model(
    problem: &SvmProblem,
    svm_type: RegressionSvmKind,
    resolved: &SvmResolvedConfig,
) -> SvmRegressionResult {
    set_quiet(true);
    let param = build_param_for_regression(svm_type, resolved);
    let model = svm_train(problem, &param);
    let predictions: Vec<f64> = problem
        .instances
        .iter()
        .map(|instance| predict(&model, instance))
        .collect();
    let (mae, mse, rmse, r2) = regression_metrics(&problem.labels, &predictions);

    SvmRegressionResult {
        svm_type: regression_svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        predictions,
        mae,
        mse,
        rmse,
        r2,
        support_vector_count: support_vector_count(&model.sv),
        resolved_config: resolved.clone(),
    }
}

fn regression_prediction_result_from_model(
    train_problem: &SvmProblem,
    x_test: &[f64],
    n_test: usize,
    m: usize,
    svm_type: RegressionSvmKind,
    resolved: &SvmResolvedConfig,
) -> Result<SvmRegressionPredictionResult, String> {
    if x_test.len() != n_test * m {
        return Err(format!(
            "x_test length mismatch: expected {}, got {}",
            n_test * m,
            x_test.len()
        ));
    }

    set_quiet(true);
    let param = build_param_for_regression(svm_type, resolved);
    let model = svm_train(train_problem, &param);
    let test_instances = build_problem(&vec![0.0; n_test], x_test, n_test, m)?.instances;
    let predictions: Vec<f64> = test_instances
        .iter()
        .map(|instance| predict(&model, instance))
        .collect();

    Ok(SvmRegressionPredictionResult {
        svm_type: regression_svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        predictions,
        support_vector_count: support_vector_count(&model.sv),
        resolved_config: resolved.clone(),
    })
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn sample_std(values: &[f64], mean_value: f64) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let variance = values
        .iter()
        .map(|value| {
            let diff = *value - mean_value;
            diff * diff
        })
        .sum::<f64>()
        / (values.len() as f64 - 1.0);
    variance.sqrt()
}

fn make_stratified_folds(y: &[u32], k: usize) -> Vec<Vec<usize>> {
    let mut grouped = BTreeMap::<u32, Vec<usize>>::new();
    for (idx, value) in y.iter().enumerate() {
        grouped.entry(*value).or_default().push(idx);
    }

    let mut folds = vec![Vec::new(); k];
    for indices in grouped.values() {
        for (offset, row_idx) in indices.iter().enumerate() {
            folds[offset % k].push(*row_idx);
        }
    }

    folds.into_iter().filter(|fold| !fold.is_empty()).collect()
}

fn make_round_robin_folds(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut folds = vec![Vec::new(); k];
    for idx in 0..n {
        folds[idx % k].push(idx);
    }
    folds.into_iter().filter(|fold| !fold.is_empty()).collect()
}

fn complement_indices(n: usize, excluded: &[usize]) -> Vec<usize> {
    let excluded_set: BTreeSet<usize> = excluded.iter().copied().collect();
    (0..n).filter(|idx| !excluded_set.contains(idx)).collect()
}

fn validate_fold_count(n: usize, k: usize) -> Result<(), String> {
    if k < 2 {
        return Err("cross-validation requires at least 2 folds".to_string());
    }
    if k > n {
        return Err(format!(
            "cross-validation folds cannot exceed sample size: k={k}, n={n}"
        ));
    }
    Ok(())
}

pub fn svm_classification_impl(
    y_data: Vec<u32>,
    x_data: Vec<f64>,
    n: usize,
    m: usize,
    svm_type: ClassificationSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmClassificationResult, String> {
    let _ = classification_labels(&y_data)?;
    let resolved = resolve_classification_config(svm_type, &config, m)?;
    let y_vec: Vec<f64> = y_data.into_iter().map(|value| value as f64).collect();
    let problem = build_problem(&y_vec, &x_data, n, m)?;
    Ok(classification_result_from_model(&problem, svm_type, &resolved))
}

pub fn svm_classification_predict_impl(
    y_train: Vec<u32>,
    x_train: Vec<f64>,
    x_test: Vec<f64>,
    n_train: usize,
    n_test: usize,
    m: usize,
    svm_type: ClassificationSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmClassificationPredictionResult, String> {
    let _ = classification_labels(&y_train)?;
    let resolved = resolve_classification_config(svm_type, &config, m)?;
    let y_train_vec: Vec<f64> = y_train.into_iter().map(|value| value as f64).collect();
    let train_problem = build_problem(&y_train_vec, &x_train, n_train, m)?;
    classification_prediction_result_from_model(
        &train_problem,
        &x_test,
        n_test,
        m,
        svm_type,
        &resolved,
    )
}

pub fn svm_classification_cross_validate_impl(
    y_data: Vec<u32>,
    x_data: Vec<f64>,
    n: usize,
    m: usize,
    k_folds: usize,
    svm_type: ClassificationSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmClassificationCrossValidationResult, String> {
    validate_fold_count(n, k_folds)?;
    let class_labels = classification_labels(&y_data)?;
    let resolved = resolve_classification_config(svm_type, &config, m)?;
    let y_vec: Vec<f64> = y_data.iter().map(|value| *value as f64).collect();
    let _ = build_problem(&y_vec, &x_data, n, m)?;

    let folds = make_stratified_folds(&y_data, k_folds);
    if folds.len() < 2 {
        return Err("cross-validation requires at least two non-empty folds".to_string());
    }

    let mut fold_results = Vec::with_capacity(folds.len());
    let mut accuracies = Vec::with_capacity(folds.len());

    for (fold_idx, test_indices) in folds.iter().enumerate() {
        let train_indices = complement_indices(n, test_indices);
        if train_indices.is_empty() || test_indices.is_empty() {
            return Err("cross-validation produced an empty training or test fold".to_string());
        }

        let train_problem = build_problem_from_indices(&y_vec, &x_data, m, &train_indices)?;
        let test_problem = build_problem_from_indices(&y_vec, &x_data, m, test_indices)?;

        set_quiet(true);
        let param = build_param_for_classification(svm_type, &resolved);
        let model = svm_train(&train_problem, &param);

        let mut correct = 0usize;
        for (instance, actual) in test_problem.instances.iter().zip(test_problem.labels.iter()) {
            let predicted = predict(&model, instance);
            if (predicted - *actual).abs() < 1e-10 {
                correct += 1;
            }
        }

        let accuracy = correct as f64 / test_problem.labels.len() as f64;
        accuracies.push(accuracy);
        fold_results.push(SvmClassificationCrossValidationFoldResult {
            fold: fold_idx + 1,
            train_size: train_indices.len(),
            test_size: test_indices.len(),
            accuracy,
            support_vector_count: support_vector_count(&model.sv),
        });
    }

    let mean_accuracy = mean(&accuracies);
    let std_accuracy = sample_std(&accuracies, mean_accuracy);

    Ok(SvmClassificationCrossValidationResult {
        svm_type: svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        class_labels,
        folds: fold_results,
        mean_accuracy,
        std_accuracy,
        resolved_config: resolved,
    })
}

pub fn svm_regression_impl(
    y_data: Vec<f64>,
    x_data: Vec<f64>,
    n: usize,
    m: usize,
    svm_type: RegressionSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmRegressionResult, String> {
    if y_data.is_empty() {
        return Err("regression target is empty".to_string());
    }
    if y_data.iter().any(|value| !value.is_finite()) {
        return Err("regression target contains non-finite values".to_string());
    }
    let resolved = resolve_regression_config(svm_type, &config, m)?;
    let problem = build_problem(&y_data, &x_data, n, m)?;
    Ok(regression_result_from_model(&problem, svm_type, &resolved))
}

pub fn svm_regression_predict_impl(
    y_train: Vec<f64>,
    x_train: Vec<f64>,
    x_test: Vec<f64>,
    n_train: usize,
    n_test: usize,
    m: usize,
    svm_type: RegressionSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmRegressionPredictionResult, String> {
    if y_train.is_empty() {
        return Err("regression target is empty".to_string());
    }
    if y_train.iter().any(|value| !value.is_finite()) {
        return Err("regression target contains non-finite values".to_string());
    }
    let resolved = resolve_regression_config(svm_type, &config, m)?;
    let train_problem = build_problem(&y_train, &x_train, n_train, m)?;
    regression_prediction_result_from_model(
        &train_problem,
        &x_test,
        n_test,
        m,
        svm_type,
        &resolved,
    )
}

pub fn svm_regression_cross_validate_impl(
    y_data: Vec<f64>,
    x_data: Vec<f64>,
    n: usize,
    m: usize,
    k_folds: usize,
    svm_type: RegressionSvmKind,
    config: SvmTrainConfig,
) -> Result<SvmRegressionCrossValidationResult, String> {
    if y_data.is_empty() {
        return Err("regression target is empty".to_string());
    }
    if y_data.iter().any(|value| !value.is_finite()) {
        return Err("regression target contains non-finite values".to_string());
    }
    validate_fold_count(n, k_folds)?;
    let resolved = resolve_regression_config(svm_type, &config, m)?;
    let _ = build_problem(&y_data, &x_data, n, m)?;
    let folds = make_round_robin_folds(n, k_folds);
    if folds.len() < 2 {
        return Err("cross-validation requires at least two non-empty folds".to_string());
    }

    let mut fold_results = Vec::with_capacity(folds.len());
    let mut maes = Vec::with_capacity(folds.len());
    let mut mses = Vec::with_capacity(folds.len());
    let mut rmses = Vec::with_capacity(folds.len());
    let mut r2s = Vec::with_capacity(folds.len());

    for (fold_idx, test_indices) in folds.iter().enumerate() {
        let train_indices = complement_indices(n, test_indices);
        if train_indices.is_empty() || test_indices.is_empty() {
            return Err("cross-validation produced an empty training or test fold".to_string());
        }

        let train_problem = build_problem_from_indices(&y_data, &x_data, m, &train_indices)?;
        let test_problem = build_problem_from_indices(&y_data, &x_data, m, test_indices)?;

        set_quiet(true);
        let param = build_param_for_regression(svm_type, &resolved);
        let model = svm_train(&train_problem, &param);
        let predictions: Vec<f64> = test_problem
            .instances
            .iter()
            .map(|instance| predict(&model, instance))
            .collect();
        let (mae, mse, rmse, r2) = regression_metrics(&test_problem.labels, &predictions);

        maes.push(mae);
        mses.push(mse);
        rmses.push(rmse);
        r2s.push(r2);
        fold_results.push(SvmRegressionCrossValidationFoldResult {
            fold: fold_idx + 1,
            train_size: train_indices.len(),
            test_size: test_indices.len(),
            mae,
            mse,
            rmse,
            r2,
            support_vector_count: support_vector_count(&model.sv),
        });
    }

    Ok(SvmRegressionCrossValidationResult {
        svm_type: regression_svm_type_name(svm_type).to_string(),
        kernel_type: resolved.kernel_type.clone(),
        folds: fold_results,
        mean_mae: mean(&maes),
        mean_mse: mean(&mses),
        mean_rmse: mean(&rmses),
        mean_r2: mean(&r2s),
        resolved_config: resolved,
    })
}

fn svm_type_name(value: ClassificationSvmKind) -> &'static str {
    match value {
        ClassificationSvmKind::CSvc => "c_svc",
        ClassificationSvmKind::NuSvc => "nu_svc",
    }
}

fn regression_svm_type_name(value: RegressionSvmKind) -> &'static str {
    match value {
        RegressionSvmKind::EpsilonSvr => "epsilon_svr",
        RegressionSvmKind::NuSvr => "nu_svr",
    }
}

fn kernel_name(value: SvmKernelKind) -> &'static str {
    match value {
        SvmKernelKind::Linear => "linear",
        SvmKernelKind::Polynomial => "polynomial",
        SvmKernelKind::Rbf => "rbf",
        SvmKernelKind::Sigmoid => "sigmoid",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_classification_config() -> SvmTrainConfig {
        SvmTrainConfig {
            kernel: SvmKernelKind::Linear,
            degree: None,
            gamma: None,
            coef0: None,
            c: Some(1.0),
            nu: None,
            eps: Some(1e-3),
            p: None,
            shrinking: Some(true),
            probability: Some(false),
        }
    }

    fn base_regression_config() -> SvmTrainConfig {
        SvmTrainConfig {
            kernel: SvmKernelKind::Linear,
            degree: None,
            gamma: None,
            coef0: None,
            c: Some(1.0),
            nu: None,
            eps: Some(1e-3),
            p: Some(0.1),
            shrinking: Some(true),
            probability: None,
        }
    }

    #[test]
    fn svm_classification_smoke_test() {
        let y = vec![0, 0, 1, 1];
        let x = vec![-2.0, -1.0, -1.0, -1.5, 1.0, 1.0, 2.0, 1.5];
        let result = svm_classification_impl(
            y,
            x,
            4,
            2,
            ClassificationSvmKind::CSvc,
            base_classification_config(),
        )
        .expect("classification should succeed");

        assert_eq!(result.predicted_labels.len(), 4);
        assert!(result.accuracy >= 0.75);
        assert_eq!(result.resolved_config.c, 1.0);
    }

    #[test]
    fn svm_regression_smoke_test() {
        let y = vec![1.0, 2.0, 3.0, 4.0];
        let x = vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0, 4.0, 0.0];
        let result = svm_regression_impl(
            y,
            x,
            4,
            2,
            RegressionSvmKind::EpsilonSvr,
            base_regression_config(),
        )
        .expect("regression should succeed");

        assert_eq!(result.predictions.len(), 4);
        assert!(result.rmse < 1.0);
    }

    #[test]
    fn non_linear_kernel_resolves_default_gamma() {
        let mut config = base_classification_config();
        config.kernel = SvmKernelKind::Rbf;
        let resolved = resolve_classification_config(ClassificationSvmKind::CSvc, &config, 4)
            .expect("config should resolve");

        assert_eq!(resolved.gamma, Some(0.25));
    }

    #[test]
    fn invalid_c_is_rejected() {
        let mut config = base_classification_config();
        config.c = Some(0.0);

        let err = resolve_classification_config(ClassificationSvmKind::CSvc, &config, 2)
            .expect_err("invalid C should be rejected");
        assert!(err.contains("C must be > 0"));
    }

    #[test]
    fn classification_cross_validation_runs() {
        let y = vec![0, 0, 0, 1, 1, 1];
        let x = vec![
            -3.0, -1.0, -2.5, -1.2, -2.0, -1.1, 2.0, 1.0, 2.5, 1.2, 3.0, 1.1,
        ];

        let result = svm_classification_cross_validate_impl(
            y,
            x,
            6,
            2,
            3,
            ClassificationSvmKind::CSvc,
            base_classification_config(),
        )
        .expect("cross validation should succeed");

        assert_eq!(result.folds.len(), 3);
        assert!(result.mean_accuracy >= 0.5);
    }

    #[test]
    fn regression_cross_validation_runs() {
        let y = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let x = vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0, 4.0, 0.0, 5.0, 0.0, 6.0, 0.0];

        let result = svm_regression_cross_validate_impl(
            y,
            x,
            6,
            2,
            3,
            RegressionSvmKind::EpsilonSvr,
            base_regression_config(),
        )
        .expect("cross validation should succeed");

        assert_eq!(result.folds.len(), 3);
        assert!(result.mean_rmse >= 0.0);
    }
}
