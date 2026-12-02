//! The check value of Modbus RTU (spec 021, research R16): the published examples.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::decoders::modbus::crc::{crc_bytes, crc16};

#[test]
fn the_published_frames_have_their_check_values() {
    // Read holding registers, slave 17, 3 registers from 107 (the Modbus guide's example).
    assert_eq!(
        crc_bytes(&[0x11, 0x03, 0x00, 0x6B, 0x00, 0x03]),
        [0x76, 0x87]
    );
    // Its answer.
    assert_eq!(
        crc_bytes(&[0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52, 0x43, 0x40]),
        [0x49, 0xAD]
    );
    assert_eq!(crc_bytes(&[0x01, 0x04, 0x02, 0xFF, 0xFF]), [0xB8, 0x80]);
}

#[test]
fn the_empty_message_and_the_check_string() {
    assert_eq!(crc16(&[]), 0xFFFF);
    assert_eq!(crc16(b"123456789"), 0x4B37);
}

#[test]
fn appending_the_check_low_byte_first_makes_the_check_of_the_whole_zero() {
    for seed in 0..200_u32 {
        let body: Vec<u8> = (0..(seed % 40) + 1)
            .map(|i| (seed.wrapping_mul(31).wrapping_add(i * 17) >> 2) as u8)
            .collect();
        let mut whole = body.clone();
        whole.extend(crc_bytes(&body));
        assert_eq!(crc16(&whole), 0, "{body:?}");
    }
}

#[test]
fn a_flipped_bit_changes_the_check() {
    let body = [0x11, 0x03, 0x00, 0x6B, 0x00, 0x03];
    let good = crc16(&body);
    for byte in 0..body.len() {
        for bit in 0..8 {
            let mut bad = body;
            bad[byte] ^= 1 << bit;
            assert_ne!(crc16(&bad), good);
        }
    }
}
