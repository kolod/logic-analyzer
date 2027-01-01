//! The tokens of the formulas with their places (`contracts/language.md`, lexical rules).
//!
//! Lines and columns count from 1, columns in characters. A problem is an issue with the key of the contract; the
//! lexer goes on after it, so that every problem of a text is found.

use crate::descriptor::TextIssue;

/// The longest name, in bytes.
pub const MAX_NAME_BYTES: usize = 16;
/// The most bits of a bit string.
pub const MAX_BITS: usize = 32;

/// A word of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// `and`.
    And,
    /// `or`.
    Or,
    /// `nand`.
    Nand,
    /// `nor`.
    Nor,
    /// `xor`.
    Xor,
    /// `xnor`.
    Xnor,
    /// `not`.
    Not,
    /// `when`.
    When,
    /// `else`.
    Else,
    /// `downto`.
    Downto,
}

impl Word {
    /// The word as the text of a message.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::And => "and",
            Self::Or => "or",
            Self::Nand => "nand",
            Self::Nor => "nor",
            Self::Xor => "xor",
            Self::Xnor => "xnor",
            Self::Not => "not",
            Self::When => "when",
            Self::Else => "else",
            Self::Downto => "downto",
        }
    }

    fn of(lower: &str) -> Option<Self> {
        Some(match lower {
            "and" => Self::And,
            "or" => Self::Or,
            "nand" => Self::Nand,
            "nor" => Self::Nor,
            "xor" => Self::Xor,
            "xnor" => Self::Xnor,
            "not" => Self::Not,
            "when" => Self::When,
            "else" => Self::Else,
            "downto" => Self::Downto,
            _ => return None,
        })
    }
}

/// The other reserved words of VHDL-2008: refused as names.
const RESERVED: &[&str] = &[
    "abs",
    "access",
    "after",
    "alias",
    "all",
    "architecture",
    "array",
    "assert",
    "assume",
    "assume_guarantee",
    "attribute",
    "begin",
    "block",
    "body",
    "buffer",
    "bus",
    "case",
    "component",
    "configuration",
    "constant",
    "context",
    "cover",
    "default",
    "disconnect",
    "elsif",
    "end",
    "entity",
    "exit",
    "fairness",
    "file",
    "for",
    "force",
    "function",
    "generate",
    "generic",
    "group",
    "guarded",
    "if",
    "impure",
    "in",
    "inertial",
    "inout",
    "is",
    "label",
    "library",
    "linkage",
    "literal",
    "loop",
    "map",
    "mod",
    "new",
    "next",
    "null",
    "of",
    "on",
    "open",
    "others",
    "out",
    "package",
    "parameter",
    "port",
    "postponed",
    "procedure",
    "process",
    "property",
    "protected",
    "pure",
    "range",
    "record",
    "register",
    "reject",
    "release",
    "rem",
    "report",
    "restrict",
    "restrict_guarantee",
    "return",
    "rol",
    "ror",
    "select",
    "sequence",
    "severity",
    "shared",
    "signal",
    "sla",
    "sll",
    "sra",
    "srl",
    "strong",
    "subtype",
    "then",
    "to",
    "transport",
    "type",
    "unaffected",
    "units",
    "until",
    "use",
    "variable",
    "vmode",
    "vprop",
    "vunit",
    "wait",
    "while",
    "with",
];

/// What a token is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A name, as written.
    Name(String),
    /// `'0'` or `'1'`.
    Bit(bool),
    /// A bit string, the most significant bit first.
    Bits(Vec<bool>),
    /// A decimal number.
    Number(u32),
    /// A word.
    Word(Word),
    /// `<=`.
    Assign,
    /// `(`.
    Open,
    /// `)`.
    Close,
    /// `;`.
    Semicolon,
    /// `=`.
    Equal,
    /// `/=`.
    NotEqual,
    /// A token that breaks the rules; its issue is reported already.
    Bad,
    /// The end of the text.
    End,
}

impl Token {
    /// The token as the argument `found` of a message, as written; empty for the end of the text.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Name(name) => name.clone(),
            Self::Bit(bit) => if *bit { "'1'" } else { "'0'" }.to_owned(),
            Self::Bits(bits) => format!(
                "\"{}\"",
                bits.iter()
                    .map(|b| if *b { '1' } else { '0' })
                    .collect::<String>()
            ),
            Self::Number(n) => n.to_string(),
            Self::Word(word) => word.text().to_owned(),
            Self::Assign => "<=".to_owned(),
            Self::Open => "(".to_owned(),
            Self::Close => ")".to_owned(),
            Self::Semicolon => ";".to_owned(),
            Self::Equal => "=".to_owned(),
            Self::NotEqual => "/=".to_owned(),
            Self::Bad => "?".to_owned(),
            Self::End => String::new(),
        }
    }
}

