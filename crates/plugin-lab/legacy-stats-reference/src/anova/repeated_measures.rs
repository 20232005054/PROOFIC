use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use nalgebra::DMatrix;
use statrs::distribution::{ContinuousCDF, FisherSnedecor, ChiSquared};

// Mauchly's sphericity test result
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SphericityTest {
    pub w: f64,              // Mauchly's W statistic
    pub chi_square: f64,     // Chi-square approximation
    pub df: usize,           // Degrees of freedom
    pub p_value: f64,        // p-value
    pub epsilon_gg: f64,     // Greenhouse-Geisser epsilon
    pub epsilon_hf: f64,     // Huynh-Feldt epsilon
    pub sphericity_assumed: bool, // Whether sphericity can be assumed
}

// Repeated measures ANOVA result
#[derive(Serialize, Deserialize, Debug)]
pub struct RepeatedMeasuresAnovaResult {
    // Within-subjects effect (Time)
    pub ss_time: f64,
    pub df_time: usize,
    pub ms_time: f64,
    pub f_time: f64,
    pub p_time: f64,
    
    // Error (residual)
    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,
    
    // Between-subjects (individual differences)
    pub ss_subjects: f64,
    pub df_subjects: usize,
    
    // Total
    pub ss_total: f64,
    pub df_total: usize,
    
    // Effect sizes
    pub eta_squared: f64,           // η² = SStime / SST
    pub partial_eta_squared: f64,   // partial η² = SStime / (SStime + SSerror)
    
    // Sphericity test
    pub sphericity: SphericityTest,
    
    // Corrected F-tests (if sphericity violated)
    pub f_time_gg: f64,      // Greenhouse-Geisser corrected F
    pub p_time_gg: f64,
    pub df_time_gg: f64,
    pub df_error_gg: f64,
    
    pub f_time_hf: f64,      // Huynh-Feldt corrected F
    pub p_time_hf: f64,
    pub df_time_hf: f64,
    pub df_error_hf: f64,
    
    pub f_time_lb: f64,      // Lower-bound corrected F
    pub p_time_lb: f64,
    pub df_time_lb: f64,
    pub df_error_lb: f64,
    
    // Descriptive statistics
    pub n_subjects: usize,
    pub n_timepoints: usize,
    pub time_means: Vec<f64>,
    pub time_sds: Vec<f64>,
    pub time_ses: Vec<f64>,  // Standard errors
    pub grand_mean: f64,
}

// Prepare data: matrix where rows are subjects, columns are time points
fn prepare_repeated_measures_data(
    data: &[f64],
    n_subjects: usize,
    n_timepoints: usize,
) -> Result<DMatrix<f64>, String> {
    if data.len() != n_subjects * n_timepoints {
        return Err(format!(
            "Data length {} does not match n_subjects * n_timepoints = {}",
            data.len(),
            n_subjects * n_timepoints
        ));
    }
    
    // Create matrix: rows = subjects, columns = time points
    let matrix = DMatrix::from_row_slice(n_subjects, n_timepoints, data);
    
    // Check for missing values (NaN)
    for val in matrix.iter() {
        if val.is_nan() {
            return Err("Data contains missing values (NaN). Repeated measures ANOVA requires complete data.".to_string());
        }
    }
    
    Ok(matrix)
}

