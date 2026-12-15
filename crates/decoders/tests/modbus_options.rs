//! The descriptor and the settings of the Modbus RTU decoder (spec 021, FR-001 to FR-003).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use la_decoders::ChannelRef;
use la_decoders::decoders::modbus::{DESCRIPTOR, ID, ITEM, options};
use la_decoders::descriptor::{BlockOutline, Input, OptionKind};
use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::{Setup, Value};

/// A Modbus setup reading UART instance 1 as `tx`, and the UART instance itself.
fn pair() -> (Setup, Vec<Setup>) {
    let mut uart = Setup::new(1, "uart");
    uart.channels.insert("line".into(), ChannelRef::Physical(0));
    let mut modbus = Setup::new(2, ID);
    modbus.inputs.insert("tx".into(), 1);
    (modbus.clone(), vec![uart, modbus])
}

fn validate(setup: &Setup, others: &[Setup]) -> Result<(), la_core::Error> {
    setup.validate(&Registry::builtin(), others, 4)
}

#[test]
fn the_descriptor_is_valid_and_registered() {
    DESCRIPTOR.validate().unwrap();
    assert_eq!(DESCRIPTOR.id, "modbus");
    let Input::ItemRoles { kind, roles } = DESCRIPTOR.input else {
        panic!("a decoder with item roles");
    };
    assert_eq!(kind, "uart");
    assert_eq!(
        roles.iter().map(|r| r.role).collect::<Vec<_>>(),
        ["tx", "rx"]
    );
    assert!(DESCRIPTOR.signals.is_empty());
    assert_eq!(DESCRIPTOR.outputs, &[ITEM]);
    assert_eq!(DESCRIPTOR.lane_rows, 1);
    assert_eq!(DESCRIPTOR.block_outline, BlockOutline::Hexagon);
    assert!(DESCRIPTOR.generator);
    assert!(Registry::builtin().get(ID).is_some());
}

#[test]
fn the_options_and_their_defaults() {
    assert!(matches!(
        DESCRIPTOR.option("silence_us").unwrap().kind,
        OptionKind::Integer {
            min: 0,
            max: 1_000_000,
            default: 0
        }
    ));
    assert!(matches!(
        DESCRIPTOR.option("check").unwrap().kind,
        OptionKind::Boolean { default: true }
    ));
    assert!(matches!(
        DESCRIPTOR.option("registers").unwrap().kind,
        OptionKind::Choice { default: "hex", .. }
    ));
    let (modbus, _) = pair();
    let read = options(&modbus).unwrap();
    assert_eq!(read.silence_us, 0);
    assert!(read.check);
    assert!(!read.decimal);
}

#[test]
fn an_option_is_read_from_the_setup() {
    let (mut modbus, _) = pair();
    modbus
        .options
        .insert("silence_us".into(), Value::Integer(2_500));
    modbus.options.insert("check".into(), Value::Boolean(false));
    modbus
        .options
        .insert("registers".into(), Value::Choice("dec".into()));
    let read = options(&modbus).unwrap();
    assert_eq!(read.silence_us, 2_500);
    assert!(!read.check);
    assert!(read.decimal);
}

#[test]
fn a_setup_needs_an_input_that_is_a_uart_decoder() {
    let (modbus, all) = pair();
    assert!(validate(&modbus, &all).is_ok());
    // No input.
    let mut none = modbus.clone();
    none.inputs.clear();
    let e = validate(&none, &all).unwrap_err();
    assert_eq!(e.code(), error::INVALID_SETUP);
    assert!(e.detail().contains("inputs.tx"), "{}", e.detail());
    // An input that is not a UART decoder (another Modbus decoder).
    let mut other = Setup::new(3, ID);
    other.inputs.insert("tx".into(), 1);
    let mut wrong = modbus.clone();
    wrong.inputs.insert("rx".into(), 3);
    let mut all = all;
    all.push(other);
    let e = validate(&wrong, &all).unwrap_err();
    assert_eq!(e.code(), error::STACK_INCOMPATIBLE);
    assert!(e.detail().contains("inputs.rx"), "{}", e.detail());
}

