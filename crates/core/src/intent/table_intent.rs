use crate::domain::TableIntentKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableIntent {
    pub intent_id: String,
    pub kind: TableIntentKind,
    pub dataset_id: String,
    pub title: String,
}
