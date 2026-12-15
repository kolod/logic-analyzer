//! The `DECO` section with item inputs (decoder API 1.4, spec 021, research R4), in payload version 3
//! (`specs/027-virtual-channels/contracts/deco-section-3.md`).
//!
//! The vectors are written here byte by byte with a tiny encoder of their own, independent of the
//! writer under test.
#![cfg(feature = "test-support")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::collections::BTreeMap;

use la_decoders::persist::Rejection;
use la_decoders::persist::deco::{
    Context, Record, assemble, decode, encode_instance, record_identity,
};
use la_decoders::registry::Registry;
use la_decoders::setup::Setup;
use la_decoders::testing::{self, LOWER_BYTES, TWO_ROLES};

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

fn record(content: &[u8]) -> Vec<u8> {
    let mut out = varint(content.len() as u64);
    out.extend_from_slice(content);
    out
}

/// A record of the test decoders (its ordinal is its id): `source` as saved (0 = capture), `flags`,
/// an inputs block when given, the channel `clock` on physical channel 0 when `channels`.
fn spec(
    id: u64,
    decoder: &str,
    source: u64,
    flags: u8,
    inputs: Option<&[(&str, u64)]>,
    channels: bool,
) -> Vec<u8> {
    let mut out = varint(id);
    out.extend(string(decoder));
    out.extend(varint(1));
    out.extend(varint(id));
    out.extend(string(""));
    out.extend(varint(source));
    out.push(flags);
    if let Some(inputs) = inputs {
        out.extend(varint(inputs.len() as u64));
        for (role, instance) in inputs {
            out.extend(string(role));
            out.extend(varint(*instance + 1));
        }
    }
    if channels {
        out.extend(varint(1));
        out.extend(string("clock"));
        out.push(0);
        out.extend(varint(0));
    } else {
        out.extend(varint(0));
    }
    out.extend(varint(0));
    out.extend(record(&varint(0)));
    out
}

/// A version 3 payload whose next ordinals are one above the highest ordinal of each decoder.
fn payload(records: &[Vec<u8>]) -> Vec<u8> {
    let mut next: BTreeMap<String, u64> = BTreeMap::new();
    for r in records {
        if let Some((decoder, ordinal)) = record_identity(r) {
            let slot = next.entry(decoder).or_insert(1);
            *slot = (*slot).max(u64::from(ordinal) + 1);
        }
    }
    let mut out = vec![3];
    out.extend(varint(next.len() as u64));
    for (decoder, n) in &next {
        out.extend(string(decoder));
        out.extend(varint(*n));
    }
    out.extend(varint(records.len() as u64));
    for r in records {
        out.extend(record(r));
    }
    out
}

fn context(registry: &Registry) -> Context<'_> {
    Context {
        registry,
        channels: 4,
    }
}

fn rejected(bytes: &[u8]) -> String {
    let registry = testing::registry();
    match decode(bytes, &context(&registry)) {
        Err(Rejection::Invalid(why)) => why.0.to_owned(),
        Err(Rejection::Newer) => "newer".to_owned(),
        Err(Rejection::TooOld) => "too old".to_owned(),
        Ok(_) => panic!("accepted"),
    }
}

fn producer(id: u64) -> Vec<u8> {
    spec(id, LOWER_BYTES.id, 0, 1, None, true)
}

fn reader(id: u64, inputs: &[(&str, u64)]) -> Vec<u8> {
    spec(id, TWO_ROLES.id, 0, 3, Some(inputs), false)
}

/// The next ordinals of the setups.
fn ordinals(setups: &[&Setup]) -> BTreeMap<String, u32> {
    let mut next = BTreeMap::new();
    for setup in setups {
        let slot = next.entry(setup.decoder.clone()).or_insert(1);
        *slot = (*slot).max(setup.ordinal + 1);
    }
    next
}

#[test]
fn a_section_without_item_inputs_is_written_as_version_3() {
    let mut setup = testing::setup(&LOWER_BYTES, 1);
    setup.lane_visible = true;
    let bytes = assemble(&ordinals(&[&setup]), &[encode_instance(&setup, 1)]);
    assert_eq!(bytes[0], 3);
    assert_eq!(bytes, payload(&[producer(1)]));
}

#[test]
fn an_instance_with_inputs_is_written_with_its_flag_and_block() {
    let low = testing::setup(&LOWER_BYTES, 1);
    let mut two = testing::setup_roles(&TWO_ROLES, 3, &[("b", 2), ("a", 1)]);
    two.lane_visible = true;
    two.ordinal = 3;
    let mut other = testing::setup(&LOWER_BYTES, 2);
    other.ordinal = 2;
    let bytes = assemble(
        &ordinals(&[&low, &other, &two]),
        &[
            encode_instance(&low, 1),
            encode_instance(&other, 1),
            encode_instance(&two, 1),
        ],
    );
    assert_eq!(
        bytes,
        payload(&[producer(1), producer(2), reader(3, &[("a", 1), ("b", 2)])])
    );
}

