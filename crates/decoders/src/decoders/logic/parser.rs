//! The grammar of the formulas to a syntax tree with places (`contracts/language.md`, grammar).
//!
//! After an error the parser skips to the next `;` and goes on, so that one pass finds the problems of every
//! formula. The names are checked against each other and against the inputs of the setup by
//! [`super::compile`].

use super::lexer::{Place, Spanned, Token, Word, lex};
use crate::descriptor::TextIssue;

/// The most issues reported; the rest are counted in one `logic-error-more`.
pub const MAX_ISSUES: usize = 200;
/// The deepest nesting of parentheses and `when`.
pub const MAX_DEPTH: usize = 64;
/// The longest text, in bytes.
pub const MAX_TEXT_BYTES: usize = 16_000;

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// `'0'` or `'1'`.
    Bit(bool, Place),
    /// A bit string, the most significant bit first.
    Bits(Vec<bool>, Place),
    /// A name: an input or an output above.
    Name(String, Place),
    /// `name(index)`.
    Index {
        /// The name.
        name: String,
        /// The index.
        index: u32,
        /// From the name to the closing parenthesis.
        place: Place,
    },
    /// `name(high downto low)`.
    Slice {
        /// The name.
        name: String,
        /// The first index.
        high: u32,
        /// The last index.
        low: u32,
        /// From the name to the closing parenthesis.
        place: Place,
    },
    /// `not value`.
    Not(Box<Expr>, Place),
    /// A logic operation.
    Binary {
        /// `and`, `or`, `xor`, `xnor`, `nand` or `nor`.
        op: Word,
        /// The left operand.
        left: Box<Expr>,
        /// The right operand.
        right: Box<Expr>,
    },
    /// `left = right` or `left /= right`.
    Compare {
        /// `=` rather than `/=`.
        equal: bool,
        /// The left operand.
        left: Box<Expr>,
        /// The right operand.
        right: Box<Expr>,
        /// The place of the operator.
        place: Place,
    },
    /// `value when condition else otherwise`.
    When {
        /// The value when the condition is `1`.
        value: Box<Expr>,
        /// The condition.
        condition: Box<Expr>,
        /// The value when the condition is `0`.
        otherwise: Box<Expr>,
    },
}

impl Expr {
    /// Where the expression starts, with the length of its first part (for messages).
    #[must_use]
    pub fn place(&self) -> Place {
        match self {
            Self::Bit(_, place)
            | Self::Bits(_, place)
            | Self::Name(_, place)
            | Self::Index { place, .. }
            | Self::Slice { place, .. }
            | Self::Not(_, place) => *place,
            Self::Binary { left, .. } | Self::Compare { left, .. } => left.place(),
            Self::When { value, .. } => value.place(),
        }
    }
}

/// `name <= value;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    /// The name of the output, as written.
    pub name: String,
    /// The place of the name.
    pub place: Place,
    /// The value.
    pub value: Expr,
}

/// The assignments of `text` and the issues of its syntax, at most [`MAX_ISSUES`] and a count of the rest.
#[must_use]
pub fn parse(text: &str) -> (Vec<Assignment>, Vec<TextIssue>) {
    let (assignments, issues) = parse_all(text);
    (assignments, limited(issues))
}

/// The assignments of `text` that have no issue of syntax, and all the issues of its syntax in the order of the
/// text: after an issue the parser goes on past the next `;`.
#[must_use]
pub fn parse_all(text: &str) -> (Vec<Assignment>, Vec<TextIssue>) {
    if text.len() > MAX_TEXT_BYTES {
        let place = Place {
            line: 1,
            column: 1,
            length: 1,
        };
        return (
            Vec::new(),
            vec![place.issue(
                "logic-error-too-long",
                vec![("limit", MAX_TEXT_BYTES.to_string())],
            )],
        );
    }
    let (tokens, mut issues) = lex(text);
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        issues: Vec::new(),
        depth: 0,
    };
    let mut assignments = Vec::new();
    while parser.peek().token != Token::End {
        match parser.assignment() {
            Ok(assignment) => assignments.push(assignment),
            Err(()) => parser.skip_past_semicolon(),
        }
    }
    issues.extend(parser.issues);
    issues.sort_by_key(|i| (i.line, i.column));
    (assignments, issues)
}

