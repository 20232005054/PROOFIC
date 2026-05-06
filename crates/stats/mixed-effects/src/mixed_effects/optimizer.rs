#[derive(Debug, Clone)]
pub struct NelderMeadResult<Eval> {
    pub best_eta: Vec<f64>,
    pub best_eval: Eval,
    pub iterations: usize,
    pub simplex_diameter: f64,
    pub converged: bool,
}

#[derive(Clone)]
struct SimplexVertex<Eval> {
    eta: Vec<f64>,
    eval: Eval,
}

pub fn nelder_mead_optimize<Eval, F, P>(
    initial_eta: &[f64],
    mut objective: F,
    penalty_eval: P,
    max_iterations: usize,
    tolerance: f64,
) -> NelderMeadResult<Eval>
where
    Eval: Clone + ObjectiveValue,
    F: FnMut(&[f64]) -> Result<Eval, String>,
    P: Fn() -> Eval,
{
    let dim = initial_eta.len();
    let initial_eta = clamp_eta(initial_eta.to_vec());
    let mut simplex = Vec::with_capacity(dim + 1);
    simplex.push(SimplexVertex {
        eta: initial_eta.clone(),
        eval: objective(&initial_eta).unwrap_or_else(|_| penalty_eval()),
    });

    for i in 0..dim {
        let mut eta = initial_eta.clone();
        eta[i] += if eta[i].abs() > 1.0 {
            0.15 * eta[i].abs()
        } else {
            0.2
        };
        eta = clamp_eta(eta);
        let eval = objective(&eta).unwrap_or_else(|_| penalty_eval());
        simplex.push(SimplexVertex { eta, eval });
    }

    let alpha = 1.0_f64;
    let gamma = 2.0_f64;
    let rho = 0.5_f64;
    let sigma = 0.5_f64;
    let mut iterations = 0_usize;

    while iterations < max_iterations {
        simplex.sort_by(|a, b| objective_value(&a.eval).total_cmp(&objective_value(&b.eval)));
        let diameter = simplex_diameter(&simplex);
        let objective_span = (objective_value(&simplex.last().unwrap().eval)
            - objective_value(&simplex[0].eval))
        .abs();
        if diameter <= tolerance && objective_span <= tolerance {
            return NelderMeadResult {
                best_eta: simplex[0].eta.clone(),
                best_eval: simplex[0].eval.clone(),
                iterations,
                simplex_diameter: diameter,
                converged: true,
            };
        }

        iterations += 1;

        let centroid = simplex_centroid(&simplex[..dim]);
        let worst = simplex[dim].eta.clone();

        let reflected = clamp_eta(
            centroid
                .iter()
                .zip(worst.iter())
                .map(|(c, w)| c + alpha * (c - w))
                .collect(),
        );
        let reflected_eval = objective(&reflected).unwrap_or_else(|_| penalty_eval());

        if objective_value(&reflected_eval) < objective_value(&simplex[0].eval) {
            let expanded = clamp_eta(
                centroid
                    .iter()
                    .zip(reflected.iter())
                    .map(|(c, r)| c + gamma * (r - c))
                    .collect(),
            );
            let expanded_eval = objective(&expanded).unwrap_or_else(|_| penalty_eval());
            simplex[dim] = if objective_value(&expanded_eval) < objective_value(&reflected_eval) {
                SimplexVertex {
                    eta: expanded,
                    eval: expanded_eval,
                }
            } else {
                SimplexVertex {
                    eta: reflected,
                    eval: reflected_eval,
                }
            };
            continue;
        }

        if objective_value(&reflected_eval) < objective_value(&simplex[dim - 1].eval) {
            simplex[dim] = SimplexVertex {
                eta: reflected,
                eval: reflected_eval,
            };
            continue;
        }

        let contract_target =
            if objective_value(&reflected_eval) < objective_value(&simplex[dim].eval) {
                reflected
            } else {
                worst.clone()
            };
        let contracted = clamp_eta(
            centroid
                .iter()
                .zip(contract_target.iter())
                .map(|(c, t)| c + rho * (t - c))
                .collect(),
        );
        let contracted_eval = objective(&contracted).unwrap_or_else(|_| penalty_eval());
        if objective_value(&contracted_eval) < objective_value(&simplex[dim].eval) {
            simplex[dim] = SimplexVertex {
                eta: contracted,
                eval: contracted_eval,
            };
            continue;
        }

        let best = simplex[0].eta.clone();
        for vertex in simplex.iter_mut().skip(1) {
            vertex.eta = clamp_eta(
                best.iter()
                    .zip(vertex.eta.iter())
                    .map(|(b, v)| b + sigma * (v - b))
                    .collect(),
            );
            vertex.eval = objective(&vertex.eta).unwrap_or_else(|_| penalty_eval());
        }
    }

    simplex.sort_by(|a, b| objective_value(&a.eval).total_cmp(&objective_value(&b.eval)));
    NelderMeadResult {
        best_eta: simplex[0].eta.clone(),
        best_eval: simplex[0].eval.clone(),
        iterations,
        simplex_diameter: simplex_diameter(&simplex),
        converged: false,
    }
}