#[test]
fn numbers_outside_their_range_and_choices_not_offered_are_refused() {
    let (modbus, all) = pair();
    for bad in [-1_i64, 1_000_001] {
        let mut setup = modbus.clone();
        setup
            .options
            .insert("silence_us".into(), Value::Integer(bad));
        let e = validate(&setup, &all).unwrap_err();
        assert_eq!(e.code(), error::INVALID_SETUP);
        assert!(e.detail().contains("options.silence_us"), "{}", e.detail());
    }
    let mut setup = modbus.clone();
    setup
        .options
        .insert("registers".into(), Value::Choice("octal".into()));
    assert_eq!(
        validate(&setup, &all).unwrap_err().code(),
        error::INVALID_SETUP
    );
    let mut setup = modbus;
    setup.options.insert("check".into(), Value::Integer(1));
    assert_eq!(
        validate(&setup, &all).unwrap_err().code(),
        error::INVALID_SETUP
    );
}

// ---------------------------------------------------------------------------------------------
// What the options and the swapped sides do (spec 021, user story 2).
// ---------------------------------------------------------------------------------------------

mod behaviour {
    use super::*;
    use crate::common::modbus::{
        Wire, answer3, answer3_block, crc, mark, read3, read3_block, run, setup as modbus_setup,
        sorted, two,
    };
    use la_decoders::decoders::modbus::items::{BAD_LAYOUT, CRC_BAD, MISMATCH, RESPONSE};

    // `common` is declared once at the top of the file.
    #[test]
    fn swapping_the_inputs_reads_requests_as_responses_and_marks_them() {
        let wire = Wire::new(1_000);
        let request = read3(5, 10, 2);
        let response = answer3(5, &[7, 8]);
        // The master's bytes on the stream that is read as the slave's, and the other way round.
        let decoded = run(
            &[wire.bytes(&response, 20_000), wire.bytes(&request, 10_000)],
            &two(),
            60_000,
        );
        let events = decoded.events();
        let first = &events.iter().find(|(e, _, _)| e.direction == 0).unwrap().0;
        assert_eq!(first.flags & BAD_LAYOUT, BAD_LAYOUT);
        let second = &events
            .iter()
            .find(|(e, _, _)| e.direction == RESPONSE)
            .unwrap()
            .0;
        assert_eq!(
            second.flags & (MISMATCH | BAD_LAYOUT),
            MISMATCH | BAD_LAYOUT
        );
        assert!(decoded.errors().len() >= 2);
    }

    #[test]
    fn with_the_check_off_a_wrong_check_value_is_no_error_and_with_it_on_it_is() {
        let wire = Wire::new(1_000);
        let mut body = vec![0x05, 0x03, 0x00, 0x0A, 0x00, 0x02];
        body.extend(crc(&body));
        let last = body.len() - 1;
        body[last] ^= 0x01;
        let line = wire.bytes(&body, 10_000);
        let found = u16::from_le_bytes([body[6], body[7]]);
        let expected = u16::from_le_bytes(crc(&body[..6])[..2].try_into().unwrap());
        let on = run(
            std::slice::from_ref(&line),
            &modbus_setup(&[("tx", 1)], &[]),
            40_000,
        );
        assert_eq!(
            on.all,
            sorted(vec![
                read3_block(10_000, 18_000, 5, 10, 2, true),
                mark(
                    16_000,
                    "ann-modbus-error-crc",
                    &[&format!("0x{found:04X}"), &format!("0x{expected:04X}")]
                ),
                mark(21_500, "ann-modbus-error-no-answer", &[]),
            ])
        );
        assert_eq!(on.events()[0].0.flags & CRC_BAD, CRC_BAD);
        let off = run(
            &[line],
            &modbus_setup(&[("tx", 1)], &[("check", Value::Boolean(false))]),
            40_000,
        );
        assert_eq!(off.events()[0].0.flags & CRC_BAD, 0);
        assert!(off.errors().iter().all(|a| a.span().0 == 21_500));
        assert!(
            off.all
                .contains(&read3_block(10_000, 18_000, 5, 10, 2, false))
        );
        let _ = answer3_block;
    }
}
