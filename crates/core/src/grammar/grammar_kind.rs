use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrammarKind {
    Aggregation,
    Contrast,
    Model,
    HierarchyTransition,
    Record,
    EvaluationScenario,
}
