//! The wire protocol of the board against `specs/012-driver-logic16-clone/contracts/usb-protocol.md`
//! (spec 012, task T005). Every expected value is written by hand from the contract.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_driver_logic16::protocol::{
    MAX_RATES, PRODUCT_ID, SAMPLE_RATES, VENDOR_ID, buffer_plan, channel_limit_ok, decrypt,
    encrypt, rate_setting, register0_supported, setup_commands, start_commands, stop_commands,
};

const MHZ: u64 = 1_000_000;

#[test]
fn the_identity_is_the_one_of_the_board() {
    assert_eq!((VENDOR_ID, PRODUCT_ID), (0x21a9, 0x1001));
}

#[test]
fn the_cipher_matches_the_vectors_of_the_contract() {
    assert_eq!(encrypt(&[0x7D, 0x55]), [0x61, 0xD4]);
    assert_eq!(encrypt(&[0x01]), [0xD5]);
    assert_eq!(encrypt(&[0x02]), [0xD8]);
    assert_eq!(encrypt(&[0x80, 0x01, 0x0F, 0x24]), [0x5A, 0x32, 0xF3, 0xCF]);
    assert_eq!(encrypt(&[0x81, 0x01, 0x00]), [0x55, 0xE0, 0xC4]);
    assert_eq!(decrypt(&[0x40]), [0xAA]);
    assert!(encrypt(&[]).is_empty());
}

#[test]
fn the_state_restarts_for_each_message() {
    assert_eq!(encrypt(&[0x01]), [0xD5]);
    assert_eq!(encrypt(&[0x01]), [0xD5]);
    assert_eq!(decrypt(&[0x40]), [0xAA]);
    assert_eq!(decrypt(&[0x40]), [0xAA]);
}

/// A fixed-seed linear congruential generator (Knuth's MMIX constants).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

#[test]
fn decrypt_undoes_encrypt_for_every_length_up_to_64() {
    let mut rng = Lcg(0x5eed);
    for _ in 0..10_000 {
        let len = (rng.next() % 65) as usize;
        let plain: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        let wire = encrypt(&plain);
        assert_eq!(wire.len(), plain.len());
        assert_eq!(decrypt(&wire), plain);
    }
}

#[test]
fn the_rate_table_equals_the_contract() {
    let table: [(u64, u8, u8); 16] = [
        (500_000, 0x00, 199),
        (MHZ, 0x00, 99),
        (2 * MHZ, 0x00, 49),
        (4 * MHZ, 0x00, 24),
        (5 * MHZ, 0x00, 19),
        (8 * MHZ, 0x04, 19),
        (10 * MHZ, 0x00, 9),
        (12_500_000, 0x00, 7),
        (16 * MHZ, 0x04, 9),
        (20 * MHZ, 0x00, 4),
        (25 * MHZ, 0x00, 3),
        (32 * MHZ, 0x04, 4),
        (40 * MHZ, 0x04, 3),
        (50 * MHZ, 0x00, 1),
        (80 * MHZ, 0x04, 1),
        (100 * MHZ, 0x00, 0),
    ];
    assert_eq!(SAMPLE_RATES, table.map(|(rate, _, _)| rate));
    for (rate, mode, divisor) in table {
        assert_eq!(rate_setting(rate).unwrap(), (mode, divisor), "{rate} Hz");
    }
}

#[test]
fn every_other_rate_is_an_error() {
    for rate in [0, 1, 499_999, 3 * MHZ, 60 * MHZ, 160 * MHZ, u64::MAX] {
        let error = rate_setting(rate).unwrap_err();
        assert_eq!(error.code(), "device.unsupported_sample_rate", "{rate} Hz");
    }
}

