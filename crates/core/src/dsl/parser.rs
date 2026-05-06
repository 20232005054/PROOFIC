use crate::dsl::ast::{
    AdjustStmt, AlphaStmt, CompareColumnsStmt, CompareMethodName, ComparePolicyKind,
    ComparePolicyStmt, CompareStmt, ComparisonOp, ContrastBlock, ContrastCompareStmt,
    ContrastCompareStrategyStmt, ContrastConfigStmt, ContrastHead, DslDocument, EffectStmt,
    EquivalenceStmt, ExpectedCountThresholdStmt, FilterExpr, Identifier, LayoutStmt,
    LiteralValue, LogicalOp, MethodName, MethodStmt, MetricName, NonInferiorityStmt,
    NormalityAlphaStmt, NormalityRuleStmt, OrdinalStmt, PairedStmt, PopulationStmt,
    PValueDigitsStmt, PValueFloorStmt, PValueStyleStmt, ReportStmt, ScoreStmt, ShowItem,
    ShowStmt, SidednessStmt, SmallSampleTotalThresholdStmt, SourceSpan,
    SparseCellRatioThresholdStmt, StatsStmt, SubjectStmt, SuccessLevelStmt, SummaryBlock,
    SummaryConfigStmt, SummaryHead, SuperiorityStmt, TableBlock, TitleStmt, UseStmt,
    VariableKind, VisitStmt, WhereStmt,
};
use crate::dsl::diagnostic::{Diagnostic, DiagnosticCode};
use crate::dsl::lexer::{lex, Token, TokenKind};

