//! The documentation of the driver says what a person needs (spec 012, user story 5, task T034).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::path::PathBuf;

use la_driver_logic16::error;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative))
        .unwrap_or_else(|e| panic!("{relative} must exist: {e}"))
}

#[test]
fn the_driver_page_names_every_code_and_the_facts_a_user_needs() {
    let page = read("docs/drivers/logic16.md");
    for code in [
        error::ACCESS_DENIED,
        error::DRIVER_MISSING,
        error::IN_USE,
        error::FIRMWARE_INVALID,
        error::NOT_RENUMERATED,
        error::PREPARING,
        error::NO_ANSWER,
        error::UNSUPPORTED_BOARD,
        error::NO_DATA,
        error::STREAM_STOPPED,
        "device.disconnected",
        "device.transport",
        "device.not_found",
        "device.unsupported_sample_rate",
        "device.invalid_channel",
    ] {
        assert!(page.contains(code), "logic16.md must explain `{code}`");
    }
    for word in [
        "WinUSB",
        "Zadig",
        "udev",
        "5 s",
        "LED",
        "300 MHz",
        "100 MHz",
        "16 MHz",
        "1.5 V",
        "6 V",
        "no trigger",
        "GPL",
        "la16fw",
        "logic16-verification.md",
    ] {
        assert!(page.contains(word), "logic16.md must mention {word}");
    }
}

#[test]
fn the_udev_rule_matches_the_board_and_gives_the_logged_in_user_access() {
    let rule = read("packaging/linux/60-logic-analyzer-logic16.rules");
    for word in ["21a9", "1001", "uaccess"] {
        assert!(rule.contains(word), "the rule must contain {word}");
    }
}

#[test]
fn the_windows_notes_say_the_clone_needs_winusb() {
    let notes = read("packaging/windows/README.md");
    assert!(notes.contains("Logic16 clone"));
    assert!(notes.contains("21A9 1001"));
    assert!(notes.contains("WinUSB"));
}

#[test]
fn the_verification_procedure_has_its_record_template() {
    let page = read("docs/drivers/logic16-verification.md");
    assert!(page.contains("Record template"));
    assert!(page.contains("Date:"));
    assert!(page.contains("Operating system"));
    assert!(page.contains("60-second"));
}

#[test]
fn the_source_notes_have_the_checksum_and_both_commits() {
    let notes = read("crates/driver-logic16/firmware/SOURCE.md");
    let line = notes
        .lines()
        .find(|l| l.contains("SHA-256 of the file"))
        .unwrap();
    let digest = line.split('`').nth(1).unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
    // The commits of la16fw and of fx2lib: two hashes of 40 hex digits in backticks.
    let commits = notes
        .split('`')
        .filter(|part| part.len() == 40 && part.bytes().all(|b| b.is_ascii_hexdigit()))
        .count();
    assert!(commits >= 2, "both commit hashes must be recorded");
}

#[test]
fn the_user_guide_points_to_the_driver_page() {
    let guide = read("docs/user-guide.md");
    assert!(guide.contains("mcupro Logic16 clone"));
    assert!(guide.contains("docs/drivers/logic16.md"));
}
