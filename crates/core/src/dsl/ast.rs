use serde::{Deserialize, Serialize};

// 所有 DSL 节点都保留源码坐标，便于 diagnostics 和 provenance 回溯到作者输入。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SourceSpan {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

impl SourceSpan {
    pub fn new(start_line: usize, start_col: usize, end_line: usize, end_col: usize) -> Self {
        Self {
            start_line,
            start_col,
            end_line,
            end_col,
        }
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            start_line: self.start_line,
            start_col: self.start_col,
            end_line: other.end_line,
            end_col: other.end_col,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identifier {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricName {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareMethodName {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MethodName {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DslDocument {
    pub blocks: Vec<TableBlock>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableBlock {
    Summary(SummaryBlock),
    Contrast(ContrastBlock),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryBlock {
    pub head: SummaryHead,
    pub configs: Vec<SummaryConfigStmt>,
    pub span: SourceSpan,
    pub end_span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryHead {
    pub variables: Vec<Identifier>,
    pub group_by: Option<Identifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastBlock {
    pub head: ContrastHead,
    pub configs: Vec<ContrastConfigStmt>,
    pub span: SourceSpan,
    pub end_span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastHead {
    pub response_variable: Identifier,
    pub group_by: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummaryConfigStmt {
    Use(UseStmt),
    Where(WhereStmt),
    Population(PopulationStmt),
    Visit(VisitStmt),
    Stats(StatsStmt),
    Ordinal(OrdinalStmt),
    Compare(CompareStmt),
    CompareColumns(CompareColumnsStmt),
    ComparePolicy(ComparePolicyStmt),
    NormalityRule(NormalityRuleStmt),
    NormalityAlpha(NormalityAlphaStmt),
    ExpectedCountThreshold(ExpectedCountThresholdStmt),
    SparseCellRatioThreshold(SparseCellRatioThresholdStmt),
    SmallSampleTotalThreshold(SmallSampleTotalThresholdStmt),
    PValueDigits(PValueDigitsStmt),
    PValueFloor(PValueFloorStmt),
    PValueStyle(PValueStyleStmt),
    Method(MethodStmt),
    Adjust(AdjustStmt),
    Report(ReportStmt),
    Show(ShowStmt),
    Title(TitleStmt),
}

impl SummaryConfigStmt {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::Use(stmt) => stmt.span,
            Self::Where(stmt) => stmt.span,
            Self::Population(stmt) => stmt.span,
            Self::Visit(stmt) => stmt.span,
            Self::Stats(stmt) => stmt.span,
            Self::Ordinal(stmt) => stmt.span,
            Self::Compare(stmt) => stmt.span,
            Self::CompareColumns(stmt) => stmt.span,
            Self::ComparePolicy(stmt) => stmt.span,
            Self::NormalityRule(stmt) => stmt.span,
            Self::NormalityAlpha(stmt) => stmt.span,
            Self::ExpectedCountThreshold(stmt) => stmt.span,
            Self::SparseCellRatioThreshold(stmt) => stmt.span,
            Self::SmallSampleTotalThreshold(stmt) => stmt.span,
            Self::PValueDigits(stmt) => stmt.span,
            Self::PValueFloor(stmt) => stmt.span,
            Self::PValueStyle(stmt) => stmt.span,
            Self::Method(stmt) => stmt.span,
            Self::Adjust(stmt) => stmt.span,
            Self::Report(stmt) => stmt.span,
            Self::Show(stmt) => stmt.span,
            Self::Title(stmt) => stmt.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContrastConfigStmt {
    Use(UseStmt),
    Where(WhereStmt),
    Population(PopulationStmt),
    Subject(SubjectStmt),
    Visit(VisitStmt),
    Paired(PairedStmt),
    PairedContrast(ContrastCompareStmt),
    PairedStrategy(ContrastCompareStrategyStmt),
    Score(ScoreStmt),
    CompareContrast(ContrastCompareStmt),
    CompareStrategy(ContrastCompareStrategyStmt),
    Effect(EffectStmt),
    Method(MethodStmt),
    Superiority(SuperiorityStmt),
    NonInferiority(NonInferiorityStmt),
    Equivalence(EquivalenceStmt),
    SuccessLevel(SuccessLevelStmt),
    Alpha(AlphaStmt),
    Sidedness(SidednessStmt),
    Adjust(AdjustStmt),
    Report(ReportStmt),
    Layout(LayoutStmt),
    Title(TitleStmt),
}

impl ContrastConfigStmt {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::Use(stmt) => stmt.span,
            Self::Where(stmt) => stmt.span,
            Self::Population(stmt) => stmt.span,
            Self::Subject(stmt) => stmt.span,
            Self::Visit(stmt) => stmt.span,
            Self::Paired(stmt) => stmt.span,
            Self::PairedContrast(stmt) => stmt.span,
            Self::PairedStrategy(stmt) => stmt.span,
            Self::Score(stmt) => stmt.span,
            Self::CompareContrast(stmt) => stmt.span,
            Self::CompareStrategy(stmt) => stmt.span,
            Self::Effect(stmt) => stmt.span,
            Self::Method(stmt) => stmt.span,
            Self::Superiority(stmt) => stmt.span,
            Self::NonInferiority(stmt) => stmt.span,
            Self::Equivalence(stmt) => stmt.span,
            Self::SuccessLevel(stmt) => stmt.span,
            Self::Alpha(stmt) => stmt.span,
            Self::Sidedness(stmt) => stmt.span,
            Self::Adjust(stmt) => stmt.span,
            Self::Report(stmt) => stmt.span,
            Self::Layout(stmt) => stmt.span,
            Self::Title(stmt) => stmt.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseStmt {
    pub dataset: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhereStmt {
    pub expr: FilterExpr,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationStmt {
    pub variable: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectStmt {
    pub variable: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisitStmt {
    pub variable: Identifier,
    pub value: Option<LiteralValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedStmt {
    pub variable: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreStmt {
    pub variable: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatsStmt {
    pub kind: VariableKind,
    pub metrics: Vec<MetricName>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdinalStmt {
    pub variables: Vec<Identifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareStmt {
    pub group_by: Option<Identifier>,
    pub method: Option<CompareMethodName>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareColumnsStmt {
    pub columns: Vec<Identifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparePolicyStmt {
    pub kind: ComparePolicyKind,
    pub policy: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalityRuleStmt {
    pub rule: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalityAlphaStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpectedCountThresholdStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparseCellRatioThresholdStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmallSampleTotalThresholdStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PValueDigitsStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PValueFloorStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PValueStyleStmt {
    pub value: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComparePolicyKind {
    Continuous,
    Categorical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastCompareStmt {
    pub reference: LiteralValue,
    pub comparators: Vec<LiteralValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastCompareStrategyStmt {
    pub strategy: Identifier,
    pub reference: Option<LiteralValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectStmt {
    pub effect: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MethodStmt {
    pub method: MethodName,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuperiorityStmt {
    pub direction: Option<Identifier>,
    pub margin: Option<LiteralValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonInferiorityStmt {
    pub direction: Identifier,
    pub margin: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquivalenceStmt {
    pub symmetric_margin: Option<LiteralValue>,
    pub lower_margin: Option<LiteralValue>,
    pub upper_margin: Option<LiteralValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuccessLevelStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlphaStmt {
    pub value: LiteralValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidednessStmt {
    pub value: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdjustStmt {
    pub variables: Vec<Identifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportStmt {
    pub items: Vec<Identifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowStmt {
    pub items: Vec<ShowItem>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleStmt {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutStmt {
    pub shell: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VariableKind {
    Continuous,
    Categorical,
    Binary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShowItem {
    Total,
    N,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterExpr {
    Identifier(Identifier),
    Literal(LiteralValue),
    Comparison {
        left: Box<FilterExpr>,
        op: ComparisonOp,
        right: Box<FilterExpr>,
        span: SourceSpan,
    },
    Not {
        expr: Box<FilterExpr>,
        span: SourceSpan,
    },
    Logical {
        left: Box<FilterExpr>,
        op: LogicalOp,
        right: Box<FilterExpr>,
        span: SourceSpan,
    },
}

impl FilterExpr {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::Identifier(ident) => ident.span,
            Self::Literal(lit) => lit.span(),
            Self::Comparison { span, .. } => *span,
            Self::Not { span, .. } => *span,
            Self::Logical { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiteralValue {
    String { value: String, span: SourceSpan },
    Number { value: String, span: SourceSpan },
}

impl LiteralValue {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::String { span, .. } | Self::Number { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComparisonOp {
    Eq,
    NotEq,
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogicalOp {
    And,
    Or,
}
