//! `DECO` version 5: text values (`specs/030-logic-expressions/contracts/api-changes.md`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::collections::BTreeMap;

use la_decoders::descriptor::{Descriptor, Dynamic, OptionKind, OptionSpec, TextCheck, TextIssue};
use la_decoders::persist::Rejection;
use la_decoders::persist::deco::{Context, Decoded, assemble, decode, encode_instance};
use la_decoders::registry::Registry;
use la_decoders::setup::{Setup, Value};
use la_decoders::testing::HEALTHY;

static OPTIONS: [OptionSpec; 2] = [
    OptionSpec {
        id: "formulas",
        label: "decoder-test-name",
        kind: OptionKind::Text {
            max_bytes: 16_000,
            multiline: true,
        },
    },
    OptionSpec {
        id: "width",
        label: "decoder-test-name",
        kind: OptionKind::Integer {
            min: 1,
            max: 8,
            default: 1,
        },
    },
];

/// Refuses every text that holds `bad`.
fn check(_: &Setup, _: &str, text: &str, _: TextCheck) -> Vec<TextIssue> {
    if text.contains("bad") {
        vec![TextIssue {
            line: 1,
            column: 1,
            length: 3,
            key: "decoder-test-name",
            args: Vec::new(),
        }]
    } else {
        Vec::new()
    }
}

static DYNAMIC: Dynamic = Dynamic {
    check_text: Some(check),
    channels_of: None,
    free_inputs: None,
    inputs_of: None,
    rename_input: None,
};

static TEXT: Descriptor = Descriptor {
    id: "test.text",
    options: &OPTIONS,
    dynamic: Some(&DYNAMIC),
    ..HEALTHY
};

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(&TEXT).unwrap();
    registry
}

