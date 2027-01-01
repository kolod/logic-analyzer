//! The syntax tree to a program of steps over three-valued bits (`data-model.md`, "The decoder `logic`"), with the
//! checks of names and types of `contracts/language.md`.
//!
//! The input lines are numbered in one row, the *slots*: the lines of the first input used in the text, from line
//! 0, then those of the next one. A formula is a short program in postfix order over a stack of [`Tri`].

use std::collections::BTreeMap;
use std::ops::Not;

use super::lexer::{Place, Word};
use super::parser::{Assignment, Expr, limited, parse_all};
use crate::descriptor::{MAX_BUS_LINES, MAX_CHANNELS_READ, MAX_VIRTUAL_CHANNELS, TextIssue};

/// A three-valued bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tri {
    /// `0`.
    Zero,
    /// `1`.
    One,
    /// Not known.
    Unknown,
}

impl Tri {
    /// `0` or `1`.
    #[must_use]
    pub fn of(bit: bool) -> Self {
        if bit { Self::One } else { Self::Zero }
    }

    /// `self and other`: `0` if either is `0`.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Zero, _) | (_, Self::Zero) => Self::Zero,
            (Self::One, Self::One) => Self::One,
            _ => Self::Unknown,
        }
    }

    /// `self or other`: `1` if either is `1`.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::One, _) | (_, Self::One) => Self::One,
            (Self::Zero, Self::Zero) => Self::Zero,
            _ => Self::Unknown,
        }
    }

    /// `self xor other`: not known if either is not.
    #[must_use]
    pub fn xor(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (a, b) => Self::of(a != b),
        }
    }

    /// `self when condition else otherwise`: with an unknown condition, the value both give when they agree and
    /// are known.
    #[must_use]
    pub fn when(self, condition: Self, otherwise: Self) -> Self {
        match condition {
            Self::One => self,
            Self::Zero => otherwise,
            Self::Unknown if self == otherwise => self,
            Self::Unknown => Self::Unknown,
        }
    }
}

impl Not for Tri {
    type Output = Self;

    /// `not self`.
    fn not(self) -> Self {
        match self {
            Self::Zero => Self::One,
            Self::One => Self::Zero,
            Self::Unknown => Self::Unknown,
        }
    }
}

/// One step of a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Pushes a constant.
    Bit(Tri),
    /// Pushes the level of an input line.
    Line(u8),
    /// Pushes the value of an output above.
    Output(u8),
    /// Replaces the top by its `not`.
    Not,
    /// Replaces the two on top by their `and`.
    And,
    /// Replaces the two on top by their `or`.
    Or,
    /// Replaces the two on top by their `xor`.
    Xor,
    /// Pushes whether the lines `first` to `first + width - 1` (the lowest line first) hold `value` (bit 0 on
    /// line `first`); its `not` when not `equal`.
    Compare {
        /// The slot of the lowest line.
        first: u8,
        /// The number of lines.
        width: u8,
        /// The value compared with.
        value: u32,
        /// `=` rather than `/=`.
        equal: bool,
    },
    /// Replaces `value`, `condition`, `otherwise` (pushed in that order) by `value when condition else otherwise`.
    When,
}

/// An output: a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The name, as written.
    pub name: String,
    /// The steps.
    pub steps: Vec<Step>,
    /// The slots it reads, directly or through the outputs above it, in order.
    pub depends: Vec<u8>,
    /// The place of the name.
    pub place: Place,
}

/// An input the formulas read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputUse {
    /// The name in lower case, as its roles write it.
    pub name: String,
    /// Its lines: those with channels, or, for an input without, the highest index used + 1 (1 for a bit).
    pub width: u8,
    /// Its first slot.
    pub first: u8,
    /// Whether a formula reads it with an index or a slice.
    pub indexed: bool,
    /// The place of its first use.
    pub place: Place,
}

/// What the formulas compute.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    /// The outputs, in the order of the text.
    pub outputs: Vec<Output>,
    /// The inputs, in the order of their first use.
    pub inputs: Vec<InputUse>,
}

impl Program {
    /// The number of input lines.
    #[must_use]
    pub fn slots(&self) -> usize {
        self.inputs.iter().map(|i| usize::from(i.width)).sum()
    }

    /// The input and line of a slot.
    #[must_use]
    pub fn slot(&self, slot: u8) -> Option<(&InputUse, u8)> {
        let input = self
            .inputs
            .iter()
            .find(|i| slot >= i.first && slot.wrapping_sub(i.first) < i.width)?;
        Some((input, slot.wrapping_sub(input.first)))
    }

