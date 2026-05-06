use crate::dsl::ast::{FilterExpr, SourceSpan};
use crate::dsl::normalize::ValueOrigin;
use serde::{Deserialize, Serialize};

// summary / contrast 共用的标准化原语放到独立模块，避免 contrast 再反向依赖 summary。
// 这样后续新增 model 或其他 analysis intent 时，也能直接复用这一层稳定合同。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueWithOrigin<T> {
    pub value: T,
    pub origin: ValueOrigin,
    pub span: SourceSpan,
}

pub type DatasetRefWithOrigin = ValueWithOrigin<String>;
pub type TemplateRefWithOrigin = ValueWithOrigin<String>;
pub type TitleWithOrigin = ValueWithOrigin<Option<String>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterExprWithOrigin {
    pub value: FilterExpr,
    pub source_kind: FilterSourceKind,
    pub origin: ValueOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterSourceKind {
    Where,
    Population,
    Visit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareMethodNameRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareColumnRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparePolicyNameRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumericValueRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisMethodNameRef {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportItemRef {
    pub value: String,
    pub span: SourceSpan,
}
