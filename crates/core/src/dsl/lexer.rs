use crate::dsl::ast::SourceSpan;
use crate::dsl::diagnostic::{Diagnostic, DiagnosticCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Summary,
    Contrast,
    Use,
    Where,
    Population,
    Subject,
    Visit,
    Paired,
    Score,
    Stats,
    Compare,
    CompareColumns,
    ComparePolicy,
    NormalityRule,
    NormalityAlpha,
    ExpectedCountThreshold,
    SparseCellRatioThreshold,
    SmallSampleTotalThreshold,
    PValueDigits,
    PValueFloor,
    PValueStyle,
    Strategy,
    Reference,
    Vs,
    Effect,
    Adjust,
    Superiority,
    NonInferiority,
    Equivalence,
    Success,
    Level,
    HigherBetter,
    LowerBetter,
    Lower,
    Upper,
    Alpha,
    Sidedness,
    Report,
    Layout,
    Show,
    Title,
    End,
    By,
    Method,
    Continuous,
    Categorical,
    Binary,
    Ordinal,
    Total,
    N,
    Missing,
    And,
    Or,
    Not,
    Identifier(String),
    String(String),
    Number(String),
    Plus,
    Comma,
    Eq,
    EqEq,
    NotEq,
    Gt,
    Gte,
    Lt,
    Lte,
    LParen,
    RParen,
    Newline,
    Eof,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut lexer = Lexer::new(source);
    lexer.lex()
}