/// At most [`MAX_ISSUES`] issues, and one `logic-error-more` with the count of the others at the first of them.
#[must_use]
pub fn limited(mut issues: Vec<TextIssue>) -> Vec<TextIssue> {
    if issues.len() <= MAX_ISSUES {
        return issues;
    }
    let rest = issues.split_off(MAX_ISSUES);
    if let Some(first) = rest.first() {
        issues.push(TextIssue {
            key: "logic-error-more",
            args: vec![("count", rest.len().to_string())],
            ..first.clone()
        });
    }
    issues
}

/// The issues of `text`: of its syntax, then of its names and types.
#[must_use]
pub fn issues(text: &str) -> Vec<TextIssue> {
    super::compile::check(text, &|_| None)
}

/// The names of the outputs of `text`, in order, as written; empty when the text does not parse.
#[must_use]
pub fn outputs(text: &str) -> Vec<String> {
    let (assignments, issues) = parse(text);
    if issues.is_empty() {
        assignments.into_iter().map(|a| a.name).collect()
    } else {
        Vec::new()
    }
}

struct Parser<'t> {
    tokens: &'t [Spanned],
    at: usize,
    issues: Vec<TextIssue>,
    depth: usize,
}

/// A failed parse: its issue is reported (or the token was bad already).
type Parsed<T> = Result<T, ()>;

