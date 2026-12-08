//! Failures of the board and of the bus, through the registry and the acquisition engine (spec
//! 012, user story 3, task T022). Expected numbers are worked out here.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use la_core::Error;
use la_devices::{
    Acquisition, AcquisitionOutcome, DeviceId, DeviceProvider, DeviceRegistry, EndReason,
};
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::protocol::CMD_START;
use la_driver_logic16::testing::{
    BoardSpec, Capture, Fail, Fault, Point, RecordedUsb, Request, StreamStep, steps_from_bytes,
    stream_from_samples,
};
use la_driver_logic16::usb::BoardKey;

use common::{config, one_ready_board, options, outcome, registry_with, signal, wait_until};

/// Eight channels at 1 MHz: a round is 8 words, 16 bytes, 16 samples.
const MASK: u16 = 0x00FF;
const RATE: u64 = 1_000_000;

/// The engine reports the errors of a driver that are not `device.*` as `device.driver_error`
/// with the driver's code in the detail; this gives the driver's code back.
fn driver_code(error: &Error) -> String {
    if error.code() == "device.driver_error" {
        if let Some(code) = error.detail().split('`').nth(1) {
            return code.to_owned();
        }
    }
    error.code().to_owned()
}

/// What a capture ended with: the code of the failure, whichever way it was reported.
fn failure_code(started: Result<Acquisition, Error>) -> (String, Option<Acquisition>) {
    match started {
        Err(error) => (driver_code(&error), None),
        Ok(acquisition) => {
            let result = outcome(&acquisition);
            assert_eq!(result.end, EndReason::Failed, "{result:?}");
            let code = driver_code(result.error.as_ref().unwrap());
            (code, Some(acquisition))
        }
    }
}

fn run(
    registry: &DeviceRegistry,
    id: &DeviceId,
    length: Option<u64>,
) -> Result<Acquisition, Error> {
    registry.start(id, config(u32::from(MASK), RATE, length), options())
}

/// One prepared board with `capture` queued, and a registry that lists it.
fn board_with(capture: Capture) -> (RecordedUsb, DeviceRegistry, DeviceId) {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(&key, capture);
    let registry = registry_with(provider, &key);
    (usb, registry, key.device_id())
}

#[test]
fn an_unplug_in_the_middle_of_a_stream_keeps_what_was_stored_and_marks_the_capture() {
    let samples = signal(30_000, 5, 20);
    let bytes = stream_from_samples(&samples, MASK);
    // 10,000 bytes is not a whole number of rounds: rounds are split across transfers.
    let mut steps = steps_from_bytes(&bytes, 10_000);
    steps.push(StreamStep::Fail(Fail::Disconnected));
    let (_usb, registry, id) = board_with(Capture::stream(steps));
    let acquisition = run(&registry, &id, Some(100_000)).unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Failed, "{result:?}");
    assert_eq!(result.error.as_ref().unwrap().code(), "device.disconnected");
    assert_eq!(
        result.delivered_samples, 30_000,
        "everything before the unplug is kept"
    );
    assert!(result.capture_status.interrupted);
    assert!(!result.capture_status.complete);
    common::assert_capture_equals(&acquisition, &samples, MASK);
}

#[test]
fn an_unplug_before_any_data_is_disconnected_with_nothing_stored() {
    let (_usb, registry, id) = board_with(Capture::stream(vec![
        StreamStep::Timeout,
        StreamStep::Empty,
        StreamStep::Fail(Fail::Disconnected),
    ]));
    let (code, acquisition) = failure_code(run(&registry, &id, Some(1_000)));
    assert_eq!(code, "device.disconnected");
    let result = acquisition.unwrap().outcome().unwrap();
    assert_eq!(result.delivered_samples, 0);
    assert_eq!(result.lost_positions, 0);
}

#[test]
fn an_unplug_at_the_start_gives_disconnected_and_no_capture_is_left_open() {
    let (usb, registry, id) = board_with(Capture::stream(Vec::new()));
    // The first exchange of a start is the drain before the handshake of `open`.
    usb.inject(Point::Discard, Fault::Fail(Fail::Disconnected));
    let (code, _) = failure_code(run(&registry, &id, Some(100)));
    assert_eq!(code, "device.disconnected");
    assert!(
        !usb.log()
            .iter()
            .any(|r| matches!(r, Request::OpenStream(_))),
        "no stream was opened: {:?}",
        usb.log()
    );
}

