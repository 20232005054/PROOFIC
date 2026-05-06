use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, FisherSnedecor};

pub trait SatterthwaiteEval: Clone {
    fn objective_value(&self) -> f64;
    fn beta_covariance(&self) -> &DMatrix<f64>;
}

pub struct SatterthwaiteResult {
    pub dfs: Vec<f64>,
    pub fallback_terms: usize,
    pub workspace: Option<SatterthwaiteWorkspace>,
}

#[derive(Clone)]
pub struct SatterthwaiteWorkspace {
    pub parameter_covariance: DMatrix<f64>,
    pub beta_covariance_gradients: Vec<DMatrix<f64>>,
    pub residual_df: f64,
}

pub struct WaldEffectTest {
    pub effect: String,
    pub num_df: f64,
    pub den_df: f64,
    pub f_value: f64,
    pub p_value: f64,
}

pub fn compute_satterthwaite<Eval, F>(
    eta: &[f64],
    residual_df: f64,
    objective: &mut F,
) -> SatterthwaiteResult
where
    Eval: SatterthwaiteEval,
    F: FnMut(&[f64]) -> Result<Eval, String>,
{
    let base_eval = match objective(eta) {
        Ok(eval) if is_valid_eval(&eval) => eval,
        _ => {
            return SatterthwaiteResult {
                dfs: Vec::new(),
                fallback_terms: 0,
                workspace: None,
            };
        }
    };

    let p = base_eval.beta_covariance().nrows();
    if p == 0 {
        return SatterthwaiteResult {
            dfs: Vec::new(),
            fallback_terms: 0,
            workspace: None,
        };
    }

    let dim = eta.len();
    let mut hessian = DMatrix::<f64>::zeros(dim, dim);
    for j in 0..dim {
        for k in j..dim {
            let hj = step_size(eta[j]);
            let hk = step_size(eta[k]);

            let f_pp = objective_value_or_nan(objective, &perturb2(eta, j, hj, k, hk));
            let f_pm = objective_value_or_nan(objective, &perturb2(eta, j, hj, k, -hk));
            let f_mp = objective_value_or_nan(objective, &perturb2(eta, j, -hj, k, hk));
            let f_mm = objective_value_or_nan(objective, &perturb2(eta, j, -hj, k, -hk));

            if !(f_pp.is_finite() && f_pm.is_finite() && f_mp.is_finite() && f_mm.is_finite()) {
                return fallback_result(p, residual_df);
            }

            let d2f = (f_pp - f_pm - f_mp + f_mm) / (4.0 * hj * hk);
            hessian[(j, k)] = d2f;
            hessian[(k, j)] = d2f;
        }

        let hj = step_size(eta[j]);
        let f_p = objective_value_or_nan(objective, &perturb1(eta, j, hj));
        let f_m = objective_value_or_nan(objective, &perturb1(eta, j, -hj));
        let f_0 = base_eval.objective_value();
        if !(f_p.is_finite() && f_m.is_finite() && f_0.is_finite()) {
            return fallback_result(p, residual_df);
        }
        hessian[(j, j)] = (f_p - 2.0 * f_0 + f_m) / (hj * hj);
    }

    let Some(hessian_inv) = regularized_inverse(hessian) else {
        return fallback_result(p, residual_df);
    };
    let a_mat = hessian_inv * 2.0;

    let base_var = variance_vector(base_eval.beta_covariance());
    let mut beta_covariance_gradients = Vec::with_capacity(dim);
    for j in 0..dim {
        let hj = step_size(eta[j]);
        let eval_p = objective_eval_or_none(objective, &perturb1(eta, j, hj));
        let eval_m = objective_eval_or_none(objective, &perturb1(eta, j, -hj));
        let (Some(eval_p), Some(eval_m)) = (eval_p, eval_m) else {
            return fallback_result(p, residual_df);
        };
        let mut grad_matrix = DMatrix::<f64>::zeros(p, p);
        for row in 0..p {
            for col in 0..p {
                grad_matrix[(row, col)] = (eval_p.beta_covariance()[(row, col)]
                    - eval_m.beta_covariance()[(row, col)])
                    / (2.0 * hj);
            }
        }
        beta_covariance_gradients.push(grad_matrix);
    }

    let mut dfs = Vec::with_capacity(p);
    let mut fallback_terms = 0usize;
    for i in 0..p {
        let g_i = DVector::from_iterator(
            dim,
            beta_covariance_gradients
                .iter()
                .map(|gradient| gradient[(i, i)]),
        );
        let denom = (g_i.transpose() * &a_mat * &g_i)[(0, 0)];
        let v_i = base_var[i].max(0.0);
        let mut df = if denom.is_finite() && denom > 1e-12 {
            2.0 * v_i * v_i / denom
        } else {
            fallback_terms += 1;
            residual_df
        };

        if !df.is_finite() || df <= 0.0 {
            fallback_terms += 1;
            df = residual_df;
        }
        dfs.push(df.clamp(1.0, 3000.0));
    }

    SatterthwaiteResult {
        dfs,
        fallback_terms,
        workspace: Some(SatterthwaiteWorkspace {
            parameter_covariance: a_mat,
            beta_covariance_gradients,
            residual_df,
        }),
    }
}

