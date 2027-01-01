//! The version of a decoder follows its interface and its results (spec 027, FR-039, research R17).
//!
//! For every built-in decoder the test computes a fingerprint: an FNV-1a hash of its descriptor's
//! interface and of the canonical `DANN` encoding of its results (with the levels of the channels it
//! publishes) over the signals of the generators for a few seeds. The table below holds the version
//! and the fingerprint of each. A change of the results or of the interface that keeps the version
//! fails here, so it cannot be merged without a new version, and saved results of the old version
//! are then decoded again instead of being shown as if they were current.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::fmt::Write as _;
use std::sync::atomic::AtomicBool;

use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::descriptor::{Descriptor, Input, OptionKind};
use la_decoders::model::{Annotation, Item};
use la_decoders::persist::dann::{Block, encode};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Pass, Sink, run_item_pass, run_pass};
use la_decoders::setup::{Setup, Source, Value};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};

/// `(decoder id, version, fingerprint)` of every built-in decoder.
const TABLE: [(&str, u16, u64); 8] = [
    ("sample.clocked_bits", 1, 0x1cea_2241_868e_9302),
    ("i2c", 1, 0x85dd_7acf_ac3a_18a6),
    ("spi", 1, 0x9708_3ddf_dd40_ba26),
    ("uart", 1, 0x6913_3d5f_0a1f_eba4),
    ("modbus", 1, 0xfc93_728c_879b_ec71),
    ("pcf8574", 1, 0x249b_2977_cbc3_7e5e),
    ("parallel", 1, 0x3327_192f_8e0b_190d),
    ("logic", 1, 0xeba1_fee6_5e17_d6a1),
];

/// The decoders whose pass does nothing yet, so their case produces nothing: `logic` until its formulas are
/// compiled and run (030, T018, which empties this list).
const NOT_RUN_YET: [&str; 1] = ["logic"];

/// The seeds the generators run with.
const SEEDS: [u64; 3] = [1, 2, 3];

/// FNV-1a, 64 bits: the same on every platform and toolchain, unlike `DefaultHasher`.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn text(&mut self, text: &str) {
        self.write(&(text.len() as u64).to_le_bytes());
        self.write(text.as_bytes());
    }
}

/// The interface of a decoder as text: everything a setup, a stack or a saved file depends on.
fn interface(d: &Descriptor) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "id {}", d.id);
    let _ = writeln!(out, "name {} {}", d.name, d.description);
    for s in d.signals {
        let _ = writeln!(
            out,
            "signal {} {} {} {}",
            s.role, s.label, s.required, s.may_share
        );
        // Names (2.1) only when there are some, so that the fingerprints of 2.0 stay.
        if !s.names.is_empty() {
            let _ = writeln!(out, "names {}", s.names.join(","));
        }
    }
    for o in d.options {
        let kind = match o.kind {
            OptionKind::Choice { choices, default } => {
                let list: Vec<String> = choices.iter().map(|(v, l)| format!("{v}={l}")).collect();
                format!("choice [{}] {default}", list.join(","))
            }
            OptionKind::Integer { min, max, default } => format!("integer {min} {max} {default}"),
            OptionKind::Boolean { default } => format!("boolean {default}"),
            OptionKind::Text {
                max_bytes,
                multiline,
            } => format!("text {max_bytes} {multiline}"),
        };
        let _ = writeln!(out, "option {} {} {kind}", o.id, o.label);
    }
    let input = match d.input {
        Input::Signals => "signals".to_owned(),
        Input::Items(kind) => format!("items {kind}"),
        Input::ItemRoles { kind, roles } => {
            let list: Vec<String> = roles
                .iter()
                .map(|r| format!("{}={}", r.role, r.label))
                .collect();
            format!("item roles {kind} [{}]", list.join(","))
        }
    };
    let _ = writeln!(out, "input {input}");
    let _ = writeln!(out, "outputs {}", d.outputs.join(","));
    let _ = writeln!(out, "generator {}", d.generator);
    let _ = writeln!(out, "lane rows {}", d.lane_rows);
    let _ = writeln!(out, "needs one of {}", d.needs_one_of.join(","));
    let _ = writeln!(out, "outline {:?}", d.block_outline);
    for b in d.buses {
        let _ = writeln!(out, "bus {} {} {} {}", b.prefix, b.label, b.min, b.max);
        if !b.names.is_empty() {
            let _ = writeln!(out, "names {}", b.names.join(","));
        }
    }
    for p in d.presets {
        let options: Vec<String> = p.options.iter().map(|(o, v)| format!("{o}={v}")).collect();
        let names: Vec<String> = p
            .names
            .iter()
            .map(|(r, n)| format!("{r}={}", n.join("|")))
            .collect();
        let _ = writeln!(
            out,
            "preset {} {} [{}] [{}]",
            p.id,
            p.label,
            options.join(","),
            names.join(",")
        );
    }
    if let Some(option) = d.preset_option {
        let _ = writeln!(out, "preset option {option}");
    }
    for c in d.virtual_channels {
        let _ = writeln!(out, "virtual {}", c.name);
    }
    // What a decoder decides from its setup (2.2) only when it has some, so that the fingerprints of
    // 2.1 stay.
    if let Some(dynamic) = d.dynamic {
        let _ = writeln!(
            out,
            "dynamic {} {} {:?}",
            dynamic.check_text.is_some(),
            dynamic.channels_of.is_some(),
            dynamic.free_inputs.map(|f| f.max_lines)
        );
    }
    out
}

