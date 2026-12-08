//! The preparation of a board (spec 012, user story 2, task T019): every board first seen in a run
//! gets the firmware, whatever it reports, is waited for and checked, and only then can be opened.
//!
//! The expected requests, times and results are written by hand from the USB contract and the
//! data model. The clock is the double's virtual clock: the 300 ms head start, the 100 ms polls
//! and the 5 s limit take no real time.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use la_core::Error;
use la_devices::DeviceProvider;
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::firmware::{EMBEDDED, Image};
use la_driver_logic16::testing::{BoardSpec, Fail, Fault, Firmware, Point, RecordedUsb, Request};
use la_driver_logic16::usb::{BoardKey, Timer};

use common::wait_until;

const HOLD: [u8; 1] = [0x01];
const RELEASE: [u8; 1] = [0x00];
const LOADER: u8 = 0xA0;
const CPUCS: u16 = 0xE600;

fn provider_over(usb: &RecordedUsb) -> Logic16Provider {
    Logic16Provider::with_backend(Arc::new(usb.clone()), usb.timer())
}

/// Waits until `open` of the board no longer says that it is being prepared, and returns what
/// it says then (the device is dropped at once).
fn settled(provider: &Logic16Provider, key: &BoardKey) -> Result<(), Error> {
    let id = key.device_id();
    let mut last = None;
    let done = wait_until(Duration::from_secs(10), || match provider.open(&id) {
        Ok(_) => {
            last = Some(Ok(()));
            true
        }
        Err(error) if error.code() == "logic16.preparing" => false,
        Err(error) => {
            last = Some(Err(error));
            true
        }
    });
    assert!(done, "the preparation did not end");
    last.unwrap()
}

/// Scans once and waits for the result of the preparation of `key`.
fn scan_and_settle(provider: &Logic16Provider, key: &BoardKey) -> Result<(), Error> {
    provider.scan().unwrap();
    settled(provider, key)
}

fn position(log: &[Request], wanted: &Request) -> usize {
    log.iter()
        .position(|r| r == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} is not in {log:?}"))
}

/// How many times the worker listed the bus between the release of the core and the next open.
fn polls_after_release(log: &[Request]) -> usize {
    let release = position(
        log,
        &Request::ControlOut(LOADER, CPUCS, 0, RELEASE.to_vec()),
    );
    log[release + 1..]
        .iter()
        .take_while(|r| !matches!(r, Request::Open(_)))
        .filter(|r| matches!(r, Request::List))
        .count()
}

/// The image the log shows: the chunks between hold and release, with their addresses.
fn chunks_in(log: &[Request]) -> Vec<(u16, Vec<u8>)> {
    let hold = position(log, &Request::ControlOut(LOADER, CPUCS, 0, HOLD.to_vec()));
    let release = position(
        log,
        &Request::ControlOut(LOADER, CPUCS, 0, RELEASE.to_vec()),
    );
    log[hold + 1..release]
        .iter()
        .map(|r| match r {
            Request::ControlOut(LOADER, address, 0, data) => (*address, data.clone()),
            other => panic!("not a chunk: {other:?}"),
        })
        .collect()
}