    /// The value of output `index` for the levels of the slots and the values of the outputs above it; `stack` is
    /// scratch space.
    #[must_use]
    pub fn evaluate(
        &self,
        index: usize,
        levels: &[Tri],
        values: &[Tri],
        stack: &mut Vec<Tri>,
    ) -> Tri {
        let Some(output) = self.outputs.get(index) else {
            return Tri::Unknown;
        };
        stack.clear();
        for step in &output.steps {
            let top = match *step {
                Step::Bit(bit) => bit,
                Step::Line(slot) => levels
                    .get(usize::from(slot))
                    .copied()
                    .unwrap_or(Tri::Unknown),
                Step::Output(above) => values
                    .get(usize::from(above))
                    .copied()
                    .unwrap_or(Tri::Unknown),
                Step::Not => pop(stack).not(),
                Step::And => {
                    let right = pop(stack);
                    pop(stack).and(right)
                }
                Step::Or => {
                    let right = pop(stack);
                    pop(stack).or(right)
                }
                Step::Xor => {
                    let right = pop(stack);
                    pop(stack).xor(right)
                }
                Step::Compare {
                    first,
                    width,
                    value,
                    equal,
                } => {
                    let mut result = Tri::One;
                    for bit in 0..width {
                        let level = levels
                            .get(usize::from(first.saturating_add(bit)))
                            .copied()
                            .unwrap_or(Tri::Unknown);
                        let wanted = Tri::of(
                            value
                                .checked_shr(u32::from(bit))
                                .is_some_and(|v| v & 1 == 1),
                        );
                        result = result.and(level.xor(wanted).not());
                    }
                    if equal { result } else { result.not() }
                }
                Step::When => {
                    let otherwise = pop(stack);
                    let condition = pop(stack);
                    pop(stack).when(condition, otherwise)
                }
            };
            stack.push(top);
        }
        pop(stack)
    }
}

fn pop(stack: &mut Vec<Tri>) -> Tri {
    stack.pop().unwrap_or(Tri::Unknown)
}

/// The issues of `text`; `width_of(name)` gives the number of lines with channels of an input of the setup (the
/// name in lower case), `None` for a name without.
#[must_use]
pub fn check(text: &str, width_of: &dyn Fn(&str) -> Option<u8>) -> Vec<TextIssue> {
    compile(text, width_of).err().unwrap_or_default()
}

/// As [`compile`], but an input that has fewer lines with channels than the formulas use has the lines they use
/// (those without a channel are to be chosen), in place of an index issue.
///
/// # Errors
///
/// As [`compile`], with no `logic-error-index`.
pub fn compile_kept(
    text: &str,
    width_of: &dyn Fn(&str) -> Option<u8>,
) -> Result<Program, Vec<TextIssue>> {
    compile_as(text, width_of, true)
}

/// The program of `text`, or its issues (at most 200 and a count of the rest).
///
/// # Errors
///
/// The issues of the syntax, and those of the names and types of the assignments that have none, in the order
/// of the text.
pub fn compile(
    text: &str,
    width_of: &dyn Fn(&str) -> Option<u8>,
) -> Result<Program, Vec<TextIssue>> {
    compile_as(text, width_of, false)
}

fn compile_as(
    text: &str,
    width_of: &dyn Fn(&str) -> Option<u8>,
    grow: bool,
) -> Result<Program, Vec<TextIssue>> {
    let (assignments, issues) = parse_all(text);
    let mut compiler = Compiler {
        outputs: BTreeMap::new(),
        inputs: Vec::new(),
        issues,
        grow,
    };
    compiler.declare(&assignments, width_of);
    compiler.inputs(&assignments, width_of);
    let mut outputs: Vec<Output> = Vec::new();
    for (index, assignment) in assignments.iter().enumerate() {
        let mut steps = Vec::new();
        let mut direct = Vec::new();
        let mut above = Vec::new();
        let mut emit = Emit {
            steps: &mut steps,
            lines: &mut direct,
            outputs: &mut above,
        };
        if compiler.bit(&assignment.value, index, &mut emit).is_err() {
            continue;
        }
        let mut depends = direct;
        for o in above {
            if let Some(output) = outputs.get(usize::from(o)) {
                depends.extend(output.depends.iter().copied());
            }
        }
        depends.sort_unstable();
        depends.dedup();
        outputs.push(Output {
            name: assignment.name.clone(),
            steps,
            depends,
            place: assignment.place,
        });
    }
    if compiler.issues.is_empty() {
        Ok(Program {
            outputs,
            inputs: compiler.inputs,
        })
    } else {
        let mut issues = compiler.issues;
        issues.sort_by_key(|i| (i.line, i.column));
        Err(limited(issues))
    }
}

