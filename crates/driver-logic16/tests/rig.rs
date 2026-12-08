//! Opt-in tests with the real mcupro Logic16 clone wired to the Arduino Nano rig (spec 012, task
//! T032). Every capture goes through the provider of the real bus and the acquisition engine, so
//! the preparation of the board runs as in the application.
//!
//! They are ignored by default and never run in CI. To run them:
//!
//! ```text
//! LA_RIG_PORT=COM7 cargo test -p la-driver-logic16 --test rig -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Without `LA_RIG_PORT`, without the board, or without the `LA-RIG 2` sketch, each test prints
//! `SKIPPED: <reason>` and passes. Every test ends with `STOP` and the analyzer idle.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

#[path = "rig/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use la_devices::{
    Acquisition, AcquisitionOptions, DeviceConfig, DeviceId, DeviceOptions, DeviceProvider,
    DeviceRegistry, EndReason, RegistryConfig,
};

use support::patterns::{check_counter16, check_hold16, check_square16, check_walk16};
use support::{Guard, RECORD_VARIABLE, Rig, skip};

const MHZ: u64 = 1_000_000;
/// The step of the patterns: at 100 µs or less the Nano runs with interrupts off, and its loop
/// makes a step of about 113 µs, inside the tolerance of the checkers.
const STEP: u64 = 100;

/// Everything a rig test needs: the Nano, the registry over the real bus, the board's identity.
struct Fixture {
    guard: Guard,
    registry: DeviceRegistry,
    id: DeviceId,
}

