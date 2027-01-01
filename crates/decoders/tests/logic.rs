//! The Logic expressions decoder against a reference interpreter (`specs/030-logic-expressions`, SC-001): the
//! outputs at every sample, their edges, three-valued levels and gaps.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;
