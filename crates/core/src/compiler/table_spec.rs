use serde::{Deserialize, Serialize};

use crate::binding::ResultBindingSpec;
use crate::compiler::ShellSpec;
use crate::compiler::{CompiledContrastContract, CompiledSummaryContract};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableSpec {
    pub table_id: String,
    pub shell: ShellSpec,
    pub bindings: ResultBindingSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledTableContract {
    Summary(CompiledSummaryContract),
    Contrast(CompiledContrastContract),
}
