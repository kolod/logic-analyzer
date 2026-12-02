//! Faults in the conversation: reported where they are, and the decoding goes on (spec 021, user story 4),
//! and random item streams that must never break the decoder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::Lcg;
use common::modbus::{
    BLUE, Damage, Delivery, GREEN, GREY, ORANGE, RED, Wire, answer3, answer3_block, block, crc,
    mark, one, read3, read3_block, run, run_with, setup, sorted, two,
};
use la_decoders::decoders::modbus::items::{
    CRC_BAD, EXCEPTION, INCOMPLETE, LINE_ERROR, NOT_BYTES, RESERVED, RESPONSE, TOO_SHORT,
    UNANSWERED,
};
use la_decoders::model::Item;

const C: u64 = 1_000;

#[test]
fn a_wrong_check_value_is_a_red_block_with_a_mark_and_the_next_message_is_read() {
    let wire = Wire::new(C);
    let mut bad = read3(5, 10, 2);
    let last = bad.len() - 1;
    bad[last] ^= 0x10;
    let found = u16::from_le_bytes([bad[6], bad[7]]);
    let expected = u16::from_le_bytes(crc(&bad[..6]));
    let mut line = wire.bytes(&bad, 10_000);
    line.extend(wire.bytes(&read3(6, 0, 1), 40_000));
    let decoded = run(&[line], &one(), 80_000);
    assert!(
        decoded
            .all
            .contains(&read3_block(10_000, 18_000, 5, 10, 2, true))
    );
    assert!(decoded.all.contains(&mark(
        16_000,
        "ann-modbus-error-crc",
        &[&format!("0x{found:04X}"), &format!("0x{expected:04X}")]
    )));
    assert!(
        decoded
            .all
            .contains(&read3_block(40_000, 48_000, 6, 0, 1, false))
    );
    assert_eq!(decoded.events()[0].0.flags & CRC_BAD, CRC_BAD);
}

#[test]
fn a_message_of_three_bytes_is_too_short_and_shows_its_bytes() {
    let wire = Wire::new(C);
    let mut line = wire.bytes(&[0x05, 0x03, 0x00], 10_000);
    line.extend(wire.bytes(&read3(6, 0, 1), 40_000));
    let decoded = run(&[line], &one(), 80_000);
    assert!(decoded.all.contains(&block(
        10_000,
        13_000,
        "ann-modbus-short-full",
        &["3"],
        RED,
        true
    )));
    assert_eq!(decoded.events()[0].0.flags & TOO_SHORT, TOO_SHORT);
    assert!(
        decoded
            .all
            .contains(&read3_block(40_000, 48_000, 6, 0, 1, false))
    );
}

#[test]
fn a_byte_damaged_on_the_line_marks_the_message_and_names_the_place() {
    let wire = Wire::new(C);
    let line = wire.damaged(
        &read3(5, 10, 2),
        10_000,
        &[(
            3,
            Damage {
                parity: true,
                ..Damage::default()
            },
        )],
    );
    let decoded = run(&[line], &one(), 60_000);
    assert!(
        decoded
            .all
            .contains(&read3_block(10_000, 18_000, 5, 10, 2, true))
    );
    assert!(
        decoded
            .all
            .contains(&mark(13_000, "ann-modbus-error-line", &[]))
    );
    assert_eq!(decoded.events()[0].0.flags & LINE_ERROR, LINE_ERROR);
}

#[test]
fn a_break_ends_the_message_and_the_next_one_starts_after_it() {
    let wire = Wire::new(C);
    let mut line = wire.bytes(&read3(5, 10, 2)[..5], 10_000);
    line.push(wire.line_break(16_000, 20_000));
    line.extend(wire.bytes(&read3(6, 0, 1), 40_000));
    let decoded = run(&[line], &one(), 80_000);
    let events = decoded.events();
    assert_eq!(events[0].0.flags & LINE_ERROR, LINE_ERROR);
    assert_eq!((events[0].1, events[0].2), (10_000, 15_000));
    assert!(
        decoded
            .all
            .contains(&mark(16_000, "ann-modbus-error-line", &[]))
    );
    assert!(
        decoded
            .all
            .contains(&read3_block(40_000, 48_000, 6, 0, 1, false))
    );
}

