//! A direct interpreter of the language of the Logic expressions decoder, written from
//! `specs/030-logic-expressions/contracts/language.md` and independent of the decoder: it walks a tree of its own
//! for each sample. It assumes a valid text.

use std::collections::BTreeMap;

/// A value: a bit, or a vector with its most significant bit first; `None` is not known.
#[derive(Debug, Clone)]
enum V {
    Bit(Option<bool>),
    Vector(Vec<Option<bool>>),
}

#[derive(Debug, Clone, PartialEq)]
enum T {
    Name(String),
    Num(u32),
    Bit(bool),
    Bits(Vec<bool>),
    Sym(&'static str),
}

#[derive(Debug, Clone)]
enum E {
    Bit(bool),
    Bits(Vec<bool>),
    Name(String),
    Index(String, u32),
    Slice(String, u32, u32),
    Not(Box<E>),
    Op(String, Box<E>, Box<E>),
    Cmp(bool, Box<E>, Box<E>),
    When(Box<E>, Box<E>, Box<E>),
}

fn tokens(text: &str) -> Vec<T> {
    let c: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '\'' {
            out.push(T::Bit(c[i + 1] == '1'));
            i += 3;
        } else if ch == '"'
            || ((ch == 'x' || ch == 'X' || ch == 'b' || ch == 'B') && c.get(i + 1) == Some(&'"'))
        {
            let hex = ch == 'x' || ch == 'X';
            i += if ch == '"' { 1 } else { 2 };
            let mut bits = Vec::new();
            while c[i] != '"' {
                if c[i] != '_' {
                    if hex {
                        let d = c[i].to_digit(16).unwrap();
                        for s in [3, 2, 1, 0] {
                            bits.push((d >> s) & 1 == 1);
                        }
                    } else {
                        bits.push(c[i] == '1');
                    }
                }
                i += 1;
            }
            i += 1;
            out.push(T::Bits(bits));
        } else if ch.is_ascii_digit() {
            let mut n = 0;
            while i < c.len() && c[i].is_ascii_digit() {
                n = n * 10 + c[i].to_digit(10).unwrap();
                i += 1;
            }
            out.push(T::Num(n));
        } else if ch.is_ascii_alphabetic() {
            let mut s = String::new();
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                s.push(c[i]);
                i += 1;
            }
            out.push(T::Name(s.to_ascii_lowercase()));
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let sym = match two.as_str() {
                "<=" => Some("<="),
                "/=" => Some("/="),
                _ => None,
            };
            if let Some(sym) = sym {
                out.push(T::Sym(sym));
                i += 2;
            } else {
                out.push(T::Sym(match ch {
                    '(' => "(",
                    ')' => ")",
                    ';' => ";",
                    '=' => "=",
                    _ => panic!("the reference does not know `{ch}`"),
                }));
                i += 1;
            }
        }
    }
    out
}

struct P {
    t: Vec<T>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn word(&self, w: &str) -> bool {
        self.peek() == Some(&T::Name(w.to_owned()))
    }
    fn sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(T::Sym(x)) if *x == s)
    }
    fn eat(&mut self) -> T {
        self.i += 1;
        self.t[self.i - 1].clone()
    }
    fn conditional(&mut self) -> E {
        let value = self.logical();
        if self.word("when") {
            self.eat();
            let cond = self.logical();
            assert!(self.word("else"));
            self.eat();
            let otherwise = self.conditional();
            return E::When(Box::new(value), Box::new(cond), Box::new(otherwise));
        }
        value
    }
    fn logical(&mut self) -> E {
        let mut left = self.relation();
        while let Some(T::Name(op)) = self.peek().cloned() {
            if !["and", "or", "xor", "xnor", "nand", "nor"].contains(&op.as_str()) {
                break;
            }
            self.eat();
            let right = self.relation();
            left = E::Op(op, Box::new(left), Box::new(right));
        }
        left
    }
    fn relation(&mut self) -> E {
        let left = self.unary();
        if self.sym("=") || self.sym("/=") {
            let equal = self.sym("=");
            self.eat();
            let right = self.unary();
            return E::Cmp(equal, Box::new(left), Box::new(right));
        }
        left
    }
    fn unary(&mut self) -> E {
        if self.word("not") {
            self.eat();
            return E::Not(Box::new(self.unary()));
        }
        match self.eat() {
            T::Bit(b) => E::Bit(b),
            T::Bits(b) => E::Bits(b),
            T::Sym("(") => {
                let e = self.conditional();
                self.eat();
                e
            }
            T::Name(n) => {
                if !self.sym("(") {
                    return E::Name(n);
                }
                self.eat();
                let T::Num(h) = self.eat() else { panic!() };
                if self.sym(")") {
                    self.eat();
                    return E::Index(n, h);
                }
                assert!(self.word("downto"));
                self.eat();
                let T::Num(l) = self.eat() else { panic!() };
                self.eat();
                E::Slice(n, h, l)
            }
            other => panic!("the reference cannot read {other:?}"),
        }
    }
}