pub fn parse_document(source: &str) -> Result<DslDocument, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    Parser::new(tokens).parse_document()
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            index: 0,
            diagnostics: Vec::new(),
        }
    }

    fn parse_document(mut self) -> Result<DslDocument, Vec<Diagnostic>> {
        let start = self.current().span;
        let mut blocks = Vec::new();

        self.skip_newlines();
        while !self.is_eof() {
            blocks.push(match self.current().kind {
                TokenKind::Summary => TableBlock::Summary(self.parse_summary_block()?),
                TokenKind::Contrast => TableBlock::Contrast(self.parse_contrast_block()?),
                _ => {
                    return Err(vec![Diagnostic::error(
                        DiagnosticCode::UnexpectedToken,
                        "文档块必须以 `summary` 或 `contrast` 开始。",
                        self.current().span,
                    )]);
                }
            });
            self.skip_newlines();
        }

        let end = if let Some(last) = blocks.last() {
            match last {
                TableBlock::Summary(block) => block.span,
                TableBlock::Contrast(block) => block.span,
            }
        } else {
            start
        };

        let span = if blocks.is_empty() {
            start
        } else {
            start.merge(end)
        };

        if self.diagnostics.is_empty() {
            Ok(DslDocument { blocks, span })
        } else {
            Err(self.diagnostics)
        }
    }

    fn parse_summary_block(&mut self) -> Result<SummaryBlock, Vec<Diagnostic>> {
        let head = self.parse_summary_head()?;
        self.expect_newline()?;

        let mut configs = Vec::new();
        self.skip_newlines();

        while !self.is_eof() && !matches!(self.current().kind, TokenKind::End) {
            configs.push(self.parse_config_stmt()?);
            self.expect_newline()?;
            self.skip_newlines();
        }

        if self.is_eof() {
            return Err(vec![Diagnostic::error(
                DiagnosticCode::MissingEnd,
                "summary block 缺少 `end`。",
                head.span,
            )]);
        }

        let end_span = self.current().span;
        self.bump();
        let span = head.span.merge(end_span);

        Ok(SummaryBlock {
            head,
            configs,
            span,
            end_span,
        })
    }

    fn parse_contrast_block(&mut self) -> Result<ContrastBlock, Vec<Diagnostic>> {
        let head = self.parse_contrast_head()?;
        self.expect_newline()?;

        let mut configs = Vec::new();
        self.skip_newlines();

        while !self.is_eof() && !matches!(self.current().kind, TokenKind::End) {
            configs.push(self.parse_contrast_config_stmt()?);
            self.expect_newline()?;
            self.skip_newlines();
        }

        if self.is_eof() {
            return Err(vec![Diagnostic::error(
                DiagnosticCode::MissingEnd,
                "contrast block 缺少 `end`。",
                head.span,
            )]);
        }

        let end_span = self.current().span;
        self.bump();
        let span = head.span.merge(end_span);

        Ok(ContrastBlock {
            head,
            configs,
            span,
            end_span,
        })
    }

    fn parse_summary_head(&mut self) -> Result<SummaryHead, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Summary)?;
        let mut variables = Vec::new();
        variables.push(self.parse_identifier()?);

        while matches!(self.current().kind, TokenKind::Plus) {
            self.bump();
            variables.push(self.parse_identifier()?);
        }

        let group_by = if matches!(self.current().kind, TokenKind::By) {
            self.bump();
            Some(self.parse_identifier()?)
        } else {
            None
        };
        let span = group_by
            .as_ref()
            .map(|group_by| start.merge(group_by.span))
            .unwrap_or_else(|| {
                variables
                    .last()
                    .map(|variable| start.merge(variable.span))
                    .unwrap_or(start)
            });

        Ok(SummaryHead {
            variables,
            group_by,
            span,
        })
    }

    fn parse_contrast_head(&mut self) -> Result<ContrastHead, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Contrast)?;
        let response_variable = self.parse_identifier()?;
        self.expect_keyword(TokenKind::By)?;
        let group_by = self.parse_identifier()?;
        let span = start.merge(group_by.span);

        Ok(ContrastHead {
            response_variable,
            group_by,
            span,
        })
    }

    fn parse_config_stmt(&mut self) -> Result<SummaryConfigStmt, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Use => Ok(SummaryConfigStmt::Use(self.parse_use_stmt()?)),
            TokenKind::Where => Ok(SummaryConfigStmt::Where(self.parse_where_stmt()?)),
            TokenKind::Population => {
                Ok(SummaryConfigStmt::Population(self.parse_population_stmt()?))
            }
            TokenKind::Visit => Ok(SummaryConfigStmt::Visit(self.parse_visit_stmt()?)),
            TokenKind::Stats => Ok(SummaryConfigStmt::Stats(self.parse_stats_stmt()?)),
            TokenKind::Ordinal => Ok(SummaryConfigStmt::Ordinal(self.parse_ordinal_stmt()?)),
            TokenKind::Compare => Ok(SummaryConfigStmt::Compare(self.parse_compare_stmt()?)),
            TokenKind::CompareColumns => {
                Ok(SummaryConfigStmt::CompareColumns(self.parse_compare_columns_stmt()?))
            }
            TokenKind::ComparePolicy => {
                Ok(SummaryConfigStmt::ComparePolicy(self.parse_compare_policy_stmt()?))
            }
            TokenKind::NormalityRule => {
                Ok(SummaryConfigStmt::NormalityRule(self.parse_normality_rule_stmt()?))
            }
            TokenKind::NormalityAlpha => {
                Ok(SummaryConfigStmt::NormalityAlpha(self.parse_normality_alpha_stmt()?))
            }
            TokenKind::ExpectedCountThreshold => Ok(SummaryConfigStmt::ExpectedCountThreshold(
                self.parse_expected_count_threshold_stmt()?,
            )),
            TokenKind::SparseCellRatioThreshold => Ok(
                SummaryConfigStmt::SparseCellRatioThreshold(
                    self.parse_sparse_cell_ratio_threshold_stmt()?,
                ),
            ),
            TokenKind::SmallSampleTotalThreshold => Ok(
                SummaryConfigStmt::SmallSampleTotalThreshold(
                    self.parse_small_sample_total_threshold_stmt()?,
                ),
            ),
            TokenKind::PValueDigits => {
                Ok(SummaryConfigStmt::PValueDigits(self.parse_p_value_digits_stmt()?))
            }
            TokenKind::PValueFloor => {
                Ok(SummaryConfigStmt::PValueFloor(self.parse_p_value_floor_stmt()?))
            }
            TokenKind::PValueStyle => {
                Ok(SummaryConfigStmt::PValueStyle(self.parse_p_value_style_stmt()?))
            }
            TokenKind::Method => Ok(SummaryConfigStmt::Method(self.parse_method_stmt()?)),
            TokenKind::Adjust => Ok(SummaryConfigStmt::Adjust(self.parse_adjust_stmt()?)),
            TokenKind::Report => Ok(SummaryConfigStmt::Report(self.parse_report_stmt()?)),
            TokenKind::Show => Ok(SummaryConfigStmt::Show(self.parse_show_stmt()?)),
            TokenKind::Title => Ok(SummaryConfigStmt::Title(self.parse_title_stmt()?)),
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::InvalidStatementPosition,
                "当前语句不能出现在 summary block 内。",
                self.current().span,
            )]),
        }
    }

    fn parse_contrast_config_stmt(&mut self) -> Result<ContrastConfigStmt, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Use => Ok(ContrastConfigStmt::Use(self.parse_use_stmt()?)),
            TokenKind::Where => Ok(ContrastConfigStmt::Where(self.parse_where_stmt()?)),
            TokenKind::Population => Ok(ContrastConfigStmt::Population(
                self.parse_population_stmt()?,
            )),
            TokenKind::Subject => Ok(ContrastConfigStmt::Subject(self.parse_subject_stmt()?)),
            TokenKind::Visit => Ok(ContrastConfigStmt::Visit(self.parse_visit_stmt()?)),
            TokenKind::Paired => self.parse_paired_config_stmt(),
            TokenKind::Score => Ok(ContrastConfigStmt::Score(self.parse_score_stmt()?)),
            TokenKind::Compare => self.parse_contrast_compare_config_stmt(),
            TokenKind::Effect => Ok(ContrastConfigStmt::Effect(self.parse_effect_stmt()?)),
            TokenKind::Method => Ok(ContrastConfigStmt::Method(self.parse_method_stmt()?)),
            TokenKind::Superiority => Ok(ContrastConfigStmt::Superiority(
                self.parse_superiority_stmt()?,
            )),
            TokenKind::NonInferiority => Ok(ContrastConfigStmt::NonInferiority(
                self.parse_non_inferiority_stmt()?,
            )),
            TokenKind::Equivalence => Ok(ContrastConfigStmt::Equivalence(
                self.parse_equivalence_stmt()?,
            )),
            TokenKind::Success => Ok(ContrastConfigStmt::SuccessLevel(
                self.parse_success_level_stmt()?,
            )),
            TokenKind::Alpha => Ok(ContrastConfigStmt::Alpha(self.parse_alpha_stmt()?)),
            TokenKind::Sidedness => Ok(ContrastConfigStmt::Sidedness(self.parse_sidedness_stmt()?)),
            TokenKind::Adjust => Ok(ContrastConfigStmt::Adjust(self.parse_adjust_stmt()?)),
            TokenKind::Report => Ok(ContrastConfigStmt::Report(self.parse_report_stmt()?)),
            TokenKind::Layout => Ok(ContrastConfigStmt::Layout(self.parse_layout_stmt()?)),
            TokenKind::Title => Ok(ContrastConfigStmt::Title(self.parse_title_stmt()?)),
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::InvalidStatementPosition,
                "当前语句不能出现在 contrast block 内。",
                self.current().span,
            )]),
        }
    }

    fn parse_use_stmt(&mut self) -> Result<UseStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Use)?;
        let dataset = self.parse_identifier()?;
        Ok(UseStmt {
            dataset: dataset.clone(),
            span: start.merge(dataset.span),
        })
    }

    fn parse_where_stmt(&mut self) -> Result<WhereStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Where)?;
        let expr = self.parse_filter_expr()?;
        Ok(WhereStmt {
            span: start.merge(expr.span()),
            expr,
        })
    }

    fn parse_population_stmt(&mut self) -> Result<PopulationStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Population)?;
        let variable = self.parse_identifier()?;
        Ok(PopulationStmt {
            variable: variable.clone(),
            span: start.merge(variable.span),
        })
    }

    fn parse_subject_stmt(&mut self) -> Result<SubjectStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Subject)?;
        let variable = self.parse_identifier()?;
        Ok(SubjectStmt {
            variable: variable.clone(),
            span: start.merge(variable.span),
        })
    }

    fn parse_visit_stmt(&mut self) -> Result<VisitStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Visit)?;
        let variable = self.parse_identifier()?;
        let value = if matches!(self.current().kind, TokenKind::Eq) {
            self.bump();
            Some(self.parse_literal_value("visit 语句需要字符串或数字值。")?)
        } else {
            None
        };
        Ok(VisitStmt {
            variable: variable.clone(),
            span: start.merge(value.as_ref().map(|literal| literal.span()).unwrap_or(variable.span)),
            value,
        })
    }

    fn parse_paired_config_stmt(&mut self) -> Result<ContrastConfigStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Paired)?;
        match self.current().kind {
            TokenKind::Reference => {
                self.bump();
                let reference =
                    self.parse_literal_value("paired reference 语句需要字符串或数字值。")?;
                self.expect_keyword(TokenKind::Vs)?;
                let mut comparators =
                    vec![self.parse_literal_value("paired vs 语句需要字符串或数字值。")?];
                while matches!(self.current().kind, TokenKind::Comma) {
                    self.bump();
                    comparators
                        .push(self.parse_literal_value("paired vs 语句需要字符串或数字值。")?);
                }
                let end = comparators
                    .last()
                    .map(LiteralValue::span)
                    .unwrap_or_else(|| reference.span());
                Ok(ContrastConfigStmt::PairedContrast(ContrastCompareStmt {
                    reference,
                    comparators,
                    span: start.merge(end),
                }))
            }
            TokenKind::Strategy => Ok(ContrastConfigStmt::PairedStrategy(
                self.parse_contrast_compare_strategy_stmt(start)?,
            )),
            TokenKind::Identifier(_) => {
                let variable = self.parse_identifier()?;
                if Self::is_contrast_compare_strategy_name(&variable.value) {
                    let reference = if matches!(self.current().kind, TokenKind::Reference) {
                        self.bump();
                        Some(self.parse_literal_value(
                            "paired 语句中的 reference 需要字符串或数字值。",
                        )?)
                    } else {
                        None
                    };
                    let end = reference
                        .as_ref()
                        .map(LiteralValue::span)
                        .unwrap_or(variable.span);
                    Ok(ContrastConfigStmt::PairedStrategy(ContrastCompareStrategyStmt {
                        strategy: variable,
                        reference,
                        span: start.merge(end),
                    }))
                } else {
                    Ok(ContrastConfigStmt::Paired(PairedStmt {
                        variable: variable.clone(),
                        span: start.merge(variable.span),
                    }))
                }
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "paired 语句后需要配对变量、策略名或 `reference`。",
                self.current().span,
            )]),
        }
    }

    fn parse_score_stmt(&mut self) -> Result<ScoreStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Score)?;
        let variable = self.parse_identifier()?;
        Ok(ScoreStmt {
            span: start.merge(variable.span),
            variable,
        })
    }

    fn parse_stats_stmt(&mut self) -> Result<StatsStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Stats)?;
        let kind = match self.current().kind {
            TokenKind::Continuous => {
                self.bump();
                VariableKind::Continuous
            }
            TokenKind::Categorical => {
                self.bump();
                VariableKind::Categorical
            }
            TokenKind::Binary => {
                self.bump();
                VariableKind::Binary
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    "stats 语句需要 `continuous`、`categorical` 或 `binary`。",
                    self.current().span,
                )])
            }
        };
        self.expect_keyword(TokenKind::Eq)?;

        let mut metrics = vec![self.parse_metric_name()?];
        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            metrics.push(self.parse_metric_name()?);
        }

        let end = metrics.last().map(|item| item.span).unwrap_or(start);
        Ok(StatsStmt {
            kind,
            metrics,
            span: start.merge(end),
        })
    }

    fn parse_ordinal_stmt(&mut self) -> Result<OrdinalStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Ordinal)?;
        let mut variables = vec![self.parse_identifier()?];
        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            variables.push(self.parse_identifier()?);
        }

        let end = variables.last().map(|variable| variable.span).unwrap_or(start);
        Ok(OrdinalStmt {
            variables,
            span: start.merge(end),
        })
    }

    fn parse_compare_stmt(&mut self) -> Result<CompareStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Compare)?;
        let group_by = if matches!(self.current().kind, TokenKind::By) {
            self.bump();
            Some(self.parse_identifier()?)
        } else {
            None
        };
        let method = if matches!(self.current().kind, TokenKind::Method) {
            self.bump();
            self.expect_keyword(TokenKind::Eq)?;
            Some(self.parse_compare_method_name()?)
        } else {
            None
        };
        let end = method
            .as_ref()
            .map(|value| value.span)
            .or_else(|| group_by.as_ref().map(|value| value.span))
            .unwrap_or(start);

        Ok(CompareStmt {
            group_by,
            method,
            span: start.merge(end),
        })
    }

    fn parse_compare_columns_stmt(&mut self) -> Result<CompareColumnsStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::CompareColumns)?;
        let mut columns = vec![self.parse_compare_column_name()?];
        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            columns.push(self.parse_compare_column_name()?);
        }
        let end = columns.last().map(|column| column.span).unwrap_or(start);
        Ok(CompareColumnsStmt {
            columns,
            span: start.merge(end),
        })
    }

    fn parse_compare_column_name(&mut self) -> Result<Identifier, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(_) => self.parse_identifier(),
            TokenKind::Method => {
                let token = self.current().clone();
                self.bump();
                Ok(Identifier {
                    value: "method".to_string(),
                    span: token.span,
                })
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "compare_columns 语句需要合法列名。",
                self.current().span,
            )]),
        }
    }

    fn parse_compare_policy_stmt(&mut self) -> Result<ComparePolicyStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::ComparePolicy)?;
        let kind = match self.current().kind {
            TokenKind::Continuous => {
                self.bump();
                ComparePolicyKind::Continuous
            }
            TokenKind::Categorical | TokenKind::Binary => {
                self.bump();
                ComparePolicyKind::Categorical
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    "compare_policy 语句需要 `continuous` 或 `categorical`。",
                    self.current().span,
                )])
            }
        };
        self.expect_keyword(TokenKind::Eq)?;
        let policy = self.parse_identifier()?;
        Ok(ComparePolicyStmt {
            kind,
            policy: policy.clone(),
            span: start.merge(policy.span),
        })
    }

    fn parse_normality_rule_stmt(&mut self) -> Result<NormalityRuleStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::NormalityRule)?;
        let rule = self.parse_identifier()?;
        Ok(NormalityRuleStmt {
            rule: rule.clone(),
            span: start.merge(rule.span),
        })
    }

    fn parse_normality_alpha_stmt(&mut self) -> Result<NormalityAlphaStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::NormalityAlpha)?;
        let value = self.parse_literal_value("normality_alpha 语句需要数字值。")?;
        Ok(NormalityAlphaStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_expected_count_threshold_stmt(
        &mut self,
    ) -> Result<ExpectedCountThresholdStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::ExpectedCountThreshold)?;
        let value = self.parse_literal_value("expected_count_threshold 语句需要数字值。")?;
        Ok(ExpectedCountThresholdStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_sparse_cell_ratio_threshold_stmt(
        &mut self,
    ) -> Result<SparseCellRatioThresholdStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::SparseCellRatioThreshold)?;
        let value =
            self.parse_literal_value("sparse_cell_ratio_threshold 语句需要数字值。")?;
        Ok(SparseCellRatioThresholdStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_small_sample_total_threshold_stmt(
        &mut self,
    ) -> Result<SmallSampleTotalThresholdStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::SmallSampleTotalThreshold)?;
        let value =
            self.parse_literal_value("small_sample_total_threshold 语句需要数字值。")?;
        Ok(SmallSampleTotalThresholdStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_p_value_digits_stmt(&mut self) -> Result<PValueDigitsStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::PValueDigits)?;
        let value = self.parse_literal_value("p_value_digits 语句需要数字值。")?;
        Ok(PValueDigitsStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_p_value_floor_stmt(&mut self) -> Result<PValueFloorStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::PValueFloor)?;
        let value = self.parse_literal_value("p_value_floor 语句需要数字值。")?;
        Ok(PValueFloorStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_p_value_style_stmt(&mut self) -> Result<PValueStyleStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::PValueStyle)?;
        let value = self.parse_identifier()?;
        Ok(PValueStyleStmt {
            span: start.merge(value.span),
            value,
        })
    }

    fn parse_contrast_compare_config_stmt(
        &mut self,
    ) -> Result<ContrastConfigStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Compare)?;
        match self.current().kind {
            TokenKind::Reference => {
                self.bump();
                let reference =
                    self.parse_literal_value("compare reference 语句需要字符串或数字值。")?;
                self.expect_keyword(TokenKind::Vs)?;
                let mut comparators =
                    vec![self.parse_literal_value("compare vs 语句需要字符串或数字值。")?];
                while matches!(self.current().kind, TokenKind::Comma) {
                    self.bump();
                    comparators
                        .push(self.parse_literal_value("compare vs 语句需要字符串或数字值。")?);
                }
                let end = comparators
                    .last()
                    .map(LiteralValue::span)
                    .unwrap_or_else(|| reference.span());

                Ok(ContrastConfigStmt::CompareContrast(ContrastCompareStmt {
                    reference,
                    comparators,
                    span: start.merge(end),
                }))
            }
            TokenKind::Strategy => Ok(ContrastConfigStmt::CompareStrategy(
                self.parse_contrast_compare_strategy_stmt(start)?,
            )),
            TokenKind::Identifier(_) => Ok(ContrastConfigStmt::CompareStrategy(
                self.parse_contrast_compare_strategy_stmt(start)?,
            )),
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "compare 语句后需要 `reference` 或策略名。",
                self.current().span,
            )]),
        }
    }

    fn parse_contrast_compare_strategy_stmt(
        &mut self,
        start: SourceSpan,
    ) -> Result<ContrastCompareStrategyStmt, Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Strategy) {
            self.bump();
        }
        let strategy = self.parse_identifier()?;
        let reference = if matches!(self.current().kind, TokenKind::Reference) {
            self.bump();
            Some(self.parse_literal_value("compare strategy reference 需要字符串或数字值。")?)
        } else {
            None
        };
        let end = reference
            .as_ref()
            .map(LiteralValue::span)
            .unwrap_or(strategy.span);
        Ok(ContrastCompareStrategyStmt {
            strategy,
            reference,
            span: start.merge(end),
        })
    }

    fn is_contrast_compare_strategy_name(value: &str) -> bool {
        matches!(
            value,
            "reference_vs" | "all_vs_control" | "pairwise" | "trend"
        )
    }

    fn parse_effect_stmt(&mut self) -> Result<EffectStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Effect)?;
        let effect = self.parse_identifier()?;
        Ok(EffectStmt {
            effect: effect.clone(),
            span: start.merge(effect.span),
        })
    }

    fn parse_method_stmt(&mut self) -> Result<MethodStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Method)?;
        let method = self.parse_method_name()?;
        Ok(MethodStmt {
            method: method.clone(),
            span: start.merge(method.span),
        })
    }

    fn parse_superiority_stmt(&mut self) -> Result<SuperiorityStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Superiority)?;
        if matches!(self.current().kind, TokenKind::Newline | TokenKind::End | TokenKind::Eof) {
            return Ok(SuperiorityStmt {
                direction: None,
                margin: None,
                span: start,
            });
        }

        let direction = self.parse_decision_direction_identifier(
            "superiority 语句需要 `higher_better` 或 `lower_better`。",
        )?;
        let margin = self.parse_literal_value("superiority 语句在方向后需要界值幅度。")?;
        Ok(SuperiorityStmt {
            direction: Some(direction.clone()),
            margin: Some(margin.clone()),
            span: start.merge(margin.span()),
        })
    }

    fn parse_non_inferiority_stmt(&mut self) -> Result<NonInferiorityStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::NonInferiority)?;
        let direction = self.parse_decision_direction_identifier(
            "non_inferiority 语句需要 `higher_better` 或 `lower_better`。",
        )?;
        let margin = self.parse_literal_value("non_inferiority 语句需要界值幅度。")?;
        Ok(NonInferiorityStmt {
            direction: direction.clone(),
            margin: margin.clone(),
            span: start.merge(margin.span()),
        })
    }

    fn parse_equivalence_stmt(&mut self) -> Result<EquivalenceStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Equivalence)?;
        match self.current().kind {
            TokenKind::Lower => {
                self.bump();
                let lower_margin =
                    self.parse_literal_value("equivalence lower 后需要下界幅度。")?;
                self.expect_keyword(TokenKind::Upper)?;
                let upper_margin =
                    self.parse_literal_value("equivalence upper 后需要上界幅度。")?;
                Ok(EquivalenceStmt {
                    symmetric_margin: None,
                    lower_margin: Some(lower_margin.clone()),
                    upper_margin: Some(upper_margin.clone()),
                    span: start.merge(upper_margin.span()),
                })
            }
            _ => {
                let symmetric_margin =
                    self.parse_literal_value("equivalence 语句需要界值幅度。")?;
                Ok(EquivalenceStmt {
                    symmetric_margin: Some(symmetric_margin.clone()),
                    lower_margin: None,
                    upper_margin: None,
                    span: start.merge(symmetric_margin.span()),
                })
            }
        }
    }

    fn parse_decision_direction_identifier(
        &mut self,
        message: &str,
    ) -> Result<Identifier, Vec<Diagnostic>> {
        match self.current().kind.clone() {
            TokenKind::HigherBetter => {
                let token = self.current().clone();
                self.bump();
                Ok(Identifier {
                    value: "higher_better".to_string(),
                    span: token.span,
                })
            }
            TokenKind::LowerBetter => {
                let token = self.current().clone();
                self.bump();
                Ok(Identifier {
                    value: "lower_better".to_string(),
                    span: token.span,
                })
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                message,
                self.current().span,
            )]),
        }
    }

    fn parse_success_level_stmt(&mut self) -> Result<SuccessLevelStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Success)?;
        self.expect_keyword(TokenKind::Level)?;
        let value = self.parse_literal_value("success level 语句需要字符串或数字值。")?;
        Ok(SuccessLevelStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_alpha_stmt(&mut self) -> Result<AlphaStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Alpha)?;
        let value = self.parse_literal_value("alpha 语句需要数字或字符串值。")?;
        Ok(AlphaStmt {
            span: start.merge(value.span()),
            value,
        })
    }

    fn parse_sidedness_stmt(&mut self) -> Result<SidednessStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Sidedness)?;
        let value = self.parse_identifier()?;
        Ok(SidednessStmt {
            span: start.merge(value.span),
            value,
        })
    }

    fn parse_adjust_stmt(&mut self) -> Result<AdjustStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Adjust)?;
        let mut variables = vec![self.parse_identifier()?];
        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            variables.push(self.parse_identifier()?);
        }
        Ok(AdjustStmt {
            variables,
            span: start.merge(self.previous().span),
        })
    }

    fn parse_report_stmt(&mut self) -> Result<ReportStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Report)?;
        let mut items = vec![self.parse_identifier()?];
        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            items.push(self.parse_identifier()?);
        }
        Ok(ReportStmt {
            items,
            span: start.merge(self.previous().span),
        })
    }

    fn parse_show_stmt(&mut self) -> Result<ShowStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Show)?;
        let mut items = vec![self.parse_show_item()?];

        while matches!(self.current().kind, TokenKind::Comma) {
            self.bump();
            items.push(self.parse_show_item()?);
        }

        Ok(ShowStmt {
            items,
            span: start.merge(self.previous().span),
        })
    }

    fn parse_title_stmt(&mut self) -> Result<TitleStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Title)?;
        let value = match &self.current().kind {
            TokenKind::String(value) => {
                let value = value.clone();
                let span = self.current().span;
                self.bump();
                (value, span)
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    "title 语句需要双引号字符串。",
                    self.current().span,
                )])
            }
        };

        Ok(TitleStmt {
            value: value.0,
            span: start.merge(value.1),
        })
    }

    fn parse_layout_stmt(&mut self) -> Result<LayoutStmt, Vec<Diagnostic>> {
        let start = self.expect_keyword(TokenKind::Layout)?;
        let shell = self.parse_identifier()?;
        Ok(LayoutStmt {
            shell: shell.clone(),
            span: start.merge(shell.span),
        })
    }

    fn parse_filter_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        self.parse_or_expr()
    }

    fn parse_or_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        let mut expr = self.parse_and_expr()?;

        while matches!(self.current().kind, TokenKind::Or) {
            self.bump();
            let right = self.parse_and_expr()?;
            let span = expr.span().merge(right.span());
            expr = FilterExpr::Logical {
                left: Box::new(expr),
                op: LogicalOp::Or,
                right: Box::new(right),
                span,
            };
        }

        Ok(expr)
    }

    fn parse_and_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        let mut expr = self.parse_not_expr()?;

        while matches!(self.current().kind, TokenKind::And) {
            self.bump();
            let right = self.parse_not_expr()?;
            let span = expr.span().merge(right.span());
            expr = FilterExpr::Logical {
                left: Box::new(expr),
                op: LogicalOp::And,
                right: Box::new(right),
                span,
            };
        }

        Ok(expr)
    }

    fn parse_not_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Not) {
            let start = self.current().span;
            self.bump();
            let expr = self.parse_not_expr()?;
            let span = start.merge(expr.span());
            return Ok(FilterExpr::Not {
                expr: Box::new(expr),
                span,
            });
        }

        self.parse_comparison_expr()
    }

    fn parse_comparison_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        let left = self.parse_primary_expr()?;
        let op = match self.current().kind {
            TokenKind::EqEq => Some(ComparisonOp::Eq),
            TokenKind::NotEq => Some(ComparisonOp::NotEq),
            TokenKind::Gt => Some(ComparisonOp::Gt),
            TokenKind::Gte => Some(ComparisonOp::Gte),
            TokenKind::Lt => Some(ComparisonOp::Lt),
            TokenKind::Lte => Some(ComparisonOp::Lte),
            _ => None,
        };

        if let Some(op) = op {
            self.bump();
            let right = self.parse_primary_expr()?;
            let span = left.span().merge(right.span());
            Ok(FilterExpr::Comparison {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span,
            })
        } else {
            Ok(left)
        }
    }

    fn parse_primary_expr(&mut self) -> Result<FilterExpr, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(_) => Ok(FilterExpr::Identifier(self.parse_identifier()?)),
            TokenKind::String(_) | TokenKind::Number(_) => Ok(FilterExpr::Literal(
                self.parse_literal_value("where 表达式里出现了不合法的值。")?,
            )),
            TokenKind::LParen => {
                self.bump();
                let expr = self.parse_filter_expr()?;
                self.expect_keyword(TokenKind::RParen)?;
                Ok(expr)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "where 表达式里出现了不合法的值。",
                self.current().span,
            )]),
        }
    }

    fn parse_literal_value(
        &mut self,
        error_message: &str,
    ) -> Result<LiteralValue, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::String(value) => {
                let literal = LiteralValue::String {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(literal)
            }
            TokenKind::Number(value) => {
                let literal = LiteralValue::Number {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(literal)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                error_message,
                self.current().span,
            )]),
        }
    }

    fn parse_identifier(&mut self) -> Result<Identifier, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(value) => {
                let ident = Identifier {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(ident)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "这里需要标识符。",
                self.current().span,
            )]),
        }
    }

    fn parse_metric_name(&mut self) -> Result<MetricName, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(value) => {
                let metric = MetricName {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(metric)
            }
            TokenKind::N => {
                let metric = MetricName {
                    value: "n".to_string(),
                    span: self.current().span,
                };
                self.bump();
                Ok(metric)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "这里需要统计指标名。",
                self.current().span,
            )]),
        }
    }

    fn parse_compare_method_name(&mut self) -> Result<CompareMethodName, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(value) => {
                let method = CompareMethodName {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(method)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "这里需要比较方法名。",
                self.current().span,
            )]),
        }
    }

    fn parse_method_name(&mut self) -> Result<MethodName, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Identifier(value) => {
                let method = MethodName {
                    value: value.clone(),
                    span: self.current().span,
                };
                self.bump();
                Ok(method)
            }
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "method 语句需要方法名标识符。",
                self.current().span,
            )]),
        }
    }

    fn parse_show_item(&mut self) -> Result<ShowItem, Vec<Diagnostic>> {
        let item = match self.current().kind {
            TokenKind::Total => ShowItem::Total,
            TokenKind::N => ShowItem::N,
            TokenKind::Missing => ShowItem::Missing,
            _ => {
                return Err(vec![Diagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    "show 语句只允许 total、n、missing。",
                    self.current().span,
                )])
            }
        };
        self.bump();
        Ok(item)
    }

    fn expect_newline(&mut self) -> Result<(), Vec<Diagnostic>> {
        match self.current().kind {
            TokenKind::Newline => {
                self.bump();
                Ok(())
            }
            TokenKind::Eof => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedEof,
                "语句后缺少换行。",
                self.current().span,
            )]),
            _ => Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                "一行只允许一条语句，当前语句后缺少换行。",
                self.current().span,
            )]),
        }
    }

    fn expect_keyword(&mut self, expected: TokenKind) -> Result<SourceSpan, Vec<Diagnostic>> {
        let span = self.current().span;
        if std::mem::discriminant(&self.current().kind) == std::mem::discriminant(&expected) {
            self.bump();
            Ok(span)
        } else {
            Err(vec![Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                format!("这里需要 `{}`。", token_name(&expected)),
                span,
            )])
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.bump();
        }
    }

    fn is_eof(&self) -> bool {
        matches!(self.current().kind, TokenKind::Eof)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.index - 1]
    }

    fn bump(&mut self) {
        if !self.is_eof() {
            self.index += 1;
        }
    }
}

