//! What the data of each function reads as (spec 021, user story 5, research R12): the examples of the
//! Modbus application protocol guide for each function, in the request and in the answer.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{Wire, one, run, setup, two, with_crc};
use la_decoders::decoders::modbus::items::{BAD_LAYOUT, UNKNOWN_FUNCTION};
use la_decoders::model::{Annotation, Text};
use la_decoders::setup::Value;

const C: u64 = 1_000;

/// The key and the arguments of the block of the first and the second message of a conversation.
fn read(request: &[u8], response: &[u8], options: &[(&str, Value)]) -> Vec<(String, Vec<String>)> {
    let wire = Wire::new(C);
    let tx = wire.bytes(&with_crc(request), 10_000);
    let rx = wire.bytes(&with_crc(response), 10_000 + 60 * C);
    let setup = setup(&[("tx", 1), ("rx", 2)], options);
    let decoded = run(&[tx, rx], &setup, 400_000);
    assert_eq!(decoded.refused, 0);
    for (event, _, _) in decoded.events() {
        assert_eq!(event.flags & BAD_LAYOUT, 0, "{event:?}");
    }
    decoded
        .blocks()
        .iter()
        .map(|a: &Annotation| match &a.text {
            Text::Message { key, args } => ((*key).to_owned(), args.clone()),
            Text::Literal(t) => (t.clone(), Vec::new()),
        })
        .collect()
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| (*p).to_owned()).collect()
}

fn check(request: &[u8], response: &[u8], wanted: [(&str, &[&str]); 2], options: &[(&str, Value)]) {
    let got = read(request, response, options);
    let wanted: Vec<(String, Vec<String>)> = wanted
        .iter()
        .map(|(k, a)| ((*k).to_owned(), s(a)))
        .collect();
    assert_eq!(got, wanted);
}

#[test]
fn read_coils_and_discrete_inputs() {
    // Coils 20 to 56 (the guide's example: address 19, 37 coils); five bytes of status.
    check(
        &[0x11, 0x01, 0x00, 0x13, 0x00, 0x25],
        &[0x11, 0x01, 0x05, 0xCD, 0x6B, 0xB2, 0x0E, 0x1B],
        [
            ("ann-modbus-req-1-full", &["17", "19", "37"]),
            (
                "ann-modbus-rsp-1-full",
                &["17", "5", "0xCD 0x6B 0xB2 0x0E 0x1B"],
            ),
        ],
        &[],
    );
    check(
        &[0x11, 0x02, 0x00, 0xC4, 0x00, 0x16],
        &[0x11, 0x02, 0x03, 0xAC, 0xDB, 0x35],
        [
            ("ann-modbus-req-2-full", &["17", "196", "22"]),
            ("ann-modbus-rsp-2-full", &["17", "3", "0xAC 0xDB 0x35"]),
        ],
        &[],
    );
}

#[test]
fn read_holding_and_input_registers_in_hexadecimal_and_in_decimal() {
    let request = [0x11, 0x03, 0x00, 0x6B, 0x00, 0x03];
    let response = [0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52, 0x43, 0x40];
    check(
        &request,
        &response,
        [
            ("ann-modbus-req-3-full", &["17", "107", "3"]),
            (
                "ann-modbus-rsp-3-full",
                &["17", "3", "0xAE41 0x5652 0x4340"],
            ),
        ],
        &[],
    );
    check(
        &request,
        &response,
        [
            ("ann-modbus-req-3-full", &["17", "107", "3"]),
            ("ann-modbus-rsp-3-full", &["17", "3", "44609 22098 17216"]),
        ],
        &[("registers", Value::Choice("dec".into()))],
    );
    check(
        &[0x11, 0x04, 0x00, 0x08, 0x00, 0x01],
        &[0x11, 0x04, 0x02, 0x00, 0x0A],
        [
            ("ann-modbus-req-4-full", &["17", "8", "1"]),
            ("ann-modbus-rsp-4-full", &["17", "1", "0x000A"]),
        ],
        &[],
    );
}