#[test]
fn every_board_is_downloaded_to_whatever_it_reports_then_checked() {
    // A blank board has no strings; a board may report the strings of another firmware (Windows
    // keeps the strings of an earlier enumeration), or those of la16fw itself.
    /// The name of the case, what runs in the board, and the strings the system reports.
    type Case = (&'static str, Firmware, Option<(&'static str, &'static str)>);
    let cases: [Case; 4] = [
        ("blank", Firmware::None, None),
        (
            "cached strings",
            Firmware::Other,
            Some(("Saleae LLC", "Logic S/16")),
        ),
        ("la16fw strings", Firmware::La16fw, None),
        ("another firmware", Firmware::Other, None),
    ];
    for (name, firmware, strings) in cases {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::running("001", &[1], firmware);
        let key = spec.key.clone();
        usb.plug(spec);
        if let Some((manufacturer, product)) = strings {
            usb.set_strings(&key, Some(manufacturer), Some(product));
        }
        usb.set_register0(&key, &[0x41]);
        let provider = provider_over(&usb);
        scan_and_settle(&provider, &key).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let log = usb.log();

        // Hold, the image from address 0 in chunks of at most 4,096 bytes, release.
        let chunks = chunks_in(&log);
        let mut next = 0_usize;
        let mut joined = Vec::new();
        for (address, data) in &chunks {
            assert_eq!(usize::from(*address), next, "{name}: no gap");
            assert!(!data.is_empty() && data.len() <= 4_096, "{name}");
            next += data.len();
            joined.extend_from_slice(data);
        }
        assert_eq!(joined, EMBEDDED, "{name}: the image is the shipped file");
        assert_eq!(chunks.len(), 4, "{name}: 16,312 bytes are four chunks");
        assert_eq!(usb.downloaded_image(&key), EMBEDDED, "{name}");

        // The board returns 510 ms after the release: polls at 300, 400, 500 and 600 ms.
        assert_eq!(polls_after_release(&log), 4, "{name}: {log:?}");

        // Then the check: the handshake, then register 0, each after the drain of old replies.
        let release = position(
            &log,
            &Request::ControlOut(LOADER, CPUCS, 0, RELEASE.to_vec()),
        );
        let check: Vec<&Request> = log[release + 1..]
            .iter()
            .filter(|r| !matches!(r, Request::List))
            .take(5)
            .collect();
        assert_eq!(
            check,
            [
                &Request::Open(key.clone()),
                &Request::DiscardReplies,
                &Request::Command(vec![0x7D, 0x55], 1),
                &Request::DiscardReplies,
                &Request::Command(vec![0x81, 0x01, 0x00], 1),
            ],
            "{name}"
        );
        assert_eq!(usb.firmware(&key), Firmware::La16fw, "{name}");
        assert_eq!(usb.downloads(), 1, "{name}");
    }
}

#[test]
fn the_head_start_is_300_ms_and_the_polls_are_100_ms_apart() {
    // (return after the release, polls until it is seen)
    for (back_after, polls) in [(1, 1), (300, 1), (301, 2), (400, 2), (401, 3), (4_999, 48)] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        usb.renumerate_after(&key, Some(Duration::from_millis(back_after)));
        let provider = provider_over(&usb);
        scan_and_settle(&provider, &key).unwrap();
        assert_eq!(
            polls_after_release(&usb.log()),
            polls,
            "back after {back_after} ms"
        );
    }
}

#[test]
fn a_board_that_does_not_return_within_5_s_is_not_renumerated_and_not_before() {
    // Back exactly at the limit: the last poll sees it.
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec);
    usb.renumerate_after(&key, Some(Duration::from_millis(5_000)));
    let provider = provider_over(&usb);
    scan_and_settle(&provider, &key).unwrap();
    assert_eq!(
        polls_after_release(&usb.log()),
        48,
        "300 ms, then every 100 ms to 5 s"
    );

    for back in [Some(Duration::from_millis(5_001)), None] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        usb.renumerate_after(&key, back);
        let provider = provider_over(&usb);
        let started = usb.timer().now();
        let error = scan_and_settle(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.not_renumerated", "{back:?}");
        assert!(error.detail().contains("5000 ms"), "{}", error.detail());
        assert!(usb.timer().now() - started >= Duration::from_secs(5));
        assert_eq!(polls_after_release(&usb.log()), 48);
    }
}

#[test]
fn a_ready_board_is_not_downloaded_to_again_until_it_leaves_the_bus() {
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec.clone());
    let provider = provider_over(&usb);
    scan_and_settle(&provider, &key).unwrap();
    for _ in 0..10 {
        provider.scan().unwrap();
    }
    settled(&provider, &key).unwrap();
    assert_eq!(usb.downloads(), 1, "the same board in the same run");

    // A scan sees it gone, and later back.
    usb.unplug(&key);
    assert!(provider.scan().unwrap().is_empty());
    usb.plug(BoardSpec::blank("001", &[1]));
    scan_and_settle(&provider, &key).unwrap();
    assert_eq!(usb.downloads(), 2, "back after it was gone");

    // Unplugged and plugged in between two scans: it comes back at another address.
    usb.unplug(&key);
    usb.plug(BoardSpec::blank("001", &[1]));
    scan_and_settle(&provider, &key).unwrap();
    assert_eq!(usb.downloads(), 3, "back at another address");
}

#[test]
fn a_wrong_handshake_answer_is_no_answer() {
    for reply in [&[0x00][..], &[0xAA, 0x00][..], &[][..]] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        usb.set_handshake_reply(&key, reply);
        let provider = provider_over(&usb);
        let error = scan_and_settle(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.no_answer", "reply {reply:02x?}");
    }
}

