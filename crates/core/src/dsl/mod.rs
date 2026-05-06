pub mod ast;
pub mod diagnostic;
pub mod lexer;
pub mod normalize;
pub mod parser;
pub mod validate;

pub use ast::{
    AdjustStmt, AlphaStmt, CompareColumnsStmt, CompareMethodName, ComparePolicyKind,
    ComparePolicyStmt, CompareStmt, ContrastBlock, ContrastCompareStmt, ContrastConfigStmt,
    ContrastHead, DslDocument, EffectStmt, EquivalenceStmt, ExpectedCountThresholdStmt,
    FilterExpr, Identifier, LayoutStmt, LiteralValue, MethodName, MethodStmt, MetricName,
    NonInferiorityStmt, NormalityAlphaStmt, NormalityRuleStmt, OrdinalStmt, PairedStmt,
    PopulationStmt, PValueDigitsStmt, PValueFloorStmt, PValueStyleStmt, ReportStmt, ShowItem,
    ShowStmt, SidednessStmt, SuperiorityStmt,
    SmallSampleTotalThresholdStmt, SourceSpan, SparseCellRatioThresholdStmt, StatsStmt,
    SummaryBlock, SummaryConfigStmt, SummaryHead, TableBlock, TitleStmt, UseStmt, VariableKind,
    VisitStmt, WhereStmt,
};
pub use diagnostic::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
pub use lexer::{lex, Token, TokenKind};
pub use normalize::{
    normalize_contrast_block, normalize_summary_block, NormalizeContext, ValueOrigin,
};
pub use parser::parse_document;
pub use validate::validate_normalized_summary_intent;
