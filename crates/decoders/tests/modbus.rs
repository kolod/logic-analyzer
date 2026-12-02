//! The Modbus RTU decoder reads a request and its answer (spec 021, user story 1).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{
    BLUE, GREEN, Wire, block, guide_request, guide_response, message_item, one, run, setup, sorted,
    two,
};
use la_decoders::decoders::modbus::items::{REQUEST, RESPONSE};

const C: u64 = 1_000;

#[test]
fn a_request_and_its_answer_on_two_inputs_are_two_messages() {
    let wire = Wire::new(C);
    let request = guide_request();
    let response = guide_response();
    let tx = wire.bytes(&request, 10_000);
    let rx = wire.bytes(&response, 22_000);
    let decoded = run(&[tx, rx], &two(), 50_000);
    assert_eq!(
        decoded.all,
        sorted(vec![
            block(
                10_000,
                18_000,
                "ann-modbus-req-3-full",
                &["17", "107", "3"],
                BLUE,
                false
            ),
            block(
                22_000,
                33_000,
                "ann-modbus-rsp-3-full",
                &["17", "3", "0xAE41 0x5652 0x4340"],
                GREEN,
                false
            ),
        ])
    );
    assert_eq!(
        decoded.items,
        vec![
            message_item(REQUEST, 0, &request, 10_000, 18_000),
            message_item(RESPONSE, 0, &response, 22_000, 33_000),
        ]
    );
    assert_eq!(decoded.refused, 0);
    assert!(!decoded.incomplete);
}

#[test]
fn with_one_input_both_messages_are_told_apart_by_the_protocol() {
    let wire = Wire::new(C);
    let request = guide_request();
    let response = guide_response();
    let mut line = wire.bytes(&request, 10_000);
    line.extend(wire.bytes(&response, 22_000));
    let one_input = run(std::slice::from_ref(&line), &one(), 50_000);
    let wanted = run(
        &[wire.bytes(&request, 10_000), wire.bytes(&response, 22_000)],
        &two(),
        50_000,
    );
    assert_eq!(one_input.all, wanted.all);
    assert_eq!(one_input.items, wanted.items);
}

#[test]
fn the_same_decoder_given_for_both_inputs_is_read_once() {
    let wire = Wire::new(C);
    let mut line = wire.bytes(&guide_request(), 10_000);
    line.extend(wire.bytes(&guide_response(), 22_000));
    let both = setup(&[("tx", 1), ("rx", 1)], &[]);
    let once = run(std::slice::from_ref(&line), &both, 50_000);
    let alone = run(std::slice::from_ref(&line), &one(), 50_000);
    assert_eq!(once.all.len(), 2, "no message is shown twice");
    assert_eq!(once.all, alone.all);
    assert_eq!(once.items, alone.items);
}

#[test]
fn nothing_on_the_input_gives_nothing() {
    let decoded = run(&[Vec::new(), Vec::new()], &two(), 10_000);
    assert!(decoded.all.is_empty());
    assert!(decoded.items.is_empty());
}
