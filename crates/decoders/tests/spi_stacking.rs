//! The items the SPI decoder offers to a decoder stacked on it (spec 019, user story 5).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::spi::{Bus, LEAD, Mode, SLOT, decode};
use la_decoders::decoders::spi::ITEM;
use la_decoders::decoders::spi::items::{
    Event, FRAME_END, FRAME_START, INCOMPLETE, MISO_GIVEN, MOSI_GIVEN, START_UNKNOWN, WORD,
};

fn events(items: &[la_decoders::model::Item]) -> Vec<(Event, u64, u64)> {
    items
        .iter()
        .map(|item| {
            assert_eq!(item.kind, ITEM);
            (Event::from_item(item).unwrap(), item.start, item.end)
        })
        .collect()
}

#[test]
fn a_stacked_decoder_receives_the_frame_start_the_words_and_the_frame_end_in_order() {
    for (cpol, cpha) in [(false, false), (false, true), (true, false), (true, true)] {
        let mode = Mode {
            cpol,
            cpha,
            ..Mode::default_mode()
        };
        let mut bus = Bus::new(mode);
        bus.idle(40);
        let info = bus.frame(&[0x9F, 0x01, 0xC3], &[0x00, 0xEF, 0x40]);
        bus.idle(40);
        let decoded = decode(&bus.words(), &mode);
        let got = events(&decoded.items);
        assert_eq!(got.len(), 5, "cpol {cpol} cpha {cpha}");
        let both = MOSI_GIVEN | MISO_GIVEN;
        assert_eq!(
            got[0],
            (
                Event {
                    tag: FRAME_START,
                    bits: 0,
                    flags: 0,
                    mosi: 0,
                    miso: 0
                },
                info.start,
                info.start
            )
        );
        for (i, word) in info.words.iter().enumerate() {
            assert_eq!(
                got[i + 1],
                (
                    Event {
                        tag: WORD,
                        bits: 8,
                        flags: both,
                        mosi: word.mosi,
                        miso: word.miso
                    },
                    word.start,
                    word.end
                ),
                "word {i}"
            );
        }
        assert_eq!(
            got[4],
            (
                Event {
                    tag: FRAME_END,
                    bits: 0,
                    flags: 0,
                    mosi: 0,
                    miso: 0
                },
                info.end,
                info.end
            )
        );
        // The ends never go back: the watermark of a stack depends on it.
        assert!(decoded.items.windows(2).all(|w| w[0].end <= w[1].end));
        assert!(decoded.items.iter().all(|i| !i.error));
    }
}

#[test]
fn only_the_given_lines_are_flagged() {
    let mode = Mode {
        miso: false,
        ..Mode::default_mode()
    };
    let mut bus = Bus::new(mode);
    bus.idle(40);
    bus.frame(&[0x55], &[0x00]);
    bus.idle(40);
    let got = events(&decode(&bus.words(), &mode).items);
    assert_eq!(got[1].0.flags, MOSI_GIVEN);
    assert_eq!(got[1].0.mosi, 0x55);
}

#[test]
fn a_word_cut_short_is_flagged_and_so_is_a_frame_the_capture_ended_in() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(40);
    let info = bus.frame(&[0xFF, 0xFF], &[0x00, 0x00]);
    // The frame ends before its last word is whole (the enable line ends it).
    let bits: Vec<bool> = vec![true; 11];
    let mut cut = Bus::new(mode);
    cut.idle(40);
    let short = cut.frame_bits(&bits, &[false; 11]);
    cut.idle(40);
    let got = events(&decode(&cut.words(), &mode).items);
    let word = got
        .iter()
        .find(|(e, _, _)| e.tag == WORD && e.flags & INCOMPLETE != 0);
    let (event, _, end) = word.unwrap();
    assert_eq!(event.bits, 3);
    assert_eq!(*end, short.end);
    assert!(decode(&cut.words(), &mode).items.iter().any(|i| i.error));

    // A capture that ends in the frame: the end of the frame says so, and is not an error.
    let words: Vec<u32> = bus.words()[..(info.start + LEAD + SLOT * 3 + 2) as usize].to_vec();
    let decoded = decode(&words, &mode);
    let got = events(&decoded.items);
    let last = got.last().unwrap();
    assert_eq!(last.0.tag, FRAME_END);
    assert_eq!(last.0.flags, INCOMPLETE);
    assert!(decoded.items.iter().all(|i| !i.error));
}

#[test]
fn a_frame_that_began_before_the_capture_is_flagged() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.frame(&[0x12], &[0x34]);
    bus.idle(40);
    let got = events(&decode(&bus.words(), &mode).items);
    assert_eq!(got[0].0.tag, FRAME_START);
    assert_eq!(got[0].0.flags, START_UNKNOWN);
    assert_eq!((got[0].1, got[0].2), (0, 0));
}

#[test]
fn an_item_of_another_kind_or_a_damaged_payload_is_not_read() {
    let mut item = Event {
        tag: WORD,
        bits: 8,
        flags: 0,
        mosi: 1,
        miso: 2,
    }
    .item(0, 1, false);
    assert!(Event::from_item(&item).is_some());
    item.kind = "i2c";
    assert!(Event::from_item(&item).is_none());
    item.kind = ITEM;
    item.payload = la_decoders::model::Payload::Bytes(vec![1, 2, 3]);
    assert!(Event::from_item(&item).is_none());
    item.payload = la_decoders::model::Payload::Integer(5);
    assert!(Event::from_item(&item).is_none());
}
