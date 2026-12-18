//! The descriptor and the settings of the UART decoder (spec 020, FR-001 and FR-002).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_decoders::decoders::uart::frame::{Mode, Parity};
use la_decoders::decoders::uart::{DESCRIPTOR, FRAME_KEYS, ID, ITEM, settings};
use la_decoders::descriptor::{BlockOutline, Input, OptionKind};
use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::{Setup, Value};

fn full() -> Setup {
    let mut setup = Setup::new(1, ID);
    setup
        .channels
        .insert("line".into(), ChannelRef::Physical(0));
    setup
}

fn refusal(setup: &Setup) -> (&'static str, String) {
    let e = setup.validate(&Registry::builtin(), &[], 4).unwrap_err();
    (e.code(), e.detail().to_owned())
}

#[test]
fn the_descriptor_is_valid_and_registered() {
    DESCRIPTOR.validate().unwrap();
    assert_eq!(DESCRIPTOR.id, "uart");
    assert_eq!(DESCRIPTOR.input, Input::Signals);
    assert_eq!(DESCRIPTOR.outputs, &[ITEM]);
    assert_eq!(DESCRIPTOR.lane_rows, 1);
    assert_eq!(DESCRIPTOR.block_outline, BlockOutline::Hexagon);
    assert!(DESCRIPTOR.generator);
    assert!(DESCRIPTOR.needs_one_of.is_empty());
    assert!(Registry::builtin().get(ID).is_some());
    assert_eq!(FRAME_KEYS.len(), 12);
}

#[test]
fn there_is_one_required_signal_the_line() {
    assert_eq!(DESCRIPTOR.signals.len(), 1);
    let line = DESCRIPTOR.signal("line").unwrap();
    assert!(line.required);
    assert!(!line.may_share);
}

#[test]
fn the_defaults_are_9600_8n1_lsb_first_not_inverted_and_normal() {
    let defaults = settings(&full()).unwrap();
    assert_eq!(defaults.baud, 9600);
    assert_eq!(defaults.data_bits, 8);
    assert_eq!(defaults.parity, Parity::None);
    assert_eq!(defaults.stop_halves, 2);
    assert!(!defaults.msb_first);
    assert!(!defaults.invert);
    assert_eq!(defaults.mode, Mode::Normal);
    assert!(matches!(
        DESCRIPTOR.option("baud").unwrap().kind,
        OptionKind::Integer {
            min: 1,
            max: 100_000_000,
            default: 9600
        }
    ));
    assert!(matches!(
        DESCRIPTOR.option("data_bits").unwrap().kind,
        OptionKind::Integer {
            min: 5,
            max: 9,
            default: 8
        }
    ));
}

#[test]
fn a_setup_needs_the_line_on_a_channel_that_exists() {
    assert!(full().validate(&Registry::builtin(), &[], 4).is_ok());
    let mut without = full();
    without.channels.remove("line");
    let (code, detail) = refusal(&without);
    assert_eq!(code, error::INVALID_SETUP);
    assert!(detail.contains("channels.line"), "{detail}");
    let mut absent = full();
    absent
        .channels
        .insert("line".into(), ChannelRef::Physical(4));
    assert_eq!(refusal(&absent).0, error::INVALID_SETUP);
}

#[test]
fn numbers_outside_their_range_are_refused_and_name_the_setting() {
    for (id, bad) in [
        ("baud", 0_i64),
        ("baud", -5),
        ("baud", 100_000_001),
        ("data_bits", 4),
        ("data_bits", 10),
        ("data_bits", 0),
    ] {
        let mut setup = full();
        setup.options.insert(id.into(), Value::Integer(bad));
        let (code, detail) = refusal(&setup);
        assert_eq!(code, error::INVALID_SETUP, "{id} {bad}");
        assert!(detail.contains(&format!("options.{id}")), "{detail}");
    }
    for (id, good) in [
        ("baud", 1_i64),
        ("baud", 100_000_000),
        ("data_bits", 5),
        ("data_bits", 9),
    ] {
        let mut setup = full();
        setup.options.insert(id.into(), Value::Integer(good));
        assert!(
            setup.validate(&Registry::builtin(), &[], 4).is_ok(),
            "{id} {good}"
        );
    }
}

#[test]
fn a_choice_that_is_not_offered_is_refused() {
    for (id, value) in [
        ("parity", "sometimes"),
        ("stop_bits", "3"),
        ("stop_bits", "1,5"),
        ("order", "middle"),
        ("mode", "ninth"),
    ] {
        let mut setup = full();
        setup.options.insert(id.into(), Value::Choice(value.into()));
        let (code, detail) = refusal(&setup);
        assert_eq!(code, error::INVALID_SETUP, "{id}");
        assert!(detail.contains(&format!("options.{id}")), "{detail}");
    }
    let mut wrong_kind = full();
    wrong_kind
        .options
        .insert("invert".into(), Value::Integer(1));
    assert_eq!(refusal(&wrong_kind).0, error::INVALID_SETUP);
}

#[test]
fn every_option_is_read_from_the_setup() {
    let mut setup = full();
    for (id, value) in [
        ("parity", "odd"),
        ("stop_bits", "1.5"),
        ("order", "msb"),
        ("mode", "address_msb1"),
    ] {
        setup.options.insert(id.into(), Value::Choice(value.into()));
    }
    setup.options.insert("baud".into(), Value::Integer(115_200));
    setup.options.insert("data_bits".into(), Value::Integer(9));
    setup.options.insert("invert".into(), Value::Boolean(true));
    let read = settings(&setup).unwrap();
    assert_eq!(read.baud, 115_200);
    assert_eq!(read.data_bits, 9);
    assert_eq!(read.parity, Parity::Odd);
    assert_eq!(read.stop_halves, 3);
    assert!(read.msb_first);
    assert!(read.invert);
    assert_eq!(read.mode, Mode::AddressMsb1);
    // 1 start, 9 data, 1 parity and 1.5 stop bits: 25 half bits.
    assert_eq!(read.frame_halves(), 25);
    assert_eq!(read.stop_index(), 11);
}
