//! The setup of a decoder with several item inputs (decoder API 1.4, spec 021, research R2).
#![cfg(feature = "test-support")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::Setup;
use la_decoders::testing::{self, LOWER_BYTES, TWO_ROLES, UPPER_WORDS};

fn registry() -> Registry {
    testing::registry()
}

/// A `LOWER_BYTES` producer with this id.
fn lower(id: u32) -> Setup {
    testing::setup(&LOWER_BYTES, id)
}

fn roles(id: u32, inputs: &[(&str, u32)]) -> Setup {
    testing::setup_roles(&TWO_ROLES, id, inputs)
}

fn code(setup: &Setup, others: &[Setup]) -> (&'static str, String) {
    let e = setup.validate(&registry(), others, 4).unwrap_err();
    (e.code(), e.detail().to_owned())
}

#[test]
fn one_or_two_inputs_that_produce_the_kind_are_accepted() {
    let others = [lower(1), lower(2)];
    for inputs in [
        &[("a", 1)][..],
        &[("b", 2)],
        &[("a", 1), ("b", 2)],
        &[("a", 1), ("b", 1)],
    ] {
        assert!(
            roles(3, inputs).validate(&registry(), &others, 4).is_ok(),
            "{inputs:?}"
        );
    }
}

#[test]
fn below_lists_the_distinct_instances_read() {
    assert_eq!(roles(3, &[("a", 2), ("b", 1)]).below(), vec![2, 1]);
    assert_eq!(roles(3, &[("a", 1), ("b", 1)]).below(), vec![1]);
    assert!(lower(1).below().is_empty());
    assert_eq!(testing::setup_above(&UPPER_WORDS, 2, 1).below(), vec![1]);
}

#[test]
fn a_complete_setup_needs_an_input_and_a_partial_one_does_not() {
    let (c, detail) = code(&roles(3, &[]), &[lower(1)]);
    assert_eq!(c, error::INVALID_SETUP);
    assert!(detail.contains("inputs.a"), "{detail}");
    assert!(roles(3, &[]).validate_partial(&registry(), &[], 4).is_ok());
}

#[test]
fn a_bad_input_is_refused_with_the_right_code_and_names_the_role() {
    let others = [lower(1), testing::setup(&testing::HEALTHY, 5)];
    // An unknown role.
    let (c, d) = code(&roles(3, &[("zzz", 1)]), &others);
    assert_eq!(c, error::INVALID_SETUP);
    assert!(d.contains("inputs.zzz"), "{d}");
    // An instance that does not exist.
    let (c, d) = code(&roles(3, &[("a", 9)]), &others);
    assert_eq!(c, error::INVALID_SETUP);
    assert!(d.contains("inputs.a"), "{d}");
    // An instance that does not produce the kind.
    let (c, d) = code(&roles(3, &[("a", 5)]), &others);
    assert_eq!(c, error::STACK_INCOMPATIBLE);
    assert!(d.contains("inputs.a"), "{d}");
    // Itself.
    let (c, _) = code(&roles(3, &[("b", 3)]), &others);
    assert_eq!(c, error::STACK_CYCLE);
    // A source that is not the capture.
    let mut bad = roles(3, &[("a", 1)]);
    bad.source = la_decoders::setup::Source::Instance(1);
    assert_eq!(code(&bad, &others).0, error::STACK_INCOMPATIBLE);
    // A single-source decoder has no inputs.
    let mut single = testing::setup_above(&UPPER_WORDS, 2, 1);
    single.inputs.insert("a".into(), 1);
    assert_eq!(code(&single, &others).0, error::STACK_INCOMPATIBLE);
}

#[test]
fn a_cycle_through_an_input_and_a_chain_that_is_too_deep_are_refused() {
    // 1 produces bytes; each roles decoder reads and produces bytes.
    let chain = |n: u32| {
        let mut all = vec![lower(1)];
        for id in 2..=n {
            all.push(roles(id, &[("a", id - 1)]));
        }
        all
    };
    // Four deep is the most.
    let four = chain(4);
    assert_eq!(code(&roles(5, &[("a", 4)]), &four).0, error::STACK_TOO_DEEP);
    // The longest branch counts, also through the second input.
    assert_eq!(
        code(&roles(5, &[("a", 1), ("b", 4)]), &four).0,
        error::STACK_TOO_DEEP
    );
    let three = chain(3);
    assert!(
        roles(4, &[("a", 3)])
            .validate(&registry(), &three, 4)
            .is_ok()
    );
    // Instances above count too: giving instance 2 a longer chain below would be too deep.
    let mut above = chain(4);
    above[1] = roles(2, &[("a", 1)]);
    let extra = lower(9);
    let mut deeper = roles(2, &[("a", 9)]);
    deeper.instance = 2;
    above.push(extra);
    assert!(deeper.validate(&registry(), &above, 4).is_ok());
    // A cycle through the second input.
    let others = [lower(1), roles(3, &[("b", 2)])];
    assert_eq!(
        code(&roles(2, &[("a", 1), ("b", 3)]), &others).0,
        error::STACK_CYCLE
    );
}