#[test]
fn an_unplug_during_stop_does_not_hang_or_lose_the_capture() {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(&key, Capture::endless(vec![0x55; 512]));
    let registry = registry_with(provider, &key);
    let acquisition = run(&registry, &key.device_id(), None).unwrap();
    assert!(wait_until(Duration::from_secs(10), || acquisition
        .progress()
        .samples_captured
        >= 10_000));
    usb.unplug(&key);
    let started = Instant::now();
    acquisition.stop();
    let result = outcome(&acquisition);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(result.delivered_samples >= 10_000);
    assert!(
        matches!(result.end, EndReason::Stopped | EndReason::Failed),
        "{result:?}"
    );
}

#[test]
fn a_transfer_error_is_a_transport_error_and_empty_and_late_chunks_are_not_errors() {
    // One channel: each word is 16 samples.
    let word = |w: u16| w.to_le_bytes().to_vec();
    let (usb, key, provider) = one_ready_board();
    usb_script(
        &usb,
        &key,
        vec![
            StreamStep::Data(word(0x8001)),
            StreamStep::Empty,
            StreamStep::Timeout,
            StreamStep::Data([word(0xFFFF), word(0x0000)].concat()),
            StreamStep::Empty,
            StreamStep::Data(word(0x00FF)),
            StreamStep::Fail(Fail::Transport),
        ],
    );
    let registry = registry_with(provider, &key);
    let started = registry.start(&key.device_id(), config(1, RATE, Some(1_000)), options());
    let (code, acquisition) = failure_code(started);
    assert_eq!(code, "device.transport");
    let result = acquisition.unwrap().outcome().unwrap();
    assert_eq!(result.delivered_samples, 64, "four words of 16 samples");
    assert!(result.capture_status.interrupted);
}

fn usb_script(usb: &RecordedUsb, key: &BoardKey, steps: Vec<StreamStep>) {
    usb.script_capture(key, Capture::stream(steps));
}

#[test]
fn a_completion_of_odd_length_is_a_transport_error() {
    let (usb, key, provider) = one_ready_board();
    usb_script(
        &usb,
        &key,
        vec![
            StreamStep::Data(vec![0xFF, 0xFF]),
            StreamStep::Data(vec![1, 2, 3]),
        ],
    );
    let registry = registry_with(provider, &key);
    let started = registry.start(&key.device_id(), config(1, RATE, Some(1_000)), options());
    let (code, acquisition) = failure_code(started);
    assert_eq!(code, "device.transport");
    let result = acquisition.unwrap().outcome().unwrap();
    assert_eq!(
        result.delivered_samples, 16,
        "the whole word before it is kept"
    );
}

#[test]
fn a_stalled_setup_command_is_a_transport_error_and_nothing_streams() {
    let (usb, registry, id) = board_with(Capture::endless(vec![0; 512]));
    // The handshake of `open` passes; the first setup command stalls.
    usb.inject_after(Point::Command, 1, Fault::Fail(Fail::Stall));
    let (code, _) = failure_code(run(&registry, &id, Some(1_000)));
    assert_eq!(code, "device.transport");
    let log = usb.log();
    assert!(
        !log.iter().any(|r| matches!(r, Request::OpenStream(_))),
        "{log:?}"
    );
    assert!(
        !usb.written().iter().any(|c| c.as_slice() == [CMD_START]),
        "the board was never started: {log:?}"
    );
}

#[test]
fn a_stream_that_stops_in_a_capture_of_a_set_length_is_one_gap_and_the_books_balance() {
    let requested = 100_000_u64;
    // Whole rounds received, then (`true`) one more word of a round that never completes: the
    // partial round is part of the loss.
    for (received, partial) in [
        (16_u64, false),
        (16, true),
        (4_800, false),
        (4_800, true),
        (99_984, true),
    ] {
        let samples = signal(received as usize, received, 30);
        let mut bytes = stream_from_samples(&samples, MASK);
        if partial {
            bytes.extend_from_slice(&[0xFF, 0xFF]);
        }
        let (_usb, registry, id) = board_with(Capture::stream(steps_from_bytes(&bytes, 4_096)));
        let (code, acquisition) = failure_code(run(&registry, &id, Some(requested)));
        let case = format!("received {received}, partial {partial}");
        assert_eq!(code, "logic16.stream_stopped", "{case}");
        let acquisition = acquisition.unwrap();
        let result: AcquisitionOutcome = acquisition.outcome().unwrap();
        assert_eq!(result.delivered_samples, received, "{case}");
        assert_eq!(result.lost_positions, requested - received, "{case}");
        assert_eq!(
            result.delivered_samples + result.lost_positions,
            requested,
            "{case}"
        );
        assert_eq!(result.positions, requested, "{case}");
        assert!(result.capture_status.interrupted, "{case}");
    }
}

