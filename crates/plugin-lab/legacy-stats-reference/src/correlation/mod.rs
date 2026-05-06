
 pub mod kendall;
 pub mod pearson;
 pub mod preprocess;
 pub mod rank;
 pub mod spearman;
 pub mod types;

 pub use types::{CorrelationMethod, CorrelationResult};

 use std::str::FromStr;
 use statrs::distribution::{ContinuousCDF, Normal, StudentsT};

 #[derive(Clone, Copy, Debug, PartialEq, Eq)]
 pub enum Tail {
     TwoSided,
     Greater,
     Less,
 }

 impl FromStr for Tail {
     type Err = String;

     fn from_str(s: &str) -> Result<Self, Self::Err> {
         match s.trim().to_lowercase().as_str() {
             "two" | "two_sided" | "two-sided" | "two_tailed" | "two-tailed" | "双尾" => Ok(Self::TwoSided),
             "greater" | ">" | "positive" | "单尾" | "单尾正" => Ok(Self::Greater),
             "less" | "<" | "negative" | "单尾负" => Ok(Self::Less),
             _ => Err(format!("unknown tail: {s}")),
         }
     }
 }

 pub fn correlation_impl(method: CorrelationMethod, x: &[f64], y: &[f64]) -> Result<CorrelationResult, String> {
     match method {
         CorrelationMethod::Pearson => pearson::pearson(x, y),
         CorrelationMethod::Spearman => spearman::spearman(x, y),
         CorrelationMethod::Kendall => kendall::kendall_tau_b(x, y),
     }
 }

 fn p_value_from_t(t: f64, df: f64, tail: Tail) -> f64 {
     let dist = StudentsT::new(0.0, 1.0, df).unwrap();
     match tail {
         Tail::TwoSided => {
             let p = 1.0 - dist.cdf(t.abs());
             (2.0 * p).min(1.0).max(0.0)
         }
         Tail::Greater => (1.0 - dist.cdf(t)).min(1.0).max(0.0),
         Tail::Less => dist.cdf(t).min(1.0).max(0.0),
     }
 }

 fn p_value_from_z(z: f64, tail: Tail) -> f64 {
     let normal = Normal::new(0.0, 1.0).unwrap();
     match tail {
         Tail::TwoSided => {
             let p = 1.0 - normal.cdf(z.abs());
             (2.0 * p).min(1.0).max(0.0)
         }
         Tail::Greater => (1.0 - normal.cdf(z)).min(1.0).max(0.0),
         Tail::Less => normal.cdf(z).min(1.0).max(0.0),
     }
 }

 fn fisher_ci(r: f64, n: usize, level: f64) -> Option<(f64, f64)> {
     if n <= 3 {
         return None;
     }
     if !r.is_finite() {
         return None;
     }
     if r.abs() >= 1.0 {
         return None;
     }
     if !(0.0 < level && level < 1.0) {
         return None;
     }

     let normal = Normal::new(0.0, 1.0).ok()?;
     let alpha = 1.0 - level;
     let z_crit = normal.inverse_cdf(1.0 - alpha / 2.0);
     let z = r.atanh();
     let se = 1.0 / ((n as f64 - 3.0).sqrt());
     let lo = (z - z_crit * se).tanh();
     let hi = (z + z_crit * se).tanh();
     Some((lo, hi))
 }

 pub fn correlation_adv_impl(
     method: CorrelationMethod,
     x: &[f64],
     y: &[f64],
     compute_p_value: bool,
     tail: Tail,
     compute_ci: bool,
     ci_level: f64,
 ) -> Result<CorrelationResult, String> {
     let mut base = correlation_impl(method, x, y)?;
     let n = base.n_used;

     if compute_p_value {
         let r = base.coefficient;
         let p = match method {
             CorrelationMethod::Pearson | CorrelationMethod::Spearman => {
                 if n <= 2 || !r.is_finite() || r.abs() >= 1.0 {
                     None
                 } else {
                     let df = (n - 2) as f64;
                     let t = r * ((df) / (1.0 - r * r)).sqrt();
                     Some(p_value_from_t(t, df, tail))
                 }
             }
             CorrelationMethod::Kendall => {
                 if n < 2 || !r.is_finite() {
                     None
                 } else {
                     let nn = n as f64;
                     let denom = (2.0 * (2.0 * nn + 5.0)).sqrt();
                     if denom == 0.0 {
                         None
                     } else {
                         let z = r * (3.0 * (nn * (nn - 1.0)).sqrt()) / denom;
                         Some(p_value_from_z(z, tail))
                     }
                 }
             }
         };
         base.p_value = p;
     }

     if compute_ci {
         let r = base.coefficient;
         let ci = match method {
             CorrelationMethod::Pearson | CorrelationMethod::Spearman => fisher_ci(r, n, ci_level),
             CorrelationMethod::Kendall => None,
         };
         if let Some((lo, hi)) = ci {
             base.ci_low = Some(lo);
             base.ci_high = Some(hi);
         }
     }

     Ok(base)
 }