#[test]
fn inputs_round_trip_and_older_versions_are_too_old() {
    let registry = testing::registry();
    let low = testing::setup(&LOWER_BYTES, 1);
    let mut two = testing::setup_roles(&TWO_ROLES, 2, &[("a", 1)]);
    two.lane_visible = true;
    let next = ordinals(&[&low, &two]);
    let bytes = assemble(&next, &[encode_instance(&low, 1), encode_instance(&two, 1)]);
    let decoded = decode(&bytes, &context(&registry)).unwrap();
    assert_eq!(decoded.records.len(), 2);
    let parsed = decoded.records[1].parsed.clone().unwrap();
    assert_eq!(parsed.setup.inputs, two.inputs);
    assert_eq!(parsed.setup.below(), vec![1]);
    let raws: Vec<Vec<u8>> = decoded.records.iter().map(|r| r.raw.clone()).collect();
    assert_eq!(assemble(&decoded.next_ordinals, &raws), bytes);
    // Payloads of versions 1 and 2 are no longer read.
    assert_eq!(rejected(&[1, 0]), "too old");
    assert_eq!(rejected(&[2, 0]), "too old");
}

#[test]
fn a_newer_version_is_refused_as_newer() {
    assert_eq!(rejected(&[4, 0, 0]), "newer");
}

#[test]
fn what_is_invalid_is_refused_and_says_what() {
    // An input that is not an earlier record.
    let forward = payload(&[reader(2, &[("a", 5)]), producer(5)]);
    assert!(
        rejected(&forward).contains("earlier"),
        "{}",
        rejected(&forward)
    );
    // A role repeated or out of order.
    let repeated = payload(&[producer(1), reader(2, &[("a", 1), ("a", 1)])]);
    assert!(!rejected(&repeated).is_empty());
    let unordered = payload(&[producer(1), reader(2, &[("b", 1), ("a", 1)])]);
    assert!(!rejected(&unordered).is_empty());
    // An unknown role.
    let unknown = payload(&[producer(1), reader(2, &[("zzz", 1)])]);
    assert!(!rejected(&unknown).is_empty());
    // A count of 0 and a count above 4.
    let mut empty = spec(2, TWO_ROLES.id, 0, 3, Some(&[]), false);
    let zero = payload(&[producer(1), empty]);
    assert!(!rejected(&zero).is_empty());
    empty = spec(
        2,
        TWO_ROLES.id,
        0,
        3,
        Some(&[("a", 1), ("b", 1), ("c", 1), ("d", 1), ("e", 1)]),
        false,
    );
    let many = payload(&[producer(1), empty]);
    assert!(!rejected(&many).is_empty());
    // Bytes remaining in a record.
    let mut extra = reader(2, &[("a", 1)]);
    extra.push(0);
    let remaining = payload(&[producer(1), extra]);
    assert!(!rejected(&remaining).is_empty());
    // The flag bit with the decoder's own `source` also set to an instance: the record is read, the
    // setup validation (not this reader) refuses the combination; the reader needs the source to be an
    // earlier record.
    let bad_source = payload(
        &[
            producer(1),
            spec(2, TWO_ROLES.id, 9, 3, Some(&[("a", 1)]), false),
        ],
    );
    assert!(rejected(&bad_source).contains("earlier"));
}

#[test]
fn a_chain_over_four_deep_through_an_input_is_refused() {
    let registry = testing::registry();
    let ok = payload(
        &[
            producer(1),
            reader(2, &[("a", 1)]),
            reader(3, &[("a", 2)]),
            reader(4, &[("a", 3)]),
        ],
    );
    assert_eq!(decode(&ok, &context(&registry)).unwrap().records.len(), 4);
    let deep = payload(
        &[
            producer(1),
            reader(2, &[("a", 1)]),
            reader(3, &[("a", 2)]),
            reader(4, &[("a", 3)]),
            reader(5, &[("a", 4), ("b", 1)]),
        ],
    );
    assert!(rejected(&deep).contains("deeper"), "{}", rejected(&deep));
}

#[test]
fn an_unknown_decoders_record_is_kept_as_bytes() {
    let registry = testing::registry();
    let unknown = spec(9, "future.decoder", 0, 1, None, true);
    let bytes = payload(&[producer(1), reader(2, &[("a", 1)]), unknown.clone()]);
    let decoded = decode(&bytes, &context(&registry)).unwrap();
    let records: &[Record] = &decoded.records;
    assert!(records[2].parsed.is_none());
    assert_eq!(records[2].raw, unknown);
    let raws: Vec<Vec<u8>> = records.iter().map(|r| r.raw.clone()).collect();
    let again = assemble(&decoded.next_ordinals, &raws);
    assert_eq!(again, bytes);
}

#[test]
fn setup_new_has_no_inputs() {
    assert!(Setup::new(1, "x").inputs.is_empty());
}
