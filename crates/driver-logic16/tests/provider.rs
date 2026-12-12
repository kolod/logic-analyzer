//! Listing, identity and what the provider ignores (spec 012, user story 1, task T013).
//!
//! Expected identities, names and capabilities are written by hand from the data model.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::Arc;
use std::time::Instant;

use la_devices::{DeviceId, DeviceProvider, SampleRates};
use la_driver_logic16::Logic16Provider;
use la_driver_logic16::testing::{BoardSpec, Fail, Firmware, RecordedUsb, Request};
use la_driver_logic16::usb::BoardKey;

use common::{one_ready_board, prepare};

const MHZ: u64 = 1_000_000;

#[test]
fn a_ready_board_is_listed_once_with_its_identity_name_and_capabilities() {
    let (_usb, _key, provider) = one_ready_board();
    let list = provider.scan().unwrap();
    assert_eq!(list.len(), 1);
    let board = &list[0];
    assert_eq!(board.id.as_str(), "logic16:001-1");
    assert_eq!(board.name, "mcupro Logic16 clone");
    assert!(!board.simulated);
    let caps = &board.capabilities;
    assert_eq!(caps.channels, 16);
    assert_eq!(
        caps.sample_rates,
        SampleRates::List(vec![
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
        ])
    );
    assert_eq!(
        caps.max_rates,
        vec![
            (3, 100 * MHZ),
            (6, 50 * MHZ),
            (7, 40 * MHZ),
            (9, 32 * MHZ),
            (12, 25 * MHZ),
            (15, 20 * MHZ),
            (16, 16 * MHZ),
        ]
    );
    assert!(caps.triggers.is_empty(), "no trigger");
    assert_eq!(caps.buffer_depth, None, "it streams");
    assert!(caps.buffer_depths.is_empty() && caps.pre_post.is_empty());
    assert!(caps.actions.is_empty() && !caps.chainable);
    board.validate().unwrap();
    // Asking again gives the same board with the same identity.
    assert_eq!(provider.scan().unwrap(), list);
}

#[test]
fn two_boards_have_two_identities_and_numbered_names_a_single_board_has_no_number() {
    let usb = RecordedUsb::new();
    usb.plug(BoardSpec::blank("001", &[2]));
    usb.plug(BoardSpec::running("001", &[1], Firmware::La16fw));
    let provider = Logic16Provider::with_backend(Arc::new(usb.clone()), usb.timer());
    prepare(&usb, &provider, &BoardKey::new("001", [1]));
    prepare(&usb, &provider, &BoardKey::new("001", [2]));
    let list = provider.scan().unwrap();
    let mut found: Vec<(String, String)> = list
        .iter()
        .map(|d| (d.id.as_str().to_owned(), d.name.clone()))
        .collect();
    found.sort();
    assert_eq!(
        found,
        vec![
            (
                "logic16:001-1".to_owned(),
                "mcupro Logic16 clone (1)".to_owned()
            ),
            (
                "logic16:001-2".to_owned(),
                "mcupro Logic16 clone (2)".to_owned()
            ),
        ],
        "numbered by position, whatever the order the bus lists them in"
    );
    // One goes away: the other loses its number.
    usb.unplug(&BoardKey::new("001", [2]));
    let list = provider.scan().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "mcupro Logic16 clone");
    assert_eq!(list[0].id.as_str(), "logic16:001-1");
}

#[test]
fn a_device_with_another_identity_is_never_listed_or_opened() {
    let usb = RecordedUsb::new();
    // The blank Cypress FX2 identity, the neighbouring product ID, and an unrelated device.
    for (ports, vendor, product) in [
        (&[2_u8][..], 0x04b4, 0x8613),
        (&[3][..], 0x21a9, 0x1002),
        (&[4][..], 0x0403, 0x6001),
    ] {
        let mut spec = BoardSpec::running("001", ports, Firmware::La16fw);
        spec.vendor_id = vendor;
        spec.product_id = product;
        usb.plug(spec);
    }
    let provider = Logic16Provider::with_backend(Arc::new(usb.clone()), usb.timer());
    for _ in 0..5 {
        assert!(provider.scan().unwrap().is_empty());
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        !usb.log()
            .iter()
            .any(|r| matches!(r, Request::Open(_) | Request::ControlOut(..))),
        "nothing was opened: {:?}",
        usb.log()
    );
}

#[test]
fn a_bus_that_cannot_be_read_does_not_fail_the_application() {
    let (usb, _key, provider) = one_ready_board();
    usb.fail_list(Some(Fail::Transport));
    let kept = provider.scan().unwrap();
    assert_eq!(kept.len(), 1, "the board already known stays listed");
    assert_eq!(kept[0].id.as_str(), "logic16:001-1");
    usb.fail_list(None);
    assert_eq!(provider.scan().unwrap().len(), 1);

    // Nothing known yet and the bus cannot be read: a typed error.
    let empty = RecordedUsb::new();
    empty.fail_list(Some(Fail::Transport));
    let provider = Logic16Provider::with_backend(Arc::new(empty.clone()), empty.timer());
    assert_eq!(provider.scan().unwrap_err().code(), "device.transport");
}

#[test]
fn scanning_is_quick() {
    let (_usb, _key, provider) = one_ready_board();
    for _ in 0..20 {
        let started = Instant::now();
        provider.scan().unwrap();
        assert!(
            started.elapsed().as_millis() < 200,
            "a scan took {:?}",
            started.elapsed()
        );
    }
}

#[test]
fn opening_an_identity_that_is_not_a_board_of_this_driver_is_not_found() {
    let (_usb, _key, provider) = one_ready_board();
    for id in [
        DeviceId::new("logic16", "001-9"),
        DeviceId::new("logic16", ""),
        DeviceId::new("weact", "001-1"),
        DeviceId::new("logic16", "x".repeat(10_000).as_str()),
    ] {
        let error = provider.open(&id).err().unwrap();
        assert_eq!(error.code(), "device.not_found", "{id:?}");
    }
}

#[test]
fn the_provider_is_called_logic16() {
    let (_usb, _key, provider) = one_ready_board();
    assert_eq!(provider.name(), "logic16");
}