fn token_name(kind: &TokenKind) -> &'static str {
    match kind {
        TokenKind::Summary => "summary",
        TokenKind::Contrast => "contrast",
        TokenKind::Use => "use",
        TokenKind::Where => "where",
        TokenKind::Population => "population",
        TokenKind::Subject => "subject",
        TokenKind::Visit => "visit",
        TokenKind::Paired => "paired",
        TokenKind::Score => "score",
        TokenKind::Stats => "stats",
        TokenKind::Compare => "compare",
        TokenKind::CompareColumns => "compare_columns",
        TokenKind::ComparePolicy => "compare_policy",
        TokenKind::NormalityRule => "normality_rule",
        TokenKind::NormalityAlpha => "normality_alpha",
        TokenKind::ExpectedCountThreshold => "expected_count_threshold",
        TokenKind::SparseCellRatioThreshold => "sparse_cell_ratio_threshold",
        TokenKind::SmallSampleTotalThreshold => "small_sample_total_threshold",
        TokenKind::PValueDigits => "p_value_digits",
        TokenKind::PValueFloor => "p_value_floor",
        TokenKind::PValueStyle => "p_value_style",
        TokenKind::Strategy => "strategy",
        TokenKind::Reference => "reference",
        TokenKind::Vs => "vs",
        TokenKind::Effect => "effect",
        TokenKind::Superiority => "superiority",
        TokenKind::NonInferiority => "non_inferiority",
        TokenKind::Equivalence => "equivalence",
        TokenKind::Success => "success",
        TokenKind::Level => "level",
        TokenKind::HigherBetter => "higher_better",
        TokenKind::LowerBetter => "lower_better",
        TokenKind::Lower => "lower",
        TokenKind::Upper => "upper",
        TokenKind::Alpha => "alpha",
        TokenKind::Sidedness => "sidedness",
        TokenKind::Show => "show",
        TokenKind::Layout => "layout",
        TokenKind::Title => "title",
        TokenKind::End => "end",
        TokenKind::By => "by",
        TokenKind::Method => "method",
        TokenKind::Ordinal => "ordinal",
        TokenKind::Eq => "=",
        TokenKind::RParen => ")",
        _ => "token",
    }
}