#[test]
fn the_setup_sequence_equals_the_contract() {
    let commands = setup_commands(16 * MHZ, 0xFFFF).unwrap();
    let expected: Vec<Vec<u8>> = vec![
        vec![0x02],
        vec![0x80, 0x01, 0x0F, 0x04],
        vec![0x80, 0x01, 0x04, 0x04],
        vec![0x80, 0x01, 0x0B, 0x09],
        vec![0x80, 0x01, 0x01, 0xFF],
        vec![0x80, 0x01, 0x06, 0xFF],
        vec![0x80, 0x01, 0x0F, 0x0C],
        vec![0x80, 0x01, 0x0F, 0x04],
    ];
    assert_eq!(commands, expected);
    let commands = setup_commands(100 * MHZ, 0x0007).unwrap();
    assert_eq!(commands[2], [0x80, 0x01, 0x04, 0x00]);
    assert_eq!(commands[3], [0x80, 0x01, 0x0B, 0x00]);
    assert_eq!(commands[4], [0x80, 0x01, 0x01, 0x07]);
    assert_eq!(commands[5], [0x80, 0x01, 0x06, 0x00]);
    assert!(setup_commands(3 * MHZ, 0x0001).is_err());
    assert!(setup_commands(MHZ, 0x0000).is_err(), "no channel enabled");
}

#[test]
fn start_and_stop_equal_the_contract() {
    assert_eq!(
        start_commands(),
        vec![vec![0x01], vec![0x80, 0x01, 0x0F, 0x24]]
    );
    assert_eq!(
        stop_commands(),
        vec![vec![0x02], vec![0x80, 0x01, 0x0F, 0x00]]
    );
}

#[test]
fn the_channel_limit_is_300_mhz_in_all() {
    assert!(channel_limit_ok(3, 100 * MHZ));
    assert!(!channel_limit_ok(4, 100 * MHZ));
    assert!(channel_limit_ok(7, 40 * MHZ));
    assert!(channel_limit_ok(16, 16 * MHZ));
    assert!(!channel_limit_ok(16, 20 * MHZ));
    assert!(!channel_limit_ok(0, MHZ));
    assert!(!channel_limit_ok(17, 500_000));
    assert!(!channel_limit_ok(usize::MAX, u64::MAX));
}

#[test]
fn the_highest_rates_follow_the_limit() {
    assert_eq!(
        MAX_RATES,
        [
            (3, 100 * MHZ),
            (6, 50 * MHZ),
            (7, 40 * MHZ),
            (9, 32 * MHZ),
            (12, 25 * MHZ),
            (15, 20 * MHZ),
            (16, 16 * MHZ),
        ]
    );
    let listed = [
        500_000,
        MHZ,
        2 * MHZ,
        4 * MHZ,
        5 * MHZ,
        8 * MHZ,
        10 * MHZ,
        12_500_000,
        16 * MHZ,
        20 * MHZ,
        25 * MHZ,
        32 * MHZ,
        40 * MHZ,
        50 * MHZ,
        80 * MHZ,
        100 * MHZ,
    ];
    for count in 1..=16_u64 {
        let mut highest = 0;
        for rate in listed {
            if count * rate <= 300 * MHZ && rate > highest {
                highest = rate;
            }
        }
        let from_table = MAX_RATES
            .iter()
            .find(|(up_to, _)| u64::from(*up_to) >= count)
            .map(|(_, rate)| *rate)
            .unwrap();
        assert_eq!(from_table, highest, "{count} channels");
    }
}

#[test]
fn register_0_tells_the_supported_board() {
    assert!(register0_supported(0x40));
    assert!(register0_supported(0x41));
    for value in [0x00, 0x42, 0xC0, 0xFF] {
        assert!(!register0_supported(value), "{value:#04x}");
    }
}

#[test]
fn the_buffers_hold_10_ms_and_500_ms_in_flight() {
    let plan = buffer_plan(3, 100 * MHZ).unwrap();
    assert_eq!((plan.size, plan.count), (375_296, 32));
    // 62,500 B/s: 10 ms is 625 bytes, rounded up to 1,024; 500 ms is 31,250 bytes, 30 buffers.
    let plan = buffer_plan(1, 500_000).unwrap();
    assert_eq!((plan.size, plan.count), (1_024, 30));
    for count in 1..=16 {
        for rate in SAMPLE_RATES {
            let plan = buffer_plan(count, rate).unwrap();
            assert_eq!(plan.size % 512, 0);
            assert!(plan.size >= 512);
            assert!((4..=32).contains(&plan.count), "{count} x {rate}");
        }
    }
    assert!(buffer_plan(1, 3 * MHZ).is_err());
    assert!(buffer_plan(0, MHZ).is_err());
    assert!(buffer_plan(17, MHZ).is_err());
}