#[test]
fn an_incomplete_uart_frame_or_the_end_of_the_capture_makes_a_grey_message_not_an_error() {
    let wire = Wire::new(C);
    // An incomplete frame after five bytes of a request.
    let mut line = wire.bytes(&read3(5, 10, 2)[..5], 10_000);
    line.push(wire.byte(
        0,
        15_000,
        Damage {
            incomplete: true,
            ..Damage::default()
        },
    ));
    let decoded = run(&[line], &one(), 40_000);
    let events = decoded.events();
    assert_eq!(events[0].0.flags & INCOMPLETE, INCOMPLETE);
    assert!(decoded.errors().iter().all(|a| a.span().0 != 10_000));
    assert!(decoded.all.iter().any(|a| a.style.colour == Some(GREY)));
    // The capture ends inside the message: before the silence has passed.
    let line = wire.bytes(&read3(5, 10, 2)[..6], 10_000);
    let decoded = run(&[line], &one(), 17_000);
    assert_eq!(decoded.events()[0].0.flags & INCOMPLETE, INCOMPLETE);
    assert!(decoded.errors().is_empty(), "{:?}", decoded.errors());
    // The same bytes with the capture going on long enough are a message with a wrong check value.
    let line = wire.bytes(&read3(5, 10, 2)[..6], 10_000);
    let decoded = run(&[line], &one(), 60_000);
    assert_eq!(decoded.events()[0].0.flags & CRC_BAD, CRC_BAD);
}

#[test]
fn an_exception_is_orange_with_the_code_and_is_no_line_error() {
    let wire = Wire::new(C);
    let exception = common::modbus::with_crc(&[17, 0x83, 0x02]);
    let decoded = run(
        &[
            wire.bytes(&read3(17, 107, 3), 10_000),
            wire.bytes(&exception, 22_000),
        ],
        &two(),
        60_000,
    );
    assert_eq!(
        decoded.all,
        sorted(vec![
            read3_block(10_000, 18_000, 17, 107, 3, false),
            block(
                22_000,
                27_000,
                "ann-modbus-exception-2-full",
                &["17", "0x03", "0x02"],
                ORANGE,
                false
            ),
        ])
    );
    let events = decoded.events();
    assert_eq!(events[1].0.flags & EXCEPTION, EXCEPTION);
    assert_eq!(events[1].0.direction, RESPONSE);
    // It answered the request: nothing is unanswered.
    assert!(events.iter().all(|(e, _, _)| e.tag != UNANSWERED));
}

#[test]
fn a_request_with_no_answer_is_marked_where_the_answer_should_have_begun() {
    let wire = Wire::new(C);
    let decoded = run(&[wire.bytes(&read3(17, 107, 3), 10_000)], &one(), 60_000);
    assert_eq!(
        decoded.all,
        sorted(vec![
            read3_block(10_000, 18_000, 17, 107, 3, false),
            mark(18_000 + 3_500, "ann-modbus-error-no-answer", &[]),
        ])
    );
    let events = decoded.events();
    assert_eq!(events[1].0.tag, UNANSWERED);
    assert_eq!((events[1].1, events[1].2), (21_500, 21_500));
}