#[test]
fn an_open_ended_capture_whose_stream_stops_gives_only_the_error() {
    let samples = signal(3_008, 8, 10);
    let bytes = stream_from_samples(&samples, MASK);
    let (_usb, registry, id) = board_with(Capture::stream(steps_from_bytes(&bytes, 1_000)));
    let (code, acquisition) = failure_code(run(&registry, &id, None));
    assert_eq!(code, "logic16.stream_stopped");
    let result = acquisition.unwrap().outcome().unwrap();
    assert_eq!(result.lost_positions, 0);
    assert_eq!(result.delivered_samples, 3_008);
}

#[test]
fn nothing_at_all_after_the_start_is_no_data() {
    let (_usb, registry, id) = board_with(Capture::stream(Vec::new()));
    let (code, acquisition) = failure_code(run(&registry, &id, Some(1_000)));
    assert_eq!(code, "logic16.no_data");
    let result = acquisition.unwrap().outcome().unwrap();
    assert_eq!(result.delivered_samples, 0);
    assert_eq!(result.lost_positions, 0);
}

#[test]
fn a_pause_shorter_than_the_silence_limit_is_not_the_end_of_the_stream() {
    // 20 waits of 40 ms are 0.8 s of the virtual clock: before the first data (limit 2 s) and
    // in the middle of the stream (limit the larger of 2 s and four transfer periods).
    let samples = signal(2_000, 4, 10);
    let bytes = stream_from_samples(&samples, MASK);
    let (first, second) = bytes.split_at(1_008);
    let mut steps = vec![StreamStep::Timeout; 20];
    steps.push(StreamStep::Data(first.to_vec()));
    steps.extend(vec![StreamStep::Timeout; 20]);
    steps.push(StreamStep::Data(second.to_vec()));
    let (_usb, registry, id) = board_with(Capture::stream(steps));
    let acquisition = run(&registry, &id, Some(2_000)).unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    assert_eq!(result.lost_positions, 0);
    common::assert_capture_equals(&acquisition, &samples, MASK);
}

#[test]
fn a_board_unplugged_and_plugged_again_is_prepared_again_and_captures_again() {
    let (usb, key, provider) = one_ready_board();
    let samples = signal(5_008, 9, 10);
    let bytes = stream_from_samples(&samples, MASK);
    usb.set_default_capture(&key, Capture::stream(steps_from_bytes(&bytes, 1_000)));
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    usb.unplug(&key);
    assert!(wait_until(Duration::from_secs(5), || registry
        .describe(&id)
        .is_none()));
    let downloads = usb.downloads();
    usb.plug(BoardSpec::blank("001", &[1]));
    assert!(wait_until(Duration::from_secs(5), || registry
        .describe(&id)
        .is_some()));
    let acquisition = (0..200)
        .find_map(|_| match run(&registry, &id, Some(5_008)) {
            Ok(acquisition) => Some(acquisition),
            Err(error) if driver_code(&error) == "logic16.preparing" => {
                std::thread::sleep(Duration::from_millis(10));
                None
            }
            Err(error) => panic!("{error}"),
        })
        .expect("the board became ready");
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    common::assert_capture_equals(&acquisition, &samples, MASK);
    assert_eq!(usb.downloads(), downloads + 1, "prepared again, once");
}

#[test]
fn a_board_held_by_another_program_is_reported_without_a_capture() {
    let (usb, registry, id) = board_with(Capture::endless(vec![0; 512]));
    usb.inject(Point::OpenStream, Fault::Fail(Fail::InUse));
    let (code, acquisition) = failure_code(run(&registry, &id, Some(100)));
    assert_eq!(code, "logic16.in_use");
    if let Some(acquisition) = acquisition {
        assert_eq!(acquisition.outcome().unwrap().delivered_samples, 0);
    }
    assert!(
        !usb.written().iter().any(|c| c.as_slice() == [CMD_START]),
        "the board was never started"
    );
}

#[test]
fn a_failure_while_sending_the_stop_commands_is_logged_not_returned() {
    let (usb, key, provider) = one_ready_board();
    usb.script_capture(&key, Capture::endless(vec![0x33; 512]));
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let acquisition = run(&registry, &id, None).unwrap();
    assert!(wait_until(Duration::from_secs(10), || acquisition
        .progress()
        .samples_captured
        >= 5_000));
    // No command is sent while the stream runs: the next one is the first stop command.
    usb.inject(Point::Command, Fault::Fail(Fail::Transport));
    acquisition.stop();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Stopped, "{result:?}");
    assert!(result.error.is_none(), "{result:?}");
    // The board still captures afterwards.
    usb.script_capture(&key, Capture::endless(vec![0x44; 512]));
    let again = run(&registry, &id, Some(1_024)).unwrap();
    assert_eq!(outcome(&again).end, EndReason::Completed);
}