// Calculate Mauchly's test of sphericity (Standard implementation)
fn mauchly_sphericity_test(
    data: &DMatrix<f64>,
) -> Result<SphericityTest, String> {
    let n = data.nrows() as f64;  // number of subjects
    let k = data.ncols();          // number of time points
    
    if k < 3 {
        // Sphericity test not needed for 2 time points
        return Ok(SphericityTest {
            w: 1.0,
            chi_square: 0.0,
            df: 0,
            p_value: 1.0,
            epsilon_gg: 1.0,
            epsilon_hf: 1.0,
            sphericity_assumed: true,
        });
    }
    
    // Step 1: Calculate covariance matrix S
    let mut cov_matrix = DMatrix::zeros(k, k);
    
    for i in 0..k {
        for j in 0..k {
            let col_i = data.column(i);
            let col_j = data.column(j);
            
            let mean_i: f64 = col_i.iter().sum::<f64>() / n;
            let mean_j: f64 = col_j.iter().sum::<f64>() / n;
            
            let mut cov = 0.0;
            for row in 0..data.nrows() {
                cov += (col_i[row] - mean_i) * (col_j[row] - mean_j);
            }
            cov_matrix[(i, j)] = cov / (n - 1.0);
        }
    }
    
    // Step 2: Create orthonormal contrast matrix C
    // C is (k-1) × k matrix of orthonormal contrasts
    // Using Helmert contrasts (standard for repeated measures)
    let mut c_matrix = DMatrix::zeros(k - 1, k);
    
    for i in 0..(k - 1) {
        // Helmert contrast: compare level i+1 to mean of levels 0..i
        let divisor = ((i + 1) * (i + 2)) as f64;
        let scale = (divisor).sqrt();
        
        for j in 0..=i {
            c_matrix[(i, j)] = 1.0 / scale;
        }
        c_matrix[(i, i + 1)] = -((i + 1) as f64) / scale;
    }
    
    // Step 3: Calculate C * S * C'
    let cs = &c_matrix * &cov_matrix;
    let csc = &cs * c_matrix.transpose();
    
    // Step 4: Calculate Mauchly's W
    // W = |C * S * C'| / (trace(C * S * C') / (k-1))^(k-1)
    let det = csc.determinant();
    let trace: f64 = (0..(k-1)).map(|i| csc[(i, i)]).sum();
    let avg_var = trace / (k - 1) as f64;
    
    if avg_var <= 0.0 {
        return Err("Invalid covariance matrix: average variance is non-positive".to_string());
    }
    
    if det < 0.0 {
        return Err("Invalid covariance matrix: determinant is negative".to_string());
    }
    
    // Mauchly's W
    let w = det / avg_var.powi((k - 1) as i32);
    
    // Ensure W is in valid range [0, 1]
    let w = w.max(0.0).min(1.0);
    
    // Step 5: Calculate chi-square approximation
    // χ² = -(n - 1 - (2k² - 3k + 3) / (6(k-1))) * ln(W)
    let k_f = k as f64;
    let correction = (2.0 * k_f * k_f - 3.0 * k_f + 3.0) / (6.0 * (k_f - 1.0));
    let chi_square = -(n - 1.0 - correction) * w.ln();
    
    // Degrees of freedom for chi-square test
    let df = (k * (k - 1) / 2) - 1;
    
    // Step 6: Calculate p-value
    let chi_dist = ChiSquared::new(df as f64)
        .map_err(|e| format!("Failed to create chi-square distribution: {}", e))?;
    let p_value = 1.0 - chi_dist.cdf(chi_square);
    
    // Step 7: Calculate epsilon corrections
    // Greenhouse-Geisser epsilon
    let epsilon_gg = calculate_epsilon_gg(&csc, k);
    
    // Huynh-Feldt epsilon (less conservative correction)
    let epsilon_hf = calculate_epsilon_hf(epsilon_gg, n, k);
    
    Ok(SphericityTest {
        w,
        chi_square,
        df,
        p_value,
        epsilon_gg,
        epsilon_hf,
        sphericity_assumed: p_value > 0.05,
    })
}

// Calculate Greenhouse-Geisser epsilon
fn calculate_epsilon_gg(csc: &DMatrix<f64>, k: usize) -> f64 {
    let k_f = k as f64;
    let p = k - 1; // dimension of CSC matrix
    
    // ε_GG = (trace(CSC)²) / ((k-1) * trace(CSC²))
    let trace_csc: f64 = (0..p).map(|i| csc[(i, i)]).sum();
    let trace_csc_sq = trace_csc * trace_csc;
    
    // Calculate trace(CSC²)
    let csc_squared = csc * csc;
    let trace_csc2: f64 = (0..p).map(|i| csc_squared[(i, i)]).sum();
    
    if trace_csc2 <= 0.0 {
        return 1.0;
    }
    
    let epsilon = trace_csc_sq / ((k_f - 1.0) * trace_csc2);
    
    // Bound epsilon between 1/(k-1) and 1
    let lower_bound = 1.0 / (k_f - 1.0);
    epsilon.max(lower_bound).min(1.0)
}