#[test]
fn a_reserved_address_is_shown_as_reserved_and_is_no_error_and_a_slow_answer_is_unanswered() {
    let wire = Wire::new(C);
    // Slave 250 is above the last address of a device.
    let decoded = run(&[wire.bytes(&read3(250, 1, 1), 10_000)], &one(), 60_000);
    assert_eq!(decoded.events()[0].0.flags & RESERVED, RESERVED);
    assert!(decoded.blocks().iter().all(|b| !b.error));
    // An answer that comes more than a second after the request is not its answer.
    let wire = Wire::new(100);
    let late = 10_000 + 8 * 100 + 1_100_000;
    let decoded = run(
        &[
            wire.bytes(&read3(5, 10, 2), 10_000),
            wire.bytes(&answer3(5, &[7, 8]), late),
        ],
        &two(),
        1_300_000,
    );
    let tags: Vec<u8> = decoded.events().iter().map(|(e, _, _)| e.tag).collect();
    assert_eq!(tags, [1, 2, 1]);
    assert_eq!(
        decoded.events()[2].0.flags & 0x80,
        0x80,
        "a response with no request"
    );
    let _ = (BLUE, GREEN, answer3_block, RED);
}

#[test]
fn a_frame_that_is_not_eight_bits_wide_is_reported_once_with_a_mark() {
    let wire = Wire::new(C);
    let line = wire.damaged(
        &read3(5, 10, 2),
        10_000,
        &[(
            2,
            Damage {
                bits: Some(7),
                ..Damage::default()
            },
        )],
    );
    let decoded = run(&[line], &one(), 60_000);
    assert_eq!(decoded.events()[0].0.flags & NOT_BYTES, NOT_BYTES);
    let marks: Vec<_> = decoded
        .marks()
        .into_iter()
        .filter(|m| m.span().0 == 12_000)
        .collect();
    assert_eq!(marks.len(), 1);
}

/// Random streams of items: frames of every kind of damage, breaks, items of other kinds, gaps and
/// overlaps between the inputs.
fn random_stream(random: &mut Lcg, wire: &Wire, length: u64) -> Vec<Item> {
    let mut items = Vec::new();
    let mut at = random.below(5_000);
    while at + wire.character < length {
        match random.below(12) {
            0 => {
                let end = (at + 1 + random.below(3_000)).min(length);
                items.push(wire.line_break(at, end));
                at = end;
            }
            1 => {
                // An item that is not the UART's.
                items.push(Item {
                    kind: "spi",
                    start: at,
                    end: at + wire.character,
                    payload: la_decoders::model::Payload::Integer(1),
                    error: false,
                });
                at += wire.character;
            }
            _ => {
                let damage = Damage {
                    parity: random.below(10) == 0,
                    framing: random.below(10) == 0,
                    incomplete: random.below(15) == 0,
                    bits: (random.below(20) == 0).then_some(7),
                };
                items.push(wire.byte(random.below(256) as u8, at, damage));
                at += wire.character;
                if random.below(4) == 0 {
                    at += random.below(8_000);
                }
            }
        }
    }
    items
}

#[test]
fn random_item_streams_never_break_the_decoder() {
    let mut random = Lcg(2026);
    let wire = Wire::new(500);
    let length = 200_000;
    let mut with_messages = 0_u32;
    for round in 0..240_u32 {
        let streams = vec![
            random_stream(&mut random, &wire, length),
            random_stream(&mut random, &wire, length),
        ];
        let setup = match round % 3 {
            0 => two(),
            1 => one(),
            _ => setup(
                &[("tx", 1), ("rx", 2)],
                &[(
                    "silence_us",
                    la_decoders::setup::Value::Integer(((round % 5) * 700) as i64),
                )],
            ),
        };
        let streams: Vec<Vec<Item>> = if round % 3 == 1 {
            streams[..1].to_vec()
        } else {
            streams
        };
        let delivery = if round % 2 == 0 {
            Delivery::Whole
        } else {
            Delivery::Growing(1 + u64::from(round % 7) * 5_000)
        };
        let decoded = run_with(&streams, &setup, length, delivery, round % 11 != 0);
        assert_eq!(decoded.refused, 0, "round {round}: {}", decoded.refusals);
        assert!(
            decoded.items.windows(2).all(|w| w[0].end <= w[1].end),
            "round {round}: items go backwards"
        );
        if !decoded.items.is_empty() {
            with_messages += 1;
        }
    }
    assert!(
        with_messages > 200,
        "the streams reach messages: {with_messages}"
    );
}
