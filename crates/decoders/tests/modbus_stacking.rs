//! The items the Modbus RTU decoder offers to a decoder stacked on it (spec 021, user story 6).
#![cfg(feature = "test-support")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::modbus::{Wire, answer3, one, read3, run, two};
use la_decoders::ChannelRef;
use la_decoders::decoders::modbus::ITEM;
use la_decoders::decoders::modbus::items::{
    Event, HEADER, MAX_DATA, MESSAGE, REQUEST, RESPONSE, UNANSWERED,
};
use la_decoders::model::{Item, Payload};
use la_decoders::run::{Pass, Sink, run_item_pass};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};
use la_decoders::testing::{self, MODBUS_READER};

#[test]
fn a_stacked_decoder_receives_the_messages_and_the_unanswered_requests_in_order() {
    let wire = Wire::new(1_000);
    let tx = wire
        .bytes(&read3(17, 107, 3), 10_000)
        .into_iter()
        .chain(wire.bytes(&read3(18, 1, 1), 60_000))
        .collect::<Vec<_>>();
    let rx = wire.bytes(&answer3(17, &[1, 2, 3]), 22_000);
    let decoded = run(&[tx, rx], &two(), 100_000);
    let events = decoded.events();
    let tags: Vec<u8> = events.iter().map(|(e, _, _)| e.tag).collect();
    assert_eq!(tags, [MESSAGE, MESSAGE, MESSAGE, UNANSWERED]);
    assert_eq!(events[0].0.direction, REQUEST);
    assert_eq!(events[1].0.direction, RESPONSE);
    assert_eq!((events[0].0.slave, events[0].0.function), (17, 3));
    assert_eq!(events[0].0.data, vec![0x00, 0x6B, 0x00, 0x03]);
    assert_eq!((events[3].0.slave, events[3].0.function), (18, 3));
    // The ends never go back: the watermark of a stack depends on it.
    assert!(decoded.items.windows(2).all(|w| w[0].end <= w[1].end));

    // A decoder stacked on it gets these items and nothing else.
    let stream = ItemStream::new();
    for item in &decoded.items {
        stream.push(item.clone());
    }
    stream.set_covered(100_000);
    stream.end(true);
    let mut capture =
        common::capture_from_parts(1, 1_000_000, &[common::Part::Samples(vec![1; 100_000])]);
    capture.close().unwrap();
    let setup = testing::setup_above(&MODBUS_READER, 4, 3);
    let registry = testing::registry();
    let mut upper = Pass::new(
        &MODBUS_READER,
        setup.clone(),
        registry.create(&setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
    run_item_pass(
        &mut upper,
        &mut ItemInput::new(vec![(0, stream)]),
        &capture.reader(),
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    let results = upper.sink().results();
    let received: Vec<(u64, u64)> = results
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| e.annotation.span())
        .collect();
    assert_eq!(
        received,
        decoded
            .items
            .iter()
            .map(|i| (i.start, i.end))
            .collect::<Vec<_>>()
    );
}

#[test]
fn an_item_of_another_kind_or_a_damaged_payload_is_not_read() {
    let wire = Wire::new(1_000);
    let decoded = run(&[wire.bytes(&read3(17, 107, 3), 10_000)], &one(), 50_000);
    let mut item = decoded.items[0].clone();
    assert!(Event::from_item(&item).is_some());
    item.kind = "uart";
    assert!(Event::from_item(&item).is_none());
    item.kind = ITEM;
    item.payload = Payload::Bytes(vec![1, 2, 3]);
    assert!(Event::from_item(&item).is_none());
    item.payload = Payload::Bytes(vec![0; HEADER + MAX_DATA + 1]);
    assert!(Event::from_item(&item).is_none());
    item.payload = Payload::Bytes(vec![9, 0, 0, 0, 0, 0]);
    assert!(Event::from_item(&item).is_none(), "an unknown tag");
    item.payload = Payload::Integer(5);
    assert!(Event::from_item(&item).is_none());
    // The largest payload is accepted by the framework.
    let big = Event {
        tag: MESSAGE,
        direction: REQUEST,
        flags: 0,
        slave: 1,
        function: 16,
        data: vec![0; MAX_DATA + 10],
    }
    .item(0, 1);
    let Payload::Bytes(bytes) = &big.payload else {
        panic!("bytes");
    };
    assert_eq!(bytes.len(), HEADER + MAX_DATA);
    let _: &Item = &big;
}

#[test]
fn the_modbus_decoder_can_be_the_middle_of_a_chain_of_three() {
    use la_decoders::registry::Registry;
    use la_decoders::setup::Setup;
    // UART <- Modbus <- reader: three deep; a fourth level above is fine, a fifth is refused.
    let registry = Registry::builtin();
    let mut uart = Setup::new(1, "uart");
    uart.channels.insert("line".into(), ChannelRef::Physical(0));
    let mut modbus = Setup::new(2, "modbus");
    modbus.inputs.insert("tx".into(), 1);
    assert!(modbus.validate(&registry, &[uart.clone()], 4).is_ok());
    let mut another = Setup::new(3, "modbus");
    another.inputs.insert("tx".into(), 2);
    // A Modbus decoder reads `uart` items, not `modbus` ones.
    assert!(another.validate(&registry, &[uart, modbus], 4).is_err());
}
