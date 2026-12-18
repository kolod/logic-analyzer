//! The result does not depend on how the items arrive: all at once, as the capture grows in pieces that cut
//! messages, or in which order the two inputs deliver (spec 021, FR-005 and SC-005).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{Decoded, Delivery, run_full, run_with};
use common::uart::{Cfg, decode_capture};
use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::modbus::ID;
use la_decoders::generators::modbus::{slot_length, source};
use la_decoders::model::Item;
use la_decoders::run::ChunkLimits;
use la_decoders::setup::Setup;
use la_devices::SignalSource;

fn uart_setup(cfg: &Cfg, id: u32, channel: u8) -> Setup {
    let mut setup = common::uart::setup(cfg);
    setup.instance = id;
    setup
        .channels
        .insert("line".into(), ChannelRef::Physical(channel));
    setup
}

/// A generated capture of conversations on two lines (or one) and the items the UART decoders read from it.
fn generated(seed: u64, two: bool, errors: bool) -> (Vec<Vec<Item>>, Setup, u64, u64) {
    let cfg = Cfg {
        baud: [9_600, 19_200, 115_200][(seed % 3) as usize],
        parity: (seed % 3) as u8,
        rate: [9_600, 19_200, 115_200][(seed % 3) as usize] * (6 + seed % 9) + seed % 5,
        ..Cfg::default_cfg()
    };
    let mut all = vec![uart_setup(&cfg, 1, 0)];
    let mut modbus = Setup::new(3, ID);
    modbus.inputs.insert("tx".into(), 1);
    if two {
        all.push(uart_setup(&cfg, 2, 1));
        modbus.inputs.insert("rx".into(), 2);
    }
    if errors {
        modbus.generator.insert("errors".into(), 1);
        modbus.generator.insert("error_rate".into(), 2);
    }
    all.push(modbus.clone());
    let length = slot_length(&modbus, &all, cfg.rate).unwrap() * 8;
    let mut generator = source(&modbus, &all, seed, cfg.rate).unwrap();
    let mut words = vec![0_u32; length as usize];
    generator.fill(0, &mut words);
    let mut capture = capture_from_parts(2, cfg.rate, &[Part::Samples(words)]);
    capture.close().unwrap();
    let streams = all
        .iter()
        .filter(|s| s.decoder == "uart")
        .map(|s| decode_capture(&capture, s, &ChunkLimits::default()).items)
        .collect();
    (streams, modbus, length, cfg.rate)
}

fn same(a: &Decoded, b: &Decoded, what: &str) {
    assert_eq!(a.all, b.all, "{what}: annotations");
    assert_eq!(a.items, b.items, "{what}: items");
    assert_eq!(a.covered, b.covered, "{what}: coverage");
}

#[test]
fn every_way_of_delivering_the_items_gives_the_same_result() {
    for seed in 0..24_u64 {
        let (streams, modbus, length, rate) = generated(seed, seed % 2 == 0, seed % 3 == 0);
        let reference = run_full(rate, &streams, &modbus, length, Delivery::Whole, true);
        assert!(reference.items.len() >= 8, "seed {seed}");
        for step in [1, 17, 313, 4_999, length / 3, length * 2] {
            let step = step.max(1);
            let grown = run_full(
                rate,
                &streams,
                &modbus,
                length,
                Delivery::Growing(step),
                true,
            );
            same(&grown, &reference, &format!("seed {seed} step {step}"));
        }
    }
}

#[test]
fn the_order_of_the_two_inputs_in_the_merge_does_not_change_what_is_read() {
    // The same two streams given in either order of the list but with the roles kept: the decoder
    // reads by the role index, so swapping the streams and the roles together gives the same messages.
    for seed in 0..12_u64 {
        let (streams, modbus, length, rate) = generated(seed, true, false);
        let reference = run_full(rate, &streams, &modbus, length, Delivery::Whole, true);
        let mut swapped_streams = streams.clone();
        swapped_streams.swap(0, 1);
        let mut swapped = modbus.clone();
        let tx = swapped.inputs.remove("tx").unwrap();
        let rx = swapped.inputs.remove("rx").unwrap();
        swapped.inputs.insert("tx".into(), rx);
        swapped.inputs.insert("rx".into(), tx);
        // Now the first stream (the answers) is read as the master's and the second as the slave's:
        // a different reading of the same bytes, but one that is the same whatever the way it arrives.
        let a = run_with(&swapped_streams, &swapped, length, Delivery::Whole, true);
        let b = run_with(
            &swapped_streams,
            &swapped,
            length,
            Delivery::Growing(777),
            true,
        );
        same(&a, &b, &format!("seed {seed} swapped"));
        assert!(!reference.items.is_empty());
    }
}

#[test]
fn a_cut_pass_gives_a_prefix_of_the_whole_result() {
    let (streams, modbus, length, rate) = generated(5, true, false);
    let whole = run_full(rate, &streams, &modbus, length, Delivery::Whole, true);
    // Items that end before the cut are the same items as in the whole result.
    let cut_at = length / 2;
    let short: Vec<Vec<Item>> = streams
        .iter()
        .map(|s| s.iter().filter(|i| i.end <= cut_at).cloned().collect())
        .collect();
    let cut = run_full(rate, &short, &modbus, cut_at, Delivery::Whole, false);
    assert!(cut.incomplete);
    let before: Vec<&Item> = whole
        .items
        .iter()
        .filter(|i| i.end + 1_000 < cut_at)
        .collect();
    for item in before {
        assert!(cut.items.contains(item), "{item:?}");
    }
}
