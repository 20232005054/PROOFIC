use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EstimandStrategy {
    TreatmentPolicy,
    Hypothetical,
    Composite,
    PrincipalStratum,
    WhileOnTreatment,
}
