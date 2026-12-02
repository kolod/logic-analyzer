//! Direction and pairing of requests and responses (spec 021, research R10 and R11).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{
    Delivery, Wire, answer3, answer3_block, mark, one, read3, read3_block, run, run_with, sorted,
    two,
};
use la_decoders::decoders::modbus::items::{
    BROADCAST, MESSAGE, MISMATCH, REQUEST, RESPONSE, UNANSWERED,
};

const C: u64 = 1_000;

#[test]
fn two_inputs_give_the_direction_by_the_role() {
    let wire = Wire::new(C);
    let request = read3(5, 10, 2);
    let response = answer3(5, &[7, 8]);
    let decoded = run(
        &[wire.bytes(&request, 10_000), wire.bytes(&response, 20_000)],
        &two(),
        50_000,
    );
    let events = decoded.events();
    assert_eq!(events[0].0.direction, REQUEST);
    assert_eq!(events[1].0.direction, RESPONSE);
    assert!(events.iter().all(|(e, _, _)| e.flags == 0));
}

#[test]
fn a_response_that_does_not_fit_the_request_is_marked_and_the_request_stays_open() {
    let wire = Wire::new(C);
    // The answer of slave 6 to a request to slave 5.
    let decoded = run(
        &[
            wire.bytes(&read3(5, 10, 2), 10_000),
            wire.bytes(&answer3(6, &[7, 8]), 20_000),
        ],
        &two(),
        60_000,
    );
    let events = decoded.events();
    assert_eq!(events[1].0.direction, RESPONSE);
    assert_eq!(events[1].0.flags & MISMATCH, MISMATCH);
    // The mark at the start of the response.
    assert!(
        decoded
            .marks()
            .iter()
            .any(|m| m.span().0 == 20_000 && m.error)
    );
}

#[test]
fn a_response_with_no_request_is_a_mismatch_with_two_inputs() {
    let wire = Wire::new(C);
    let decoded = run(
        &[Vec::new(), wire.bytes(&answer3(5, &[1]), 20_000)],
        &two(),
        50_000,
    );
    let events = decoded.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0.direction, RESPONSE);
    assert_eq!(events[0].0.flags & MISMATCH, MISMATCH);
}

#[test]
fn with_one_input_a_message_that_fits_the_open_request_is_its_response() {
    let wire = Wire::new(C);
    let mut line = wire.bytes(&read3(5, 10, 2), 10_000);
    line.extend(wire.bytes(&answer3(5, &[7, 8]), 22_000));
    // A second request (another slave), and nothing after it.
    line.extend(wire.bytes(&read3(9, 0, 1), 40_000));
    let decoded = run(&[line], &one(), 80_000);
    let directions: Vec<u8> = decoded
        .events()
        .iter()
        .filter(|(e, _, _)| e.tag == MESSAGE)
        .map(|(e, _, _)| e.direction)
        .collect();
    assert_eq!(directions, [REQUEST, RESPONSE, REQUEST]);
    assert!(
        decoded
            .events()
            .iter()
            .all(|(e, _, _)| e.flags & MISMATCH == 0)
    );
}

#[test]
fn with_one_input_a_message_that_does_not_fit_is_a_new_request() {
    let wire = Wire::new(C);
    let mut line = wire.bytes(&read3(5, 10, 2), 10_000);
    // Slave 6 answering a request to slave 5 reads as a request of its own on a single line.
    line.extend(wire.bytes(&answer3(6, &[7, 8]), 22_000));
    let decoded = run(&[line], &one(), 60_000);
    let messages: Vec<_> = decoded
        .events()
        .into_iter()
        .filter(|(e, _, _)| e.tag == MESSAGE)
        .collect();
    assert_eq!(messages[0].0.direction, REQUEST);
    assert_eq!(messages[1].0.direction, REQUEST);
}

#[test]
fn a_request_while_another_is_open_closes_it_as_unanswered() {
    let wire = Wire::new(C);
    let first = read3(5, 10, 2);
    let second = read3(5, 20, 1);
    let line = {
        let mut l = wire.bytes(&first, 10_000);
        l.extend(wire.bytes(&second, 30_000));
        l
    };
    let decoded = run(&[line], &one(), 80_000);
    let events = decoded.events();
    // The first request, its unanswered item at its end plus the silence (3,500), the second request, and
    // its own unanswered item at the end of the pass.
    let tags: Vec<u8> = events.iter().map(|(e, _, _)| e.tag).collect();
    assert_eq!(tags, [MESSAGE, UNANSWERED, MESSAGE, UNANSWERED]);
    assert_eq!((events[1].1, events[1].2), (18_000 + 3_500, 18_000 + 3_500));
    assert!(
        decoded
            .all
            .contains(&mark(18_000 + 3_500, "ann-modbus-error-no-answer", &[]))
    );
    assert_eq!(events[1].0.slave, 5);
    assert_eq!(events[1].0.function, 3);
    // Items never go backwards.
    assert!(decoded.items.windows(2).all(|w| w[0].end <= w[1].end));
}

#[test]
fn a_broadcast_is_never_open_and_is_never_unanswered() {
    let wire = Wire::new(C);
    let mut body = vec![0x00, 0x06, 0x00, 0x01, 0x00, 0x03];
    body.extend(common::modbus::crc(&body));
    let decoded = run(&[wire.bytes(&body, 10_000)], &one(), 50_000);
    let events = decoded.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0.flags & BROADCAST, BROADCAST);
    assert!(decoded.marks().is_empty());
}

#[test]
fn the_result_does_not_depend_on_the_order_in_which_the_inputs_deliver() {
    let wire = Wire::new(C);
    let mut tx = wire.bytes(&read3(5, 10, 2), 10_000);
    tx.extend(wire.bytes(&read3(5, 20, 1), 40_000));
    let mut rx = wire.bytes(&answer3(5, &[7, 8]), 20_000);
    rx.extend(wire.bytes(&answer3(5, &[9]), 50_000));
    let whole = run(&[tx.clone(), rx.clone()], &two(), 90_000);
    let wanted = sorted(vec![
        read3_block(10_000, 18_000, 5, 10, 2, false),
        answer3_block(20_000, 29_000, 5, &[7, 8], false),
        read3_block(40_000, 48_000, 5, 20, 1, false),
        answer3_block(50_000, 57_000, 5, &[9], false),
    ]);
    assert_eq!(whole.all, wanted);
    for step in [1, 500, 4_000, 25_000] {
        let grown = run_with(
            &[tx.clone(), rx.clone()],
            &two(),
            90_000,
            Delivery::Growing(step),
            true,
        );
        assert_eq!(grown.all, whole.all, "step {step}");
        assert_eq!(grown.items, whole.items, "step {step}");
    }
    // Also with the streams given to the decoder in the other order (the roles swapped).
    let swapped = common::modbus::setup(&[("tx", 2), ("rx", 1)], &[]);
    let other = run(&[rx.clone(), tx.clone()], &swapped, 90_000);
    // The first stream is now read as the request side: what was a response is now a request.
    assert_eq!(other.refused, 0);
    assert!(other.items.windows(2).all(|w| w[0].end <= w[1].end));
}
