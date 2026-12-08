//! Unpacking the stream against the data model of `specs/012-driver-logic16-clone/data-model.md`
//! (spec 012, task T006): one word per enabled channel in ascending order, bit 15 first.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_driver_logic16::unpack::Unpacker;

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn unpack(mask: u16, bytes: &[u8]) -> Vec<u32> {
    let mut unpacker = Unpacker::new(mask);
    let mut out = Vec::new();
    let n = unpacker.push(bytes, &mut out).unwrap();
    assert_eq!(n, out.len());
    out
}

#[test]
fn one_channel_gives_16_samples_bit_15_first() {
    let out = unpack(0x0001, &[0x01, 0x80]);
    let bits: Vec<u32> = out.iter().map(|s| s & 1).collect();
    let mut expected = vec![0; 16];
    expected[0] = 1;
    expected[15] = 1;
    assert_eq!(bits, expected);
    assert!(out.iter().all(|s| s & !1 == 0));
}

#[test]
fn two_channels_take_turns_in_ascending_order() {
    // Channel 0 is high in the first sample only, channel 5 in the last only.
    let out = unpack(0b10_0001, &words(&[0x8000, 0x0001]));
    assert_eq!(out.len(), 16);
    assert_eq!(out[0], 1);
    assert_eq!(out[15], 1 << 5);
    assert!(out[1..15].iter().all(|s| *s == 0));
}

#[test]
fn sixteen_channels_walk_across_a_round() {
    let round: Vec<u16> = (0..16).map(|i| 1 << (15 - i)).collect();
    let out = unpack(0xFFFF, &words(&round));
    let expected: Vec<u32> = (0..16).map(|k| 1 << k).collect();
    assert_eq!(out, expected);
}

#[test]
fn disabled_channels_are_zero() {
    let mask = (1 << 3) | (1 << 8) | (1 << 15);
    let out = unpack(mask, &words(&[0xFFFF, 0xFFFF, 0xFFFF]));
    assert_eq!(out.len(), 16);
    assert!(out.iter().all(|s| *s == u32::from(mask)));
}

#[test]
fn a_round_split_across_transfers_gives_the_same_samples() {
    for mask in [0xFFFF_u16, 0b111, 0x8421] {
        let n = mask.count_ones() as usize;
        let round: Vec<u16> = (0..n as u16)
            .map(|i| 0x1234_u16.rotate_left(u32::from(i)))
            .collect();
        let bytes = words(&round);
        let whole = unpack(mask, &bytes);
        // A transfer is a whole number of words (an odd length is an error), so a round can be
        // split at every word border inside it.
        for at in (2..2 * n).step_by(2) {
            let mut unpacker = Unpacker::new(mask);
            let mut out = Vec::new();
            assert_eq!(unpacker.push(&bytes[..at], &mut out).unwrap(), 0);
            assert_eq!(unpacker.push(&bytes[at..], &mut out).unwrap(), 16);
            assert_eq!(out, whole, "mask {mask:#06x} split at {at}");
        }
    }
}

#[test]
fn three_rounds_in_one_transfer_give_48_samples() {
    let out = unpack(0b11, &words(&[0xFFFF, 0, 0, 0xFFFF, 0xAAAA, 0x5555]));
    assert_eq!(out.len(), 48);
    assert!(out[..16].iter().all(|s| *s == 1));
    assert!(out[16..32].iter().all(|s| *s == 2));
    assert!(out[32..].iter().step_by(2).all(|s| *s == 1));
    assert!(out[33..].iter().step_by(2).all(|s| *s == 2));
}

#[test]
fn an_odd_transfer_is_a_transport_error_with_its_length() {
    let mut unpacker = Unpacker::new(0xFFFF);
    let mut out = Vec::new();
    let error = unpacker.push(&[0; 513], &mut out).unwrap_err();
    assert_eq!(error.code(), "device.transport");
    assert!(error.detail().contains("513"), "{}", error.detail());
    assert!(out.is_empty());
}

#[test]
fn an_empty_transfer_yields_nothing() {
    assert!(unpack(0xFFFF, &[]).is_empty());
}

#[test]
fn no_enabled_channel_yields_nothing() {
    assert!(unpack(0, &words(&[0xFFFF; 8])).is_empty());
}

#[test]
fn random_streams_never_panic_and_give_whole_rounds() {
    let mut state = 0x1u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state >> 33
    };
    for _ in 0..10_000 {
        let mask = next() as u16;
        let len = (next() % 2_048) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        let mut unpacker = Unpacker::new(mask);
        let mut out = Vec::new();
        match unpacker.push(&bytes, &mut out) {
            Ok(n) => {
                assert_eq!(len % 2, 0);
                let enabled = mask.count_ones() as usize;
                let expected = if enabled == 0 {
                    0
                } else {
                    16 * (len / (2 * enabled))
                };
                assert_eq!(n, expected);
                assert_eq!(out.len(), expected);
                assert!(out.iter().all(|s| s & !u32::from(mask) == 0));
            }
            Err(error) => {
                assert_eq!(len % 2, 1);
                assert_eq!(error.code(), "device.transport");
            }
        }
    }
}