impl Parser<'_> {
    fn peek(&self) -> &Spanned {
        self.tokens
            .get(self.at)
            .or_else(|| self.tokens.last())
            .unwrap_or(&END)
    }

    fn next(&mut self) -> Spanned {
        let token = self.peek().clone();
        if token.token != Token::End {
            self.at = self.at.saturating_add(1);
        }
        token
    }

    /// Reports that `expected` (a code of the message: `value`, `name`, `semicolon`, …) was wanted where the next
    /// token is; a bad token has its issue already.
    fn expected<T>(&mut self, expected: &str) -> Parsed<T> {
        let found = self.peek().clone();
        if found.token != Token::Bad {
            self.issues.push(found.place.issue(
                "logic-error-syntax",
                vec![
                    ("expected", expected.to_owned()),
                    (
                        "at",
                        if found.token == Token::End { "end" } else { "token" }.to_owned(),
                    ),
                    ("found", found.token.text()),
                ],
            ));
        }
        Err(())
    }

    fn expect(&mut self, token: &Token, expected: &str) -> Parsed<Spanned> {
        if self.peek().token == *token {
            Ok(self.next())
        } else {
            self.expected(expected)
        }
    }

    fn skip_past_semicolon(&mut self) {
        loop {
            match self.next().token {
                Token::Semicolon | Token::End => return,
                _ => {}
            }
        }
    }

    fn assignment(&mut self) -> Parsed<Assignment> {
        let Spanned { token, place } = self.peek().clone();
        let Token::Name(name) = token else {
            return self.expected("name");
        };
        self.next();
        self.expect(&Token::Assign, "assign")?;
        self.depth = 0;
        let value = self.conditional()?;
        self.expect(&Token::Semicolon, "semicolon")?;
        Ok(Assignment { name, place, value })
    }

    /// One level deeper, at `place` (the parenthesis, `when` or `not` that opens it).
    fn deeper(&mut self, place: Place) -> Parsed<()> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > MAX_DEPTH {
            self.issues.push(place.issue(
                "logic-error-too-deep",
                vec![("limit", MAX_DEPTH.to_string())],
            ));
            return Err(());
        }
        Ok(())
    }

    fn conditional(&mut self) -> Parsed<Expr> {
        let value = self.logical()?;
        if self.peek().token != Token::Word(Word::When) {
            return Ok(value);
        }
        let place = self.next().place;
        self.deeper(place)?;
        let condition = self.logical()?;
        self.expect(&Token::Word(Word::Else), "else")?;
        let otherwise = self.conditional()?;
        self.depth = self.depth.saturating_sub(1);
        Ok(Expr::When {
            value: Box::new(value),
            condition: Box::new(condition),
            otherwise: Box::new(otherwise),
        })
    }

    fn logical(&mut self) -> Parsed<Expr> {
        let mut left = self.relation()?;
        let mut first: Option<(Word, Place)> = None;
        while let Token::Word(
            op @ (Word::And | Word::Or | Word::Xor | Word::Xnor | Word::Nand | Word::Nor),
        ) = self.peek().token
        {
            let place = self.next().place;
            match first {
                None => first = Some((op, place)),
                Some((earlier, _)) if earlier != op => {
                    self.issues.push(place.issue(
                        "logic-error-mixed",
                        vec![
                            ("first", earlier.text().to_owned()),
                            ("second", op.text().to_owned()),
                        ],
                    ));
                    return Err(());
                }
                Some(_) if matches!(op, Word::Nand | Word::Nor) => {
                    self.issues.push(place.issue(
                        "logic-error-chain",
                        vec![("operator", op.text().to_owned())],
                    ));
                    return Err(());
                }
                Some(_) => {}
            }
            let right = self.relation()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn relation(&mut self) -> Parsed<Expr> {
        let left = self.unary()?;
        let equal = match self.peek().token {
            Token::Equal => true,
            Token::NotEqual => false,
            _ => return Ok(left),
        };
        let place = self.next().place;
        let right = self.unary()?;
        Ok(Expr::Compare {
            equal,
            left: Box::new(left),
            right: Box::new(right),
            place,
        })
    }

    fn unary(&mut self) -> Parsed<Expr> {
        if self.peek().token == Token::Word(Word::Not) {
            let place = self.next().place;
            self.deeper(place)?;
            let value = self.unary()?;
            self.depth = self.depth.saturating_sub(1);
            return Ok(Expr::Not(Box::new(value), place));
        }
        self.primary()
    }

    fn primary(&mut self) -> Parsed<Expr> {
        let Spanned { token, place } = self.peek().clone();
        match token {
            Token::Bit(bit) => {
                self.next();
                Ok(Expr::Bit(bit, place))
            }
            Token::Bits(bits) => {
                self.next();
                Ok(Expr::Bits(bits, place))
            }
            Token::Open => {
                self.next();
                self.deeper(place)?;
                let inner = self.conditional()?;
                self.expect(&Token::Close, "close")?;
                self.depth = self.depth.saturating_sub(1);
                Ok(inner)
            }
            Token::Name(name) => {
                self.next();
                if self.peek().token != Token::Open {
                    return Ok(Expr::Name(name, place));
                }
                self.next();
                let high = self.number()?;
                if self.peek().token == Token::Close {
                    let close = self.next().place;
                    return Ok(Expr::Index {
                        name,
                        index: high,
                        place: place.to(close),
                    });
                }
                self.expect(&Token::Word(Word::Downto), "downto")?;
                let low = self.number()?;
                let close = self.expect(&Token::Close, "close")?.place;
                let whole = place.to(close);
                if high < low {
                    self.issues
                        .push(whole.issue("logic-error-downto", Vec::new()));
                    return Err(());
                }
                Ok(Expr::Slice {
                    name,
                    high,
                    low,
                    place: whole,
                })
            }
            _ => self.expected("value"),
        }
    }

    fn number(&mut self) -> Parsed<u32> {
        match self.peek().token {
            Token::Number(n) => {
                self.next();
                Ok(n)
            }
            _ => self.expected("number"),
        }
    }
}

static END: Spanned = Spanned {
    token: Token::End,
    place: Place {
        line: 1,
        column: 1,
        length: 1,
    },
};