/// A capture the guard decodes: the setups of a stack, the decoder under test last.
struct Case {
    setups: Vec<Setup>,
    channels: u8,
    rate: u64,
    length: usize,
}

fn physical(setup: &mut Setup, role: &str, channel: u8) {
    setup
        .channels
        .insert(role.into(), ChannelRef::Physical(channel));
}

fn with_errors(mut setup: Setup) -> Setup {
    setup.generator.insert("errors".into(), 1);
    setup
}

fn i2c(instance: u32) -> Setup {
    let mut setup = Setup::new(instance, "i2c");
    physical(&mut setup, "scl", 0);
    physical(&mut setup, "sda", 1);
    setup
}

fn uart(instance: u32, channel: u8) -> Setup {
    let mut setup = Setup::new(instance, "uart");
    physical(&mut setup, "line", channel);
    setup.options.insert("baud".into(), Value::Integer(115_200));
    setup
}

/// The case of each built-in decoder: its generator with planted errors.
fn case(id: &str) -> Case {
    match id {
        "sample.clocked_bits" => {
            let mut setup = Setup::new(1, id);
            physical(&mut setup, "clock", 0);
            physical(&mut setup, "data", 1);
            Case {
                setups: vec![with_errors(setup)],
                channels: 2,
                rate: 1_000_000,
                length: 100_000,
            }
        }
        "i2c" => Case {
            setups: vec![with_errors(i2c(1))],
            channels: 2,
            rate: 1_000_000,
            length: 100_000,
        },
        "spi" => {
            let mut setup = Setup::new(1, id);
            for (role, channel) in [("clk", 0), ("mosi", 1), ("miso", 2), ("enable", 3)] {
                physical(&mut setup, role, channel);
            }
            Case {
                setups: vec![with_errors(setup)],
                channels: 4,
                rate: 1_000_000,
                length: 100_000,
            }
        }
        "uart" => Case {
            setups: vec![with_errors(uart(1, 0))],
            channels: 1,
            rate: 1_000_000,
            length: 100_000,
        },
        "modbus" => {
            let mut modbus = Setup::new(3, id);
            modbus.inputs.insert("tx".into(), 1);
            modbus.inputs.insert("rx".into(), 2);
            Case {
                setups: vec![uart(1, 0), uart(2, 1), with_errors(modbus)],
                channels: 2,
                rate: 1_000_000,
                length: 300_000,
            }
        }
        "pcf8574" => {
            let mut expander = Setup::new(2, id);
            expander.source = Source::Instance(1);
            expander.options.insert("address".into(), Value::Integer(5));
            Case {
                setups: vec![i2c(1), with_errors(expander)],
                channels: 2,
                rate: 1_000_000,
                length: 100_000,
            }
        }
        "parallel" => {
            // HD44780 wired directly: D0..D7 on 0..7, E on 8, RS on 9, R/W on 10.
            let mut setup = Setup::new(1, id);
            for line in 0..8 {
                physical(&mut setup, &format!("d{line}"), line);
            }
            for (role, channel) in [("e", 8), ("rs", 9), ("rw", 10)] {
                physical(&mut setup, role, channel);
            }
            for (option, value) in [("preset", "hd44780"), ("e_level", "high")] {
                setup
                    .options
                    .insert(option.into(), Value::Choice(value.into()));
            }
            Case {
                setups: vec![with_errors(setup)],
                channels: 11,
                rate: 1_000_000,
                length: 100_000,
            }
        }
        "logic" => {
            // Until its own generator exists (T039), the signals of the sample decoder on 0 and 1.
            let mut sample = Setup::new(1, "sample.clocked_bits");
            physical(&mut sample, "clock", 0);
            physical(&mut sample, "data", 1);
            let mut setup = Setup::new(2, id);
            physical(&mut setup, "a.0", 0);
            physical(&mut setup, "b.0", 1);
            Case {
                setups: vec![sample, setup],
                channels: 2,
                rate: 1_000_000,
                length: 100_000,
            }
        }
        other => panic!("no case for the built-in decoder `{other}`: add one to version_guard.rs"),
    }
}