struct Compiler {
    /// The index of each output by its name in lower case.
    outputs: BTreeMap<String, usize>,
    inputs: Vec<InputUse>,
    issues: Vec<TextIssue>,
    /// An input with fewer lines than the formulas use grows to them ([`compile_kept`]).
    grow: bool,
}

/// What the formulas need of one input.
struct Need {
    /// The name in lower case.
    name: String,
    /// The highest index used + 1 (1 for a bit).
    lines: u32,
    /// The place of its first use.
    place: Place,
    /// The uses with an index: the highest index, its place and the name as written.
    indexes: Vec<(u32, Place, String)>,
}

/// Where the steps of one formula go.
struct Emit<'a> {
    steps: &'a mut Vec<Step>,
    lines: &'a mut Vec<u8>,
    outputs: &'a mut Vec<u8>,
}

/// A vector operand: lines of an input (the lowest first), or constant bits (the most significant first).
enum Vector {
    Lines { first: u8, width: u8 },
    Bits(Vec<bool>),
}

impl Vector {
    fn width(&self) -> usize {
        match self {
            Self::Lines { width, .. } => usize::from(*width),
            Self::Bits(bits) => bits.len(),
        }
    }
}

/// What an operand of a comparison is.
enum Operand {
    Bit,
    Vector(Vector),
}

impl Compiler {
    /// The outputs: unique, not the name of an input with channels, at most 32.
    fn declare(&mut self, assignments: &[Assignment], width_of: &dyn Fn(&str) -> Option<u8>) {
        for (index, assignment) in assignments.iter().enumerate() {
            let lower = assignment.name.to_ascii_lowercase();
            if self.outputs.contains_key(&lower) {
                self.issues.push(
                    assignment
                        .place
                        .issue("logic-error-twice", vec![("name", assignment.name.clone())]),
                );
                continue;
            }
            if width_of(&lower).is_some() {
                self.issues.push(assignment.place.issue(
                    "logic-error-input-output",
                    vec![("name", assignment.name.clone())],
                ));
            }
            if index == MAX_VIRTUAL_CHANNELS {
                self.issues.push(assignment.place.issue(
                    "logic-error-too-many",
                    vec![("limit", MAX_VIRTUAL_CHANNELS.to_string())],
                ));
            }
            self.outputs.insert(lower, index);
        }
    }

    /// The inputs: every name that is not an output, with the width it has or needs.
    fn inputs(&mut self, assignments: &[Assignment], width_of: &dyn Fn(&str) -> Option<u8>) {
        let mut needs: Vec<Need> = Vec::new();
        for assignment in assignments {
            visit(&assignment.value, &mut |expr| {
                let (name, need, index) = match expr {
                    Expr::Name(name, _) => (name, 1, None),
                    Expr::Index { name, index, place } => {
                        (name, index.saturating_add(1), Some((*index, *place)))
                    }
                    Expr::Slice {
                        name, high, place, ..
                    } => (name, high.saturating_add(1), Some((*high, *place))),
                    _ => return,
                };
                let lower = name.to_ascii_lowercase();
                if self.outputs.contains_key(&lower) {
                    return;
                }
                let place = expr.place();
                let entry = match needs.iter().position(|n| n.name == lower) {
                    Some(at) => needs.get_mut(at),
                    None => {
                        needs.push(Need {
                            name: lower,
                            lines: 0,
                            place,
                            indexes: Vec::new(),
                        });
                        needs.last_mut()
                    }
                };
                if let Some(entry) = entry {
                    entry.lines = entry.lines.max(need);
                    if let Some((index, place)) = index {
                        entry.indexes.push((index, place, name.clone()));
                    }
                }
            });
        }
        let mut first: u8 = 0;
        let mut total: usize = 0;
        for Need {
            name,
            lines: need,
            place,
            indexes,
        } in needs
        {
            let width = match width_of(&name) {
                Some(width) if self.grow && need > u32::from(width) => u8::try_from(need)
                    .unwrap_or(MAX_BUS_LINES)
                    .min(MAX_BUS_LINES),
                Some(width) => {
                    for (index, at, written) in &indexes {
                        if *index >= u32::from(width) {
                            self.issues.push(at.issue(
                                "logic-error-index",
                                vec![
                                    ("name", written.clone()),
                                    ("index", index.to_string()),
                                    ("width", width.to_string()),
                                ],
                            ));
                        }
                    }
                    width
                }
                None if need > u32::from(MAX_BUS_LINES) => {
                    self.issues.push(place.issue(
                        "logic-error-too-many",
                        vec![("limit", MAX_BUS_LINES.to_string())],
                    ));
                    continue;
                }
                None => u8::try_from(need).unwrap_or(MAX_BUS_LINES),
            };
            total = total.saturating_add(usize::from(width));
            if total > MAX_CHANNELS_READ {
                self.issues.push(place.issue(
                    "logic-error-too-many",
                    vec![("limit", MAX_CHANNELS_READ.to_string())],
                ));
                return;
            }
            self.inputs.push(InputUse {
                name,
                width,
                first,
                indexed: !indexes.is_empty(),
                place,
            });
            first = first.saturating_add(width);
        }
    }