impl Fixture {
    /// `None` after printing why the test is skipped.
    fn open() -> Option<Self> {
        let mut rig = match Rig::connect() {
            Ok(rig) => rig,
            Err(reason) => {
                skip(&reason);
                return None;
            }
        };
        // Start from silence: the analyzer sees no pattern until the test asks for one.
        if let Err(reason) = rig.expect_ok("STOP") {
            skip(&reason);
            return None;
        }
        if std::env::var(RECORD_VARIABLE).is_ok() {
            // The recording wrapper of the USB seam comes with task T028.
            println!("{RECORD_VARIABLE} is set, but this driver does not record yet (task T028)");
        }
        let registry = DeviceRegistry::new(RegistryConfig {
            scan_interval: Duration::from_millis(200),
            scan_timeout: Duration::from_secs(2),
        });
        registry.add_provider(la_driver_logic16::provider() as std::sync::Arc<dyn DeviceProvider>);
        // A board first seen in this run is prepared by the provider: allow for it.
        let started = Instant::now();
        let id = loop {
            if let Some(device) = registry
                .list()
                .into_iter()
                .find(|d| d.id.as_str().starts_with("logic16:"))
            {
                break device.id;
            }
            if started.elapsed() > Duration::from_secs(20) {
                skip("no mcupro Logic16 clone was found within 20 s");
                return None;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        Some(Self {
            guard: Guard { rig },
            registry,
            id,
        })
    }

    /// Captures `length` samples at `rate` with the channels of `mask` and returns one word a
    /// sample (bit `c` is channel `c`; channels that are not enabled are zero).
    fn capture(&self, mask: u16, rate: u64, length: u64) -> Result<Vec<u16>, String> {
        let config = DeviceConfig {
            enabled_channels: la_devices::ChannelSet::from_u32(u32::from(mask)),
            sample_rate_hz: rate,
            trigger: None,
            capture_length: Some(length),
            options: DeviceOptions::None,
            accept_budget_risk: false,
            pattern: None,
            pre_trigger_samples: 0,
            bursts: 0,
        };
        let preparing = |e: &la_core::Error| {
            e.code() == "logic16.preparing" || e.detail().contains("logic16.preparing")
        };
        // The board may still be preparing for a moment.
        let started = Instant::now();
        let acquisition: Acquisition = loop {
            match self.registry.start(
                &self.id,
                config.clone(),
                AcquisitionOptions {
                    channel_capacity: 100_000,
                    ..AcquisitionOptions::default()
                },
            ) {
                Ok(acquisition) => break acquisition,
                Err(error) if started.elapsed() < Duration::from_secs(20) && preparing(&error) => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => return Err(format!("start failed: {error}")),
            }
        };
        let result = acquisition
            .wait_timeout(Duration::from_secs(60))
            .ok_or("the capture did not end in 60 s")?;
        if result.end != EndReason::Completed {
            if result.error.as_ref().is_some_and(|e| preparing(e))
                && started.elapsed() < Duration::from_secs(20)
            {
                std::thread::sleep(Duration::from_millis(200));
                return self.capture(mask, rate, length);
            }
            return Err(format!("the capture ended with {result:?}"));
        }
        if result.lost_positions != 0 {
            return Err(format!(
                "{} samples were lost: {result:?}",
                result.lost_positions
            ));
        }
        let snapshot = acquisition.capture().snapshot();
        let length = usize::try_from(snapshot.length()).map_err(|e| e.to_string())?;
        let mut samples = vec![0_u16; length];
        for channel in 0..16_u8 {
            let mut level = snapshot.initial_high(channel).map_err(|e| e.to_string())?;
            let mut at = 0_usize;
            let edges = snapshot
                .transitions(channel, 0, length as u64)
                .map_err(|e| e.to_string())?;
            for edge in edges {
                let to = usize::try_from(edge.position).map_err(|e| e.to_string())?;
                if level {
                    for sample in &mut samples[at..to] {
                        *sample |= 1 << channel;
                    }
                }
                level = !level;
                at = to;
            }
            if level {
                for sample in &mut samples[at..] {
                    *sample |= 1 << channel;
                }
            }
        }
        Ok(samples)
    }

    fn command(&mut self, text: &str) {
        self.guard.rig.expect_ok(text).unwrap();
        // Let the pattern settle before the capture starts.
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn hold_on_each_of_the_sixteen_channels() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    for channel in 0..16_u16 {
        let value = 1_u16 << channel;
        fixture.command(&format!("HOLD16 {value:04X}"));
        let samples = fixture.capture(0xFFFF, MHZ, 2_000).unwrap();
        check_hold16(&samples, value, 0xFFFF)
            .unwrap_or_else(|m| panic!("input {} (channel {channel}): {m}", channel + 1));
    }
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn walk_at_one_megasample_shows_every_channel_in_order() {
    // The check of the bit and channel order (research open item 2).
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("WALK16 {STEP}"));
    let samples = fixture.capture(0xFFFF, MHZ, 40_000).unwrap();
    check_walk16(&samples, 0xFFFF, MHZ, STEP).unwrap();
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn counter_over_three_hundred_milliseconds_counts_up_without_skipping() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("COUNTER16 {STEP}"));
    let samples = fixture.capture(0xFFFF, MHZ, 300_000).unwrap();
    check_counter16(&samples, MHZ, STEP).unwrap();
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn square_wave_at_500_khz_toggles_all_channels_together() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("SQUARE16 {STEP}"));
    let samples = fixture.capture(0xFFFF, 500_000, 50_000).unwrap();
    check_square16(&samples, 0xFFFF, 500_000, STEP).unwrap();
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn the_lower_and_the_upper_eight_channels_alone() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("WALK16 {STEP}"));
    for mask in [0x00FF_u16, 0xFF00] {
        let samples = fixture.capture(mask, MHZ, 40_000).unwrap();
        check_walk16(&samples, mask, MHZ, STEP).unwrap_or_else(|m| panic!("{mask:#06x}: {m}"));
    }
    fixture.command("HOLD16 A5C3");
    for mask in [0x00FF_u16, 0xFF00] {
        let samples = fixture.capture(mask, MHZ, 2_000).unwrap();
        check_hold16(&samples, 0xA5C3, mask).unwrap_or_else(|m| panic!("{mask:#06x}: {m}"));
    }
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn every_second_channel_unpacks_with_gaps() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("WALK16 {STEP}"));
    for mask in [0x5555_u16, 0xAAAA] {
        let samples = fixture.capture(mask, MHZ, 40_000).unwrap();
        check_walk16(&samples, mask, MHZ, STEP).unwrap_or_else(|m| panic!("{mask:#06x}: {m}"));
    }
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn three_channels_at_5_mhz_and_at_100_mhz() {
    // The rig cannot make steps much shorter than 100 µs (its loop adds about 13 µs), so the fast
    // captures use the same step and see many samples per step.
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("WALK16 {STEP}"));
    let samples = fixture.capture(0x0007, 5 * MHZ, 200_000).unwrap();
    check_walk16(&samples, 0x0007, 5 * MHZ, STEP).unwrap();
    fixture.command(&format!("SQUARE16 {STEP}"));
    let samples = fixture.capture(0x0007, 100 * MHZ, 3_000_000).unwrap();
    check_square16(&samples, 0x0007, 100 * MHZ, STEP).unwrap();
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn sixteen_channels_at_16_mhz_hold_their_value() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    for value in [0xA5C3_u16, 0x5A3C] {
        fixture.command(&format!("HOLD16 {value:04X}"));
        let samples = fixture.capture(0xFFFF, 16 * MHZ, 1_000_000).unwrap();
        check_hold16(&samples, value, 0xFFFF).unwrap_or_else(|m| panic!("{value:04X}: {m}"));
    }
}

#[test]
#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]
fn two_captures_in_a_row_give_the_same_structure() {
    let Some(mut fixture) = Fixture::open() else {
        return;
    };
    fixture.command(&format!("WALK16 {STEP}"));
    for round in 0..2 {
        let samples = fixture.capture(0xFFFF, MHZ, 40_000).unwrap();
        check_walk16(&samples, 0xFFFF, MHZ, STEP)
            .unwrap_or_else(|m| panic!("capture {round}: {m}"));
    }
}
