use report_shared::{AtomValue, ResultAtom, ResultAtomComponent, ResultFamilyKind};

pub fn atom(
    atom_id: &str,
    semantic_unit_id: &str,
    metric_key: &str,
    result_family: ResultFamilyKind,
    value: AtomValue,
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id.to_string(),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family,
        value,
        components: Vec::new(),
        unit: None,
        dimensions: Vec::new(),
        provenance_refs: Vec::new(),
    }
}

pub fn composite_atom(
    atom_id: &str,
    semantic_unit_id: &str,
    metric_key: &str,
    result_family: ResultFamilyKind,
    components: Vec<ResultAtomComponent>,
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id.to_string(),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family,
        value: AtomValue::Missing,
        components,
        unit: None,
        dimensions: Vec::new(),
        provenance_refs: Vec::new(),
    }
}

pub fn preprocess_finite(values: &[f64]) -> Vec<f64> {
    values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect()
}

pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

pub fn sample_sd(values: &[f64], mean: f64) -> f64 {
    let sum_squares = values
        .iter()
        .map(|value| {
            let diff = value - mean;
            diff * diff
        })
        .sum::<f64>();
    (sum_squares / ((values.len() as f64) - 1.0)).sqrt()
}