/// Where a token or an issue is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1, in characters.
    pub column: u32,
    /// The characters it covers, at least 1.
    pub length: u32,
}

impl Place {
    /// An issue at this place.
    #[must_use]
    pub fn issue(self, key: &'static str, args: Vec<(&'static str, String)>) -> TextIssue {
        TextIssue {
            line: self.line,
            column: self.column,
            length: self.length.max(1),
            key,
            args,
        }
    }

    /// The place from the start of `self` to the end of `last`, on the line of `self` (the length of `self` when
    /// `last` is on another line).
    #[must_use]
    pub fn to(self, last: Self) -> Self {
        if last.line == self.line && last.column >= self.column {
            Self {
                length: last
                    .column
                    .saturating_sub(self.column)
                    .saturating_add(last.length),
                ..self
            }
        } else {
            self
        }
    }
}

/// A token with its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned {
    /// The token.
    pub token: Token,
    /// Where it is.
    pub place: Place,
}

/// Whether `name` follows the rules of a name: a letter, then letters, digits and `_`; no `__`, no `_` at the end;
/// ASCII; at most 16 bytes.
#[must_use]
pub fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME_BYTES
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.contains("__")
        && !name.ends_with('_')
}

/// Whether `lower` (in lower case) is a word of the language or another reserved word of VHDL-2008.
#[must_use]
pub fn is_reserved(lower: &str) -> bool {
    Word::of(lower).is_some() || RESERVED.contains(&lower)
}

/// The characters of the text with their line and column.
struct Cursor<'t> {
    chars: std::iter::Peekable<std::str::Chars<'t>>,
    line: u32,
    column: u32,
}

impl Cursor<'_> {
    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    fn peek_second(&self) -> Option<char> {
        let mut ahead = self.chars.clone();
        ahead.next();
        ahead.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        if c == '\n' {
            self.line = self.line.saturating_add(1);
            self.column = 1;
        } else {
            self.column = self.column.saturating_add(1);
        }
        Some(c)
    }

    fn place(&self) -> Place {
        Place {
            line: self.line,
            column: self.column,
            length: 1,
        }
    }

    /// The place from `start` to here (on one line: every token is).
    fn since(&self, start: Place) -> Place {
        Place {
            length: self.column.saturating_sub(start.column).max(1),
            ..start
        }
    }

    /// Takes the characters that `keep` accepts.
    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek().filter(|c| keep(*c)) {
            out.push(c);
            self.bump();
        }
        out
    }
}

/// The tokens of `text`, the last one [`Token::End`], and the issues found on the way.
#[must_use]
pub fn lex(text: &str) -> (Vec<Spanned>, Vec<TextIssue>) {
    let mut cursor = Cursor {
        chars: text.chars().peekable(),
        line: 1,
        column: 1,
    };
    let mut tokens = Vec::new();
    let mut issues = Vec::new();
    while let Some(c) = cursor.peek() {
        let start = cursor.place();
        if c.is_whitespace() {
            cursor.bump();
            continue;
        }
        if c == '-' && cursor.peek_second() == Some('-') {
            cursor.take_while(|c| c != '\n');
            continue;
        }
        let token = if c.is_ascii_alphabetic() || c == '_' || (!c.is_ascii() && c.is_alphanumeric())
        {
            let word = cursor.take_while(|c| c.is_alphanumeric() || c == '_');
            let bits_base = match word.as_str() {
                "b" | "B" => Some(1),
                "x" | "X" => Some(4),
                _ => None,
            };
            match bits_base {
                Some(base) if cursor.peek() == Some('"') => {
                    bit_string(&mut cursor, start, (&word, base), &mut issues)
                }
                _ => name_or_word(word, cursor.since(start), &mut issues),
            }
        } else if c.is_ascii_digit() {
            let digits = cursor.take_while(|c| c.is_ascii_digit());
            // Past 31 the parser reports the index; a number too long for 32 bits is as large.
            Token::Number(digits.parse().unwrap_or(u32::MAX))
        } else if c == '"' {
            bit_string(&mut cursor, start, ("", 1), &mut issues)
        } else if c == '\'' {
            cursor.bump();
            let bit = cursor.bump();
            let closed = cursor.peek() == Some('\'');
            if closed {
                cursor.bump();
            }
            match (bit, closed) {
                (Some('0'), true) => Token::Bit(false),
                (Some('1'), true) => Token::Bit(true),
                _ => {
                    issues.push(cursor.since(start).issue(
                        "logic-error-syntax",
                        vec![
                            ("expected", "bit".to_owned()),
                            (
                                "at",
                                if bit.is_some() { "token" } else { "line-end" }.to_owned(),
                            ),
                            ("found", bit.map_or_else(String::new, String::from)),
                        ],
                    ));
                    Token::Bad
                }
            }
        } else {
            cursor.bump();
            match (c, cursor.peek()) {
                ('<', Some('=')) => {
                    cursor.bump();
                    Token::Assign
                }
                ('/', Some('=')) => {
                    cursor.bump();
                    Token::NotEqual
                }
                ('(', _) => Token::Open,
                (')', _) => Token::Close,
                (';', _) => Token::Semicolon,
                ('=', _) => Token::Equal,
                _ => {
                    issues.push(start.issue(
                        "logic-error-syntax",
                        vec![
                            ("expected", "formula".to_owned()),
                            ("at", "token".to_owned()),
                            ("found", c.to_string()),
                        ],
                    ));
                    Token::Bad
                }
            }
        };
        tokens.push(Spanned {
            token,
            place: cursor.since(start),
        });
    }
    tokens.push(Spanned {
        token: Token::End,
        place: cursor.place(),
    });
    (tokens, issues)
}

