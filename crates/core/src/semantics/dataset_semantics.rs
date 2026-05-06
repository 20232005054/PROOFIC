use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetSemanticProfile {
    pub dataset_name: String,
    pub grain: String,
    pub dataset_class: Option<String>,
    pub subject_id_variable: Option<String>,
    pub treatment_variable: Option<String>,
    pub visit_variable: Option<String>,
    pub population_variables: Vec<String>,
}
