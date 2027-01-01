//! The generator of Logic expressions: the free lines it drives, the seed, and the outputs against the
//! reference interpreter (`specs/030-logic-expressions`, FR-021).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;