pub fn compute_estimand_satterthwaite_df(
    design_row: &[f64],
    beta_covariance: &DMatrix<f64>,
    workspace: &SatterthwaiteWorkspace,
) -> Option<f64> {
    let p = beta_covariance.nrows();
    let dim = workspace.beta_covariance_gradients.len();
    if p == 0
        || beta_covariance.ncols() != p
        || design_row.len() != p
        || workspace.parameter_covariance.nrows() != dim
        || workspace.parameter_covariance.ncols() != dim
        || workspace
            .beta_covariance_gradients
            .iter()
            .any(|gradient| gradient.nrows() != p || gradient.ncols() != p)
    {
        return None;
    }

    let l_vec = DVector::from_column_slice(design_row);
    let variance = (l_vec.transpose() * beta_covariance * &l_vec)[(0, 0)].max(0.0);
    let gradient = DVector::from_iterator(
        dim,
        workspace
            .beta_covariance_gradients
            .iter()
            .map(|gradient| (l_vec.transpose() * gradient * &l_vec)[(0, 0)]),
    );
    let denom = (gradient.transpose() * &workspace.parameter_covariance * gradient)[(0, 0)];

    let df = if denom.is_finite() && denom > 1e-12 {
        2.0 * variance * variance / denom
    } else {
        workspace.residual_df
    };

    if df.is_finite() && df > 0.0 {
        Some(df.clamp(1.0, 3000.0))
    } else {
        Some(workspace.residual_df.clamp(1.0, 3000.0))
    }
}

fn variance_vector(beta_cov: &DMatrix<f64>) -> Vec<f64> {
    (0..beta_cov.nrows())
        .map(|i| beta_cov[(i, i)].max(0.0))
        .collect()
}

fn regularized_inverse(mut matrix: DMatrix<f64>) -> Option<DMatrix<f64>> {
    for ridge in [0.0_f64, 1e-8, 1e-6, 1e-4] {
        if ridge > 0.0 {
            for i in 0..matrix.nrows() {
                matrix[(i, i)] += ridge;
            }
        }
        if let Some(inv) = matrix.clone().try_inverse() {
            return Some(inv);
        }
    }
    None
}

fn fallback_result(p: usize, residual_df: f64) -> SatterthwaiteResult {
    SatterthwaiteResult {
        dfs: vec![residual_df; p],
        fallback_terms: p,
        workspace: None,
    }
}

fn is_valid_eval<Eval: SatterthwaiteEval>(eval: &Eval) -> bool {
    eval.objective_value().is_finite()
        && eval.beta_covariance().nrows() > 0
        && eval.beta_covariance().nrows() == eval.beta_covariance().ncols()
}

fn objective_value_or_nan<Eval, F>(objective: &mut F, eta: &[f64]) -> f64
where
    Eval: SatterthwaiteEval,
    F: FnMut(&[f64]) -> Result<Eval, String>,
{
    objective_eval_or_none(objective, eta)
        .map(|eval| eval.objective_value())
        .unwrap_or(f64::NAN)
}

fn objective_eval_or_none<Eval, F>(objective: &mut F, eta: &[f64]) -> Option<Eval>
where
    Eval: SatterthwaiteEval,
    F: FnMut(&[f64]) -> Result<Eval, String>,
{
    match objective(eta) {
        Ok(eval) if is_valid_eval(&eval) => Some(eval),
        _ => None,
    }
}

fn step_size(value: f64) -> f64 {
    let scale = value.abs().max(1.0);
    1e-4 * scale
}

fn perturb1(eta: &[f64], idx: usize, delta: f64) -> Vec<f64> {
    let mut out = eta.to_vec();
    out[idx] += delta;
    out
}

fn perturb2(eta: &[f64], idx1: usize, delta1: f64, idx2: usize, delta2: f64) -> Vec<f64> {
    let mut out = eta.to_vec();
    out[idx1] += delta1;
    out[idx2] += delta2;
    out
}

pub fn compute_wald_effect_tests(
    beta: &[f64],
    beta_cov: &DMatrix<f64>,
    denominator_df: &[f64],
    effect_groups: &[(String, Vec<usize>)],
) -> Vec<WaldEffectTest> {
    let beta_vec = DVector::from_column_slice(beta);
    let mut rows = Vec::new();

    for (effect, indices) in effect_groups {
        if indices.is_empty() {
            continue;
        }

        let q = indices.len();
        let mut beta_sub = DVector::<f64>::zeros(q);
        let mut cov_sub = DMatrix::<f64>::zeros(q, q);
        for (i_local, &i_global) in indices.iter().enumerate() {
            beta_sub[i_local] = beta_vec[i_global];
            for (j_local, &j_global) in indices.iter().enumerate() {
                cov_sub[(i_local, j_local)] = beta_cov[(i_global, j_global)];
            }
        }

        let Some(cov_inv) = regularized_inverse(cov_sub) else {
            continue;
        };
        let qf = (beta_sub.transpose() * cov_inv * beta_sub)[(0, 0)];
        let f_value = qf / q as f64;
        let den_df = indices.iter().map(|&idx| denominator_df[idx]).sum::<f64>() / q as f64;
        let den_df = den_df.clamp(1.0, 3000.0);
        let p_value = FisherSnedecor::new(q as f64, den_df)
            .ok()
            .map(|dist| 1.0 - dist.cdf(f_value.max(0.0)))
            .unwrap_or(f64::NAN);

        rows.push(WaldEffectTest {
            effect: effect.clone(),
            num_df: q as f64,
            den_df,
            f_value,
            p_value,
        });
    }

    rows
}