#[test]
fn register_0_decides_the_variant_in_up_to_three_reads() {
    for (values, outcome) in [
        (&[0x41][..], None),
        (&[0x40][..], None),
        (&[0x00, 0x41][..], None),
        (&[0x00, 0x00, 0x40][..], None),
        (
            &[0x00, 0x00, 0x00, 0x41][..],
            Some("logic16.unsupported_board"),
        ),
        (&[0x42][..], Some("logic16.unsupported_board")),
    ] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        usb.set_register0(&key, values);
        let provider = provider_over(&usb);
        let result = scan_and_settle(&provider, &key);
        assert_eq!(
            result.as_ref().err().map(Error::code),
            outcome,
            "values {values:02x?}"
        );
        let reads = usb
            .written()
            .iter()
            .filter(|c| c.as_slice() == [0x81, 0x01, 0x00])
            .count();
        assert!(reads <= 3, "at most three reads: {reads}");
        if let Err(error) = result {
            // The board stays listed under the usual name; the reason came through `open`.
            assert!(error.detail().contains("0x00") || error.detail().contains("0x42"));
            let list = provider.scan().unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].name, "mcupro Logic16 clone");
            assert_eq!(list[0].id, key.device_id());
        }
    }
}

#[test]
fn a_refusal_of_the_system_comes_through_open_with_its_code() {
    for (fail, code, mention) in [
        (Fail::AccessDenied, "logic16.access_denied", None),
        (
            Fail::DriverMissing(Some("libusb0".to_owned())),
            "logic16.driver_missing",
            Some("libusb0"),
        ),
        (Fail::InUse, "logic16.in_use", None),
    ] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        usb.fail_open(&key, Some(fail));
        let provider = provider_over(&usb);
        let error = scan_and_settle(&provider, &key).unwrap_err();
        assert_eq!(error.code(), code);
        if let Some(name) = mention {
            assert!(error.detail().contains(name), "{}", error.detail());
        }
        assert_eq!(usb.downloads(), 0);
    }
}

#[test]
fn an_unusable_image_is_refused_with_nothing_sent() {
    for length in [0, 16_385] {
        let usb = RecordedUsb::new();
        let spec = BoardSpec::blank("001", &[1]);
        let key = spec.key.clone();
        usb.plug(spec);
        let provider = Logic16Provider::with_image(
            Arc::new(usb.clone()),
            usb.timer(),
            Image::new(vec![0x02; length]),
        );
        let error = scan_and_settle(&provider, &key).unwrap_err();
        assert_eq!(error.code(), "logic16.firmware_invalid", "{length} bytes");
        assert!(
            !usb.log()
                .iter()
                .any(|r| matches!(r, Request::Open(_) | Request::ControlOut(..))),
            "{length} bytes: {:?}",
            usb.log()
        );
    }
}

#[test]
fn a_board_being_prepared_stays_listed_once_and_cannot_be_opened_yet() {
    let usb = RecordedUsb::stepped();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec);
    let provider = provider_over(&usb);
    provider.scan().unwrap();
    // The worker downloads and waits for the board, which is off the bus.
    assert!(wait_until(Duration::from_secs(5), || usb.downloads() == 1));
    assert!(usb.firmware(&key) == Firmware::None);
    for _ in 0..3 {
        let started = Instant::now();
        let list = provider.scan().unwrap();
        assert!(started.elapsed() < Duration::from_millis(200));
        assert_eq!(list.len(), 1, "listed while off the bus");
        assert_eq!(list[0].id, key.device_id(), "with the same identity");
        assert_eq!(
            provider.open(&key.device_id()).err().unwrap().code(),
            "logic16.preparing"
        );
    }
    // Time moves on: the board returns and the preparation ends.
    let timer = usb.timer();
    assert!(wait_until(Duration::from_secs(10), || {
        timer.advance(Duration::from_millis(100));
        provider.open(&key.device_id()).is_ok()
    }));
    assert_eq!(usb.downloads(), 1);
}

#[test]
fn a_failure_is_handed_over_once_and_the_next_scan_prepares_again() {
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec);
    usb.set_handshake_reply(&key, &[0x00]);
    let provider = provider_over(&usb);
    let id = key.device_id();
    assert_eq!(
        scan_and_settle(&provider, &key).unwrap_err().code(),
        "logic16.no_answer"
    );
    // Handed over: the board is not opened and no stale error comes back.
    assert_eq!(
        provider.open(&id).err().unwrap().code(),
        "logic16.preparing"
    );
    usb.set_handshake_reply(&key, &[0xAA]);
    scan_and_settle(&provider, &key).unwrap();
    assert_eq!(usb.downloads(), 2, "prepared again");
}

