//! Data from the board that is wrong never panics and is typed (spec 012, user story 3, task
//! T023). The expected samples are the ones the test packed, not values from the code under test.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use la_core::Error;
use la_devices::{DeviceProvider, EndReason};
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::protocol::{HANDSHAKE, PRODUCT_ID, REG_ID, VENDOR_ID, read_register};
use la_driver_logic16::testing::{
    BoardSpec, Capture, Fail, RecordedUsb, Request, StreamStep, stream_from_samples,
};
use la_driver_logic16::unpack::Unpacker;
use la_driver_logic16::usb::{BoardKey, UsbInfo};

use common::{config, one_ready_board, options, outcome, registry_with, signal, wait_until};

/// A deterministic generator written here (the same LCG as the other tests).
fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

/// A blank board at `spec`, changed by `script` before it is first seen, and the provider.
fn fresh(
    spec: BoardSpec,
    script: impl FnOnce(&RecordedUsb, &BoardKey),
) -> (RecordedUsb, Arc<Logic16Provider>) {
    let usb = RecordedUsb::new();
    let key = spec.key.clone();
    usb.plug(spec);
    script(&usb, &key);
    let provider = Arc::new(Logic16Provider::with_backend(
        Arc::new(usb.clone()),
        usb.timer(),
    ));
    (usb, provider)
}

/// Scans until `open` gives something other than `logic16.preparing`; that result.
fn prepared(provider: &Logic16Provider, key: &BoardKey) -> Result<(), Error> {
    let id = key.device_id();
    let mut last = None;
    let done = wait_until(Duration::from_secs(10), || {
        provider.scan().unwrap();
        match provider.open(&id) {
            Ok(_) => {
                last = Some(Ok(()));
                true
            }
            Err(error) if error.code() == "logic16.preparing" => false,
            Err(error) => {
                last = Some(Err(error));
                true
            }
        }
    });
    assert!(done, "the preparation never ended");
    last.unwrap()
}

