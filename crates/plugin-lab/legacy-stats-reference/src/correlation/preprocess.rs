pub fn preprocess(x: &[f64], y: &[f64]) -> Result<(Vec<f64>, Vec<f64>), String> {
    if x.len() != y.len() {
        return Err("x and y must have the same length".to_string());
    }

    let mut xi = Vec::with_capacity(x.len());
    let mut yi = Vec::with_capacity(y.len());

    for i in 0..x.len() {
        if x[i].is_finite() && y[i].is_finite() {
            xi.push(x[i]);
            yi.push(y[i]);
        }
    }

    Ok((xi, yi))
}