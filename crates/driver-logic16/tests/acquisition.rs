//! Captures from a ready board through the real acquisition engine (spec 012, user story 1,
//! task T014). The signals, the stream the board sends and the expected transitions are worked
//! out in the test, not by the code under test.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::time::{Duration, Instant};

use la_devices::{AcquisitionOptions, EndReason};
use la_driver_logic16::testing::{
    Capture, Request, StreamStep, steps_from_bytes, stream_from_samples,
};

use common::{
    assert_capture_equals, config, one_ready_board, options, outcome, registry_with, signal,
    wait_until,
};

const MHZ: u64 = 1_000_000;

/// The stream of `samples` for `mask` written by hand, independent of the double's packer:
/// per 16 samples one word per enabled channel, ascending, bit 15 the first sample.
fn hand_packed(samples: &[u16], mask: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    for round in samples.chunks(16) {
        for channel in 0..16 {
            if mask & (1 << channel) == 0 {
                continue;
            }
            let mut word = 0_u16;
            for (k, sample) in round.iter().enumerate() {
                if sample & (1 << channel) != 0 {
                    word |= 1 << (15 - k);
                }
            }
            bytes.push(word as u8);
            bytes.push((word >> 8) as u8);
        }
    }
    bytes
}

#[test]
fn the_hand_packed_stream_equals_the_one_of_the_double() {
    let samples = signal(4_096, 9, 7);
    for mask in [0xFFFF, 0x0007, 0x0202, 0x8001] {
        assert_eq!(
            hand_packed(&samples, mask),
            stream_from_samples(&samples, mask)
        );
    }
}

fn capture_equals_signal(mask: u16, rate: u64, length: usize, seed: u64) {
    let (usb, key, provider) = one_ready_board();
    let samples = signal(length, seed, 40);
    let bytes = hand_packed(&samples, mask);
    usb.script_capture(&key, Capture::stream(steps_from_bytes(&bytes, 16_384)));
    let registry = registry_with(provider, &key);
    let acquisition = registry
        .start(
            &key.device_id(),
            config(u32::from(mask), rate, Some(length as u64)),
            options(),
        )
        .unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    assert_eq!(result.delivered_samples, length as u64);
    assert_eq!(result.lost_positions, 0);
    assert!(result.capture_status.complete);
    assert_capture_equals(&acquisition, &samples, mask);
}

#[test]
fn sixteen_channels_at_1_mhz_are_stored_sample_for_sample() {
    capture_equals_signal(0xFFFF, MHZ, 100_000, 1);
}

#[test]
fn three_channels_at_100_mhz_are_stored_sample_for_sample() {
    capture_equals_signal(0x0007, 100 * MHZ, 100_000, 2);
}

#[test]
fn channels_that_are_not_enabled_are_zero() {
    // Channels 1 and 9 only; the signal has every bit moving.
    capture_equals_signal(0x0202, MHZ, 20_000, 3);
}

