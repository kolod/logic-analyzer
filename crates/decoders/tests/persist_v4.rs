//! `DECO` version 4 (`specs/029-parallel-bus-decoder/contracts/api-changes.md`): the roles filled by a
//! preset or a name, up to 24 options, and version 3 still written when nothing needs 4 (T006).
//!
//! The invalid vectors are written byte by byte, independent of the writer under test.
#![cfg(feature = "test-support")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::collections::BTreeMap;

use la_decoders::ChannelRef;
use la_decoders::persist::Rejection;
use la_decoders::persist::deco::{self, Context, Decoded, assemble, encode_instance};
use la_decoders::registry::Registry;
use la_decoders::setup::{Setup, Value};
use la_decoders::testing::{self, BUS_VALUE};

const CHANNELS: u8 = 8;

fn load(bytes: &[u8]) -> Result<Decoded, Rejection> {
    let registry: Registry = testing::registry();
    deco::decode(
        bytes,
        &Context {
            registry: &registry,
            channels: CHANNELS,
        },
    )
}

fn rejected(bytes: &[u8]) -> String {
    match load(bytes) {
        Err(Rejection::Invalid(why)) => why.0.to_owned(),
        Err(Rejection::Newer) => "newer".to_owned(),
        Err(Rejection::TooOld) => "too old".to_owned(),
        Ok(_) => panic!("accepted"),
    }
}

/// An instance of `BUS_VALUE` with lines `d0` .. on physical channels 0 ..
fn bus(lines: u8) -> Setup {
    let mut setup = Setup::new(1, BUS_VALUE.id);
    for line in 0..lines {
        setup
            .channels
            .insert(format!("d{line}"), ChannelRef::Physical(line));
    }
    setup
}

fn save(setup: &Setup) -> Vec<u8> {
    let next = BTreeMap::from([(setup.decoder.clone(), setup.ordinal + 1)]);
    assemble(&next, &[encode_instance(setup, 1)])
}

fn loaded(bytes: &[u8]) -> Setup {
    load(bytes).unwrap().records[0]
        .parsed
        .clone()
        .unwrap()
        .setup
}

#[test]
fn filled_roles_round_trip_in_version_4() {
    let mut setup = bus(4);
    setup.filled.extend(["d0".to_owned(), "d2".to_owned()]);
    let bytes = save(&setup);
    assert_eq!(bytes[0], 4);
    let back = loaded(&bytes);
    assert_eq!(back, setup);
    assert!(back.is_filled("d0") && back.is_filled("d2") && !back.is_filled("d1"));
    // The output is canonical.
    assert_eq!(save(&back), bytes);
}

#[test]
fn version_3_is_written_when_nothing_needs_4() {
    let setup = bus(4);
    let bytes = save(&setup);
    assert_eq!(bytes[0], 3);
    assert_eq!(loaded(&bytes), setup);
    // A filled role whose channel was taken away is not written: it does not count.
    let mut stale = bus(2);
    stale.filled.insert("d5".to_owned());
    let bytes = save(&stale);
    assert_eq!(bytes[0], 3);
    assert!(loaded(&bytes).filled.is_empty());
}

#[test]
fn more_than_16_options_need_version_4() {
    // Options this build does not know are skipped on loading, so any decoder carries them.
    let mut setup = bus(1);
    for i in 0..17 {
        setup
            .options
            .insert(format!("o{i:02}"), Value::Boolean(true));
    }
    let bytes = save(&setup);
    assert_eq!(bytes[0], 4);
    let decoded = load(&bytes).unwrap();
    assert_eq!(
        decoded.records[0].parsed.as_ref().unwrap().skipped_options,
        17
    );
    // The same record in a version-3 payload is refused.
    let mut as_3 = bytes.clone();
    as_3[0] = 3;
    assert!(matches!(load(&as_3), Err(Rejection::Invalid(_))));
}

// ---- a hand encoder of the contract -------------------------------------------------------

