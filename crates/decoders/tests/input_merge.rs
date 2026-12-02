//! The merged input of a decoder with several item inputs (decoder API 1.4, spec 021, research R3).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::Lcg;
use la_decoders::model::{Item, Payload};
use la_decoders::stack::{ItemInput, ItemStream};

fn item(start: u64, end: u64, tag: u64) -> Item {
    Item {
        kind: "byte",
        start,
        end,
        payload: Payload::Integer(tag),
        error: false,
    }
}

fn tags(items: &[Item]) -> Vec<u64> {
    items
        .iter()
        .map(|i| match i.payload {
            Payload::Integer(n) => n,
            _ => u64::MAX,
        })
        .collect()
}

/// A stream of items `[10k, 10k + 5)` numbered `base + k`, `count` of them, watermark at the end of the last.
fn stream_of(base: u64, offset: u64, count: u64) -> ItemStream {
    let stream = ItemStream::new();
    for k in 0..count {
        stream.push(item(offset + 10 * k, offset + 10 * k + 5, base + k));
    }
    stream.set_covered(offset + 10 * count);
    stream
}

#[test]
fn a_single_stream_gives_what_the_stream_gives_for_any_chunk_size() {
    let stream = stream_of(0, 0, 50);
    for max in [1, 3, 7, 50, 4_096] {
        let reference = ItemStream::new();
        for i in stream.items() {
            reference.push(i);
        }
        reference.set_covered(500);
        let mut input = ItemInput::new(vec![(0, stream.clone())]);
        let mut got = Vec::new();
        let mut next = 0;
        loop {
            let read = input.read(max);
            assert!(read.from.iter().all(|f| *f == 0));
            assert_eq!(read.from.len(), read.items.len());
            let old = reference.read(next, max);
            assert_eq!(read.items, old.items, "max {max}");
            next += old.items.len();
            let empty = read.items.is_empty();
            got.extend(read.items);
            if empty {
                assert_eq!(read.covered, 500);
                break;
            }
        }
        assert_eq!(got.len(), 50);
    }
}

#[test]
fn two_streams_merge_by_end_start_and_role() {
    let a = ItemStream::new();
    let b = ItemStream::new();
    a.push(item(0, 10, 1));
    a.push(item(30, 40, 3));
    b.push(item(12, 20, 2));
    b.push(item(30, 40, 4));
    a.set_covered(100);
    b.set_covered(100);
    let mut input = ItemInput::new(vec![(0, a), (1, b)]);
    let read = input.read(100);
    assert_eq!(tags(&read.items), [1, 2, 3, 4]);
    assert_eq!(read.from, [0, 1, 0, 1]);
    assert_eq!(read.covered, 100);
    assert_eq!(read.ended, None);
}

#[test]
fn the_watermark_is_the_lower_of_the_two_and_nothing_goes_past_it() {
    let a = ItemStream::new();
    let b = ItemStream::new();
    a.push(item(0, 10, 1));
    a.push(item(50, 60, 5));
    a.set_covered(70);
    b.push(item(20, 30, 2));
    b.set_covered(40);
    let mut input = ItemInput::new(vec![(0, a.clone()), (1, b.clone())]);
    let read = input.read(100);
    // The item of `a` that ends at 60 waits for `b` to reach 60.
    assert_eq!(tags(&read.items), [1, 2]);
    assert_eq!(read.covered, 40);
    b.push(item(55, 58, 3));
    b.set_covered(80);
    let read = input.read(100);
    assert_eq!(tags(&read.items), [3, 5]);
    assert_eq!(read.covered, 70);
}

#[test]
fn a_stream_that_has_ended_no_longer_holds_the_others_back() {
    let a = ItemStream::new();
    let b = ItemStream::new();
    a.push(item(0, 10, 1));
    a.set_covered(10);
    a.end(true);
    b.push(item(20, 30, 2));
    b.push(item(40, 50, 3));
    b.set_covered(60);
    let mut input = ItemInput::new(vec![(0, a), (1, b.clone())]);
    let read = input.read(100);
    assert_eq!(tags(&read.items), [1, 2, 3]);
    assert_eq!(read.covered, 60);
    assert_eq!(read.ended, None);
    b.end(true);
    let read = input.read(100);
    assert!(read.items.is_empty());
    assert_eq!(read.ended, Some(true));
}

