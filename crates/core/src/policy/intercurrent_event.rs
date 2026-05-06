use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntercurrentEventStrategy {
    pub strategy_id: String,
    pub labels: Vec<String>,
}
