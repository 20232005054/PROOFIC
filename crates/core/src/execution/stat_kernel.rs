#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericSummaryStats {
    pub n: usize,
    pub mean: f64,
    pub sample_variance: f64,
    pub min: f64,
    pub max: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
}

pub fn describe_numeric_values(values: &[f64]) -> Option<NumericSummaryStats> {
    if values.is_empty() {
        return None;
    }

    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let sample_variance = if values.len() > 1 {
        values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (values.len() as f64 - 1.0)
    } else {
        0.0
    };

    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));

    Some(NumericSummaryStats {
        n: values.len(),
        mean,
        sample_variance,
        min: *sorted.first().expect("sorted first"),
        max: *sorted.last().expect("sorted last"),
        median: percentile(&sorted, 0.5),
        q1: percentile(&sorted, 0.25),
        q3: percentile(&sorted, 0.75),
    })
}

pub fn percentile(values: &[f64], position: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }

    let rank = position.clamp(0.0, 1.0) * (values.len().saturating_sub(1)) as f64;
    let lower_index = rank.floor() as usize;
    let upper_index = rank.ceil() as usize;

    if lower_index == upper_index {
        values[lower_index]
    } else {
        let lower = values[lower_index];
        let upper = values[upper_index];
        lower + (upper - lower) * (rank - lower_index as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_numeric_values_returns_basic_summary_statistics() {
        let stats = describe_numeric_values(&[1.0, 2.0, 3.0, 4.0]).expect("stats");

        assert_eq!(stats.n, 4);
        assert!((stats.mean - 2.5).abs() < 1e-9);
        assert!((stats.sample_variance - 1.6666666667).abs() < 1e-6);
        assert_eq!(stats.min, 1.0);
        assert_eq!(stats.max, 4.0);
        assert_eq!(stats.median, 2.5);
        assert_eq!(stats.q1, 1.75);
        assert_eq!(stats.q3, 3.25);
    }
}
