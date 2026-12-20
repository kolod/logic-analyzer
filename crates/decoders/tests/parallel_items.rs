//! The `parallel` items against their contract (`specs/029-parallel-bus-decoder/contracts/parallel-items.md`,
//! T013): the 16 bytes read field by field, the span of each, and `end` never decreasing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::parallel::{
    Bus, DATA_KNOWN, E, EIGHT, FOUR, RS, RS_BIT, RW, RW_BIT, decode, display_setup, setup,
};
use la_decoders::model::Payload;

#[test]
fn every_byte_of_a_display_write_is_as_the_contract_says() {
    let mut bus = Bus::new();
    bus.hold(2);
    let pulse = bus.display(true, false, 0xA5, &EIGHT);
    let decoded = decode(&bus, &display_setup(&EIGHT));
    let item = &decoded.items[0];
    assert_eq!(item.kind, "parallel");
    assert!(!item.error);
    assert_eq!((item.start, item.end), (pulse.start, pulse.end + 1));
    let Payload::Bytes(bytes) = &item.payload else {
        panic!("{:?}", item.payload)
    };
    assert_eq!(
        bytes.as_slice(),
        &[
            0, // write
            0, // memory
            5, // E
            DATA_KNOWN,
            0,
            0,
            0,
            0, // no address
            0, // address width
            0,
            0,
            0,
            0xA5, // data, big endian
            8,    // data width
            RS_BIT | RW_BIT,
            RS_BIT, // RS high, R/W low
        ]
    );
}

#[test]
fn a_read_of_four_bits_and_its_levels() {
    let mut bus = Bus::new();
    bus.hold(2);
    bus.display(false, true, 0xC, &FOUR);
    let decoded = decode(&bus, &display_setup(&FOUR));
    let Payload::Bytes(bytes) = &decoded.items[0].payload else {
        panic!()
    };
    assert_eq!(bytes[0], 1, "read");
    assert_eq!(&bytes[9..14], &[0, 0, 0, 0xC, 4]);
    assert_eq!(bytes[14], RS_BIT | RW_BIT);
    assert_eq!(bytes[15], RW_BIT);
}

#[test]
fn only_the_controls_assigned_are_in_the_masks() {
    let mut bus = Bus::new();
    bus.hold(2);
    bus.set(RS, true).set(RW, true);
    bus.display(true, true, 0x01, &EIGHT);
    let only_rs = setup(&EIGHT, &[("e", E), ("rs", RS)], &[("e_level", "high")]);
    let decoded = decode(&bus, &only_rs);
    let Payload::Bytes(bytes) = &decoded.items[0].payload else {
        panic!()
    };
    assert_eq!(bytes[0], 2, "no R/W: not known");
    assert_eq!((bytes[14], bytes[15]), (RS_BIT, RS_BIT));
}

#[test]
fn ends_never_decrease_and_every_payload_has_16_bytes() {
    let mut bus = Bus::new();
    bus.hold(2);
    for n in 0..50_u32 {
        bus.display(n % 2 == 0, n % 5 == 0, n * 7, &EIGHT);
    }
    let decoded = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(decoded.items.len(), 50);
    let mut last = 0;
    for item in &decoded.items {
        assert!(item.start < item.end);
        assert!(item.end >= last);
        last = item.end;
        let Payload::Bytes(bytes) = &item.payload else {
            panic!()
        };
        assert_eq!(bytes.len(), 16);
    }
}
