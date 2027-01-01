//! The Logic expressions decoder against a reference interpreter (`specs/030-logic-expressions`, SC-001): the
//! outputs at every sample, their edges, three-valued levels and gaps.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use common::logic_reference::Reference;
use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::logic::compile::{Tri, compile};
use la_decoders::decoders::logic::{DESCRIPTOR, create};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, DerivedSource, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};
use la_storage::{DerivedChannels, LevelState};

const LENGTH: usize = 100_000;

/// The inputs of the tests: `a` on channels 0 to 7, `e` on 8, `w` on 9.
fn inputs() -> Vec<(&'static str, u8, u8)> {
    let mut lines: Vec<(&'static str, u8, u8)> = (0..8).map(|l| ("a", l, l)).collect();
    lines.push(("e", 0, 8));
    lines.push(("w", 0, 9));
    lines
}

fn widths() -> BTreeMap<String, u32> {
    BTreeMap::from([
        ("a".to_owned(), 8),
        ("e".to_owned(), 1),
        ("w".to_owned(), 1),
        ("v".to_owned(), 1),
    ])
}

fn setup(formulas: &str) -> Setup {
    let mut setup = Setup::new(1, DESCRIPTOR.id);
    for (name, line, channel) in inputs() {
        setup
            .channels
            .insert(format!("{name}.{line}"), ChannelRef::Physical(channel));
    }
    setup
        .options
        .insert("formulas".to_owned(), Value::Text(formulas.to_owned()));
    setup
}

/// Random words: each of the 10 lines keeps its level for 1 to `hold` samples, then toggles; several lines often
/// change in the same sample.
fn random_words(seed: u64, hold: u64) -> Vec<u32> {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut left = [0u64; 10];
    let mut word = (next() & 0x3ff) as u32;
    let mut words = Vec::with_capacity(LENGTH);
    for _ in 0..LENGTH {
        for (line, l) in left.iter_mut().enumerate() {
            if *l == 0 {
                word ^= 1 << line;
                *l = 1 + next() % hold;
            }
            *l -= 1;
        }
        words.push(word);
    }
    words
}

/// The levels of every output at every position, as the pass published them.
/// The levels of each output at every position, and the positions of its edges.
type Decoded = (Vec<Vec<Option<bool>>>, Vec<Vec<u64>>);

fn decoded(formulas: &str, parts: &[Part]) -> Decoded {
    let setup = setup(formulas);
    setup.validate(&Registry::builtin(), &[], 10).unwrap();
    decoded_with(setup, parts, Vec::new())
}

/// As [`decoded`] for `setup`, whose virtual channels come from `sources`.
fn decoded_with(setup: Setup, parts: &[Part], sources: Vec<(u32, DerivedSource)>) -> Decoded {
    let mut capture = capture_from_parts(10, 1_000_000, parts);
    capture.close().unwrap();
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(&setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    )
    .with_sources(sources);
    run_pass(
        &mut pass,
        &capture.reader(),
        &ChunkLimits::default(),
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    let results = pass.sink().results();
    let snapshot = capture.reader().snapshot();
    let length = snapshot.length();
    let outputs = DESCRIPTOR.published(&setup).len();
    let mut levels = Vec::new();
    let mut edges = Vec::new();
    for output in 0..outputs {
        let channel = u8::try_from(output).unwrap();
        let Some(channels) = &results.channels else {
            levels.push(vec![None; length as usize]);
            edges.push(Vec::new());
            continue;
        };
        levels.push(
            (0..length)
                .map(
                    |p| match channels.level_at(&snapshot, channel, p).unwrap() {
                        LevelState::High => Some(true),
                        LevelState::Low => Some(false),
                        LevelState::Missing => None,
                    },
                )
                .collect(),
        );
        edges.push(
            channels
                .transitions(channel, 0, length)
                .map(|t| t.map(|e| e.position).collect())
                .unwrap_or_default(),
        );
    }
    (levels, edges)
}

/// The reference outputs at every position of `words`; a position of `None` (a gap) is not known.
fn expected(formulas: &str, words: &[Option<u32>]) -> Vec<Vec<Option<bool>>> {
    let reference = Reference::new(formulas, &widths());
    let mut out: Vec<Vec<Option<bool>>> = Vec::new();
    for word in words {
        let level = |name: &str, line: u32| {
            let (_, _, channel) = inputs()
                .into_iter()
                .find(|(n, l, _)| *n == name && u32::from(*l) == line)?;
            word.map(|w| (w >> channel) & 1 == 1)
        };
        for (index, value) in reference.eval(&level).into_iter().enumerate() {
            if out.len() <= index {
                out.push(Vec::with_capacity(words.len()));
            }
            out[index].push(value);
        }
    }
    out
}

const FORMULAS: &str = "\
-- every kind of formula
cs <= '1' when a(7 downto 4) = x\"E\" else '0';
we <= cs and not w;
x <= (a(0) xor a(1)) or (e nand w);
k <= a(3 downto 0) /= b\"0101\" when e = '1' else a(2);
m <= a(1) xnor we;
n <= not (a(5) nor a(6));
";

fn compare(formulas: &str, words: &[Option<u32>], parts: &[Part]) -> Vec<Vec<u64>> {
    let (got, edges) = decoded(formulas, parts);
    let want = expected(formulas, words);
    assert_eq!(got.len(), want.len());
    for (output, (got, want)) in got.iter().zip(&want).enumerate() {
        for (position, (g, w)) in got.iter().zip(want).enumerate() {
            assert_eq!(g, w, "output {output} at {position}");
        }
    }
    edges
}

#[test]
fn every_output_equals_the_reference_at_every_sample() {
    for seed in [1, 2, 3] {
        for hold in [3, 40, 2000] {
            let words = random_words(seed, hold);
            let known: Vec<Option<u32>> = words.iter().map(|w| Some(*w)).collect();
            compare(FORMULAS, &known, &[Part::Samples(words)]);
        }
    }
}

#[test]
fn each_output_edge_lies_on_an_input_edge() {
    let words = random_words(7, 30);
    let known: Vec<Option<u32>> = words.iter().map(|w| Some(*w)).collect();
    let edges = compare(FORMULAS, &known, &[Part::Samples(words.clone())]);
    for (output, positions) in edges.iter().enumerate() {
        assert!(!positions.is_empty(), "output {output} never changes");
        for p in positions {
            let p = *p as usize;
            assert_ne!(
                words[p],
                words[p - 1],
                "output {output} changes at {p} with no input edge"
            );
        }
    }
}

#[test]
fn inputs_changing_in_one_sample_give_no_glitch() {
    // a(0) and a(1) change together at every edge: a(0) xor a(1) stays 1, and x = 1 throughout.
    let words: Vec<u32> = (0..LENGTH)
        .map(|i| if (i / 10) % 2 == 0 { 0b01 } else { 0b10 })
        .collect();
    let (got, edges) = decoded("x <= a(0) xor a(1);", &[Part::Samples(words)]);
    assert!(got[0].iter().all(|v| *v == Some(true)));
    assert!(edges[0].is_empty());
}

#[test]
fn a_formula_with_no_input_is_a_constant_with_no_edge() {
    let words = random_words(5, 10);
    let (got, edges) = decoded("one <= '1';\nzero <= not one;", &[Part::Samples(words)]);
    assert!(got[0].iter().all(|v| *v == Some(true)));
    assert!(got[1].iter().all(|v| *v == Some(false)));
    assert!(edges.iter().all(Vec::is_empty));
}

#[test]
fn an_output_that_reads_a_line_in_a_gap_is_not_known_there_and_comes_back_after() {
    let words = random_words(11, 50);
    let (before, after) = words.split_at(40_000);
    let gap = 5_000usize;
    let mut all: Vec<Option<u32>> = before.iter().map(|w| Some(*w)).collect();
    all.extend(std::iter::repeat_n(None, gap));
    all.extend(after.iter().map(|w| Some(*w)));
    let parts = [
        Part::Samples(before.to_vec()),
        Part::Gap(gap as u64),
        Part::Samples(after.to_vec()),
    ];
    // (A published channel reads as not known in a gap of the capture, whatever the decoder writes, so the
    // reference is not known there for every output.)
    compare(FORMULAS, &all, &parts);
}

/// The glue logic of a board: twelve outputs, several read by later ones, a chain four deep.
const BOARD: &str = "\
-- address decoding
rom_cs <= '1' when a(7 downto 6) = \"00\" else '0';
ram_cs <= '1' when a(7 downto 6) = \"01\" else '0';
io_cs <= '1' when a(7 downto 5) = \"110\" else '0';
lcd_cs <= io_cs and a(4);
key_cs <= io_cs and not a(4);
-- strobes
rd <= e and not w;
wr <= e and w;
lcd_e <= lcd_cs and (rd or wr);
lcd_rw <= lcd_cs and rd;
key_oe <= key_cs and rd;
any_cs <= rom_cs or ram_cs or io_cs;
busy <= lcd_e xor key_oe when any_cs = '1' else '0';
";

#[test]
fn twelve_outputs_of_a_board_equal_the_reference_and_read_the_ones_above() {
    assert_eq!(
        la_decoders::decoders::logic::parser::outputs(BOARD).len(),
        12
    );
    for (seed, hold) in [(21, 5), (22, 60), (23, 900)] {
        let words = random_words(seed, hold);
        let known: Vec<Option<u32>> = words.iter().map(|w| Some(*w)).collect();
        compare(BOARD, &known, &[Part::Samples(words)]);
    }
}

/// Formulas where an unknown line may or may not decide the output.
const UNKNOWN: &str = "\
zero <= '0' and a(0);
one <= '1' or a(0);
x <= a(0) xor a(1);
eq <= a(1 downto 0) = \"10\";
ne <= a(1 downto 0) /= \"10\";
same <= a(0) when e = '1' else a(0);
pick <= a(0) when e = '1' else a(1);
";

#[test]
fn three_valued_outputs_equal_the_reference_for_every_mix_of_known_and_unknown_lines() {
    let program = compile(UNKNOWN, &|n| widths().get(n).map(|w| *w as u8)).unwrap();
    let reference = Reference::new(UNKNOWN, &widths());
    let all = [Some(false), Some(true), None];
    let tri = |v: Option<bool>| v.map_or(Tri::Unknown, Tri::of);
    let back = |t: Tri| match t {
        Tri::One => Some(true),
        Tri::Zero => Some(false),
        Tri::Unknown => None,
    };
    let slot = |name: &str, line: u8| {
        let input = program.inputs.iter().find(|i| i.name == name).unwrap();
        usize::from(input.first + line)
    };
    let mut decided = 0;
    for a0 in all {
        for a1 in all {
            for e in all {
                let mut levels = vec![Tri::Unknown; program.slots()];
                levels[slot("a", 0)] = tri(a0);
                levels[slot("a", 1)] = tri(a1);
                levels[slot("e", 0)] = tri(e);
                let mut values = Vec::new();
                let mut stack = Vec::new();
                for index in 0..program.outputs.len() {
                    values.push(program.evaluate(index, &levels, &values, &mut stack));
                }
                let got: Vec<Option<bool>> = values.into_iter().map(back).collect();
                let want = reference.eval(&|name, line| match (name, line) {
                    ("a", 0) => a0,
                    ("a", 1) => a1,
                    ("e", 0) => e,
                    _ => None,
                });
                assert_eq!(got, want, "a(0) = {a0:?}, a(1) = {a1:?}, e = {e:?}");
                let unknown_input = a0.is_none() || a1.is_none() || e.is_none();
                decided += usize::from(unknown_input && got.iter().any(Option::is_some));
            }
        }
    }
    assert!(decided > 0, "a known value under an unknown line");
    // The cases of the story, one by one.
    let with = |a0: Option<bool>, a1: Option<bool>, e: Option<bool>| {
        reference.eval(&|name, line| match (name, line) {
            ("a", 0) => a0,
            ("a", 1) => a1,
            ("e", 0) => e,
            _ => None,
        })
    };
    let out = with(None, Some(false), None);
    assert_eq!(out[0], Some(false), "'0' and U");
    assert_eq!(out[1], Some(true), "'1' or U");
    assert_eq!(out[2], None, "xor with U");
    assert_eq!(out[3], Some(false), "a differing known bit decides =");
    assert_eq!(out[4], Some(true), "and /=");
    assert_eq!(out[5], None, "a(0) is not known");
    let out = with(Some(true), Some(true), None);
    assert_eq!(
        out[5],
        Some(true),
        "equal branches under an unknown condition"
    );
    assert_eq!(
        out[6],
        Some(true),
        "equal values chosen by an unknown condition"
    );
}

#[test]
fn an_input_on_a_virtual_channel_is_not_known_before_its_first_state_and_where_it_is_not_known() {
    const FIRST: u64 = 40_000;
    let words = random_words(31, 70);
    let mut channels = DerivedChannels::new(1);
    channels.set_level(0, FIRST, true).unwrap();
    // Not known again for a while, as an output of another instance can be.
    channels.set_unknown(0, 50_000).unwrap();
    channels.set_level(0, 60_000, false).unwrap();
    channels.set_level(0, 75_000, true).unwrap();
    channels.end(true);
    let source = DerivedSource::new();
    source.publish(channels.publish(LENGTH as u64));
    let v = |p: usize| {
        let p = p as u64;
        (p >= FIRST && !(50_000..60_000).contains(&p))
            .then_some((FIRST..50_000).contains(&p) || p >= 75_000)
    };
    let formulas = "\
a0 <= '0' and v;
o1 <= '1' or v;
x <= v xor e;
y <= v and a(0);
z <= a(1) when v = '1' else a(1);
";
    let mut setup = setup(formulas);
    setup.channels.insert(
        "v.0".to_owned(),
        ChannelRef::Virtual {
            instance: 9,
            channel: 0,
        },
    );
    let (got, _) = decoded_with(setup, &[Part::Samples(words.clone())], vec![(9, source)]);
    let reference = Reference::new(formulas, &widths());
    for (position, word) in words.iter().enumerate() {
        let want = reference.eval(&|name, line| {
            if name == "v" {
                return v(position);
            }
            let (_, _, channel) = inputs()
                .into_iter()
                .find(|(n, l, _)| *n == name && u32::from(*l) == line)?;
            Some((word >> channel) & 1 == 1)
        });
        for (output, want) in want.iter().enumerate() {
            assert_eq!(
                &got[output][position], want,
                "output {output} at {position}"
            );
        }
    }
    // Before the first state: '0' and v, '1' or v and the equal branches are known; v xor e is not.
    assert_eq!(got[0][100], Some(false));
    assert_eq!(got[1][100], Some(true));
    assert_eq!(got[2][100], None);
    assert!(got[4][100].is_some());
}

#[test]
fn a_capture_that_ends_one_sample_after_an_input_edge_or_in_a_gap_is_decoded_to_its_end() {
    // Truncated input (constitution IX): the last edge one sample before the end.
    let mut words = random_words(41, 90);
    let last = words.len() - 1;
    words[last] = words[last - 1] ^ 0b1;
    let known: Vec<Option<u32>> = words.iter().map(|w| Some(*w)).collect();
    let edges = compare(FORMULAS, &known, &[Part::Samples(words.clone())]);
    let x = 2; // x reads a(0) through xor: it changes at the last sample.
    assert_eq!(edges[x].last(), Some(&(last as u64)));

    // The last samples in a gap.
    let (head, _) = words.split_at(LENGTH - 1_000);
    let mut all: Vec<Option<u32>> = head.iter().map(|w| Some(*w)).collect();
    all.extend(std::iter::repeat_n(None, 1_000));
    compare(
        FORMULAS,
        &all,
        &[Part::Samples(head.to_vec()), Part::Gap(1_000)],
    );
}
