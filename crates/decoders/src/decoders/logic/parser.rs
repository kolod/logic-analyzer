//! The grammar of the formulas to a syntax tree with places (`contracts/language.md`, grammar).

use crate::descriptor::TextIssue;

/// The issues of `text`, at most 200 and a count of the rest. None until the parser exists (T016).
#[must_use]
pub fn issues(text: &str) -> Vec<TextIssue> {
    let _ = text;
    Vec::new()
}

/// The names of the outputs of `text`, in order. None until the parser exists (T016).
#[must_use]
pub fn outputs(text: &str) -> Vec<String> {
    let _ = text;
    Vec::new()
}
