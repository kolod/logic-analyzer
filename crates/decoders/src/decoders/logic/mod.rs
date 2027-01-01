//! The Logic expressions decoder (`specs/030-logic-expressions/contracts/logic-decoder.md`): channels computed
//! from channels by formulas in a subset of VHDL, one published channel for each output.
//!
//! Its inputs are free inputs (decoder API 2.2): the roles `{name}.{line}` of the names the formulas read, with
//! the name in lower case (names ignore case, and a role is an identifier). Its outputs are the channels it
//! publishes, named by the formulas ([`crate::descriptor::Dynamic::channels_of`]).

pub mod compile;
pub mod lexer;
pub mod parser;
mod run;

use la_core::Error;

use crate::descriptor::{
    BlockOutline, Descriptor, Dynamic, FreeInputs, Input, MAX_CHANNELS_READ, MAX_VIRTUAL_NAME_LEN,
    OptionKind, OptionSpec, TextIssue,
};
use crate::run::Run;
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "logic";
/// The id of the option that holds the formulas.
pub const OPTION_FORMULAS: &str = "formulas";
/// The most bytes of the formulas.
pub const MAX_FORMULA_BYTES: u32 = 16_000;
/// The most input lines in all.
pub const MAX_INPUT_LINES: u8 = 96;

static OPTIONS: [OptionSpec; 1] = [OptionSpec {
    id: OPTION_FORMULAS,
    label: "decoder-logic-option-formulas",
    kind: OptionKind::Text {
        max_bytes: MAX_FORMULA_BYTES,
        multiline: true,
    },
}];

static DYNAMIC: Dynamic = Dynamic {
    check_text: Some(check_text),
    channels_of: Some(channels_of),
    free_inputs: Some(FreeInputs {
        max_lines: MAX_INPUT_LINES,
        accepts: is_input_name,
    }),
};

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-logic-name",
    description: "decoder-logic-description",
    signals: &[],
    options: &OPTIONS,
    input: Input::Signals,
    outputs: &[],
    // The generator comes with user story 6 (T039).
    generator: true,
    lane_rows: 1,
    needs_one_of: &[],
    block_outline: BlockOutline::Rectangle,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: Some(&DYNAMIC),
};

const _: () = assert!(MAX_INPUT_LINES as usize <= MAX_CHANNELS_READ);

/// Whether `name` is the name of an input as its roles write it: a name of `contracts/language.md` in lower
/// case (a letter, then letters, digits and `_`, no `__`, no `_` at the end, at most 16 bytes).
#[must_use]
pub fn is_input_name(name: &str) -> bool {
    name.len() <= MAX_VIRTUAL_NAME_LEN
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.contains("__")
        && !name.ends_with('_')
}

/// The text of the formulas of `setup`; empty when the option is not set.
fn formulas(setup: &Setup) -> String {
    match setup.option_value(&DESCRIPTOR, OPTION_FORMULAS) {
        Some(Value::Text(text)) => text,
        _ => String::new(),
    }
}

/// The issues of the formulas `text` (`contracts/language.md`); none for another option.
fn check_text(_setup: &Setup, option: &str, text: &str) -> Vec<TextIssue> {
    if option == OPTION_FORMULAS {
        parser::issues(text)
    } else {
        Vec::new()
    }
}

/// The channels an instance publishes: the outputs of its formulas, in order.
fn channels_of(setup: &Setup) -> Vec<String> {
    parser::outputs(&formulas(setup))
}

/// Creates a pass.
///
/// # Errors
///
/// None yet: the pass does nothing until the formulas are compiled and run (T017, T018).
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    Ok(Box::new(run::Logic::new(setup)))
}
