//! The firmware image that ships with the application (spec 012, task T020).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_driver_logic16::firmware::{EMBEDDED, Image};
use la_driver_logic16::protocol::MAX_IMAGE;
use sha2::{Digest, Sha256};

/// The size `SOURCE.md` records for the image.
const RECORDED_SIZE: usize = 16_312;

#[test]
fn the_embedded_image_is_the_one_recorded_in_the_source_notes() {
    let notes = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/firmware/SOURCE.md"))
        .unwrap();
    let line = notes
        .lines()
        .find(|line| line.contains("SHA-256 of the file"))
        .expect("SOURCE.md records the checksum of the image");
    let recorded = line
        .split('`')
        .nth(1)
        .expect("the checksum is in backticks");
    let actual: String = Sha256::digest(EMBEDDED)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        actual, recorded,
        "the image and SOURCE.md have drifted apart"
    );
    assert!(
        notes.contains("16,312 bytes"),
        "SOURCE.md records the size of the image"
    );
}

#[test]
fn the_embedded_image_fits_the_chip_and_passes_its_own_check() {
    assert_eq!(EMBEDDED.len(), RECORDED_SIZE);
    assert!(EMBEDDED.len() <= MAX_IMAGE, "{} bytes", EMBEDDED.len());
    let image = Image::embedded();
    assert_eq!(image.bytes(), EMBEDDED);
    image.checked().unwrap();
}
