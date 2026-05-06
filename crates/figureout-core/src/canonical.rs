use report_shared::ExecutionPlan;
use serde::{Deserialize, Serialize};

use crate::RenderSpec;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalFigure {
    pub figure_id: String,
    pub semantic_pattern: Option<String>,
    pub dataset: Option<String>,
    pub source_result_id: Option<String>,
    pub population: Option<String>,
    pub render_spec: RenderSpec,
    pub required_plugins: Vec<String>,
    pub execution_plan: ExecutionPlan,
}
