use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityAnalysisSpec {
    pub family: String,
    pub methods: Vec<String>,
}
