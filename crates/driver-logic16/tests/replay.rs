//! Each file of `tests/recordings/` replays against the driver and gives the outcome its
//! `expect` line names (spec 012, user story 4, task T026).
//!
//! The files are written by hand from the USB contract (their headers say so). The `expect` line
//! is a few words: `[prepared] completed N`, `failed CODE received R requested L` or
//! `open CODE [driver]`, with `rate R`, `mask M` (hex) and `signal counter` as options. Every
//! `cmd` line of a file is a command the driver must send, in the order of the file.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use la_core::Error;
use la_devices::{Acquisition, DeviceProvider, DeviceRegistry, EndReason};
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::recording::{Recording, bytes_to_hex};
use la_driver_logic16::testing::RecordedUsb;
use la_driver_logic16::usb::BoardKey;

use common::{assert_capture_equals, config, options, outcome, registry_with, wait_until};

fn files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "rec"))
        .collect();
    files.sort();
    files
}

/// The word after `name` in the expectation.
fn word_after<'a>(words: &[&'a str], name: &str) -> Option<&'a str> {
    let at = words.iter().position(|w| *w == name)?;
    words.get(at + 1).copied()
}

fn number_after(words: &[&str], name: &str) -> Option<u64> {
    word_after(words, name)?.parse().ok()
}

/// Whether `wanted` appears in `sent` in order (other commands may come between).
fn in_order(wanted: &[Vec<u8>], sent: &[Vec<u8>]) -> Result<(), String> {
    let mut sent = sent.iter();
    for (index, command) in wanted.iter().enumerate() {
        if !sent.any(|s| s == command) {
            return Err(format!(
                "command {index} of the file, {}, was not sent (in this order)",
                bytes_to_hex(command)
            ));
        }
    }
    Ok(())
}

fn driver_code(error: &Error) -> String {
    if error.code() == "device.driver_error" {
        if let Some(code) = error.detail().split('`').nth(1) {
            return code.to_owned();
        }
    }
    error.code().to_owned()
}

/// Starts a capture, waiting while the board is still being prepared.
fn start(
    registry: &DeviceRegistry,
    key: &BoardKey,
    mask: u16,
    rate: u64,
    length: u64,
) -> Acquisition {
    let started = Instant::now();
    loop {
        match registry.start(
            &key.device_id(),
            config(u32::from(mask), rate, Some(length)),
            options(),
        ) {
            Err(error)
                if started.elapsed() < Duration::from_secs(10)
                    && driver_code(&error) == "logic16.preparing" =>
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            other => return other.unwrap(),
        }
    }
}

fn replay(path: &PathBuf) {
    let label = path.file_name().unwrap().to_string_lossy().into_owned();
    let recording = Recording::parse(&std::fs::read(path).unwrap()).unwrap();
    assert!(
        recording.origin.contains("hand-written") || recording.origin.contains("recorded"),
        "{label}: the header must say where the file came from"
    );
    let expectations = recording.expectations();
    assert_eq!(expectations.len(), 1, "{label}: one expect line");
    let words: Vec<&str> = expectations[0].split_whitespace().collect();
    let usb = RecordedUsb::new();
    let key = BoardKey::new("001", [1]);
    recording.apply(&usb, &key);
    let provider = Arc::new(Logic16Provider::with_backend(
        Arc::new(usb.clone()),
        usb.timer(),
    ));
    let id = key.device_id();
    if words[0] == "open" {
        // Every board is prepared first; the refusal comes through `open` once it is over.
        let mut result = None;
        assert!(wait_until(Duration::from_secs(10), || {
            provider.scan().unwrap();
            match provider.open(&id) {
                Err(error) if error.code() == "logic16.preparing" => false,
                other => {
                    result = Some(other.map(|_| ()));
                    true
                }
            }
        }));
        let Some(Err(error)) = result else {
            panic!("{label}: opening must fail");
        };
        assert_eq!(error.code(), words[1], "{label}: {error}");
        if let Some(driver) = words.get(2) {
            assert!(
                error.detail().contains(driver),
                "{label}: {}",
                error.detail()
            );
        }
        in_order(&recording.commands(), &usb.written()).unwrap_or_else(|m| panic!("{label}: {m}"));
        return;
    }
    let rate = number_after(&words, "rate").unwrap_or(1_000_000);
    let mask = word_after(&words, "mask").map_or(0xFFFF, |m| u16::from_str_radix(m, 16).unwrap());
    let registry = registry_with(provider, &key);
    let words: Vec<&str> = if words[0] == "prepared" {
        words[1..].to_vec()
    } else {
        words
    };
    match words[0] {
        "completed" => {
            let length: u64 = words[1].parse().unwrap();
            let acquisition = start(&registry, &key, mask, rate, length);
            let result = outcome(&acquisition);
            assert_eq!(result.end, EndReason::Completed, "{label}: {result:?}");
            assert_eq!(result.delivered_samples, length, "{label}");
            assert_eq!(result.lost_positions, 0, "{label}");
            assert_eq!(acquisition.description().sample_rate_hz(), rate, "{label}");
            if words.contains(&"counter") {
                let signal: Vec<u16> = (0..length).map(|i| (i % 65_536) as u16).collect();
                assert_capture_equals(&acquisition, &signal, mask);
            }
        }
        "failed" => {
            let received = number_after(&words, "received").unwrap();
            let requested = number_after(&words, "requested").unwrap();
            let acquisition = start(&registry, &key, mask, rate, requested);
            let result = outcome(&acquisition);
            assert_eq!(result.end, EndReason::Failed, "{label}: {result:?}");
            let code = driver_code(result.error.as_ref().unwrap());
            assert_eq!(code, words[1], "{label}");
            assert_eq!(result.delivered_samples, received, "{label}");
            if words[1] == "logic16.stream_stopped" {
                assert_eq!(result.lost_positions, requested - received, "{label}");
                assert_eq!(result.positions, requested, "{label}: the books balance");
            } else {
                assert_eq!(result.lost_positions, 0, "{label}");
            }
            assert!(result.capture_status.interrupted, "{label}");
        }
        other => panic!("{label}: unknown expectation `{other}`"),
    }
    assert!(
        usb.downloads() >= 1,
        "{label}: the board must have been downloaded to"
    );
    in_order(&recording.commands(), &usb.written()).unwrap_or_else(|m| panic!("{label}: {m}"));
}

#[test]
fn the_scenarios_are_present() {
    let names: Vec<String> = files()
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    for wanted in [
        "ready-16x1mhz.rec",
        "blank-prepared.rec",
        "three-100mhz.rec",
        "stream-stops.rec",
        "unplug-mid-stream.rec",
        "unsupported-board.rec",
        "no-winusb.rec",
        "held-board.rec",
    ] {
        assert!(
            names.iter().any(|n| n == wanted),
            "{wanted} is missing: {names:?}"
        );
    }
}

#[test]
fn every_recording_replays_to_the_outcome_its_header_names() {
    for path in files() {
        replay(&path);
    }
}

#[test]
fn a_command_out_of_order_is_found() {
    let sent = vec![vec![1], vec![2], vec![3]];
    assert!(in_order(&[vec![1], vec![3]], &sent).is_ok());
    assert!(in_order(&[vec![3], vec![1]], &sent).is_err());
    assert!(in_order(&[vec![4]], &sent).is_err());
}