/// The formulas of a text, parsed once, evaluated for one sample at a time.
pub struct Reference {
    formulas: Vec<(String, E)>,
    /// The widths of the inputs used whole as vectors (the name in lower case).
    widths: BTreeMap<String, u32>,
}

impl Reference {
    /// The formulas of `text`; `widths` gives the lines of each input (used for a name written whole).
    pub fn new(text: &str, widths: &BTreeMap<String, u32>) -> Self {
        let mut p = P {
            t: tokens(text),
            i: 0,
        };
        let mut formulas = Vec::new();
        while p.peek().is_some() {
            let T::Name(name) = p.eat() else {
                panic!("an output")
            };
            assert!(p.sym("<="));
            p.eat();
            let e = p.conditional();
            assert!(p.sym(";"));
            p.eat();
            formulas.push((name, e));
        }
        Self {
            formulas,
            widths: widths.clone(),
        }
    }

    /// The outputs for the levels `level(name, line)` of one sample (the name in lower case), in order.
    pub fn eval(&self, level: &dyn Fn(&str, u32) -> Option<bool>) -> Vec<Option<bool>> {
        let mut done: BTreeMap<String, Option<bool>> = BTreeMap::new();
        let mut out = Vec::new();
        for (name, e) in &self.formulas {
            let V::Bit(v) = self.value(e, level, &done) else {
                panic!("an output is a bit")
            };
            done.insert(name.clone(), v);
            out.push(v);
        }
        out
    }

    fn value(
        &self,
        e: &E,
        level: &dyn Fn(&str, u32) -> Option<bool>,
        done: &BTreeMap<String, Option<bool>>,
    ) -> V {
        let bit = |e: &E| match self.value(e, level, done) {
            V::Bit(b) => b,
            V::Vector(_) => panic!("a bit"),
        };
        match e {
            E::Bit(b) => V::Bit(Some(*b)),
            E::Bits(b) => V::Vector(b.iter().map(|x| Some(*x)).collect()),
            E::Name(n) => {
                if let Some(v) = done.get(n) {
                    return V::Bit(*v);
                }
                match self.widths.get(n) {
                    Some(w) if *w > 1 => V::Vector((0..*w).rev().map(|l| level(n, l)).collect()),
                    _ => V::Bit(level(n, 0)),
                }
            }
            E::Index(n, i) => V::Bit(level(n, *i)),
            E::Slice(n, h, l) => V::Vector((*l..=*h).rev().map(|x| level(n, x)).collect()),
            E::Not(x) => V::Bit(bit(x).map(|b| !b)),
            E::Op(op, a, b) => {
                let (a, b) = (bit(a), bit(b));
                let and = match (a, b) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                };
                let or = match (a, b) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    (Some(false), Some(false)) => Some(false),
                    _ => None,
                };
                let xor = match (a, b) {
                    (Some(x), Some(y)) => Some(x != y),
                    _ => None,
                };
                let not = |v: Option<bool>| v.map(|b| !b);
                V::Bit(match op.as_str() {
                    "and" => and,
                    "or" => or,
                    "xor" => xor,
                    "nand" => not(and),
                    "nor" => not(or),
                    "xnor" => not(xor),
                    other => panic!("not an operator: {other}"),
                })
            }
            E::Cmp(equal, a, b) => {
                let bits = |v: V| match v {
                    V::Bit(b) => vec![b],
                    V::Vector(v) => v,
                };
                let (a, b) = (
                    bits(self.value(a, level, done)),
                    bits(self.value(b, level, done)),
                );
                assert_eq!(a.len(), b.len());
                let pairs: Vec<(Option<bool>, Option<bool>)> = a.into_iter().zip(b).collect();
                let eq = if pairs
                    .iter()
                    .any(|(x, y)| matches!((x, y), (Some(x), Some(y)) if x != y))
                {
                    Some(false)
                } else if pairs.iter().all(|(x, y)| x.is_some() && y.is_some()) {
                    Some(true)
                } else {
                    None
                };
                V::Bit(if *equal { eq } else { eq.map(|b| !b) })
            }
            E::When(v, c, o) => {
                let (v, c, o) = (bit(v), bit(c), bit(o));
                V::Bit(match c {
                    Some(true) => v,
                    Some(false) => o,
                    None if v == o && v.is_some() => v,
                    None => None,
                })
            }
        }
    }
}

/// The outputs of `text` for one sample, as [`Reference::eval`].
pub fn eval(
    text: &str,
    widths: &BTreeMap<String, u32>,
    level: &dyn Fn(&str, u32) -> Option<bool>,
) -> Vec<Option<bool>> {
    Reference::new(text, widths).eval(level)
}