#[test]
fn the_commands_are_sent_in_the_order_of_the_contract() {
    let (usb, key, provider) = one_ready_board();
    let samples = signal(4_800, 4, 10);
    usb.script_capture(
        &key,
        Capture::stream(steps_from_bytes(&hand_packed(&samples, 0x0007), 1_024)),
    );
    let registry = registry_with(provider, &key);
    usb.clear_log();
    let acquisition = registry
        .start(
            &key.device_id(),
            config(0x0007, 100 * MHZ, Some(4_800)),
            options(),
        )
        .unwrap();
    assert_eq!(outcome(&acquisition).end, EndReason::Completed);
    // The stop commands follow the end of the capture: give the worker a moment.
    assert!(wait_until(Duration::from_secs(2), || usb
        .log()
        .contains(&Request::Close)));
    let log: Vec<Request> = usb
        .log()
        .into_iter()
        .filter(|r| !matches!(r, Request::List))
        .collect();
    let command = |plain: &[u8]| Request::Command(plain.to_vec(), 0);
    let expected_setup = [
        command(&[0x02]),
        command(&[0x80, 0x01, 0x0F, 0x04]),
        command(&[0x80, 0x01, 0x04, 0x00]),
        command(&[0x80, 0x01, 0x0B, 0x00]),
        command(&[0x80, 0x01, 0x01, 0x07]),
        command(&[0x80, 0x01, 0x06, 0x00]),
        command(&[0x80, 0x01, 0x0F, 0x0C]),
        command(&[0x80, 0x01, 0x0F, 0x04]),
    ];
    let first = log
        .iter()
        .position(|r| *r == expected_setup[0])
        .unwrap_or_else(|| panic!("no abort: {log:?}"));
    assert_eq!(&log[first..first + 8], &expected_setup, "{log:?}");
    let rest = &log[first + 8..];
    assert!(matches!(rest[0], Request::OpenStream(_)), "{log:?}");
    assert_eq!(rest[1], Request::SubmitAll, "transfers before the start");
    assert_eq!(rest[2], command(&[0x01]));
    assert_eq!(rest[3], command(&[0x80, 0x01, 0x0F, 0x24]));
    let tail: Vec<&Request> = log.iter().rev().take(3).collect();
    assert_eq!(*tail[0], Request::Close, "{log:?}");
    assert_eq!(*tail[1], command(&[0x80, 0x01, 0x0F, 0x00]));
    assert_eq!(*tail[2], command(&[0x02]));
}

#[test]
fn a_set_length_that_ends_mid_round_truncates_and_finishes() {
    let (usb, key, provider) = one_ready_board();
    let samples = signal(16_000, 5, 25);
    usb.script_capture(
        &key,
        Capture::stream(steps_from_bytes(&hand_packed(&samples, 0xFFFF), 4_096)),
    );
    let registry = registry_with(provider, &key);
    // 10,007 is seven samples into a round.
    let acquisition = registry
        .start(
            &key.device_id(),
            config(0xFFFF, MHZ, Some(10_007)),
            options(),
        )
        .unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    assert_eq!(result.delivered_samples, 10_007);
    assert_capture_equals(&acquisition, &samples[..10_007], 0xFFFF);
}

#[test]
fn an_open_ended_capture_stops_promptly_and_a_second_one_works() {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(
        &key,
        Capture::endless(hand_packed(&signal(4_096, 6, 9), 0xFFFF)),
    );
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let acquisition = registry
        .start(
            &id,
            config(0xFFFF, MHZ, None),
            AcquisitionOptions::default(),
        )
        .unwrap();
    assert!(wait_until(Duration::from_secs(10), || acquisition
        .progress()
        .samples_captured
        >= 50_000));
    let asked = Instant::now();
    acquisition.stop();
    let result = outcome(&acquisition);
    // The contract gives 100 ms; the margin is for a loaded machine.
    assert!(
        asked.elapsed() < Duration::from_millis(250),
        "stop took {:?}",
        asked.elapsed()
    );
    assert_eq!(result.end, EndReason::Stopped, "{result:?}");
    assert!(result.delivered_samples >= 50_000);
    let written = usb.written();
    assert_eq!(
        &written[written.len() - 2..],
        &[vec![0x02], vec![0x80, 0x01, 0x0F, 0x00]]
    );

    let samples = signal(3_200, 7, 11);
    usb.script_capture(
        &key,
        Capture::stream(steps_from_bytes(&hand_packed(&samples, 0x00FF), 512)),
    );
    let second = registry
        .start(&id, config(0x00FF, 2 * MHZ, Some(3_200)), options())
        .unwrap();
    assert_eq!(outcome(&second).end, EndReason::Completed);
    assert_capture_equals(&second, &samples, 0x00FF);
}

