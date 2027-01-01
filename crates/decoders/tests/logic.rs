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
use la_decoders::decoders::logic::{DESCRIPTOR, create};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};
use la_storage::LevelState;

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
    let mut capture = capture_from_parts(10, 1_000_000, parts);
    capture.close().unwrap();
    let setup = setup(formulas);
    setup.validate(&Registry::builtin(), &[], 10).unwrap();
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(&setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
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