fn varint(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let low = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(low);
            return out;
        }
        out.push(low | 0x80);
    }
}

fn string(s: &str) -> Vec<u8> {
    let mut out = varint(s.len() as u64);
    out.extend_from_slice(s.as_bytes());
    out
}

fn framed(content: &[u8]) -> Vec<u8> {
    let mut out = varint(content.len() as u64);
    out.extend_from_slice(content);
    out
}

/// A record of `BUS_VALUE` with lines `d0`, `d1` on channels 0 and 1, the given flags and the given
/// bytes after the channels block (a filled block, or nothing).
fn record(flags: u8, after_channels: &[u8]) -> Vec<u8> {
    let mut out = varint(1);
    out.extend(string(BUS_VALUE.id));
    out.extend(varint(1));
    out.extend(varint(1));
    out.extend(string(""));
    out.extend(varint(0));
    out.push(flags);
    out.extend(varint(2));
    for line in 0..2u64 {
        out.extend(string(&format!("d{line}")));
        out.push(0);
        out.extend(varint(line));
    }
    out.extend_from_slice(after_channels);
    out.extend(varint(0));
    out.extend(framed(&varint(0)));
    out
}

fn payload(version: u8, record: &[u8]) -> Vec<u8> {
    let mut out = vec![version];
    out.extend(varint(1));
    out.extend(string(BUS_VALUE.id));
    out.extend(varint(2));
    out.extend(varint(1));
    out.extend(framed(record));
    out
}

fn filled(roles: &[&str]) -> Vec<u8> {
    let mut out = varint(roles.len() as u64);
    for role in roles {
        out.extend(string(role));
    }
    out
}

#[test]
fn the_hand_encoding_reads_as_the_contract_says() {
    let setup = loaded(&payload(4, &record(1 | 4, &filled(&["d0", "d1"]))));
    assert!(setup.is_filled("d0") && setup.is_filled("d1"));
    // Version 3 has no filled block.
    assert!(loaded(&payload(3, &record(1, &[]))).filled.is_empty());
}

#[test]
fn version_4_is_refused_when_no_record_needs_it() {
    // The writer would write 3, so 4 would not write back the same.
    assert_eq!(
        rejected(&payload(4, &record(1, &[]))),
        "no record needs the version of the section"
    );
}

#[test]
fn every_invalid_filled_block_says_what_is_wrong() {
    assert_eq!(
        rejected(&payload(4, &record(1 | 4, &filled(&[])))),
        "a filled block is empty"
    );
    assert_eq!(
        rejected(&payload(4, &record(1 | 4, &filled(&["d5"])))),
        "a filled role has no channel"
    );
    assert_eq!(
        rejected(&payload(4, &record(1 | 4, &filled(&["d1", "d0"])))),
        "filled roles are not in ascending order"
    );
    assert_eq!(
        rejected(&payload(4, &record(1 | 4, &filled(&["d0", "d0"])))),
        "filled roles are not in ascending order"
    );
    // More filled roles than channels.
    assert!(matches!(
        load(&payload(4, &record(1 | 4, &filled(&["d0", "d1", "d2"])))),
        Err(Rejection::Invalid(_))
    ));
    // Bit 2 in version 3, and the bits above it in version 4.
    assert_eq!(
        rejected(&payload(3, &record(1 | 4, &filled(&["d0"])))),
        "a reserved bit is set"
    );
    assert_eq!(
        rejected(&payload(4, &record(1 | 8, &[]))),
        "a reserved bit is set"
    );
    // A count past the end of the record.
    assert!(matches!(
        load(&payload(4, &record(1 | 4, &varint(2)))),
        Err(Rejection::Invalid(_))
    ));
}

#[test]
fn a_version_above_5_is_newer() {
    assert_eq!(rejected(&[6, 0, 0]), "newer");
    assert_eq!(rejected(&[1, 0]), "too old");
}