#[cfg(test)]
mod tests {
    use super::parse_document;
    use crate::dsl::ast::{
        ContrastConfigStmt, LiteralValue, ShowItem, SummaryConfigStmt, TableBlock, VariableKind,
    };

    #[test]
    fn parses_summary_block_and_configs() {
        let doc = parse_document(
            "summary AGE+SEX by TRT01A\n  use ADSL\n  stats continuous=mean_sd,median_q1q3\n  show total,n\nend\n",
        )
        .unwrap();

        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };
        assert_eq!(block.head.variables.len(), 2);
        assert_eq!(
            block
                .head
                .group_by
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("TRT01A")
        );
        assert_eq!(block.configs.len(), 3);

        match &block.configs[1] {
            SummaryConfigStmt::Stats(stmt) => {
                assert_eq!(stmt.kind, VariableKind::Continuous);
                assert_eq!(stmt.metrics.len(), 2);
            }
            _ => panic!("expected stats"),
        }

        match &block.configs[2] {
            SummaryConfigStmt::Show(stmt) => {
                assert_eq!(stmt.items, vec![ShowItem::Total, ShowItem::N]);
            }
            _ => panic!("expected show"),
        }
    }

    #[test]
    fn parses_summary_block_without_group_by() {
        let doc = parse_document("summary AGE+SEX\n  use ADSL\nend\n").unwrap();

        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        assert_eq!(block.head.variables.len(), 2);
        assert!(block.head.group_by.is_none());
    }

    #[test]
    fn parses_population_and_visit_statements() {
        let doc = parse_document(
            "summary AGE by TRT01A\n  population ITTFL\n  visit AVISIT = \"Baseline\"\nend\n",
        )
        .unwrap();

        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        match &block.configs[0] {
            SummaryConfigStmt::Population(stmt) => {
                assert_eq!(stmt.variable.value, "ITTFL");
            }
            _ => panic!("expected population"),
        }

        match &block.configs[1] {
            SummaryConfigStmt::Visit(stmt) => {
                assert_eq!(stmt.variable.value, "AVISIT");
                match stmt.value.as_ref().expect("visit literal") {
                    LiteralValue::String { value, .. } => assert_eq!(value, "Baseline"),
                    _ => panic!("expected string literal"),
                }
            }
            _ => panic!("expected visit"),
        }
    }

    #[test]
    fn parses_contrast_visit_axis_statement_without_level_value() {
        let doc = parse_document("contrast CHG by TRT01A\n  visit AVISIT\nend\n").unwrap();

        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        match &block.configs[0] {
            ContrastConfigStmt::Visit(stmt) => {
                assert_eq!(stmt.variable.value, "AVISIT");
                assert!(stmt.value.is_none());
            }
            _ => panic!("expected visit"),
        }
    }

    #[test]
    fn parses_method_adjust_and_report_statements() {
        let doc = parse_document(
            "summary CHG by TRT01A\n  method ancova\n  adjust BASE, SEX\n  report estimate_ci, p_value\nend\n",
        )
        .unwrap();

        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        match &block.configs[0] {
            SummaryConfigStmt::Method(stmt) => assert_eq!(stmt.method.value, "ancova"),
            _ => panic!("expected method"),
        }

        match &block.configs[1] {
            SummaryConfigStmt::Adjust(stmt) => {
                assert_eq!(stmt.variables.len(), 2);
                assert_eq!(stmt.variables[0].value, "BASE");
                assert_eq!(stmt.variables[1].value, "SEX");
            }
            _ => panic!("expected adjust"),
        }

        match &block.configs[2] {
            SummaryConfigStmt::Report(stmt) => {
                assert_eq!(stmt.items.len(), 2);
                assert_eq!(stmt.items[0].value, "estimate_ci");
                assert_eq!(stmt.items[1].value, "p_value");
            }
            _ => panic!("expected report"),
        }
    }

    #[test]
    fn parses_summary_ordinal_and_compare_defaults() {
        let doc = parse_document(
            "summary AGE+AVALCAT by TRT01A\n  ordinal AVALCAT\n  compare\n  compare_columns p_value, method\n  compare_policy continuous=nonparametric_only\n  compare_policy categorical=fisher_only\n  normality_rule jarque_bera\n  normality_alpha 0.05\n  expected_count_threshold 5\n  sparse_cell_ratio_threshold 0.2\n  small_sample_total_threshold 40\n  p_value_digits 4\n  p_value_floor 0.0001\n  p_value_style threshold\nend\n",
        )
        .unwrap();

        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        match &block.configs[0] {
            SummaryConfigStmt::Ordinal(stmt) => {
                assert_eq!(stmt.variables.len(), 1);
                assert_eq!(stmt.variables[0].value, "AVALCAT");
            }
            _ => panic!("expected ordinal"),
        }

        match &block.configs[1] {
            SummaryConfigStmt::Compare(stmt) => {
                assert!(stmt.group_by.is_none());
                assert!(stmt.method.is_none());
            }
            _ => panic!("expected compare"),
        }

        match &block.configs[2] {
            SummaryConfigStmt::CompareColumns(stmt) => {
                assert_eq!(stmt.columns[0].value, "p_value");
                assert_eq!(stmt.columns[1].value, "method");
            }
            _ => panic!("expected compare_columns"),
        }

        assert!(matches!(&block.configs[5], SummaryConfigStmt::NormalityRule(_)));
        assert!(matches!(&block.configs[10], SummaryConfigStmt::PValueDigits(_)));
    }

    #[test]
    fn parses_contrast_block_and_configs() {
        let doc = parse_document(
            "contrast CHG by TRT01A\n  use ADLB\n  subject USUBJID\n  success level \"RESPONDER\"\n  score DOSE\n  compare all_vs_control reference \"Placebo\"\n  paired AVISIT\n  paired all_vs_control reference \"Baseline\"\n  effect difference\n  equivalence lower 0.12 upper 0.12\n  alpha 0.025\n  sidedness two_sided\n  layout decision_contrast\n  method ancova\n  adjust BASE, SEX\n  report estimate_ci, p_value\nend\n",
        )
        .unwrap();

        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        assert_eq!(block.head.response_variable.value, "CHG");
        assert_eq!(block.head.group_by.value, "TRT01A");

        match &block.configs[1] {
            ContrastConfigStmt::Subject(stmt) => assert_eq!(stmt.variable.value, "USUBJID"),
            _ => panic!("expected subject"),
        }

        match &block.configs[2] {
            ContrastConfigStmt::SuccessLevel(stmt) => match &stmt.value {
                LiteralValue::String { value, .. } => assert_eq!(value, "RESPONDER"),
                _ => panic!("expected success level"),
            },
            _ => panic!("expected success level"),
        }

        match &block.configs[3] {
            ContrastConfigStmt::Score(stmt) => assert_eq!(stmt.variable.value, "DOSE"),
            _ => panic!("expected score"),
        }

        match &block.configs[4] {
            ContrastConfigStmt::CompareStrategy(stmt) => {
                assert_eq!(stmt.strategy.value, "all_vs_control");
                match stmt.reference.as_ref().expect("reference") {
                    LiteralValue::String { value, .. } => assert_eq!(value, "Placebo"),
                    _ => panic!("expected contrast reference"),
                }
            }
            _ => panic!("expected contrast compare strategy"),
        }

        match &block.configs[5] {
            ContrastConfigStmt::Paired(stmt) => {
                assert_eq!(stmt.variable.value, "AVISIT");
            }
            _ => panic!("expected paired variable"),
        }

        match &block.configs[6] {
            ContrastConfigStmt::PairedStrategy(stmt) => {
                assert_eq!(stmt.strategy.value, "all_vs_control");
                match stmt.reference.as_ref().expect("reference") {
                    LiteralValue::String { value, .. } => assert_eq!(value, "Baseline"),
                    _ => panic!("expected paired reference"),
                }
            }
            _ => panic!("expected paired strategy"),
        }

        match &block.configs[7] {
            ContrastConfigStmt::Effect(stmt) => assert_eq!(stmt.effect.value, "difference"),
            _ => panic!("expected contrast effect"),
        }

        match &block.configs[8] {
            ContrastConfigStmt::Equivalence(stmt) => {
                match stmt.lower_margin.as_ref().expect("lower margin") {
                    LiteralValue::Number { value, .. } => assert_eq!(value, "0.12"),
                    _ => panic!("expected equivalence lower margin"),
                }
                match stmt.upper_margin.as_ref().expect("upper margin") {
                    LiteralValue::Number { value, .. } => assert_eq!(value, "0.12"),
                    _ => panic!("expected equivalence upper margin"),
                }
            }
            _ => panic!("expected contrast equivalence"),
        }

        match &block.configs[9] {
            ContrastConfigStmt::Alpha(stmt) => match &stmt.value {
                LiteralValue::Number { value, .. } => assert_eq!(value, "0.025"),
                _ => panic!("expected alpha"),
            },
            _ => panic!("expected alpha"),
        }

        match &block.configs[10] {
            ContrastConfigStmt::Sidedness(stmt) => assert_eq!(stmt.value.value, "two_sided"),
            _ => panic!("expected sidedness"),
        }

        match &block.configs[11] {
            ContrastConfigStmt::Layout(stmt) => assert_eq!(stmt.shell.value, "decision_contrast"),
            _ => panic!("expected layout"),
        }

        match &block.configs[12] {
            ContrastConfigStmt::Method(stmt) => assert_eq!(stmt.method.value, "ancova"),
            _ => panic!("expected method"),
        }

        match &block.configs[13] {
            ContrastConfigStmt::Adjust(stmt) => {
                assert_eq!(stmt.variables[0].value, "BASE");
                assert_eq!(stmt.variables[1].value, "SEX");
            }
            _ => panic!("expected contrast adjust"),
        }

        match &block.configs[14] {
            ContrastConfigStmt::Report(stmt) => {
                assert_eq!(stmt.items[0].value, "estimate_ci");
                assert_eq!(stmt.items[1].value, "p_value");
            }
            _ => panic!("expected contrast report"),
        }
    }
}
