use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableIntentKind {
    Summary,
    Contrast,
    Model,
    Listing,
}
