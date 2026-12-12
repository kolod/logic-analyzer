//! Helpers shared by the integration tests (not a test target itself).
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use la_devices::{
    Acquisition, AcquisitionOptions, AcquisitionOutcome, DeviceConfig, DeviceOptions,
    DeviceProvider, DeviceRegistry, RegistryConfig,
};
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::testing::{BoardSpec, RecordedUsb};
use la_driver_logic16::usb::BoardKey;

/// Polls `condition` every millisecond until it holds or `timeout` passes.
pub fn wait_until(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    condition()
}

/// Scans until the board at `key` has been prepared (it opens), then forgets the log.
pub fn prepare(usb: &RecordedUsb, provider: &Logic16Provider, key: &BoardKey) {
    let id = key.device_id();
    let ready = wait_until(Duration::from_secs(10), || {
        provider.scan().unwrap();
        provider.open(&id).is_ok()
    });
    assert!(ready, "the board was not prepared: {:?}", usb.log());
    usb.clear_log();
}

/// A bus with one board at `001` port 1, prepared through the script, and the provider over it.
pub fn one_ready_board() -> (RecordedUsb, BoardKey, Arc<Logic16Provider>) {
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec);
    let provider = Arc::new(Logic16Provider::with_backend(
        Arc::new(usb.clone()),
        usb.timer(),
    ));
    prepare(&usb, &provider, &key);
    (usb, key, provider)
}

/// A registry that scans quickly, with `provider` added, once its board is listed.
pub fn registry_with(provider: Arc<Logic16Provider>, key: &BoardKey) -> DeviceRegistry {
    let registry = DeviceRegistry::new(RegistryConfig {
        scan_interval: Duration::from_millis(10),
        scan_timeout: Duration::from_millis(500),
    });
    registry.add_provider(provider);
    let id = key.device_id();
    assert!(wait_until(Duration::from_secs(5), || registry
        .describe(&id)
        .is_some()));
    registry
}

/// A configuration for the board: the mask, the rate, the length (none: until stopped).
pub fn config(mask: u32, rate: u64, length: Option<u64>) -> DeviceConfig {
    DeviceConfig {
        enabled_channels: la_devices::ChannelSet::from_u32(mask),
        sample_rate_hz: rate,
        trigger: None,
        capture_length: length,
        options: DeviceOptions::None,
        accept_budget_risk: false,
        pattern: None,
        pre_trigger_samples: 0,
        bursts: 0,
    }
}

/// Options that never let the store lag behind the scripted board (so nothing is lost for a
/// reason that is not the test's).
pub fn options() -> AcquisitionOptions {
    AcquisitionOptions {
        channel_capacity: 100_000,
        ..AcquisitionOptions::default()
    }
}

/// Waits up to 20 seconds for the outcome of an acquisition and fails the test on timeout.
pub fn outcome(acquisition: &Acquisition) -> AcquisitionOutcome {
    acquisition
        .wait_timeout(Duration::from_secs(20))
        .expect("the acquisition must end within 20 seconds")
}

/// A deterministic signal of `length` 16-bit samples made of runs of random lengths (1 to
/// `max_run`), from a fixed seed.
pub fn signal(length: usize, seed: u64, max_run: u64) -> Vec<u16> {
    let mut state = seed;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state >> 33
    };
    let mut out = Vec::with_capacity(length);
    while out.len() < length {
        let value = next() as u16;
        let run = 1 + next() % max_run;
        for _ in 0..run {
            if out.len() == length {
                break;
            }
            out.push(value);
        }
    }
    out
}

/// The positions at which `channel` changes in `samples`, worked out here and not by the code
/// under test.
pub fn expected_transitions(samples: &[u16], channel: u8) -> Vec<u64> {
    let bit = |sample: u16| (sample >> channel) & 1;
    (1..samples.len())
        .filter(|p| bit(samples[*p]) != bit(samples[*p - 1]))
        .map(|p| p as u64)
        .collect()
}

/// Asserts that the stored capture equals `samples` restricted to the channels of `mask`, on
/// every one of the sixteen channels: the first level and every transition.
pub fn assert_capture_equals(acquisition: &Acquisition, samples: &[u16], mask: u16) {
    let snapshot = acquisition.capture().snapshot();
    assert_eq!(snapshot.length(), samples.len() as u64, "the length");
    for channel in 0..16_u8 {
        let masked: Vec<u16> = samples.iter().map(|s| s & mask).collect();
        let expected = expected_transitions(&masked, channel);
        let found: Vec<u64> = if samples.is_empty() {
            Vec::new()
        } else {
            snapshot
                .transitions(channel, 0, samples.len() as u64)
                .unwrap()
                .map(|edge| edge.position)
                .collect()
        };
        assert_eq!(found, expected, "channel {channel}: the transitions");
        let first = masked.first().is_some_and(|s| (s >> channel) & 1 == 1);
        assert_eq!(
            snapshot.initial_high(channel).unwrap(),
            first,
            "channel {channel}: the first level"
        );
    }
}