#[test]
fn a_second_start_while_capturing_is_refused_and_stopping_twice_is_harmless() {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(
        &key,
        Capture::endless(hand_packed(&signal(4_096, 6, 9), 0xFFFF)),
    );
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let first = registry
        .start(&id, config(0xFFFF, MHZ, None), options())
        .unwrap();
    assert!(wait_until(Duration::from_secs(10), || first
        .progress()
        .samples_captured
        > 0));
    let commands_before = usb.written().len();
    let error = registry
        .start(&id, config(0x0007, MHZ, Some(1_000)), options())
        .err()
        .unwrap();
    assert_eq!(error.code(), "device.busy");
    assert_eq!(
        usb.written().len(),
        commands_before,
        "a refused start sends nothing to the board"
    );
    first.stop();
    first.stop();
    assert_eq!(outcome(&first).end, EndReason::Stopped);
    first.stop();
    let stops = usb
        .written()
        .iter()
        .filter(|command| command.as_slice() == [0x02])
        .count();
    // One `02` before the setup of the capture and one to stop it; repeated stops add none.
    assert_eq!(stops, 2, "{:?}", usb.written());
}

#[test]
fn a_configuration_the_core_rejects_never_reaches_the_board() {
    let (usb, key, provider) = one_ready_board();
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    usb.clear_log();
    let cases = [
        (
            config(0x000F, 100 * MHZ, Some(1_000)),
            "device.unsupported_sample_rate",
        ),
        (
            config(0xFFFF, 20 * MHZ, Some(1_000)),
            "device.unsupported_sample_rate",
        ),
        (
            config(0x0001, 17 * MHZ, Some(1_000)),
            "device.unsupported_sample_rate",
        ),
        (config(1 << 16, MHZ, Some(1_000)), "device.invalid_channel"),
        (config(0, MHZ, Some(1_000)), "device.invalid_channel"),
    ];
    for (index, (cfg, code)) in cases.into_iter().enumerate() {
        let error = registry.start(&id, cfg, options()).err().unwrap();
        assert_eq!(error.code(), code, "case {index}");
        if index == 0 {
            // The text says what makes it valid: a rate up to 50 MHz, or fewer channels.
            let detail = error.detail();
            assert!(detail.contains("50000000"), "{detail}");
            assert!(detail.contains("fewer channels"), "{detail}");
        }
    }
    let sent = usb.log().into_iter().any(|r| {
        matches!(
            r,
            Request::Open(_)
                | Request::OpenStream(_)
                | Request::SubmitAll
                | Request::Command(..)
                | Request::ControlOut(..)
        )
    });
    assert!(!sent, "nothing may be sent to the board: {:?}", usb.log());
}

#[test]
fn a_capture_is_not_simulated_and_records_the_device_and_the_rate() {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(
        &key,
        Capture::stream(vec![StreamStep::Data(vec![0x55; 2 * 16 * 125])]),
    );
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let acquisition = registry
        .start(&id, config(0xFFFF, 16 * MHZ, Some(2_000)), options())
        .unwrap();
    assert_eq!(outcome(&acquisition).end, EndReason::Completed);
    let description = acquisition.description();
    assert!(!description.simulated());
    assert_eq!(description.device_id(), &id);
    assert_eq!(description.device_name(), "mcupro Logic16 clone");
    assert_eq!(description.sample_rate_hz(), 16 * MHZ);
    assert_eq!(description.requested_sample_rate_hz(), 16 * MHZ);
    assert_eq!(description.channels(), 16);
}

#[test]
fn every_listed_rate_starts_a_capture_with_its_own_setting() {
    use la_driver_logic16::protocol::{SAMPLE_RATES, rate_setting};
    let (usb, key, provider) = one_ready_board();
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    for rate in SAMPLE_RATES {
        usb.clear_log();
        usb.script_capture(&key, Capture::stream(vec![StreamStep::Data(vec![1; 64])]));
        let acquisition = registry
            .start(&id, config(0x0001, rate, Some(64)), options())
            .unwrap();
        assert_eq!(
            outcome(&acquisition).end,
            EndReason::Completed,
            "rate {rate}"
        );
        let (mode, divisor) = rate_setting(rate).unwrap();
        let written = usb.written();
        assert!(
            written.contains(&vec![0x80, 0x01, 0x04, mode])
                && written.contains(&vec![0x80, 0x01, 0x0B, divisor]),
            "rate {rate}: {written:?}"
        );
    }
}
