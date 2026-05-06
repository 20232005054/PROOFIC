use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MissingDataMethod {
    Locf,
    Wocf,
    ReferenceBasedImputation,
}