/// The signal of the generators of a case.
fn generate(registry: &Registry, case: &Case, seed: u64) -> Vec<u32> {
    let mut words = vec![0_u32; case.length];
    let mut part = vec![0_u32; case.length];
    let claims = registry.claims(&case.setups);
    assert!(!claims.is_empty(), "no generator claims the channels");
    for claim in claims {
        let mut source = (claim.make)(seed, case.rate).expect("a source");
        part.fill(0);
        source.fill(0, &mut part);
        for (word, generated) in words.iter_mut().zip(&part) {
            *word |= generated & claim.channels;
        }
    }
    words
}

/// What one pass produced.
struct Produced {
    annotations: Vec<Annotation>,
    items: Vec<Item>,
    pins: Vec<(u8, u64, bool)>,
}

/// Decodes every setup of a case in order, each item decoder over the items of those below it, and
/// gives what the last one produced.
fn decode(registry: &Registry, case: &Case, words: &[u32]) -> Produced {
    let mut capture =
        capture_from_parts(case.channels, case.rate, &[Part::Samples(words.to_vec())]);
    capture.close().unwrap();
    let length = words.len() as u64;
    let mut items_of: Vec<(u32, Vec<Item>)> = Vec::new();
    let mut last = None;
    for setup in &case.setups {
        let descriptor = registry.get(&setup.decoder).unwrap();
        let mut pass = Pass::new(
            descriptor,
            setup.clone(),
            registry.create(setup).unwrap(),
            Sink::new(Limits::default(), Budget::new(1 << 30)),
        );
        let sources: Vec<u32> = match descriptor.input {
            Input::Signals => Vec::new(),
            Input::Items(_) => match setup.source {
                Source::Instance(id) => vec![id],
                Source::Capture => panic!("an item decoder without a source"),
            },
            Input::ItemRoles { roles, .. } => roles
                .iter()
                .filter_map(|r| setup.inputs.get(r.role).copied())
                .collect(),
        };
        if sources.is_empty() {
            run_pass(
                &mut pass,
                &capture.reader(),
                &ChunkLimits::default(),
                &AtomicBool::new(false),
                &mut || false,
                &mut |_, _| {},
            )
            .unwrap();
        } else {
            let streams: Vec<(u8, ItemStream)> = sources
                .iter()
                .enumerate()
                .map(|(index, id)| {
                    let stream = ItemStream::new();
                    let (_, items) = items_of.iter().find(|(i, _)| i == id).unwrap();
                    for item in items {
                        stream.push(item.clone());
                    }
                    stream.set_covered(length);
                    stream.end(true);
                    (u8::try_from(index).unwrap(), stream)
                })
                .collect();
            let mut input = ItemInput::new(streams);
            run_item_pass(
                &mut pass,
                &mut input,
                &capture.reader(),
                &AtomicBool::new(false),
                &mut || true,
                &mut |_, _| {},
            )
            .unwrap();
        }
        let results = pass.sink().results();
        let mut annotations: Vec<Annotation> = results
            .lane
            .window(0, u64::MAX)
            .iter()
            .map(|e| e.annotation.clone())
            .collect();
        for snapshot in results.overlays.values() {
            annotations.extend(
                snapshot
                    .window(0, u64::MAX)
                    .iter()
                    .map(|e| e.annotation.clone()),
            );
        }
        let mut pins = Vec::new();
        if let Some(channels) = &results.channels {
            for pin in 0..u8::try_from(descriptor.published(setup).len()).unwrap() {
                pins.extend(
                    channels
                        .transitions(pin, 0, length)
                        .unwrap()
                        .map(|e| (pin, e.position, e.rising)),
                );
            }
        }
        let items = pass.sink().items().to_vec();
        items_of.push((setup.instance, items.clone()));
        last = Some(Produced {
            annotations,
            items,
            pins,
        });
    }
    last.unwrap()
}

