use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConstraintPatch {
    pub notes: Vec<String>,
}
