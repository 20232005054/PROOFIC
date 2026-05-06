use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetProfile {
    pub dataset_name: String,
    pub variables: Vec<VariableProfile>,
    #[serde(default)]
    pub level_paths: Vec<LevelPathProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableProfile {
    pub name: String,
    pub label: Option<String>,
    #[serde(default)]
    pub value_type: Option<VariableValueType>,
    pub role: Option<VariableProfileRole>,
    pub levels: Vec<LevelProfile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableValueType {
    Continuous,
    Categorical,
    Ordinal,
    Boolean,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableProfileRole {
    Treatment,
    Visit,
    Subject,
    Population,
    Analysis,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelProfile {
    pub value: String,
    pub label: String,
    pub order: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelPathProfile {
    pub variables: Vec<String>,
    pub members: Vec<LevelPathMemberProfile>,
    pub order: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelPathMemberProfile {
    pub variable: String,
    pub value: String,
    pub label: String,
}

impl DatasetProfile {
    pub fn variable(&self, name: &str) -> Option<&VariableProfile> {
        self.variables.iter().find(|variable| variable.name == name)
    }
}