/// The fingerprint of a built-in decoder.
fn fingerprint(registry: &Registry, descriptor: &Descriptor) -> u64 {
    let mut hash = Fnv::new();
    hash.text(&interface(descriptor));
    let case = case(descriptor.id);
    for seed in SEEDS {
        let words = generate(registry, &case, seed);
        let produced = decode(registry, &case, &words);
        assert!(
            !produced.annotations.is_empty()
                || !produced.pins.is_empty()
                || NOT_RUN_YET.contains(&descriptor.id),
            "`{}` produced nothing for seed {seed}: the case does not exercise it",
            descriptor.id
        );
        let mut annotations = produced.annotations;
        annotations.sort_by_key(|a| a.span().0);
        let block = Block {
            instance: 1,
            decoder_version: 0,
            setup_version: 0,
            covered: words.len() as u64,
            incomplete: false,
            annotations,
            items: produced.items,
        };
        hash.write(&encode(&[block]));
        for (pin, position, rising) in produced.pins {
            hash.write(&[pin, u8::from(rising)]);
            hash.write(&position.to_le_bytes());
        }
    }
    hash.0
}

#[test]
fn every_built_in_decoder_has_the_version_of_its_interface_and_results() {
    let registry = Registry::builtin();
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for descriptor in registry.list() {
        let print = fingerprint(&registry, descriptor);
        found.push(format!(
            "    (\"{}\", {}, 0x{print:016x}),",
            descriptor.id, descriptor.version
        ));
        match TABLE.iter().find(|(id, _, _)| *id == descriptor.id) {
            None => problems.push(format!("`{}` is not in the table: update the table", descriptor.id)),
            Some((_, version, _)) if *version != descriptor.version => problems.push(format!(
                "the version of `{}` is {}, the table says {version}: update the table",
                descriptor.id, descriptor.version
            )),
            Some((_, _, expected)) if *expected != print => problems.push(format!(
                "the interface or the results of `{}` changed: raise the version of `{}` and update the table",
                descriptor.id, descriptor.id
            )),
            Some(_) => {}
        }
    }
    for (id, _, _) in TABLE {
        if registry.get(id).is_none() {
            problems.push(format!("`{id}` is no longer built in: update the table"));
        }
    }
    assert!(
        problems.is_empty(),
        "{}\nThe table as it is now:\n{}",
        problems.join("\n"),
        found.join("\n")
    );
}
