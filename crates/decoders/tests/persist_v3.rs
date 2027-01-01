//! `DECO` 3 and `DANN` 2 (`specs/027-virtual-channels/contracts/deco-section-3.md`): channel
//! references of every kind, ordinals, old and newer versions, the invalid payloads, the references
//! left unassigned on loading, and random payloads (T024, T027).
//!
//! The invalid vectors are written byte by byte with a tiny encoder of their own, independent of
//! the writer under test.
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
use la_decoders::error::{STACK_CYCLE, STACK_TOO_DEEP, VIRTUAL_CHANNEL_UNKNOWN};
use la_decoders::model::{Annotation, Kind, Shape, Style, Target, Text};
use la_decoders::persist::Rejection;
use la_decoders::persist::dann::{self, Block};
use la_decoders::persist::deco::{self, Context, Decoded, assemble, encode_instance};
use la_decoders::registry::Registry;
use la_decoders::setup::Setup;
use la_decoders::testing::{self, BUS_VALUE, COPY};

const CHANNELS: u8 = 4;

fn context(registry: &Registry) -> Context<'_> {
    Context {
        registry,
        channels: CHANNELS,
    }
}

fn virt(instance: u32, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

/// An instance of `COPY` reading `input`.
fn copy(id: u32, ordinal: u32, input: ChannelRef) -> Setup {
    let mut setup = Setup::new(id, COPY.id);
    setup.ordinal = ordinal;
    setup.channels.insert("in".into(), input);
    setup
}

/// An instance of `BUS_VALUE` with the bus lines `lines`.
fn bus(id: u32, ordinal: u32, lines: &[ChannelRef]) -> Setup {
    let mut setup = Setup::new(id, BUS_VALUE.id);
    setup.ordinal = ordinal;
    for (line, channel) in lines.iter().enumerate() {
        setup.channels.insert(format!("d{line}"), *channel);
    }
    setup
}

/// The payload of `setups` (in this order) with the next ordinals one above the highest.
fn save(setups: &[Setup]) -> Vec<u8> {
    let mut next: BTreeMap<String, u32> = BTreeMap::new();
    for s in setups {
        let slot = next.entry(s.decoder.clone()).or_insert(1);
        *slot = (*slot).max(s.ordinal + 1);
    }
    let records: Vec<Vec<u8>> = setups.iter().map(|s| encode_instance(s, 1)).collect();
    assemble(&next, &records)
}

fn load(bytes: &[u8]) -> Result<Decoded, Rejection> {
    let registry = testing::registry();
    deco::decode(bytes, &context(&registry))
}

fn rejected(bytes: &[u8]) -> String {
    match load(bytes) {
        Err(Rejection::Invalid(why)) => why.0.to_owned(),
        Err(Rejection::Newer) => "newer".to_owned(),
        Err(Rejection::TooOld) => "too old".to_owned(),
        Ok(_) => panic!("accepted"),
    }
}

/// The setups of a loaded payload, in record order.
fn setups(decoded: &Decoded) -> Vec<Setup> {
    decoded
        .records
        .iter()
        .map(|r| r.parsed.clone().unwrap().setup)
        .collect()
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

fn physical(index: u64) -> Vec<u8> {
    [vec![0], varint(index)].concat()
}

fn virtual_ref(instance: u64, channel: u64) -> Vec<u8> {
    [vec![2], varint(instance), varint(channel)].concat()
}

/// A record with no source, no inputs, no options and no generator options; `roles` are written
/// as given (the reference bytes are raw).
fn record(id: u64, decoder: &str, ordinal: u64, roles: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = varint(id);
    out.extend(string(decoder));
    out.extend(varint(1));
    out.extend(varint(ordinal));
    out.extend(string(""));
    out.extend(varint(0));
    out.push(1);
    out.extend(varint(roles.len() as u64));
    for (role, reference) in roles {
        out.extend(string(role));
        out.extend(reference);
    }
    out.extend(varint(0));
    out.extend(framed(&varint(0)));
    out
}

fn payload(next: &[(&str, u64)], records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![3];
    out.extend(varint(next.len() as u64));
    for (decoder, n) in next {
        out.extend(string(decoder));
        out.extend(varint(*n));
    }
    out.extend(varint(records.len() as u64));
    for r in records {
        out.extend(framed(r));
    }
    out
}

const NEXT: &[(&str, u64)] = &[("test.bus_value", 9), ("test.copy", 9)];

// ---- DECO 3 -----------------------------------------------------------------------------------

#[test]
fn every_kind_of_reference_round_trips_with_ordinals_and_forward_references() {
    let saved = vec![
        copy(1, 1, ChannelRef::Physical(0)),
        copy(2, 2, virt(1, 0)),
        bus(
            3,
            1,
            &[
                virt(2, 0),
                ChannelRef::Constant(true),
                ChannelRef::Physical(3),
            ],
        ),
        // A reference to a record that comes later.
        copy(4, 5, virt(5, 0)),
        copy(5, 4, ChannelRef::Constant(false)),
    ];
    let bytes = save(&saved);
    let decoded = load(&bytes).unwrap();
    assert!(decoded.unassigned.is_empty());
    assert_eq!(setups(&decoded), saved);
    assert_eq!(
        decoded.next_ordinals,
        BTreeMap::from([("test.bus_value".into(), 2), ("test.copy".into(), 6)])
    );
    // Writing what was read gives the same bytes.
    let records: Vec<Vec<u8>> = setups(&decoded)
        .iter()
        .map(|s| encode_instance(s, 1))
        .collect();
    assert_eq!(assemble(&decoded.next_ordinals, &records), bytes);
    let raws: Vec<Vec<u8>> = decoded.records.iter().map(|r| r.raw.clone()).collect();
    assert_eq!(assemble(&decoded.next_ordinals, &raws), bytes);
}

#[test]
fn a_next_ordinal_above_every_ordinal_is_kept_as_saved() {
    let bytes = payload(
        &[("test.copy", 40), ("vendor.gone", 3)],
        &[record(1, "test.copy", 7, &[("in", physical(0))])],
    );
    let decoded = load(&bytes).unwrap();
    assert_eq!(decoded.next_ordinals.get("test.copy"), Some(&40));
    // A decoder without instances keeps its next ordinal too.
    assert_eq!(decoded.next_ordinals.get("vendor.gone"), Some(&3));
    let raws: Vec<Vec<u8>> = decoded.records.iter().map(|r| r.raw.clone()).collect();
    assert_eq!(assemble(&decoded.next_ordinals, &raws), bytes);
}

#[test]
fn older_versions_are_too_old_and_newer_ones_newer() {
    assert_eq!(rejected(&[1, 0]), "too old");
    assert_eq!(rejected(&[2, 0]), "too old");
    assert_eq!(rejected(&[6, 0, 0]), "newer");
    assert_eq!(rejected(&[0, 0, 0]), "the version is not 3, 4 or 5");
    let dann_context = dann::Context {
        capture_length: 100,
        channels: CHANNELS,
        instances: &[1],
    };
    assert_eq!(
        dann::decode(&[1, 0, 0], &dann_context),
        Err(Rejection::TooOld)
    );
    assert_eq!(
        dann::decode(&[3, 0, 0], &dann_context),
        Err(Rejection::Newer)
    );
    assert!(matches!(
        dann::decode(&[0, 0, 0], &dann_context),
        Err(Rejection::Invalid(_))
    ));
}

#[test]
fn every_invalid_payload_says_what_is_wrong() {
    let one = |roles: &[(&str, Vec<u8>)]| payload(NEXT, &[record(1, "test.copy", 1, roles)]);
    // A reference with an unknown tag; a constant that is neither 0 nor 1.
    assert_eq!(
        rejected(&one(&[("in", vec![7, 0])])),
        "a channel reference has an unknown tag"
    );
    assert_eq!(
        rejected(&one(&[("in", vec![1, 2])])),
        "a constant level is neither 0 nor 1"
    );
    // Indexes out of range: a physical channel the capture lacks, a virtual channel above 31.
    assert_eq!(
        rejected(&one(&[("in", physical(u64::from(CHANNELS)))])),
        "a channel is beyond the capture"
    );
    assert_eq!(
        rejected(&one(&[("in", physical(256))])),
        "a count or number is beyond its limit"
    );
    let two = |reference: Vec<u8>| {
        payload(
            NEXT,
            &[
                record(1, "test.copy", 1, &[("in", physical(0))]),
                record(2, "test.copy", 2, &[("in", reference)]),
            ],
        )
    };
    assert_eq!(
        rejected(&two(virtual_ref(1, 32))),
        "a count or number is beyond its limit"
    );
    // A virtual reference to its own record and to a record that does not exist.
    assert_eq!(
        rejected(&two(virtual_ref(2, 0))),
        "a record refers to its own channels"
    );
    assert_eq!(
        rejected(&two(virtual_ref(9, 0))),
        "a virtual reference names no record"
    );
    // Ordinals: repeated within a decoder, not below the next ordinal, a decoder missing from
    // the table.
    let repeated = payload(
        NEXT,
        &[
            record(1, "test.copy", 3, &[("in", physical(0))]),
            record(2, "test.copy", 3, &[("in", physical(1))]),
        ],
    );
    assert_eq!(rejected(&repeated), "an ordinal repeats");
    let not_below = payload(
        &[("test.copy", 3)],
        &[record(1, "test.copy", 3, &[("in", physical(0))])],
    );
    assert_eq!(
        rejected(&not_below),
        "an ordinal is not below the next ordinal of its decoder"
    );
    let missing = payload(&[], &[record(1, "test.copy", 1, &[("in", physical(0))])]);
    assert_eq!(
        rejected(&missing),
        "an ordinal is not below the next ordinal of its decoder"
    );
    // The same ordinal for two decoders is fine.
    let shared = payload(
        NEXT,
        &[
            record(1, "test.copy", 1, &[("in", physical(0))]),
            record(2, "test.bus_value", 1, &[("d0", physical(1))]),
        ],
    );
    assert!(load(&shared).is_ok());
    // An ordinal of 0; next ordinals out of order or of 0.
    assert_eq!(
        rejected(&payload(NEXT, &[record(1, "test.copy", 0, &[])])),
        "an ordinal is outside 1..=2^32-1"
    );
    assert_eq!(
        rejected(&payload(&[("test.copy", 2), ("test.bus_value", 2)], &[])),
        "the next ordinals are not in ascending decoder order"
    );
    assert_eq!(
        rejected(&payload(&[("test.copy", 0)], &[])),
        "a next ordinal is outside 1..=2^32-1"
    );
    // More than 96 role entries.
    let mut many = record(1, "test.copy", 1, &[]);
    let at = many.len() - 3; // the role count, before the options and the generator block
    assert_eq!(many[at], 0);
    many[at] = 97;
    assert_eq!(
        rejected(&payload(NEXT, &[many])),
        "a count or number is beyond its limit"
    );
    // Roles repeated or not in ascending order.
    let bus = |roles: &[(&str, Vec<u8>)]| payload(NEXT, &[record(1, "test.bus_value", 1, roles)]);
    assert_eq!(
        rejected(&bus(&[("d0", physical(0)), ("d0", physical(1))])),
        "roles are not in ascending order"
    );
    assert_eq!(
        rejected(&bus(&[("d1", physical(0)), ("d0", physical(1))])),
        "roles are not in ascending order"
    );
    // For a known decoder: a role it does not declare, a bus line beyond `max`, a gap.
    assert_eq!(
        rejected(&one(&[("clock", physical(0))])),
        "a role is unknown to its decoder"
    );
    assert_eq!(
        rejected(&bus(&[("d8", physical(0))])),
        "a role is unknown to its decoder"
    );
    assert_eq!(
        rejected(&bus(&[("d0", physical(0)), ("d2", physical(1))])),
        "the lines of a bus have a gap"
    );
    // Bytes after the last record.
    let mut trailing = payload(NEXT, &[record(1, "test.copy", 1, &[("in", physical(0))])]);
    trailing.push(0);
    assert_eq!(rejected(&trailing), "bytes remain after the last record");
}

#[test]
fn an_unknown_decoders_record_with_references_is_written_back_unchanged() {
    let unknown = record(
        2,
        "vendor.future",
        1,
        &[("a", virtual_ref(1, 3)), ("z", vec![1, 1])],
    );
    let bytes = payload(
        &[("test.copy", 2), ("vendor.future", 2)],
        &[
            record(1, "test.copy", 1, &[("in", physical(0))]),
            unknown.clone(),
        ],
    );
    let decoded = load(&bytes).unwrap();
    assert!(decoded.records[1].parsed.is_none());
    assert_eq!(decoded.records[1].raw, unknown);
    assert!(decoded.unassigned.is_empty());
    let raws: Vec<Vec<u8>> = decoded.records.iter().map(|r| r.raw.clone()).collect();
    assert_eq!(assemble(&decoded.next_ordinals, &raws), bytes);
}

#[test]
fn a_cycle_loads_with_the_later_reference_left_unassigned() {
    // 1 reads Q of 2 and 2 reads Q of 1: the reference of 2, met later, closes the cycle.
    let bytes = save(&[copy(1, 1, virt(2, 0)), copy(2, 2, virt(1, 0))]);
    let first = load(&bytes).unwrap();
    assert_eq!(first.unassigned, vec![(2, STACK_CYCLE)]);
    let loaded = setups(&first);
    assert_eq!(loaded[0].channels.get("in"), Some(&virt(2, 0)));
    assert!(loaded[1].channels.is_empty());
    // The same on every load.
    for _ in 0..5 {
        assert_eq!(load(&bytes).unwrap(), first);
    }
}

#[test]
fn a_chain_too_deep_loads_with_the_later_reference_left_unassigned() {
    // A chain of five instances, saved in reverse: the references are met 5, 4, 3, 2; the last
    // one met (2 reading 1) is the one that makes the chain five deep.
    let chain: Vec<Setup> = (1..=5)
        .rev()
        .map(|id| {
            let input = if id == 1 {
                ChannelRef::Physical(0)
            } else {
                virt(id - 1, 0)
            };
            copy(id, id, input)
        })
        .collect();
    let bytes = save(&chain);
    let first = load(&bytes).unwrap();
    assert_eq!(first.unassigned, vec![(2, STACK_TOO_DEEP)]);
    let loaded = setups(&first);
    let two = loaded.iter().find(|s| s.instance == 2).unwrap();
    assert!(two.channels.is_empty());
    let five = loaded.iter().find(|s| s.instance == 5).unwrap();
    assert_eq!(five.channels.get("in"), Some(&virt(4, 0)));
    for _ in 0..5 {
        assert_eq!(load(&bytes).unwrap(), first);
    }
}

#[test]
fn a_channel_the_source_does_not_declare_is_left_unassigned_and_reported_once() {
    let bytes = save(&[
        copy(1, 1, ChannelRef::Physical(0)),
        bus(2, 1, &[virt(1, 5), virt(1, 7), ChannelRef::Physical(1)]),
    ]);
    let decoded = load(&bytes).unwrap();
    assert_eq!(decoded.unassigned, vec![(2, VIRTUAL_CHANNEL_UNKNOWN)]);
    let channels = &setups(&decoded)[1].channels;
    assert_eq!(channels.len(), 1);
    assert_eq!(channels.get("d2"), Some(&ChannelRef::Physical(1)));
}

// ---- DANN 2 -----------------------------------------------------------------------------------

fn point(at: u64, target: Target) -> Annotation {
    Annotation {
        kind: Kind::Point { at },
        target,
        style: Style {
            colour: Some(2),
            shape: Shape::Dot,
        },
        text: Text::Literal("x".into()),
        error: false,
    }
}

fn rich_blocks() -> Vec<Block> {
    vec![Block {
        instance: 3,
        decoder_version: 7,
        setup_version: 1,
        covered: 90,
        incomplete: false,
        annotations: vec![
            point(1, Target::Lane),
            point(2, Target::Channel(ChannelRef::Physical(1))),
            point(3, Target::Channel(virt(2, 0))),
            point(4, Target::Channel(ChannelRef::Constant(true))),
            point(5, Target::Channel(ChannelRef::Constant(false))),
        ],
        items: vec![],
    }]
}

const DANN_CONTEXT: dann::Context<'static> = dann::Context {
    capture_length: 100,
    channels: CHANNELS,
    instances: &[1, 2, 3],
};

#[test]
fn the_four_kinds_of_target_and_the_decoder_version_round_trip() {
    let blocks = rich_blocks();
    let bytes = dann::encode(&blocks);
    assert_eq!(bytes[0], 2);
    let read = dann::decode(&bytes, &DANN_CONTEXT).unwrap();
    assert_eq!(read, blocks);
    assert_eq!(read[0].decoder_version, 7);
    assert_eq!(dann::encode(&read), bytes);
}

#[test]
fn a_virtual_target_must_name_another_instance_of_deco() {
    let mut own = rich_blocks();
    own[0].annotations[2].target = Target::Channel(virt(3, 0));
    assert!(matches!(
        dann::decode(&dann::encode(&own), &DANN_CONTEXT),
        Err(Rejection::Invalid(_))
    ));
    let mut missing = rich_blocks();
    missing[0].annotations[2].target = Target::Channel(virt(9, 0));
    assert!(matches!(
        dann::decode(&dann::encode(&missing), &DANN_CONTEXT),
        Err(Rejection::Invalid(_))
    ));
    let mut beyond = rich_blocks();
    beyond[0].annotations[1].target = Target::Channel(ChannelRef::Physical(CHANNELS));
    assert!(matches!(
        dann::decode(&dann::encode(&beyond), &DANN_CONTEXT),
        Err(Rejection::Invalid(_))
    ));
}

// ---- random payloads (T027) -------------------------------------------------------------------

/// A small deterministic generator (the style of `crates/session/tests/fuzz.rs`).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A `DECO` payload that was accepted writes back as it was read.
fn check_deco(registry: &Registry, bytes: &[u8]) {
    let Ok(decoded) = deco::decode(bytes, &context(registry)) else {
        return;
    };
    let mut rebuilt = Vec::new();
    for r in &decoded.records {
        let left = decoded.unassigned.iter().any(|(id, _)| *id == r.id);
        if let Some(p) = r
            .parsed
            .as_ref()
            .filter(|p| p.skipped_options == 0 && !left)
        {
            assert_eq!(
                encode_instance(&p.setup, p.decoder_version),
                r.raw,
                "a record was accepted but is not canonical"
            );
        }
        rebuilt.push(r.raw.clone());
    }
    assert_eq!(
        assemble(&decoded.next_ordinals, &rebuilt),
        bytes,
        "an accepted payload does not write back"
    );
}

fn check_dann(bytes: &[u8]) {
    if let Ok(blocks) = dann::decode(bytes, &DANN_CONTEXT) {
        assert_eq!(dann::encode(&blocks), bytes);
    }
}

fn mutate(random: &mut Random, base: &[u8]) -> Vec<u8> {
    let mut bytes = base.to_vec();
    for _ in 0..=random.below(4) {
        match random.below(4) {
            0 if !bytes.is_empty() => {
                let at = random.below(bytes.len());
                bytes[at] = random.next() as u8;
            }
            1 if !bytes.is_empty() => {
                let at = random.below(bytes.len());
                bytes.remove(at);
            }
            2 => {
                let at = random.below(bytes.len() + 1);
                bytes.insert(at, random.next() as u8);
            }
            _ => {
                let cut = random.below(bytes.len() + 1);
                bytes.truncate(cut);
            }
        }
    }
    bytes
}

fn rich_deco() -> Vec<u8> {
    save(&[
        copy(1, 1, ChannelRef::Physical(0)),
        copy(2, 2, virt(1, 0)),
        bus(
            3,
            1,
            &[
                virt(2, 0),
                ChannelRef::Constant(true),
                ChannelRef::Physical(3),
            ],
        ),
        copy(4, 3, virt(3, 0)),
    ])
}

#[test]
fn every_single_byte_change_of_the_payloads_is_handled() {
    let registry = testing::registry();
    let deco_bytes = rich_deco();
    let dann_bytes = dann::encode(&rich_blocks());
    for (bytes, is_deco) in [(&deco_bytes, true), (&dann_bytes, false)] {
        for at in 0..bytes.len() {
            for value in [0_u8, 1, 2, 3, 4, 0x1f, 0x20, 0x7f, 0x80, 0xff] {
                let mut mutated = bytes.clone();
                mutated[at] = value;
                if is_deco {
                    check_deco(&registry, &mutated);
                } else {
                    check_dann(&mutated);
                }
            }
        }
        for cut in 0..bytes.len() {
            if is_deco {
                check_deco(&registry, &bytes[..cut]);
            } else {
                check_dann(&bytes[..cut]);
            }
        }
    }
}

#[test]
fn seeded_random_and_mutated_payloads_never_panic() {
    let registry = testing::registry();
    let iterations: u64 = std::env::var("LA_DECO_FUZZ_ITERATIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let deco_base = rich_deco();
    let dann_base = dann::encode(&rich_blocks());
    let mut random = Random(0x5eed_0027);
    for _ in 0..iterations {
        check_deco(&registry, &mutate(&mut random, &deco_base));
        check_dann(&mutate(&mut random, &dann_base));
        // Bytes from nothing, starting with each version.
        let length = random.below(48);
        let mut noise: Vec<u8> = (0..length).map(|_| random.next() as u8).collect();
        if let Some(first) = noise.first_mut() {
            *first = 3;
        }
        check_deco(&registry, &noise);
        if let Some(first) = noise.first_mut() {
            *first = 2;
        }
        check_dann(&noise);
    }
}