#[test]
fn the_end_is_complete_only_if_every_stream_was() {
    let a = stream_of(0, 0, 2);
    let b = stream_of(10, 0, 2);
    a.end(true);
    b.end(false);
    let mut input = ItemInput::new(vec![(0, a), (1, b)]);
    let read = input.read(100);
    assert_eq!(read.items.len(), 4);
    assert_eq!(read.ended, Some(false));
}

#[test]
fn items_are_not_reported_ended_while_some_are_still_held() {
    let a = stream_of(0, 0, 10);
    let b = stream_of(100, 0, 10);
    a.end(true);
    b.end(true);
    let mut input = ItemInput::new(vec![(0, a), (1, b)]);
    let mut total = 0;
    let mut previous_end = 0;
    loop {
        let read = input.read(3);
        assert!(read.items.len() <= 3);
        for i in &read.items {
            assert!(i.end >= previous_end);
            previous_end = i.end;
        }
        total += read.items.len();
        // When it is truncated, the watermark does not run ahead of the items given.
        if let Some(last) = read.items.last() {
            if read.ended.is_none() {
                assert!(read.covered >= last.end);
            }
        }
        if read.ended.is_some() {
            break;
        }
        assert!(!read.items.is_empty(), "no progress");
    }
    assert_eq!(total, 20);
}

#[test]
fn growth_in_pieces_gives_the_same_sequence_as_one_read() {
    let mut random = Lcg(7);
    // Build the final streams, then reveal them in steps.
    let finals: Vec<Vec<Item>> = (0..2_u64)
        .map(|role| {
            let mut at = 0;
            (0..60)
                .map(|k| {
                    let start = at + random.below(20);
                    let end = start + 1 + random.below(9);
                    at = end;
                    item(start, end, role * 1_000 + k)
                })
                .collect()
        })
        .collect();
    let whole = {
        let streams: Vec<ItemStream> = finals
            .iter()
            .map(|items| {
                let s = ItemStream::new();
                for i in items {
                    s.push(i.clone());
                }
                s.set_covered(u64::MAX / 2);
                s.end(true);
                s
            })
            .collect();
        let mut input = ItemInput::new(vec![(0, streams[0].clone()), (1, streams[1].clone())]);
        let mut all = Vec::new();
        let mut from = Vec::new();
        loop {
            let read = input.read(1_000);
            all.extend(read.items);
            from.extend(read.from);
            if read.ended.is_some() {
                break;
            }
        }
        (all, from)
    };
    for step in [1_usize, 2, 5, 13] {
        let streams = [ItemStream::new(), ItemStream::new()];
        let mut input = ItemInput::new(vec![(0, streams[0].clone()), (1, streams[1].clone())]);
        let mut all = Vec::new();
        let mut from = Vec::new();
        let mut shown = [0_usize; 2];
        while shown.iter().any(|n| *n < 60) {
            for (r, stream) in streams.iter().enumerate() {
                let upto = (shown[r] + step * (r + 1)).min(60);
                for i in &finals[r][shown[r]..upto] {
                    stream.push(i.clone());
                }
                shown[r] = upto;
                let watermark = if upto == 60 {
                    u64::MAX / 2
                } else {
                    finals[r][upto - 1].end
                };
                stream.set_covered(watermark);
            }
            let read = input.read(1_000);
            all.extend(read.items);
            from.extend(read.from);
        }
        streams[0].end(true);
        streams[1].end(true);
        loop {
            let read = input.read(1_000);
            all.extend(read.items);
            from.extend(read.from);
            if read.ended.is_some() {
                break;
            }
        }
        assert_eq!((all, from), whole, "step {step}");
    }
}