#[test]
fn a_panic_in_the_preparation_is_contained_and_the_board_is_prepared_again() {
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    // The first firmware write panics; only the preparation writes control requests.
    usb.inject(Point::ControlOut, Fault::Panic);
    usb.plug(spec);
    let provider = Arc::new(Logic16Provider::with_backend(
        Arc::new(usb.clone()),
        usb.timer(),
    ));
    let id = key.device_id();
    let mut errors = Vec::new();
    let ready = wait_until(Duration::from_secs(10), || {
        provider.scan().unwrap();
        match provider.open(&id) {
            Ok(_) => true,
            Err(error) => {
                errors.push(error.code().to_owned());
                false
            }
        }
    });
    assert!(ready, "{errors:?}");
    assert!(
        errors.iter().any(|code| code == "device.transport"),
        "the failure was handed over once: {errors:?}"
    );
    assert!(usb.downloads() >= 1);
}

#[test]
fn panics_at_every_step_are_contained_and_the_next_capture_still_works() {
    let (usb, key, provider) = one_ready_board();
    let samples = signal(1_008, 3, 10);
    let bytes = stream_from_samples(&samples, MASK);
    usb.set_default_capture(&key, Capture::stream(steps_from_bytes(&bytes, 500)));
    let registry = registry_with(provider, &key);
    let id = key.device_id();
    let points = [
        Point::List,
        Point::Open,
        Point::Discard,
        Point::Command,
        Point::OpenStream,
        Point::Submit,
        Point::Wait,
        Point::Close,
        Point::ControlOut,
    ];
    let started = Instant::now();
    for round in 0..1_000_usize {
        // Vary also which request of the kind is hit.
        usb.inject_after(
            points[round % points.len()],
            round / points.len() % 3,
            Fault::Panic,
        );
        match run(&registry, &id, Some(1_008)) {
            Err(error) => assert!(error.code().starts_with("device."), "{}", error.code()),
            Ok(acquisition) => {
                let result = outcome(&acquisition);
                assert!(
                    matches!(result.end, EndReason::Failed | EndReason::Completed),
                    "round {round}: {result:?}"
                );
            }
        }
        // A fault that did not fire in this round must not carry into the next.
        usb.clear_faults();
        // The list is not affected (a board being prepared again is still listed).
        assert!(wait_until(Duration::from_secs(2), || registry
            .describe(&id)
            .is_some()));
    }
    assert!(
        started.elapsed() < Duration::from_secs(120),
        "{:?}",
        started.elapsed()
    );
    let acquisition = (0..500)
        .find_map(|_| match run(&registry, &id, Some(1_008)) {
            Ok(acquisition) => Some(acquisition),
            Err(_) => {
                std::thread::sleep(Duration::from_millis(10));
                None
            }
        })
        .expect("a capture starts again");
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Completed, "{result:?}");
    common::assert_capture_equals(&acquisition, &samples, MASK);
}

#[test]
fn a_hang_during_a_read_is_reported_and_the_application_goes_on() {
    let (usb, registry, id) = board_with(Capture::endless(vec![0xAA; 256]));
    usb.inject(Point::Wait, Fault::Hang);
    let started = Instant::now();
    let acquisition = run(&registry, &id, None).unwrap();
    let result = outcome(&acquisition);
    assert_eq!(result.end, EndReason::Failed, "{result:?}");
    assert_eq!(result.error.as_ref().unwrap().code(), "device.unresponsive");
    assert!(started.elapsed() < Duration::from_secs(15));
    usb.release();
    assert!(registry.describe(&id).is_some(), "the list still answers");
}

#[test]
fn a_hang_while_listing_the_bus_does_not_stop_the_list() {
    let (usb, registry, id) = board_with(Capture::stream(Vec::new()));
    usb.inject(Point::List, Fault::Hang);
    std::thread::sleep(Duration::from_millis(800));
    let started = Instant::now();
    let listed = registry.describe(&id).is_some();
    assert!(started.elapsed() < Duration::from_secs(1));
    usb.release();
    assert!(listed || wait_until(Duration::from_secs(5), || registry.describe(&id).is_some()));
}
