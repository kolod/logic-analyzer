//! The `DECO` section with item inputs: payload version 2 (decoder API 1.4, spec 021, research R4).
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

use la_decoders::persist::Rejection;
use la_decoders::persist::deco::{Context, Record, assemble, decode, encode_instance};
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

/// A record of the test decoders: `source` as saved (0 = capture), `flags`, an inputs block when given,
/// the channel `clock` on 0 when `channels`.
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
        out.extend(varint(0));
    } else {
        out.extend(varint(0));
    }
    out.extend(varint(0));
    out.extend(record(&varint(0)));
    out
}

fn payload(version: u8, records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![version];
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
        Ok(_) => panic!("accepted"),
    }
}

fn producer(id: u64) -> Vec<u8> {
    spec(id, LOWER_BYTES.id, 0, 1, None, true)
}

fn reader(id: u64, inputs: &[(&str, u64)]) -> Vec<u8> {
    spec(id, TWO_ROLES.id, 0, 3, Some(inputs), false)
}

#[test]
fn a_section_without_item_inputs_is_written_as_version_1() {
    let mut setup = testing::setup(&LOWER_BYTES, 1);
    setup.lane_visible = true;
    let bytes = assemble(&[encode_instance(&setup, 1)]);
    assert_eq!(bytes[0], 1);
    assert_eq!(bytes, payload(1, &[producer(1)]));
}

#[test]
fn an_instance_with_inputs_is_written_as_version_2_with_its_flag_and_block() {
    let low = testing::setup(&LOWER_BYTES, 1);
    let mut two = testing::setup_roles(&TWO_ROLES, 3, &[("b", 2), ("a", 1)]);
    two.lane_visible = true;
    let other = testing::setup(&LOWER_BYTES, 2);
    let bytes = assemble(&[
        encode_instance(&low, 1),
        encode_instance(&other, 1),
        encode_instance(&two, 1),
    ]);
    assert_eq!(bytes[0], 2);
    assert_eq!(
        bytes,
        payload(
            2,
            &[producer(1), producer(2), reader(3, &[("a", 1), ("b", 2)])]
        )
    );
}

#[test]
fn version_2_round_trips_and_a_version_1_payload_still_reads() {
    let registry = testing::registry();
    let low = testing::setup(&LOWER_BYTES, 1);
    let mut two = testing::setup_roles(&TWO_ROLES, 2, &[("a", 1)]);
    two.lane_visible = true;
    let bytes = assemble(&[encode_instance(&low, 1), encode_instance(&two, 1)]);
    let records = decode(&bytes, &context(&registry)).unwrap();
    assert_eq!(records.len(), 2);
    let parsed = records[1].parsed.clone().unwrap();
    assert_eq!(parsed.setup.inputs, two.inputs);
    assert_eq!(parsed.setup.below(), vec![1]);
    let again = assemble(&records.iter().map(|r| r.raw.clone()).collect::<Vec<_>>());
    assert_eq!(again, bytes);
    // A version 1 payload (no flag bit) reads as it always did.
    let v1 = payload(1, &[producer(1)]);
    assert_eq!(decode(&v1, &context(&registry)).unwrap().len(), 1);
}

#[test]
fn a_newer_version_is_refused_as_newer() {
    assert_eq!(rejected(&payload(3, &[])), "newer");
}

#[test]
fn what_is_invalid_is_refused_and_says_what() {
    // The flag bit in a version 1 payload.
    let one = payload(1, &[producer(1), reader(2, &[("a", 1)])]);
    assert!(!rejected(&one).is_empty());
    // An input that is not an earlier record.
    let forward = payload(2, &[reader(2, &[("a", 5)]), producer(5)]);
    assert!(
        rejected(&forward).contains("earlier"),
        "{}",
        rejected(&forward)
    );
    // A role repeated or out of order.
    let repeated = payload(2, &[producer(1), reader(2, &[("a", 1), ("a", 1)])]);
    assert!(!rejected(&repeated).is_empty());
    let unordered = payload(2, &[producer(1), reader(2, &[("b", 1), ("a", 1)])]);
    assert!(!rejected(&unordered).is_empty());
    // An unknown role.
    let unknown = payload(2, &[producer(1), reader(2, &[("zzz", 1)])]);
    assert!(!rejected(&unknown).is_empty());
    // A count of 0 and a count above 4.
    let mut zero = payload(2, &[producer(1)]);
    let mut empty = spec(2, TWO_ROLES.id, 0, 3, Some(&[]), false);
    zero[1] = 2;
    zero.extend(record(&empty));
    assert!(!rejected(&zero).is_empty());
    empty = spec(
        2,
        TWO_ROLES.id,
        0,
        3,
        Some(&[("a", 1), ("b", 1), ("c", 1), ("d", 1), ("e", 1)]),
        false,
    );
    let many = payload(2, &[producer(1), empty]);
    assert!(!rejected(&many).is_empty());
    // Bytes remaining in a record.
    let mut extra = reader(2, &[("a", 1)]);
    extra.push(0);
    let remaining = payload(2, &[producer(1), extra]);
    assert!(!rejected(&remaining).is_empty());
    // The flag bit with the decoder's own `source` also set to an instance: the record is read, the
    // setup validation (not this reader) refuses the combination; the reader needs the source to be an
    // earlier record.
    let bad_source = payload(
        2,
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
        2,
        &[
            producer(1),
            reader(2, &[("a", 1)]),
            reader(3, &[("a", 2)]),
            reader(4, &[("a", 3)]),
        ],
    );
    assert_eq!(decode(&ok, &context(&registry)).unwrap().len(), 4);
    let deep = payload(
        2,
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
fn an_unknown_decoders_record_is_kept_as_bytes_inside_a_version_2_payload() {
    let registry = testing::registry();
    let unknown = spec(9, "future.decoder", 0, 1, None, true);
    let bytes = payload(2, &[producer(1), reader(2, &[("a", 1)]), unknown.clone()]);
    let records: Vec<Record> = decode(&bytes, &context(&registry)).unwrap();
    assert!(records[2].parsed.is_none());
    assert_eq!(records[2].raw, unknown);
    let again = assemble(&records.iter().map(|r| r.raw.clone()).collect::<Vec<_>>());
    assert_eq!(again, bytes);
}

#[test]
fn setup_new_has_no_inputs() {
    assert!(Setup::new(1, "x").inputs.is_empty());
}
