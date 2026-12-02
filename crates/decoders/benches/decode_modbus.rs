//! Decoding throughput of the Modbus RTU decoder (spec 021, constitution Principle VIII): dense
//! conversations as the items of two UART decoders, fifty thousand of them.
//!
//! Run with `cargo bench -p la-decoders --bench decode_modbus`; add `-- --write-baseline` to record the
//! current machine in `benches/baseline.json`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::print_stdout,
    clippy::cast_precision_loss
)]

mod common;

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use la_decoders::decoders::modbus::{DESCRIPTOR, ID, create};
use la_decoders::decoders::uart::items as uart;
use la_decoders::model::Item;
use la_decoders::run::{Outcome, Pass, Sink, run_item_pass};
use la_decoders::setup::Setup;
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};
use la_storage::{Capture, CaptureConfig};

const CONVERSATIONS: u64 = 50_000;
/// A character of 100 samples; the silence is 350 and the conversations are 4,000 samples apart.
const CHARACTER: u64 = 100;
const SLOT: u64 = 4_000;

fn bytes(items: &mut Vec<Item>, message: &[u8], start: u64) {
    for (i, b) in message.iter().enumerate() {
        let at = start + i as u64 * CHARACTER;
        items.push(
            uart::Event {
                tag: uart::FRAME,
                kind: uart::BYTE,
                flags: 0,
                bits: 8,
                value: u16::from(*b),
            }
            .item(at, at + CHARACTER),
        );
    }
}

fn main() {
    let request = [0x11, 0x03, 0x00, 0x6B, 0x00, 0x03, 0x76, 0x87];
    let response = [
        0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52, 0x43, 0x40, 0x49, 0xAD,
    ];
    let (mut tx, mut rx) = (Vec::new(), Vec::new());
    for k in 0..CONVERSATIONS {
        bytes(&mut tx, &request, k * SLOT + 500);
        bytes(&mut rx, &response, k * SLOT + 500 + 1_200);
    }
    let length = CONVERSATIONS * SLOT + 10_000;
    let streams = [ItemStream::new(), ItemStream::new()];
    for (stream, items) in streams.iter().zip([tx, rx]) {
        for item in items {
            stream.push(item);
        }
        stream.set_covered(length);
        stream.end(true);
    }
    let mut capture = Capture::new(CaptureConfig {
        channels: 1,
        sample_rate_hz: 1_000_000,
        limits: la_storage::Limits::default(),
    })
    .unwrap();
    capture.record_gap(length).unwrap();
    capture.close().unwrap();
    let mut setup = Setup::new(3, ID);
    setup.inputs.insert("tx".into(), 1);
    setup.inputs.insert("rx".into(), 2);
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(&setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(u64::MAX)),
    );
    let mut input = ItemInput::new(vec![(0, streams[0].clone()), (1, streams[1].clone())]);
    let started = Instant::now();
    let outcome = run_item_pass(
        &mut pass,
        &mut input,
        &capture.reader(),
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    assert!(matches!(outcome, Outcome::Complete | Outcome::Limit(_)));
    let items = (CONVERSATIONS * (request.len() + response.len()) as u64) as f64 / 1e6;
    println!(
        "read {items:.2} M items in {elapsed:.2} s: {:.1} M items/s, {} annotations ({outcome:?})",
        items / elapsed,
        pass.sink().annotation_count()
    );
    common::finish(
        "decode_modbus",
        &[("microseconds_per_million_items", elapsed * 1e6 / items)],
    );
}