struct Lexer<'a> {
    chars: Vec<char>,
    index: usize,
    line: usize,
    col: usize,
    diagnostics: Vec<Diagnostic>,
    _source: &'a str,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            chars: source.chars().collect(),
            index: 0,
            line: 1,
            col: 1,
            diagnostics: Vec::new(),
            _source: source,
        }
    }

    fn lex(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\r' => {
                    self.bump();
                }
                '\n' => {
                    let span = self.single_char_span();
                    self.bump();
                    tokens.push(Token {
                        kind: TokenKind::Newline,
                        span,
                    });
                }
                '#' => {
                    let start = self.position();
                    self.bump();
                    while let Some(next) = self.peek() {
                        if next == '\n' {
                            break;
                        }
                        self.bump();
                    }

                    if !matches!(
                        tokens.last(),
                        None | Some(Token {
                            kind: TokenKind::Newline,
                            ..
                        })
                    ) {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticCode::UnsupportedInlineComment,
                            "v0.1 不支持行尾内联注释，请将注释放到独立行。",
                            SourceSpan::new(start.0, start.1, start.0, start.1),
                        ));
                    }
                }
                '"' => {
                    tokens.push(self.lex_string());
                }
                '+' => tokens.push(self.simple(TokenKind::Plus)),
                ',' => tokens.push(self.simple(TokenKind::Comma)),
                '(' => tokens.push(self.simple(TokenKind::LParen)),
                ')' => tokens.push(self.simple(TokenKind::RParen)),
                '=' => {
                    let start = self.position();
                    self.bump();
                    if self.peek() == Some('=') {
                        self.bump();
                        tokens.push(Token {
                            kind: TokenKind::EqEq,
                            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
                        });
                    } else {
                        tokens.push(Token {
                            kind: TokenKind::Eq,
                            span: SourceSpan::new(start.0, start.1, start.0, start.1),
                        });
                    }
                }
                '!' => {
                    let start = self.position();
                    self.bump();
                    if self.peek() == Some('=') {
                        self.bump();
                        tokens.push(Token {
                            kind: TokenKind::NotEq,
                            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
                        });
                    } else {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticCode::UnexpectedChar,
                            "不支持的字符 `!`，如果要比较不等，请使用 `!=`。",
                            SourceSpan::new(start.0, start.1, start.0, start.1),
                        ));
                    }
                }
                '>' => {
                    let start = self.position();
                    self.bump();
                    if self.peek() == Some('=') {
                        self.bump();
                        tokens.push(Token {
                            kind: TokenKind::Gte,
                            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
                        });
                    } else {
                        tokens.push(Token {
                            kind: TokenKind::Gt,
                            span: SourceSpan::new(start.0, start.1, start.0, start.1),
                        });
                    }
                }
                '<' => {
                    let start = self.position();
                    self.bump();
                    if self.peek() == Some('=') {
                        self.bump();
                        tokens.push(Token {
                            kind: TokenKind::Lte,
                            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
                        });
                    } else {
                        tokens.push(Token {
                            kind: TokenKind::Lt,
                            span: SourceSpan::new(start.0, start.1, start.0, start.1),
                        });
                    }
                }
                '-' if self.peek_next().is_some_and(|next| next.is_ascii_digit()) => {
                    tokens.push(self.lex_number())
                }
                c if c.is_ascii_digit() => tokens.push(self.lex_number()),
                c if is_ident_start(c) => tokens.push(self.lex_identifier_or_keyword()),
                _ => {
                    let span = self.single_char_span();
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticCode::UnexpectedChar,
                        format!("不支持的字符 `{ch}`。"),
                        span,
                    ));
                    self.bump();
                }
            }
        }

        tokens.push(Token {
            kind: TokenKind::Eof,
            span: SourceSpan::new(self.line, self.col, self.line, self.col),
        });

        if self.diagnostics.is_empty() {
            Ok(tokens)
        } else {
            Err(std::mem::take(&mut self.diagnostics))
        }
    }

    fn lex_string(&mut self) -> Token {
        let start = self.position();
        self.bump();
        let mut value = String::new();

        while let Some(ch) = self.peek() {
            match ch {
                '"' => {
                    self.bump();
                    return Token {
                        kind: TokenKind::String(value),
                        span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
                    };
                }
                '\\' => {
                    self.bump();
                    match self.peek() {
                        Some('"') => {
                            value.push('"');
                            self.bump();
                        }
                        Some('\\') => {
                            value.push('\\');
                            self.bump();
                        }
                        Some('n') => {
                            value.push('\n');
                            self.bump();
                        }
                        Some('t') => {
                            value.push('\t');
                            self.bump();
                        }
                        Some(other) => {
                            value.push(other);
                            self.bump();
                        }
                        None => break,
                    }
                }
                '\n' => break,
                _ => {
                    value.push(ch);
                    self.bump();
                }
            }
        }

        self.diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnterminatedString,
            "字符串未闭合。",
            SourceSpan::new(start.0, start.1, start.0, start.1),
        ));

        Token {
            kind: TokenKind::String(value),
            span: SourceSpan::new(start.0, start.1, start.0, start.1),
        }
    }

    fn lex_number(&mut self) -> Token {
        let start = self.position();
        let mut value = String::new();
        let mut seen_dot = false;

        if self.peek() == Some('-') {
            value.push('-');
            self.bump();
        }

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                value.push(ch);
                self.bump();
            } else if ch == '.' && !seen_dot {
                seen_dot = true;
                value.push(ch);
                self.bump();
            } else {
                break;
            }
        }

        Token {
            kind: TokenKind::Number(value),
            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
        }
    }

    fn lex_identifier_or_keyword(&mut self) -> Token {
        let start = self.position();
        let mut value = String::new();

        while let Some(ch) = self.peek() {
            if is_ident_continue(ch) {
                value.push(ch);
                self.bump();
            } else {
                break;
            }
        }

        let kind = match value.as_str() {
            "summary" => TokenKind::Summary,
            "contrast" => TokenKind::Contrast,
            "use" => TokenKind::Use,
            "where" => TokenKind::Where,
            "population" => TokenKind::Population,
            "subject" => TokenKind::Subject,
            "visit" => TokenKind::Visit,
            "paired" => TokenKind::Paired,
            "score" => TokenKind::Score,
            "stats" => TokenKind::Stats,
            "compare" => TokenKind::Compare,
            "compare_columns" => TokenKind::CompareColumns,
            "compare_policy" => TokenKind::ComparePolicy,
            "normality_rule" => TokenKind::NormalityRule,
            "normality_alpha" => TokenKind::NormalityAlpha,
            "expected_count_threshold" => TokenKind::ExpectedCountThreshold,
            "sparse_cell_ratio_threshold" => TokenKind::SparseCellRatioThreshold,
            "small_sample_total_threshold" => TokenKind::SmallSampleTotalThreshold,
            "p_value_digits" => TokenKind::PValueDigits,
            "p_value_floor" => TokenKind::PValueFloor,
            "p_value_style" => TokenKind::PValueStyle,
            "strategy" => TokenKind::Strategy,
            "reference" => TokenKind::Reference,
            "vs" => TokenKind::Vs,
            "effect" => TokenKind::Effect,
            "adjust" => TokenKind::Adjust,
            "superiority" => TokenKind::Superiority,
            "non_inferiority" => TokenKind::NonInferiority,
            "equivalence" => TokenKind::Equivalence,
            "success" => TokenKind::Success,
            "level" => TokenKind::Level,
            "higher_better" => TokenKind::HigherBetter,
            "lower_better" => TokenKind::LowerBetter,
            "lower" => TokenKind::Lower,
            "upper" => TokenKind::Upper,
            "alpha" => TokenKind::Alpha,
            "sidedness" => TokenKind::Sidedness,
            "report" => TokenKind::Report,
            "layout" => TokenKind::Layout,
            "show" => TokenKind::Show,
            "title" => TokenKind::Title,
            "end" => TokenKind::End,
            "by" => TokenKind::By,
            "method" => TokenKind::Method,
            "continuous" => TokenKind::Continuous,
            "categorical" => TokenKind::Categorical,
            "binary" => TokenKind::Binary,
            "ordinal" => TokenKind::Ordinal,
            "total" => TokenKind::Total,
            "n" => TokenKind::N,
            "missing" => TokenKind::Missing,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,
            _ => TokenKind::Identifier(value),
        };

        Token {
            kind,
            span: SourceSpan::new(start.0, start.1, self.line, self.col - 1),
        }
    }

    fn simple(&mut self, kind: TokenKind) -> Token {
        let span = self.single_char_span();
        self.bump();
        Token { kind, span }
    }

    fn single_char_span(&self) -> SourceSpan {
        SourceSpan::new(self.line, self.col, self.line, self.col)
    }

    fn position(&self) -> (usize, usize) {
        (self.line, self.col)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    use super::{lex, TokenKind};

    #[test]
    fn lexes_summary_block_keywords() {
        let tokens = lex("summary AGE+SEX by TRT01A\nend\n").unwrap();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|token| &token.kind).collect();

        assert!(kinds.iter().any(|kind| matches!(kind, TokenKind::Summary)));
        assert!(kinds.iter().any(|kind| matches!(kind, TokenKind::By)));
        assert!(kinds.iter().any(|kind| matches!(kind, TokenKind::End)));
    }
}