#[test]
fn a_list_of_more_than_32_values_is_cut_with_an_ellipsis() {
    let mut response = vec![0x11, 0x03, 80];
    for i in 0..40_u16 {
        response.extend(i.to_be_bytes());
    }
    let got = read(&[0x11, 0x03, 0x00, 0x00, 0x00, 0x28], &response, &[]);
    let expected: String = (0..32_u16)
        .map(|i| format!("0x{i:04X}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(got[1].1[2], format!("{expected} …"));
    assert_eq!(got[1].1[1], "40");
}

#[test]
fn write_single_coil_and_register() {
    check(
        &[0x11, 0x05, 0x00, 0xAC, 0xFF, 0x00],
        &[0x11, 0x05, 0x00, 0xAC, 0xFF, 0x00],
        [
            ("ann-modbus-req-5-full", &["17", "172", "0xFF00"]),
            ("ann-modbus-rsp-5-full", &["17", "172", "0xFF00"]),
        ],
        &[],
    );
    check(
        &[0x11, 0x06, 0x00, 0x01, 0x00, 0x03],
        &[0x11, 0x06, 0x00, 0x01, 0x00, 0x03],
        [
            ("ann-modbus-req-6-full", &["17", "1", "0x0003"]),
            ("ann-modbus-rsp-6-full", &["17", "1", "0x0003"]),
        ],
        &[],
    );
    check(
        &[0x11, 0x06, 0x00, 0x01, 0x00, 0x03],
        &[0x11, 0x06, 0x00, 0x01, 0x00, 0x03],
        [
            ("ann-modbus-req-6-full", &["17", "1", "3"]),
            ("ann-modbus-rsp-6-full", &["17", "1", "3"]),
        ],
        &[("registers", Value::Choice("dec".into()))],
    );
}

#[test]
fn write_multiple_coils_and_registers() {
    check(
        &[0x11, 0x0F, 0x00, 0x13, 0x00, 0x0A, 0x02, 0xCD, 0x01],
        &[0x11, 0x0F, 0x00, 0x13, 0x00, 0x0A],
        [
            ("ann-modbus-req-15-full", &["17", "19", "10"]),
            ("ann-modbus-rsp-15-full", &["17", "19", "10"]),
        ],
        &[],
    );
    check(
        &[
            0x11, 0x10, 0x00, 0x01, 0x00, 0x02, 0x04, 0x00, 0x0A, 0x01, 0x02,
        ],
        &[0x11, 0x10, 0x00, 0x01, 0x00, 0x02],
        [
            ("ann-modbus-req-16-full", &["17", "1", "2"]),
            ("ann-modbus-rsp-16-full", &["17", "1", "2"]),
        ],
        &[],
    );
}

#[test]
fn mask_write_and_read_write_registers() {
    check(
        &[0x11, 0x16, 0x00, 0x04, 0x00, 0xF2, 0x00, 0x25],
        &[0x11, 0x16, 0x00, 0x04, 0x00, 0xF2, 0x00, 0x25],
        [
            ("ann-modbus-req-22-full", &["17", "4", "0x00F2/0x0025"]),
            ("ann-modbus-rsp-22-full", &["17", "4", "0x00F2/0x0025"]),
        ],
        &[],
    );
    check(
        &[
            0x11, 0x17, 0x00, 0x03, 0x00, 0x06, 0x00, 0x0E, 0x00, 0x03, 0x06, 0x00, 0xFF, 0x00,
            0xFF, 0x00, 0xFF,
        ],
        &[
            0x11, 0x17, 0x0C, 0x00, 0xFE, 0x0A, 0xCD, 0x00, 0x01, 0x00, 0x03, 0x00, 0x0D, 0x00,
            0xFF,
        ],
        [
            ("ann-modbus-req-23-full", &["17", "3+6", "14+3"]),
            (
                "ann-modbus-rsp-23-full",
                &["17", "6", "0x00FE 0x0ACD 0x0001 0x0003 0x000D 0x00FF"],
            ),
        ],
        &[],
    );
}

#[test]
fn read_device_identification() {
    check(
        &[0x11, 0x2B, 0x0E, 0x01, 0x00],
        &[
            0x11, 0x2B, 0x0E, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x05, b'H', b'e', b'l', b'l',
            b'o',
        ],
        [
            ("ann-modbus-req-43-full", &["17", "1", "0"]),
            ("ann-modbus-rsp-43-full", &["17", "1", "0x01"]),
        ],
        &[],
    );
}

#[test]
fn a_layout_a_function_breaks_is_flagged_and_an_unknown_function_is_not() {
    let wire = Wire::new(C);
    // Read holding registers whose count does not match the bytes that follow.
    let bad = with_crc(&[0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52]);
    let decoded = run(
        &[wire.bytes(&bad, 10_000)],
        &setup(&[("rx", 1)], &[]),
        60_000,
    );
    assert_eq!(decoded.events()[0].0.flags & BAD_LAYOUT, BAD_LAYOUT);
    // A function the table does not read: its number and its bytes, no error.
    let vendor = with_crc(&[0x11, 0x41, 0x01, 0x02, 0x03]);
    let decoded = run(&[wire.bytes(&vendor, 10_000)], &one(), 60_000);
    let block = &decoded.blocks()[0];
    assert!(!block.error);
    assert_eq!(
        block.text,
        Text::Message {
            key: "ann-modbus-fn-other-full",
            args: s(&["17", "0x41", "3"])
        }
    );
    let _ = (UNKNOWN_FUNCTION, two);
}