#[test]
fn handshake_replies_of_every_wrong_length_are_no_answer() {
    for length in [0_usize, 2, 3, 63, 64, 512, 4_096] {
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        let (_usb, provider) = fresh(spec, |usb, key| {
            usb.set_handshake_reply(key, &vec![0xAA; length]);
        });
        let error = prepared(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.no_answer", "{length} bytes: {error}");
    }
}

#[test]
fn register_0_replies_of_every_wrong_length_are_no_answer() {
    for length in [0_usize, 2, 3, 64, 4_096] {
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        let (usb, provider) = fresh(spec, |usb, key| {
            usb.set_reply(key, &read_register(REG_ID), &vec![0x41; length]);
        });
        let error = prepared(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.no_answer", "{length} bytes: {error}");
        let reads = usb
            .written()
            .iter()
            .filter(|c| **c == read_register(REG_ID))
            .count();
        assert_eq!(reads, 3, "{length} bytes: register 0 is read three times");
    }
}

#[test]
fn a_handshake_reply_that_is_not_aa_is_no_answer() {
    for reply in [[0x00_u8], [0xAB], [0x55], [0xFF]] {
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        let (_usb, provider) = fresh(spec, |usb, key| usb.set_reply(key, &HANDSHAKE, &reply));
        let error = prepared(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.no_answer", "{reply:02x?}");
    }
}

#[test]
fn strange_strings_and_a_deep_port_chain_are_listed_and_prepared() {
    let huge = "x".repeat(100_000);
    let odd = "\u{fffd}\u{0}\u{202e}Logic 16";
    let spec = BoardSpec::blank("é\u{0}", &[255_u8; 255]);
    let key = spec.key.clone();
    let (_usb, provider) = fresh(spec, |usb, key| {
        usb.set_strings(key, Some(&huge), Some(odd));
        usb.set_driver(key, Some(&huge));
    });
    prepared(&provider, &key).unwrap();
    let listed = provider.scan().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, key.device_id());
    assert_eq!(
        listed[0].name, "mcupro Logic16 clone",
        "the strings never reach the name"
    );
}

#[test]
fn devices_with_other_identities_are_never_touched() {
    for (vendor_id, product_id) in [
        (u16::MAX, u16::MAX),
        (VENDOR_ID, u16::MAX),
        (u16::MAX, PRODUCT_ID),
        (0, 0),
    ] {
        let spec = BoardSpec {
            vendor_id,
            product_id,
            ..BoardSpec::blank("001", &[1])
        };
        let (usb, provider) = fresh(spec, |_, _| {});
        for _ in 0..3 {
            assert!(provider.scan().unwrap().is_empty());
        }
        assert!(
            usb.log().iter().all(|r| matches!(r, Request::List)),
            "{vendor_id:04x}:{product_id:04x}: {:?}",
            usb.log()
        );
    }
    let info = UsbInfo {
        key: BoardKey::new("é\u{0}", vec![255_u8; 255]),
        vendor_id: u16::MAX,
        product_id: u16::MAX,
        manufacturer: Some("x".repeat(100_000)),
        product: Some("\u{fffd}".to_owned()),
        address: 255,
        driver: None,
    };
    assert!(!info.is_logic16());
    let _ = info.key.device_id();
}

#[test]
fn completions_of_every_size_are_stored_sample_for_sample() {
    // Sixteen channels at 1 MHz: a round is 32 bytes. The completions split rounds anywhere on a
    // word, and one is far longer than any buffer of the plan.
    let samples = signal(20_000, 41, 25);
    let bytes = stream_from_samples(&samples, 0xFFFF);
    let mut steps = Vec::new();
    let mut at = 0;
    for size in [0_usize, 2, 30, 34, 512, 4_098, 300_000] {
        let end = (at + size).min(bytes.len());
        steps.push(if end == at {
            StreamStep::Empty
        } else {
            StreamStep::Data(bytes[at..end].to_vec())
        });
        at = end;
    }
    if at < bytes.len() {
        steps.push(StreamStep::Data(bytes[at..].to_vec()));
    }
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(&key, Capture::stream(steps));
    let registry = registry_with(provider, &key);
    let acquisition = registry
        .start(
            &key.device_id(),
            config(0xFFFF, 1_000_000, Some(20_000)),
            options(),
        )
        .unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    common::assert_capture_equals(&acquisition, &samples, 0xFFFF);
}

#[test]
fn ten_thousand_random_chunk_sequences_unpack_to_the_packed_samples() {
    let mut state = 0x1016_u64;
    for case in 0..10_000 {
        let mask = (lcg(&mut state) as u16) | 1;
        let rounds = (lcg(&mut state) % 20) as usize;
        let samples: Vec<u16> = (0..rounds * 16).map(|_| lcg(&mut state) as u16).collect();
        let bytes = stream_from_samples(&samples, mask);
        let mut unpacker = Unpacker::new(mask);
        let mut out = vec![0xDEAD_BEEF_u32]; // what was there before stays
        let mut at = 0;
        while at < bytes.len() {
            let size = (lcg(&mut state) % 70) as usize;
            if size % 2 == 1 {
                // A completion of odd length is refused whole and changes nothing.
                let junk: Vec<u8> = (0..size).map(|_| lcg(&mut state) as u8).collect();
                let before = out.len();
                let error = unpacker.push(&junk, &mut out).unwrap_err();
                assert_eq!(error.code(), "device.transport", "case {case}");
                assert_eq!(out.len(), before, "case {case}");
                continue;
            }
            let end = (at + size).min(bytes.len());
            unpacker.push(&bytes[at..end], &mut out).unwrap();
            at = end;
        }
        assert_eq!(out[0], 0xDEAD_BEEF, "case {case}");
        let expected: Vec<u32> = samples.iter().map(|s| u32::from(s & mask)).collect();
        assert_eq!(
            &out[1..],
            expected.as_slice(),
            "case {case}, mask {mask:#06x}"
        );
    }
}

#[test]
fn random_streams_through_the_engine_end_typed_and_the_books_balance() {
    let (usb, key, provider) = one_ready_board();
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let mut state = 0xBAD_u64;
    for case in 0..200 {
        let mut steps = Vec::new();
        for _ in 0..(lcg(&mut state) % 12) {
            steps.push(match lcg(&mut state) % 10 {
                0 => StreamStep::Empty,
                1 => StreamStep::Timeout,
                2 => StreamStep::Fail(Fail::Transport),
                3 => StreamStep::Data(vec![0; 2 * (1 + lcg(&mut state) % 50) as usize]),
                4 => StreamStep::Data(vec![7; (lcg(&mut state) % 9) as usize * 2 + 1]),
                _ => StreamStep::Data(
                    (0..(lcg(&mut state) % 600) as usize * 2)
                        .map(|_| lcg(&mut state) as u8)
                        .collect(),
                ),
            });
        }
        usb.script_capture(&key, Capture::stream(steps));
        let requested = 1 + lcg(&mut state) % 3_000;
        let acquisition = registry
            .start(&id, config(0x0007, 1_000_000, Some(requested)), options())
            .unwrap();
        let result = outcome(&acquisition);
        match result.end {
            EndReason::Completed => assert_eq!(result.delivered_samples, requested, "case {case}"),
            EndReason::Failed => {
                let code = result.error.as_ref().unwrap().code();
                assert!(code.starts_with("device."), "case {case}: {code}");
                assert!(
                    result.delivered_samples + result.lost_positions <= requested,
                    "case {case}: {result:?}"
                );
            }
            other => panic!("case {case}: {other:?}"),
        }
    }
}
