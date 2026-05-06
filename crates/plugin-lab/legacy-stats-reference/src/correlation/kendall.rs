
 use super::preprocess::preprocess;
 use super::types::CorrelationResult;

 pub fn kendall_tau_b(x: &[f64], y: &[f64]) -> Result<CorrelationResult, String> {
     if x.len() != y.len() {
         return Err("x and y must have the same length".to_string());
     }

     let (xi, yi) = preprocess(x, y)?;
     let n = xi.len();
     if n < 2 {
         return Err("need at least 2 valid (finite) pairs".to_string());
     }

     let mut c: i64 = 0;
     let mut d: i64 = 0;
     let mut tx: i64 = 0;
     let mut ty: i64 = 0;

     for i in 0..n {
         for j in (i + 1)..n {
             let dx = xi[i] - xi[j];
             let dy = yi[i] - yi[j];

             if dx == 0.0 && dy == 0.0 {
                 continue;
             }
             if dx == 0.0 {
                 tx += 1;
                 continue;
             }
             if dy == 0.0 {
                 ty += 1;
                 continue;
             }

             let prod = dx * dy;
             if prod > 0.0 {
                 c += 1;
             } else if prod < 0.0 {
                 d += 1;
             }
         }
     }

     let cd = (c + d) as f64;
     let denom = ((cd + tx as f64) * (cd + ty as f64)).sqrt();
     if denom == 0.0 {
         return Err("kendall tau-b undefined when denominator is zero".to_string());
     }

     let coefficient = (c - d) as f64 / denom;
     Ok(CorrelationResult {
         n_used: n,
         coefficient,
         p_value: None,
         ci_low: None,
         ci_high: None,
     })
 }