    fn input(&self, name: &str) -> Option<&InputUse> {
        let lower = name.to_ascii_lowercase();
        self.inputs.iter().find(|i| i.name == lower)
    }

    /// Whether `name` is an output of a later formula or of this one; reports it.
    fn out_of_order(&mut self, name: &str, place: Place, index: usize) -> Option<Result<u8, ()>> {
        let at = *self.outputs.get(&name.to_ascii_lowercase())?;
        if at >= index {
            self.issues
                .push(place.issue("logic-error-order", vec![("name", name.to_owned())]));
            return Some(Err(()));
        }
        Some(u8::try_from(at).map_err(|_| ()))
    }

    /// Emits `expr` as a bit.
    fn bit(&mut self, expr: &Expr, index: usize, emit: &mut Emit<'_>) -> Result<(), ()> {
        match expr {
            Expr::Bit(bit, _) => emit.steps.push(Step::Bit(Tri::of(*bit))),
            Expr::Bits(bits, place) => {
                self.issues
                    .push(place.issue("logic-error-not-bit", vec![("name", bits_text(bits))]));
                return Err(());
            }
            Expr::Name(name, place) => {
                if let Some(output) = self.out_of_order(name, *place, index) {
                    let output = output?;
                    emit.steps.push(Step::Output(output));
                    emit.outputs.push(output);
                    return Ok(());
                }
                let Some(input) = self.input(name) else {
                    return Err(());
                };
                if input.width != 1 {
                    self.issues
                        .push(place.issue("logic-error-not-bit", vec![("name", name.clone())]));
                    return Err(());
                }
                let slot = input.first;
                emit.steps.push(Step::Line(slot));
                emit.lines.push(slot);
            }
            Expr::Index {
                name,
                index: line,
                place,
            } => {
                if self.out_of_order(name, *place, index).is_some() {
                    self.issues
                        .push(place.issue("logic-error-not-bit", vec![("name", name.clone())]));
                    return Err(());
                }
                let slot = self.line(name, *line)?;
                emit.steps.push(Step::Line(slot));
                emit.lines.push(slot);
            }
            // A slice is a vector, of one line too.
            Expr::Slice { name, place, .. } => {
                self.issues
                    .push(place.issue("logic-error-not-bit", vec![("name", name.clone())]));
                return Err(());
            }
            Expr::Not(value, _) => {
                self.bit(value, index, emit)?;
                emit.steps.push(Step::Not);
            }
            Expr::Binary { op, left, right } => {
                self.bit(left, index, emit)?;
                self.bit(right, index, emit)?;
                match op {
                    Word::And => emit.steps.push(Step::And),
                    Word::Or => emit.steps.push(Step::Or),
                    Word::Xor => emit.steps.push(Step::Xor),
                    Word::Xnor => emit.steps.extend([Step::Xor, Step::Not]),
                    Word::Nand => emit.steps.extend([Step::And, Step::Not]),
                    Word::Nor => emit.steps.extend([Step::Or, Step::Not]),
                    _ => return Err(()),
                }
            }
            Expr::Compare {
                equal,
                left,
                right,
                place,
            } => self.compare(*equal, left, right, *place, index, emit)?,
            Expr::When {
                value,
                condition,
                otherwise,
            } => {
                self.bit(value, index, emit)?;
                self.bit(condition, index, emit)?;
                self.bit(otherwise, index, emit)?;
                emit.steps.push(Step::When);
            }
        }
        Ok(())
    }