pub fn bfgs_optimize<Eval, F, P>(
    initial_eta: &[f64],
    mut objective: F,
    penalty_eval: P,
    max_iterations: usize,
    tolerance: f64,
) -> NelderMeadResult<Eval>
where
    Eval: Clone + ObjectiveValue,
    F: FnMut(&[f64]) -> Result<Eval, String>,
    P: Fn() -> Eval,
{
    let dim = initial_eta.len();
    let mut eta = clamp_eta(initial_eta.to_vec());
    let mut eval = objective(&eta).unwrap_or_else(|_| penalty_eval());
    let mut inv_hessian = identity_matrix(dim);
    let mut iterations = 0usize;
    let mut final_step = f64::INFINITY;

    while iterations < max_iterations {
        let gradient = finite_difference_gradient(&eta, &eval, &mut objective, &penalty_eval);
        let grad_norm = l2_norm(&gradient);
        if grad_norm <= tolerance {
            return NelderMeadResult {
                best_eta: eta,
                best_eval: eval,
                iterations,
                simplex_diameter: grad_norm,
                converged: true,
            };
        }

        let mut direction = mat_vec_mul(&inv_hessian, &gradient)
            .into_iter()
            .map(|value| -value)
            .collect::<Vec<_>>();
        let directional_derivative = dot(&gradient, &direction);
        if !directional_derivative.is_finite() || directional_derivative >= 0.0 {
            direction = gradient.iter().map(|value| -value).collect();
        }

        let Some((next_eta, next_eval, step_size)) = line_search(
            &eta,
            &eval,
            &direction,
            &gradient,
            &mut objective,
            &penalty_eval,
        ) else {
            return NelderMeadResult {
                best_eta: eta,
                best_eval: eval,
                iterations,
                simplex_diameter: final_step,
                converged: false,
            };
        };

        final_step = step_size * l2_norm(&direction);
        if final_step <= tolerance {
            return NelderMeadResult {
                best_eta: next_eta,
                best_eval: next_eval,
                iterations: iterations + 1,
                simplex_diameter: final_step,
                converged: true,
            };
        }

        let next_gradient =
            finite_difference_gradient(&next_eta, &next_eval, &mut objective, &penalty_eval);
        let s = next_eta
            .iter()
            .zip(eta.iter())
            .map(|(new_value, old_value)| new_value - old_value)
            .collect::<Vec<_>>();
        let y = next_gradient
            .iter()
            .zip(gradient.iter())
            .map(|(new_value, old_value)| new_value - old_value)
            .collect::<Vec<_>>();

        if dot(&s, &y) > 1e-10 {
            inv_hessian = bfgs_inverse_update(inv_hessian, &s, &y);
        } else {
            inv_hessian = identity_matrix(dim);
        }

        eta = next_eta;
        eval = next_eval;
        iterations += 1;
    }

    NelderMeadResult {
        best_eta: eta,
        best_eval: eval,
        iterations,
        simplex_diameter: final_step,
        converged: false,
    }
}

fn simplex_centroid<Eval>(vertices: &[SimplexVertex<Eval>]) -> Vec<f64> {
    let dim = vertices[0].eta.len();
    let mut centroid = vec![0.0; dim];
    for vertex in vertices {
        for (j, value) in vertex.eta.iter().enumerate() {
            centroid[j] += value;
        }
    }
    let denom = vertices.len() as f64;
    for value in &mut centroid {
        *value /= denom;
    }
    centroid
}

fn simplex_diameter<Eval>(simplex: &[SimplexVertex<Eval>]) -> f64 {
    let mut max_distance = 0.0_f64;
    for i in 0..simplex.len() {
        for j in (i + 1)..simplex.len() {
            let distance = simplex[i]
                .eta
                .iter()
                .zip(simplex[j].eta.iter())
                .map(|(a, b)| {
                    let d = a - b;
                    d * d
                })
                .sum::<f64>()
                .sqrt();
            max_distance = max_distance.max(distance);
        }
    }
    max_distance
}

fn clamp_eta(mut eta: Vec<f64>) -> Vec<f64> {
    for value in &mut eta {
        *value = value.clamp(-12.0, 12.0);
    }
    eta
}

fn finite_difference_gradient<Eval, F, P>(
    eta: &[f64],
    eval: &Eval,
    objective: &mut F,
    penalty_eval: &P,
) -> Vec<f64>
where
    Eval: Clone + ObjectiveValue,
    F: FnMut(&[f64]) -> Result<Eval, String>,
    P: Fn() -> Eval,
{
    let base_value = eval.objective_value();
    let mut gradient = vec![0.0; eta.len()];
    for idx in 0..eta.len() {
        let step = 1e-4 * eta[idx].abs().max(1.0);
        let mut eta_forward = eta.to_vec();
        eta_forward[idx] += step;
        eta_forward = clamp_eta(eta_forward);
        let forward = objective(&eta_forward)
            .unwrap_or_else(|_| penalty_eval())
            .objective_value();

        if forward.is_finite() && base_value.is_finite() {
            gradient[idx] = (forward - base_value) / step;
            continue;
        }

        let mut eta_backward = eta.to_vec();
        eta_backward[idx] -= step;
        eta_backward = clamp_eta(eta_backward);
        let backward = objective(&eta_backward)
            .unwrap_or_else(|_| penalty_eval())
            .objective_value();
        if backward.is_finite() && base_value.is_finite() {
            gradient[idx] = (base_value - backward) / step;
        }
    }
    gradient
}

