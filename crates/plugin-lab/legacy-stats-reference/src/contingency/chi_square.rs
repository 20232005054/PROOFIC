use serde::Serialize;
use statrs::distribution::{ChiSquared, ContinuousCDF};

#[derive(Serialize)]
pub struct ChiSquareResult {
    pub chi2: f64,
    pub df: usize,
    pub p_value: f64,
    pub expected: Vec<f64>,
    pub row_sums: Vec<f64>,
    pub col_sums: Vec<f64>,
    pub n: f64,
    pub standardized_residuals: Vec<f64>,
    pub adjusted_residuals: Vec<f64>,
    pub cells_below_5: usize,
    pub total_cells: usize,
    pub phi: Option<f64>,
}

fn clamp01(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

pub fn chi_square_independence_impl(
    table: Vec<f64>,
    rows: usize,
    cols: usize,
) -> Result<ChiSquareResult, String> {
    if rows == 0 || cols == 0 {
        return Err("chi_square_independence_impl: rows and cols must be > 0".to_string());
    }
    if table.len() != rows * cols {
        return Err("chi_square_independence_impl: table length must equal rows*cols".to_string());
    }

    // 1) 校验：频数不能为负，且必须是有限数
    for &x in table.iter() {
        if !x.is_finite() {
            return Err("chi_square_independence_impl: table contains non-finite value".to_string());
        }
        if x < 0.0 {
            return Err("chi_square_independence_impl: table contains negative count".to_string());
        }
    }

    // 2) 计算行和、列和、总和
    let mut row_sums = vec![0.0f64; rows];
    let mut col_sums = vec![0.0f64; cols];
    let mut n = 0.0f64;

    for r in 0..rows {
        for c in 0..cols {
            let v = table[r * cols + c];
            row_sums[r] += v;
            col_sums[c] += v;
            n += v;
        }
    }

    if n <= 0.0 {
        return Err("chi_square_independence_impl: total count must be > 0".to_string());
    }

    // 3) 期望频数 E_ij = rowSum_i * colSum_j / n
    let mut expected = vec![0.0f64; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            expected[r * cols + c] = row_sums[r] * col_sums[c] / n;
        }
    }

    // 4) chi-square 统计量：sum (O-E)^2/E
    //    注意 E=0 时不能除，若 E=0 且 O>0 代表矛盾（在独立模型下不可能），直接报错更清晰。
    let mut chi2 = 0.0f64;
    for r in 0..rows {
        for c in 0..cols {
            let o = table[r * cols + c];
            let e = expected[r * cols + c];
            if e == 0.0 {
                if o == 0.0 {
                    continue;
                } else {
                    return Err("chi_square_independence_impl: expected frequency is 0 but observed is > 0".to_string());
                }
            }
            let diff = o - e;
            chi2 += diff * diff / e;
        }
    }

    // 5) 自由度 df = (r-1)(c-1)
    if rows < 2 || cols < 2 {
        return Err("chi_square_independence_impl: need at least 2 rows and 2 cols".to_string());
    }
    let df = (rows - 1) * (cols - 1);

    // 6) p-value（右尾）
    let dist = ChiSquared::new(df as f64)
        .map_err(|_| "chi_square_independence_impl: invalid ChiSquared distribution".to_string())?;
    let p_value = clamp01(1.0 - dist.cdf(chi2));

    // 7) 计算标准化残差和调整残差
    let mut standardized_residuals = vec![0.0f64; rows * cols];
    let mut adjusted_residuals = vec![0.0f64; rows * cols];
    let mut cells_below_5 = 0usize;
    
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            let o = table[idx];
            let e = expected[idx];
            
            if e < 5.0 {
                cells_below_5 += 1;
            }
            
            if e > 0.0 {
                // 标准化残差: (O - E) / sqrt(E)
                standardized_residuals[idx] = (o - e) / e.sqrt();
                
                // 调整残差: (O - E) / sqrt(E * (1 - row_prop) * (1 - col_prop))
                let row_prop = row_sums[r] / n;
                let col_prop = col_sums[c] / n;
                let variance = e * (1.0 - row_prop) * (1.0 - col_prop);
                if variance > 0.0 {
                    adjusted_residuals[idx] = (o - e) / variance.sqrt();
                }
            }
        }
    }

    // 8) 计算Phi系数（仅对2x2表）
    let phi = if rows == 2 && cols == 2 {
        Some((chi2 / n).sqrt())
    } else {
        None
    };

    let total_cells = rows * cols;

    Ok(ChiSquareResult {
        chi2,
        df,
        p_value,
        expected,
        row_sums,
        col_sums,
        n,
        standardized_residuals,
        adjusted_residuals,
        cells_below_5,
        total_cells,
        phi,
    })
}