    /// The slot of line `line` of input `name`.
    fn line(&mut self, name: &str, line: u32) -> Result<u8, ()> {
        let input = self.input(name).ok_or(())?;
        let line = u8::try_from(line).map_err(|_| ())?;
        if line >= input.width {
            return Err(());
        }
        Ok(input.first.saturating_add(line))
    }

    /// What `expr` is as an operand of a comparison: a vector when it is one, else a bit.
    fn operand(&mut self, expr: &Expr) -> Result<Operand, ()> {
        Ok(match expr {
            Expr::Bits(bits, _) => Operand::Vector(Vector::Bits(bits.clone())),
            Expr::Slice {
                name, high, low, ..
            } => {
                let first = self.line(name, *low)?;
                let width =
                    u8::try_from(high.saturating_sub(*low).saturating_add(1)).map_err(|_| ())?;
                Operand::Vector(Vector::Lines { first, width })
            }
            Expr::Name(name, _) if !self.outputs.contains_key(&name.to_ascii_lowercase()) => {
                match self.input(name) {
                    Some(input) if input.width > 1 => Operand::Vector(Vector::Lines {
                        first: input.first,
                        width: input.width,
                    }),
                    _ => Operand::Bit,
                }
            }
            _ => Operand::Bit,
        })
    }

    fn compare(
        &mut self,
        equal: bool,
        left: &Expr,
        right: &Expr,
        place: Place,
        index: usize,
        emit: &mut Emit<'_>,
    ) -> Result<(), ()> {
        let (l, r) = (self.operand(left)?, self.operand(right)?);
        match (l, r) {
            (Operand::Bit, Operand::Bit) => {
                self.bit(left, index, emit)?;
                self.bit(right, index, emit)?;
                emit.steps.push(Step::Xor);
                if equal {
                    emit.steps.push(Step::Not);
                }
            }
            (Operand::Vector(a), Operand::Vector(b)) if a.width() == b.width() => match (a, b) {
                (Vector::Lines { first, width }, Vector::Bits(bits))
                | (Vector::Bits(bits), Vector::Lines { first, width }) => {
                    let value = bits
                        .iter()
                        .fold(0u32, |v, b| v.wrapping_shl(1) | u32::from(*b));
                    emit.steps.push(Step::Compare {
                        first,
                        width,
                        value,
                        equal,
                    });
                    emit.lines
                        .extend((0..width).map(|bit| first.saturating_add(bit)));
                }
                (Vector::Bits(a), Vector::Bits(b)) => {
                    emit.steps.push(Step::Bit(Tri::of((a == b) == equal)));
                }
                (Vector::Lines { first: a, width }, Vector::Lines { first: b, .. }) => {
                    for bit in 0..width {
                        let (x, y) = (a.saturating_add(bit), b.saturating_add(bit));
                        emit.steps
                            .extend([Step::Line(x), Step::Line(y), Step::Xor, Step::Not]);
                        emit.lines.extend([x, y]);
                        if bit > 0 {
                            emit.steps.push(Step::And);
                        }
                    }
                    if !equal {
                        emit.steps.push(Step::Not);
                    }
                }
            },
            (a, b) => {
                let width = |o: &Operand| match o {
                    Operand::Bit => "bit".to_owned(),
                    Operand::Vector(v) => v.width().to_string(),
                };
                self.issues.push(place.issue(
                    "logic-error-width",
                    vec![("left", width(&a)), ("right", width(&b))],
                ));
                return Err(());
            }
        }
        Ok(())
    }
}

fn bits_text(bits: &[bool]) -> String {
    format!(
        "\"{}\"",
        bits.iter()
            .map(|b| if *b { '1' } else { '0' })
            .collect::<String>()
    )
}

/// Calls `f` on `expr` and every expression inside it.
fn visit(expr: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(expr);
    match expr {
        Expr::Not(value, _) => visit(value, f),
        Expr::Binary { left, right, .. } | Expr::Compare { left, right, .. } => {
            visit(left, f);
            visit(right, f);
        }
        Expr::When {
            value,
            condition,
            otherwise,
        } => {
            visit(value, f);
            visit(condition, f);
            visit(otherwise, f);
        }
        _ => {}
    }
}