fn load(bytes: &[u8]) -> Result<Decoded, Rejection> {
    let registry = registry();
    decode(
        bytes,
        &Context {
            registry: &registry,
            channels: 8,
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

fn setup(options: &[(&str, Value)]) -> Setup {
    let mut setup = Setup::new(1, TEXT.id);
    for (id, value) in options {
        setup.options.insert((*id).to_owned(), value.clone());
    }
    setup
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

/// The payload of one instance with `setup`.
fn payload(setup: &Setup) -> Vec<u8> {
    let next = BTreeMap::from([(TEXT.id.to_owned(), 2)]);
    assemble(&next, &[encode_instance(setup, 1)])
}

/// `bytes` with the first occurrence of `from` replaced by `to`.
fn patched(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(from.len())
        .position(|w| w == from)
        .expect("the pattern is in the bytes");
    [&bytes[..at], to, &bytes[at + from.len()..]].concat()
}

/// Where the length of the only record is in a payload of [`payload`]: after the version, the
/// count of next ordinals, `test.text` with its length, its next ordinal and the count of records.
const RECORD_LENGTH_AT: usize = 14;

#[test]
fn a_setup_with_a_text_round_trips_byte_for_byte_in_version_5() {
    let formulas = "cs <= not (a(15 downto 12) = \"1110\");\n\twe <= x and y;\n";
    let original = setup(&[("formulas", text(formulas)), ("width", Value::Integer(4))]);
    let bytes = payload(&original);
    assert_eq!(bytes[0], 5);
    let decoded = load(&bytes).unwrap();
    let parsed = decoded.records[0].parsed.as_ref().unwrap();
    assert_eq!(parsed.setup, original);
    assert_eq!(parsed.skipped_options, 0);
    let again = assemble(
        &decoded.next_ordinals,
        &[encode_instance(&parsed.setup, parsed.decoder_version)],
    );
    assert_eq!(again, bytes);
    // An empty text is a text value too.
    assert_eq!(payload(&setup(&[("formulas", text(""))]))[0], 5);
}

#[test]
fn without_a_text_the_writer_writes_the_version_it_wrote_before() {
    assert_eq!(payload(&setup(&[("width", Value::Integer(2))]))[0], 3);
    let mut filled = setup(&[]);
    filled
        .channels
        .insert("clock".to_owned(), la_decoders::ChannelRef::Physical(0));
    filled.filled.insert("clock".to_owned());
    assert_eq!(payload(&filled)[0], 4);
    let mut both = filled.clone();
    both.options.insert("formulas".to_owned(), text("a <= b;"));
    assert_eq!(payload(&both)[0], 5);
}

#[test]
fn version_5_with_no_record_that_needs_it_is_invalid() {
    let mut bytes = payload(&setup(&[("width", Value::Integer(2))]));
    assert_eq!(bytes[0], 3);
    bytes[0] = 5;
    assert_eq!(
        rejected(&bytes),
        "no record needs the version of the section"
    );
    assert_eq!(
        rejected(&[5, 0, 0]),
        "no record needs the version of the section"
    );
}

#[test]
fn version_6_is_newer() {
    assert_eq!(rejected(&[6, 0, 0]), "newer");
    let mut bytes = payload(&setup(&[("formulas", text("a <= b;"))]));
    bytes[0] = 6;
    assert_eq!(rejected(&bytes), "newer");
}

#[test]
fn a_text_value_in_version_4_is_invalid() {
    let mut filled = setup(&[("formulas", text("a <= b;"))]);
    filled
        .channels
        .insert("clock".to_owned(), la_decoders::ChannelRef::Physical(0));
    filled.filled.insert("clock".to_owned());
    let mut bytes = payload(&filled);
    assert_eq!(bytes[0], 5);
    bytes[0] = 4;
    assert_eq!(rejected(&bytes), "an option has an unknown kind");
}

#[test]
fn hostile_text_values_are_invalid_and_never_panic() {
    // Over 16 000 bytes: the encoder writes what it is given, the reader refuses it.
    let long = payload(&setup(&[("formulas", text(&"a".repeat(16_001)))]));
    assert!(matches!(load(&long), Err(Rejection::Invalid(_))));
    let longest = payload(&setup(&[("formulas", text(&"a".repeat(16_000)))]));
    assert!(load(&longest).is_ok());

    let good = payload(&setup(&[("formulas", text("QQQ"))]));
    assert!(load(&good).is_ok());
    assert_eq!(
        usize::from(good[RECORD_LENGTH_AT]),
        good.len() - RECORD_LENGTH_AT - 1
    );
    // Invalid UTF-8.
    let bytes = patched(&good, b"QQQ", b"Q\xffQ");
    assert!(matches!(load(&bytes), Err(Rejection::Invalid(_))));
    // Control characters other than line feeds and tabs.
    for control in ["\r", "\u{0}", "\u{1b}", "\u{7f}"] {
        let bytes = patched(&good, b"QQQ", format!("Q{control}Q").as_bytes());
        assert!(
            matches!(load(&bytes), Err(Rejection::Invalid(_))),
            "{control:?}"
        );
    }
    let bytes = patched(&good, b"QQQ", b"Q\nQ");
    assert!(load(&bytes).is_ok());
    // A bidirectional control takes three bytes: the lengths of the text and of the record grow
    // by 2, so only the character is wrong.
    let mut bidi = patched(
        &good,
        &[3, 3, b'Q', b'Q', b'Q'],
        &[3, 5, b'Q', 0xe2, 0x80, 0xae, b'Q'],
    );
    bidi[RECORD_LENGTH_AT] += 2;
    let mut plain = patched(
        &good,
        &[3, 3, b'Q', b'Q', b'Q'],
        &[3, 5, b'Q', b'Q', b'Q', b'Q', b'Q'],
    );
    plain[RECORD_LENGTH_AT] += 2;
    assert!(load(&plain).is_ok(), "the lengths are fixed right");
    assert!(matches!(load(&bidi), Err(Rejection::Invalid(_))));
    // A length past the end of the record.
    let bytes = patched(
        &good,
        &[3, 3, b'Q', b'Q', b'Q'],
        &[3, 100, b'Q', b'Q', b'Q'],
    );
    assert!(matches!(load(&bytes), Err(Rejection::Invalid(_))));
    // Every truncation and every single-byte change: an answer, never a panic.
    for cut in 0..good.len() {
        let _ = load(&good[..cut]);
    }
    for at in 0..good.len() {
        for value in [0u8, 1, 3, 0x7f, 0x80, 0xff] {
            let mut bytes = good.clone();
            bytes[at] = value;
            let _ = load(&bytes);
        }
    }
}

#[test]
fn a_text_the_decoder_refuses_keeps_the_record_raw_and_counts_as_skipped() {
    let bytes = payload(&setup(&[
        ("formulas", text("a bad one")),
        ("width", Value::Integer(3)),
    ]));
    let decoded = load(&bytes).unwrap();
    let record = &decoded.records[0];
    let parsed = record.parsed.as_ref().unwrap();
    assert_eq!(parsed.skipped_options, 1);
    assert!(!parsed.setup.options.contains_key("formulas"));
    assert_eq!(parsed.setup.options.get("width"), Some(&Value::Integer(3)));
    // The raw record still holds the text, so saving writes it back untouched.
    let raw = &record.raw;
    assert!(raw.windows(9).any(|w| w == b"a bad one"));
    assert_eq!(
        assemble(&decoded.next_ordinals, std::slice::from_ref(raw)),
        bytes
    );
}