fn line_search<Eval, F, P>(
    eta: &[f64],
    eval: &Eval,
    direction: &[f64],
    gradient: &[f64],
    objective: &mut F,
    penalty_eval: &P,
) -> Option<(Vec<f64>, Eval, f64)>
where
    Eval: Clone + ObjectiveValue,
    F: FnMut(&[f64]) -> Result<Eval, String>,
    P: Fn() -> Eval,
{
    let base_value = eval.objective_value();
    let slope = dot(gradient, direction);
    let mut step_size = 1.0_f64;
    for _ in 0..20 {
        let candidate = clamp_eta(
            eta.iter()
                .zip(direction.iter())
                .map(|(value, delta)| value + step_size * delta)
                .collect(),
        );
        let candidate_eval = objective(&candidate).unwrap_or_else(|_| penalty_eval());
        let candidate_value = candidate_eval.objective_value();
        if candidate_value.is_finite() && candidate_value <= base_value + 1e-4 * step_size * slope {
            return Some((candidate, candidate_eval, step_size));
        }
        step_size *= 0.5;
    }
    None
}

fn identity_matrix(dim: usize) -> Vec<Vec<f64>> {
    let mut matrix = vec![vec![0.0; dim]; dim];
    for i in 0..dim {
        matrix[i][i] = 1.0;
    }
    matrix
}

fn mat_vec_mul(matrix: &[Vec<f64>], vector: &[f64]) -> Vec<f64> {
    matrix
        .iter()
        .map(|row| row.iter().zip(vector.iter()).map(|(a, b)| a * b).sum())
        .collect()
}

fn outer(lhs: &[f64], rhs: &[f64]) -> Vec<Vec<f64>> {
    lhs.iter()
        .map(|l| rhs.iter().map(|r| l * r).collect::<Vec<_>>())
        .collect()
}

fn mat_mul(lhs: &[Vec<f64>], rhs: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let dim = lhs.len();
    let mut out = vec![vec![0.0; dim]; dim];
    for i in 0..dim {
        for k in 0..dim {
            let lhs_ik = lhs[i][k];
            if lhs_ik == 0.0 {
                continue;
            }
            for j in 0..dim {
                out[i][j] += lhs_ik * rhs[k][j];
            }
        }
    }
    out
}

fn mat_add(lhs: &[Vec<f64>], rhs: &[Vec<f64>]) -> Vec<Vec<f64>> {
    lhs.iter()
        .zip(rhs.iter())
        .map(|(left_row, right_row)| {
            left_row
                .iter()
                .zip(right_row.iter())
                .map(|(left, right)| left + right)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn mat_sub(lhs: &[Vec<f64>], rhs: &[Vec<f64>]) -> Vec<Vec<f64>> {
    lhs.iter()
        .zip(rhs.iter())
        .map(|(left_row, right_row)| {
            left_row
                .iter()
                .zip(right_row.iter())
                .map(|(left, right)| left - right)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn mat_scale(matrix: &[Vec<f64>], scalar: f64) -> Vec<Vec<f64>> {
    matrix
        .iter()
        .map(|row| row.iter().map(|value| value * scalar).collect::<Vec<_>>())
        .collect()
}

fn bfgs_inverse_update(inv_hessian: Vec<Vec<f64>>, s: &[f64], y: &[f64]) -> Vec<Vec<f64>> {
    let rho_inv = dot(s, y);
    if !rho_inv.is_finite() || rho_inv <= 1e-10 {
        return inv_hessian;
    }
    let rho = 1.0 / rho_inv;
    let identity = identity_matrix(s.len());
    let sy_t = mat_scale(&outer(s, y), rho);
    let ys_t = mat_scale(&outer(y, s), rho);
    let ss_t = mat_scale(&outer(s, s), rho);
    let left = mat_sub(&identity, &sy_t);
    let right = mat_sub(&identity, &ys_t);
    let middle = mat_mul(&mat_mul(&left, &inv_hessian), &right);
    mat_add(&middle, &ss_t)
}

fn dot(lhs: &[f64], rhs: &[f64]) -> f64 {
    lhs.iter().zip(rhs.iter()).map(|(a, b)| a * b).sum()
}

fn l2_norm(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>().sqrt()
}

fn objective_value<Eval>(eval: &Eval) -> f64
where
    Eval: Clone + ObjectiveValue,
{
    eval.objective_value()
}

pub trait ObjectiveValue {
    fn objective_value(&self) -> f64;
}
