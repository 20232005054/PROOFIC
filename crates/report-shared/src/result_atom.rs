use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AtomValue {
    Number(f64),
    Text(String),
    Bool(bool),
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultAtom {
    pub atom_id: String,
    pub semantic_unit_id: String,
    pub metric_key: String,
    pub result_family: ResultFamilyKind,
    pub value: AtomValue,
    pub components: Vec<ResultAtomComponent>,
    pub unit: Option<String>,
    pub dimensions: Vec<ResultAtomDimension>,
    pub provenance_refs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultFamilyKind {
    Descriptive,
    Inference,
    ModelEstimate,
    Decision,
    ListingValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultAtomComponent {
    pub key: String,
    pub value: AtomValue,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultAtomDimension {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultAtomBundle {
    pub plugin_key: String,
    pub atoms: Vec<ResultAtom>,
    pub diagnostics: Vec<crate::Diagnostic>,
}