#[test]
fn two_boards_are_both_prepared() {
    let usb = RecordedUsb::new();
    let a = BoardKey::new("001", [1]);
    let b = BoardKey::new("001", [2]);
    usb.plug(BoardSpec::blank("001", &[1]));
    usb.plug(BoardSpec::running("001", &[2], Firmware::Other));
    let provider = provider_over(&usb);
    provider.scan().unwrap();
    settled(&provider, &a).unwrap();
    settled(&provider, &b).unwrap();
    assert_eq!(usb.downloads(), 2);
    assert_eq!(usb.downloaded_image(&a), EMBEDDED);
    assert_eq!(usb.downloaded_image(&b), EMBEDDED);
    assert_eq!(provider.scan().unwrap().len(), 2);
}

#[test]
fn a_hung_download_stops_neither_scanning_nor_the_other_board() {
    let usb = RecordedUsb::new();
    let a = BoardKey::new("001", [1]);
    let b = BoardKey::new("001", [2]);
    usb.plug(BoardSpec::blank("001", &[1]));
    usb.plug(BoardSpec::blank("001", &[2]));
    // The first control request of either worker hangs until released.
    usb.inject(Point::ControlOut, Fault::Hang);
    let provider = provider_over(&usb);
    provider.scan().unwrap();
    let ready = |key: &BoardKey| provider.open(&key.device_id()).is_ok();
    assert!(
        wait_until(Duration::from_secs(10), || ready(&a) || ready(&b)),
        "the other board is prepared: {:?}",
        usb.log()
    );
    assert!(!(ready(&a) && ready(&b)), "one of them hangs");
    for _ in 0..20 {
        let started = Instant::now();
        assert_eq!(provider.scan().unwrap().len(), 2);
        assert!(started.elapsed() < Duration::from_millis(200));
    }
    usb.release();
    assert!(wait_until(Duration::from_secs(10), || ready(&a) && ready(&b)));
}

#[test]
fn rapid_plugging_leaves_the_list_equal_to_what_is_present() {
    let usb = RecordedUsb::new();
    let keys = [
        BoardKey::new("001", [1]),
        BoardKey::new("001", [2]),
        BoardKey::new("002", [3]),
    ];
    let provider = provider_over(&usb);
    let mut present = BTreeSet::new();
    let mut state = 7_u64;
    for _ in 0..100 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let index = (state >> 33) as usize % keys.len();
        let key = &keys[index];
        if present.remove(&index) {
            usb.unplug(key);
        } else {
            present.insert(index);
            usb.plug(BoardSpec::blank(key.bus(), key.ports()));
        }
        if state & (1 << 40) != 0 {
            provider.scan().unwrap();
        }
    }
    let wanted: BTreeSet<String> = present
        .iter()
        .map(|i| keys[*i].device_id().as_str().to_owned())
        .collect();
    // Boards that failed while off the bus are listed for 30 s; let that time pass.
    let timer = usb.timer();
    let mut listed = BTreeSet::new();
    let equal = wait_until(Duration::from_secs(10), || {
        timer.advance(Duration::from_secs(31));
        listed = provider
            .scan()
            .unwrap()
            .into_iter()
            .map(|d| d.id.as_str().to_owned())
            .collect();
        listed == wanted
    });
    assert!(equal, "listed {listed:?}, present {wanted:?}");
    // Every board that is present ends up ready; one whose preparation was cut short by the
    // plugging hands its failure over once and is prepared again by the next scan.
    for index in &present {
        let key = &keys[*index];
        let ready = (0..3).any(|_| scan_and_settle(&provider, key).is_ok());
        assert!(ready, "{key} did not become ready: {:?}", usb.log());
    }
}

#[test]
fn a_reply_left_over_from_an_earlier_command_is_never_taken_for_the_answer() {
    let usb = RecordedUsb::new();
    let spec = BoardSpec::blank("001", &[1]);
    let key = spec.key.clone();
    usb.plug(spec);
    let provider = provider_over(&usb);
    scan_and_settle(&provider, &key).unwrap();
    // A reply nobody read waits on endpoint 0x81 (it came after the host stopped waiting); the
    // firmware would hand it out as the answer to the next command.
    usb.leave_reply(&key, &[0x41]);
    usb.clear_log();
    settled(&provider, &key).unwrap();
    assert_eq!(usb.waiting_replies(&key), 0);
    let log = usb.log();
    assert!(
        !log.iter().any(|r| matches!(r, Request::ControlOut(..))),
        "the board was not prepared again: {log:?}"
    );
    // Every command with a reply follows a drain.
    for (index, request) in log.iter().enumerate() {
        if matches!(request, Request::Command(_, n) if *n > 0) {
            assert_eq!(log[index - 1], Request::DiscardReplies, "{log:?}");
        }
    }
}
