use serde::{Deserialize, Serialize};

// preview_mode 是渲染态，而不是 DSL 分析语义。
// 这一层只决定同一份 layout/value 在当前 preview 中以哪种展示状态输出。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewMode {
    Shell,
    Final,
}

impl Default for PreviewMode {
    fn default() -> Self {
        Self::Final
    }
}