fn name_or_word(word: String, place: Place, issues: &mut Vec<TextIssue>) -> Token {
    let lower = word.to_ascii_lowercase();
    if let Some(w) = Word::of(&lower) {
        return Token::Word(w);
    }
    if lower == "to" {
        issues.push(place.issue("logic-error-downto", Vec::new()));
        return Token::Bad;
    }
    if RESERVED.contains(&lower.as_str()) {
        issues.push(place.issue("logic-error-reserved", vec![("name", word)]));
        return Token::Bad;
    }
    if !is_name(&word) {
        issues.push(place.issue("logic-error-name", vec![("name", word)]));
        return Token::Bad;
    }
    Token::Name(word)
}

/// A bit string from its opening quote, after its prefix as written (`b`, `X` or none): binary digits when
/// `base` is 1, hexadecimal when 4.
fn bit_string(
    cursor: &mut Cursor<'_>,
    start: Place,
    (prefix, base): (&str, u8),
    issues: &mut Vec<TextIssue>,
) -> Token {
    cursor.bump();
    let body = cursor.take_while(|c| c != '"' && c != '\n');
    let closed = cursor.peek() == Some('"');
    if closed {
        cursor.bump();
    }
    let place = cursor.since(start);
    let raw: String = format!("{prefix}\"{body}{}", if closed { "\"" } else { "" });
    if !closed {
        issues.push(place.issue(
            "logic-error-syntax",
            vec![
                ("expected", "quote".to_owned()),
                ("at", "line-end".to_owned()),
                ("found", String::new()),
            ],
        ));
        return Token::Bad;
    }
    match bits_of(&body, base) {
        Some(bits) => Token::Bits(bits),
        None => {
            issues.push(place.issue("logic-error-bits", vec![("text", raw)]));
            Token::Bad
        }
    }
}

/// The bits of the digits `body`: 1 to 32 bits, `_` only between digits.
fn bits_of(body: &str, base: u8) -> Option<Vec<bool>> {
    if body.starts_with('_') || body.ends_with('_') || body.contains("__") {
        return None;
    }
    let mut bits = Vec::new();
    for c in body.chars().filter(|c| *c != '_') {
        if base == 1 {
            match c {
                '0' => bits.push(false),
                '1' => bits.push(true),
                _ => return None,
            }
        } else {
            let digit = c.to_digit(16)?;
            for shift in [3u32, 2, 1, 0] {
                bits.push(digit.checked_shr(shift).is_some_and(|d| d & 1 == 1));
            }
        }
    }
    (!bits.is_empty() && bits.len() <= MAX_BITS).then_some(bits)
}

/// `text` with every name `from` (the case ignored) written `to`, at the places the lexer finds them: the names in
/// comments and in bit strings stay as they are.
#[must_use]
pub fn rename(text: &str, from: &str, to: &str) -> String {
    let (tokens, _) = lex(text);
    let mut places = tokens
        .iter()
        .filter(|t| matches!(&t.token, Token::Name(name) if name.eq_ignore_ascii_case(from)))
        .map(|t| t.place)
        .peekable();
    let mut renamed = String::with_capacity(text.len());
    let (mut line, mut column) = (1_u32, 1_u32);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if let Some(place) = places.next_if(|p| p.line == line && p.column == column) {
            // A name is on one line: its other characters are skipped.
            renamed.push_str(to);
            for _ in 1..place.length {
                let _ = chars.next();
            }
            column = column.saturating_add(place.length);
            continue;
        }
        renamed.push(c);
        if c == '\n' {
            line = line.saturating_add(1);
            column = 1;
        } else {
            column = column.saturating_add(1);
        }
    }
    renamed
}
