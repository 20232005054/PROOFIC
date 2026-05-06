
 use super::pearson::pearson_coefficient;
 use super::preprocess::preprocess;
 use super::rank::rank_average_ties;
 use super::types::CorrelationResult;

 pub fn spearman(x: &[f64], y: &[f64]) -> Result<CorrelationResult, String> {
     if x.len() != y.len() {
         return Err("x and y must have the same length".to_string());
     }

     let (xi, yi) = preprocess(x, y)?;
     if xi.len() < 2 {
         return Err("need at least 2 valid (finite) pairs".to_string());
     }

     let rx = rank_average_ties(&xi);
     let ry = rank_average_ties(&yi);

     let coefficient = pearson_coefficient(&rx, &ry)?;

     Ok(CorrelationResult {
         n_used: xi.len(),
         coefficient,
         p_value: None,
         ci_low: None,
         ci_high: None,
     })
 }

