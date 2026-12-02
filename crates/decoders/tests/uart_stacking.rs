//! The items the UART decoder offers to a decoder stacked on it (spec 020, user story 6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{Cfg, Faults, Line, decode};
use la_decoders::decoders::uart::ITEM;
use la_decoders::decoders::uart::items::{
    ADDRESS, BREAK, BYTE, DATA, Event, FRAME, FRAMING_ERROR, INCOMPLETE, PARITY_ERROR,
};

fn events(decoded: &common::uart::Decoded) -> Vec<(Event, u64, u64)> {
    decoded
        .items
        .iter()
        .map(|item| {
            assert_eq!(item.kind, ITEM);
            (Event::from_item(item).unwrap(), item.start, item.end)
        })
        .collect()
}

#[test]
fn a_stacked_decoder_receives_the_frames_in_order_with_their_values_and_spans() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 20_000);
    let mut infos = Vec::new();
    for (start, value) in [(2_000, 0x48), (6_000, 0x69), (10_000, 0x0D)] {
        infos.push(line.frame(start, value, Faults::default()));
    }
    let decoded = decode(&line.words(), &cfg);
    let got = events(&decoded);
    assert_eq!(got.len(), 3);
    for (i, info) in infos.iter().enumerate() {
        assert_eq!(
            got[i],
            (
                Event {
                    tag: FRAME,
                    kind: BYTE,
                    flags: 0,
                    bits: 8,
                    value: info.value
                },
                info.start,
                info.end
            ),
            "frame {i}"
        );
    }
    // The ends never go back: the watermark of a stack depends on it.
    assert!(decoded.items.windows(2).all(|w| w[0].end <= w[1].end));
    assert!(decoded.items.iter().all(|i| !i.error));
}

#[test]
fn errors_a_break_and_an_incomplete_frame_set_their_flags() {
    let cfg = Cfg {
        parity: 1,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(cfg, 30_000);
    line.frame(
        2_000,
        0x41,
        Faults {
            bad_parity: true,
            ..Faults::default()
        },
    );
    line.frame(
        6_000,
        0x42,
        Faults {
            bad_stop: true,
            ..Faults::default()
        },
    );
    line.hold_start_level(10_000, 12_500);
    line.frame(16_000, 0x43, Faults::default());
    let mut words = line.words();
    words.truncate(16_500);
    let decoded = decode(&words, &cfg);
    let got = events(&decoded);
    assert_eq!(got[0].0.flags, PARITY_ERROR);
    assert_eq!(got[0].0.value, 0x41);
    assert_eq!(got[1].0.flags, FRAMING_ERROR);
    assert_eq!(got[2].0.tag, BREAK);
    assert_eq!((got[2].1, got[2].2), (10_000, 12_500));
    assert_eq!(got[3].0.flags, INCOMPLETE);
    assert!(decoded.items[0].error && decoded.items[1].error && decoded.items[2].error);
    assert!(!decoded.items[3].error);
}

#[test]
fn the_kind_and_the_value_of_a_frame_of_an_address_mode_are_in_the_item() {
    let cfg = Cfg {
        mode: 2,
        data_bits: 9,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(cfg, 12_000);
    line.frame(2_000, 0x105, Faults::default());
    line.frame(6_000, 0x041, Faults::default());
    let got = events(&decode(&line.words(), &cfg));
    assert_eq!(
        (got[0].0.kind, got[0].0.value, got[0].0.bits),
        (ADDRESS, 0x05, 8)
    );
    assert_eq!(
        (got[1].0.kind, got[1].0.value, got[1].0.bits),
        (DATA, 0x41, 8)
    );
}

#[test]
fn an_item_of_another_kind_or_a_damaged_payload_is_not_read() {
    let mut item = Event {
        tag: FRAME,
        kind: BYTE,
        flags: 0,
        bits: 8,
        value: 0x1FF,
    }
    .item(0, 1);
    assert_eq!(Event::from_item(&item).unwrap().value, 0x1FF);
    item.kind = "spi";
    assert!(Event::from_item(&item).is_none());
    item.kind = ITEM;
    item.payload = la_decoders::model::Payload::Bytes(vec![1, 2, 3]);
    assert!(Event::from_item(&item).is_none());
    item.payload = la_decoders::model::Payload::Integer(5);
    assert!(Event::from_item(&item).is_none());
}