// Calculate Huynh-Feldt epsilon
fn calculate_epsilon_hf(epsilon_gg: f64, n: f64, k: usize) -> f64 {
    let k_f = k as f64;
    
    // ε_HF = (n(k-1)ε_GG - 2) / ((k-1)(n - 1 - (k-1)ε_GG))
    let numerator = n * (k_f - 1.0) * epsilon_gg - 2.0;
    let denominator = (k_f - 1.0) * (n - 1.0 - (k_f - 1.0) * epsilon_gg);
    
    if denominator <= 0.0 {
        return epsilon_gg;
    }
    
    let epsilon = numerator / denominator;
    
    // Bound epsilon between 1/(k-1) and 1
    let lower_bound = 1.0 / (k_f - 1.0);
    epsilon.max(lower_bound).min(1.0)
}

// Perform repeated measures ANOVA
fn perform_repeated_measures_anova(
    data: &DMatrix<f64>,
) -> Result<RepeatedMeasuresAnovaResult, String> {
    let n_subjects = data.nrows();
    let n_timepoints = data.ncols();
    
    if n_subjects < 2 {
        return Err("At least 2 subjects required".to_string());
    }
    
    if n_timepoints < 2 {
        return Err("At least 2 time points required".to_string());
    }
    
    // Step 1: Calculate means
    let grand_mean: f64 = data.iter().sum::<f64>() / (n_subjects * n_timepoints) as f64;
    
    let mut time_means = vec![0.0; n_timepoints];
    let mut time_sds = vec![0.0; n_timepoints];
    let mut time_ses = vec![0.0; n_timepoints];
    
    for t in 0..n_timepoints {
        let col = data.column(t);
        let mean: f64 = col.iter().sum::<f64>() / n_subjects as f64;
        time_means[t] = mean;
        
        let variance: f64 = col.iter()
            .map(|x| (x - mean).powi(2))
            .sum::<f64>() / (n_subjects - 1) as f64;
        time_sds[t] = variance.sqrt();
        time_ses[t] = time_sds[t] / (n_subjects as f64).sqrt();
    }
    
    let mut subject_means = vec![0.0; n_subjects];
    for s in 0..n_subjects {
        let row = data.row(s);
        subject_means[s] = row.iter().sum::<f64>() / n_timepoints as f64;
    }
    
    // Step 2: Calculate sum of squares
    // SST (total) - total variation
    let ss_total: f64 = data.iter()
        .map(|x| (x - grand_mean).powi(2))
        .sum();
    
    // SSsubjects (between subjects) - individual differences
    let ss_subjects: f64 = subject_means.iter()
        .map(|mean| n_timepoints as f64 * (mean - grand_mean).powi(2))
        .sum();
    
    // SS_within (within subjects) - total variation within subjects
    // This is the sum of squared deviations from each subject's own mean
    let mut ss_within = 0.0;
    for s in 0..n_subjects {
        for t in 0..n_timepoints {
            ss_within += (data[(s, t)] - subject_means[s]).powi(2);
        }
    }
    
    // SStime (time main effect)
    // Based on deviations of time means from grand mean
    let ss_time: f64 = time_means.iter()
        .map(|mean| n_subjects as f64 * (mean - grand_mean).powi(2))
        .sum();
    
    // SSerror (Subject × Time interaction)
    // This is the within-subject variation that's NOT explained by time
    // SS_error = SS_within - SS_time
    let ss_error = ss_within - ss_time;
    
    // Verify: SS_total should equal SS_subjects + SS_within
    // And: SS_within should equal SS_time + SS_error
    if (ss_total - (ss_subjects + ss_within)).abs() > 1e-6 {
        return Err(format!(
            "Sum of squares decomposition error: SS_total ({}) != SS_subjects ({}) + SS_within ({})",
            ss_total, ss_subjects, ss_within
        ));
    }
    
    // Step 3: Degrees of freedom
    let df_total = n_subjects * n_timepoints - 1;
    let df_subjects = n_subjects - 1;
    let df_time = n_timepoints - 1;
    let df_error = df_subjects * df_time;
    
    // Step 4: Mean squares
    let ms_time = ss_time / df_time as f64;
    let ms_error = ss_error / df_error as f64;
    
    if ms_error == 0.0 {
        return Err("Error mean square is 0, cannot calculate F statistic".to_string());
    }
    
    // Step 5: F statistic (assuming sphericity)
    let f_time = ms_time / ms_error;
    
    // Step 6: p-value (assuming sphericity)
    let f_dist = FisherSnedecor::new(df_time as f64, df_error as f64)
        .map_err(|e| format!("Failed to create F distribution: {}", e))?;
    let p_time = 1.0 - f_dist.cdf(f_time);
    
    // Step 7: Sphericity test
    let sphericity = mauchly_sphericity_test(data)?;
    
    // Step 8: Corrected tests (Greenhouse-Geisser)
    let df_time_gg = df_time as f64 * sphericity.epsilon_gg;
    let df_error_gg = df_error as f64 * sphericity.epsilon_gg;
    
    let f_dist_gg = FisherSnedecor::new(df_time_gg, df_error_gg)
        .map_err(|e| format!("Failed to create F distribution for GG correction: {}", e))?;
    let p_time_gg = 1.0 - f_dist_gg.cdf(f_time);
    
    // Step 9: Corrected tests (Huynh-Feldt)
    let df_time_hf = df_time as f64 * sphericity.epsilon_hf;
    let df_error_hf = df_error as f64 * sphericity.epsilon_hf;
    
    let f_dist_hf = FisherSnedecor::new(df_time_hf, df_error_hf)
        .map_err(|e| format!("Failed to create F distribution for HF correction: {}", e))?;
    let p_time_hf = 1.0 - f_dist_hf.cdf(f_time);
    
    // Step 10: Lower-bound correction (most conservative)
    let epsilon_lb = 1.0 / (n_timepoints - 1) as f64;
    let df_time_lb = df_time as f64 * epsilon_lb;
    let df_error_lb = df_error as f64 * epsilon_lb;
    
    let f_dist_lb = FisherSnedecor::new(df_time_lb, df_error_lb)
        .map_err(|e| format!("Failed to create F distribution for LB correction: {}", e))?;
    let p_time_lb = 1.0 - f_dist_lb.cdf(f_time);
    
    // Step 11: Calculate effect sizes
    let eta_squared = ss_time / ss_total;
    let partial_eta_squared = ss_time / (ss_time + ss_error);
    
    Ok(RepeatedMeasuresAnovaResult {
        ss_time,
        df_time,
        ms_time,
        f_time,
        p_time,
        ss_error,
        df_error,
        ms_error,
        ss_subjects,
        df_subjects,
        ss_total,
        df_total,
        eta_squared,
        partial_eta_squared,
        sphericity,
        f_time_gg: f_time,
        p_time_gg,
        df_time_gg,
        df_error_gg,
        f_time_hf: f_time,
        p_time_hf,
        df_time_hf,
        df_error_hf,
        f_time_lb: f_time,
        p_time_lb,
        df_time_lb,
        df_error_lb,
        n_subjects,
        n_timepoints,
        time_means,
        time_sds,
        time_ses,
        grand_mean,
    })
}

// WASM export function
#[wasm_bindgen]
pub fn repeated_measures_anova(
    data_js: JsValue,
    n_subjects: usize,
    n_timepoints: usize,
) -> Result<JsValue, JsValue> {
    // Parse input data
    let data: Vec<f64> = serde_wasm_bindgen::from_value(data_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse data: {}", e)))?;
    
    // Prepare data matrix
    let matrix = prepare_repeated_measures_data(&data, n_subjects, n_timepoints)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // Perform analysis
    let result = perform_repeated_measures_anova(&matrix)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // Return result
    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {}", e)))
}
