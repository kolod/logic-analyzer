//! The value of a bus over the window against a brute-force model (FR-012 to FR-016, SC-001).
//!
//! Each line gets random levels sample by sample and its own not-known ranges (a gap of the capture
//! is a not-known range of every line). Its lane segments are made with the column model of
//! `build_plan` (`tests/plan.rs` checks `build_plan` against the same model). The bus is then
//! computed from the samples directly, column by column, and `bus_segments` must give the same.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::panic
)]

use la_host::buses::bus_segments;
use la_host::plan::{BusSegment, Segment};

/// A small random generator (the tests' usual LCG).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

/// One line: its level at each sample, and the samples where it is not known.
struct Line {
    bit: u8,
    levels: Vec<bool>,
    unknown: Vec<bool>,
}

/// The window and the columns.
#[derive(Clone, Copy)]
struct View {
    start: u64,
    length: u64,
    pixels: u32,
    capture: u64,
}

impl View {
    /// The first sample of column `i` (the column covers the transitions in `(a, b]`).
    fn boundary(self, i: u32) -> u64 {
        self.start
            + u64::try_from(u128::from(i) * u128::from(self.length) / u128::from(self.pixels))
                .unwrap()
    }

    fn x(self, position: u64) -> f64 {
        (position - self.start) as f64 * f64::from(self.pixels) / self.length as f64
    }
}

/// What one column of a line shows, as `build_plan` makes it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LineColumn {
    Level(bool),
    Edge { rising: bool, x: f64 },
    Dense(u32),
    Gap,
    Beyond,
}

/// Whether any sample of `[a, b]` (clamped to the capture) is not known on `line`.
fn touches_unknown(line: &Line, a: u64, b: u64) -> bool {
    let last = b.min(line.unknown.len() as u64 - 1);
    (a..=last).any(|p| line.unknown[usize::try_from(p).unwrap()])
}

/// The positions in `(a, b]` (within the capture) where `line` changes.
fn changes(line: &Line, a: u64, b: u64) -> Vec<u64> {
    let last = b.min(line.levels.len() as u64 - 1);
    (a + 1..=last)
        .filter(|p| {
            let p = usize::try_from(*p).unwrap();
            line.levels[p] != line.levels[p - 1]
        })
        .collect()
}

fn line_columns(line: &Line, view: View) -> Vec<LineColumn> {
    (0..view.pixels)
        .map(|i| {
            let (a, b) = (view.boundary(i), view.boundary(i + 1));
            if a >= view.capture {
                return LineColumn::Beyond;
            }
            if touches_unknown(line, a, b) {
                return LineColumn::Gap;
            }
            let inside = changes(line, a, b);
            match inside.as_slice() {
                [] => LineColumn::Level(line.levels[usize::try_from(a).unwrap()]),
                [p] => LineColumn::Edge {
                    rising: line.levels[usize::try_from(*p).unwrap()],
                    x: view.x(*p),
                },
                more => LineColumn::Dense(u32::try_from(more.len()).unwrap()),
            }
        })
        .collect()
}

/// The columns of a line as merged segments, as a lane plan holds them.
fn segments(columns: &[LineColumn]) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for (i, column) in columns.iter().enumerate() {
        let i = u32::try_from(i).unwrap();
        let next = i + 1;
        match (*column, out.last_mut()) {
            (LineColumn::Level(h), Some(Segment::Level { to, high, .. })) if *high == h => {
                *to = next;
            }
            (LineColumn::Gap, Some(Segment::Gap { to, .. }))
            | (LineColumn::Beyond, Some(Segment::Beyond { to, .. })) => *to = next,
            (LineColumn::Level(high), _) => out.push(Segment::Level {
                from: i,
                to: next,
                high,
            }),
            (LineColumn::Edge { rising, x }, _) => out.push(Segment::Edge {
                column: i,
                x,
                rising,
            }),
            (LineColumn::Dense(count), _) => out.push(Segment::Dense { column: i, count }),
            (LineColumn::Gap, _) => out.push(Segment::Gap { from: i, to: next }),
            (LineColumn::Beyond, _) => out.push(Segment::Beyond { from: i, to: next }),
        }
    }
    out
}

/// What one column of the bus shows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BusColumn {
    Value(u32),
    Change(f64),
    /// More than one change; the number of distinct positions.
    Dense(u32),
    Unknown,
    Beyond,
}

/// The bus straight from the samples: the distinct positions where any line changes.
fn model(lines: &[Line], view: View) -> Vec<BusColumn> {
    (0..view.pixels)
        .map(|i| {
            let (a, b) = (view.boundary(i), view.boundary(i + 1));
            if a >= view.capture {
                return BusColumn::Beyond;
            }
            if lines.iter().any(|l| touches_unknown(l, a, b)) {
                return BusColumn::Unknown;
            }
            let mut positions: Vec<u64> = lines.iter().flat_map(|l| changes(l, a, b)).collect();
            positions.sort_unstable();
            positions.dedup();
            match positions.as_slice() {
                [] => BusColumn::Value(
                    lines
                        .iter()
                        .filter(|l| l.levels[usize::try_from(a).unwrap()])
                        .map(|l| 1_u32 << l.bit)
                        .sum(),
                ),
                [p] => BusColumn::Change(view.x(*p)),
                more => BusColumn::Dense(u32::try_from(more.len()).unwrap()),
            }
        })
        .collect()
}

/// Expands the bus segments back into columns, checking that they are contiguous, cover every
/// column and are merged.
fn expand(segments: &[BusSegment], pixels: u32) -> Vec<BusColumn> {
    let mut columns = Vec::new();
    let mut previous: Option<BusSegment> = None;
    for segment in segments {
        let (from, to) = match *segment {
            BusSegment::Value { from, to, .. }
            | BusSegment::Unknown { from, to }
            | BusSegment::Beyond { from, to } => (from, to),
            BusSegment::Change { column, .. } | BusSegment::Dense { column, .. } => {
                (column, column + 1)
            }
        };
        assert_eq!(from as usize, columns.len(), "contiguous: {segments:?}");
        assert!(to > from, "not empty: {segment:?}");
        match (previous, *segment) {
            (Some(BusSegment::Value { value: a, .. }), BusSegment::Value { value: b, .. }) => {
                assert_ne!(a, b, "equal values are merged: {segments:?}");
            }
            (Some(BusSegment::Unknown { .. }), BusSegment::Unknown { .. })
            | (Some(BusSegment::Beyond { .. }), BusSegment::Beyond { .. }) => {
                panic!("equal segments are merged: {segments:?}");
            }
            _ => {}
        }
        for _ in from..to {
            columns.push(match *segment {
                BusSegment::Value { value, .. } => BusColumn::Value(value),
                BusSegment::Change { x, .. } => BusColumn::Change(x),
                BusSegment::Dense { count, .. } => BusColumn::Dense(count),
                BusSegment::Unknown { .. } => BusColumn::Unknown,
                BusSegment::Beyond { .. } => BusColumn::Beyond,
            });
        }
        previous = Some(*segment);
    }
    assert_eq!(columns.len(), pixels as usize, "covers every column");
    columns
}

fn random_lines(rng: &mut Lcg, capture: u64) -> Vec<Line> {
    let width = 2 + rng.below(15);
    // A missing line is simply not given: its bit counts 0.
    let mut bits: Vec<u8> = (0..width)
        .filter(|_| rng.below(4) != 0)
        .map(|b| u8::try_from(b).unwrap())
        .collect();
    if bits.is_empty() {
        bits.push(0);
    }
    let samples = usize::try_from(capture).unwrap();
    // Gaps of the capture: not known on every line.
    let mut gap = vec![false; samples];
    for _ in 0..rng.below(3) {
        let at = rng.below(capture);
        for p in at..(at + 1 + rng.below(20)).min(capture) {
            gap[usize::try_from(p).unwrap()] = true;
        }
    }
    // A shared clock of changes, so that lines often change in the same sample.
    let max_run = 1 + rng.below(40);
    let together: Vec<bool> = (0..samples).map(|_| rng.below(max_run) == 0).collect();
    bits.into_iter()
        .map(|bit| {
            let mut level = rng.below(2) == 1;
            let apart = 1 + rng.below(200);
            let levels = (0..samples)
                .map(|p| {
                    if (together[p] && rng.below(2) == 0) || rng.below(apart) == 0 {
                        level = !level;
                    }
                    level
                })
                .collect();
            let mut unknown = gap.clone();
            // A not-known range of this line alone (a virtual line not decoded that far).
            if rng.below(3) == 0 {
                let from = rng.below(capture);
                for p in from..capture.min(from + 1 + rng.below(capture)) {
                    unknown[usize::try_from(p).unwrap()] = true;
                }
            }
            Line {
                bit,
                levels,
                unknown,
            }
        })
        .collect()
}

/// How often each kind of column came up, so the test shows it covered them all.
#[derive(Default)]
struct Seen {
    value: u32,
    change: u32,
    shared_change: u32,
    dense: u32,
    unknown: u32,
    beyond: u32,
}

fn check(seed: u64, seen: &mut Seen) {
    let mut rng = Lcg(seed);
    let capture = 50 + rng.below(1500);
    let lines = random_lines(&mut rng, capture);
    let start = rng.below(capture);
    // Sometimes the window reaches past the end of the capture.
    let length = 1 + rng.below(capture + capture / 2);
    for pixels in [1_u32, 7, 64, 333] {
        let view = View {
            start,
            length,
            pixels,
            capture,
        };
        let lane_segments: Vec<Vec<Segment>> = lines
            .iter()
            .map(|l| segments(&line_columns(l, view)))
            .collect();
        let input: Vec<(u8, &[Segment])> = lines
            .iter()
            .zip(&lane_segments)
            .map(|(l, s)| (l.bit, s.as_slice()))
            .collect();
        let actual = expand(&bus_segments(&input, pixels), pixels);
        let expected = model(&lines, view);
        for (i, column) in expected.iter().enumerate() {
            match column {
                BusColumn::Value(_) => seen.value += 1,
                BusColumn::Change(_) => {
                    seen.change += 1;
                    let i = u32::try_from(i).unwrap();
                    let (a, b) = (view.boundary(i), view.boundary(i + 1));
                    if lines
                        .iter()
                        .filter(|l| !changes(l, a, b).is_empty())
                        .count()
                        > 1
                    {
                        seen.shared_change += 1;
                    }
                }
                BusColumn::Dense(_) => seen.dense += 1,
                BusColumn::Unknown => seen.unknown += 1,
                BusColumn::Beyond => seen.beyond += 1,
            }
        }
        for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
            let context = format!("seed {seed}, {pixels} px, column {i}");
            match (*a, *e) {
                // The count of a dense column is the lines' transitions: at least the distinct
                // positions.
                (BusColumn::Dense(count), BusColumn::Dense(distinct)) => {
                    assert!(count >= distinct, "{context}: {count} < {distinct}");
                }
                _ => assert_eq!(a, e, "{context}"),
            }
        }
    }
}

#[test]
fn the_value_of_a_bus_equals_the_brute_force_model() {
    let mut seen = Seen::default();
    for seed in 0..2_000 {
        check(seed, &mut seen);
    }
    for (kind, count) in [
        ("value", seen.value),
        ("change", seen.change),
        ("change of several lines in one sample", seen.shared_change),
        ("dense", seen.dense),
        ("not known", seen.unknown),
        ("beyond", seen.beyond),
    ] {
        assert!(count >= 100, "only {count} columns of kind {kind}");
    }
}

#[test]
fn a_missing_line_counts_zero_and_lines_changing_together_make_one_change() {
    // Bits 0 and 2 present, bit 1 missing; both change at sample 5 of 10, one sample per column.
    let view = View {
        start: 0,
        length: 10,
        pixels: 10,
        capture: 10,
    };
    let line = |bit| Line {
        bit,
        levels: (0..10).map(|p| p >= 5).collect(),
        unknown: vec![false; 10],
    };
    let lines = [line(0), line(2)];
    let lane_segments: Vec<Vec<Segment>> = lines
        .iter()
        .map(|l| segments(&line_columns(l, view)))
        .collect();
    let input: Vec<(u8, &[Segment])> = vec![(0, &lane_segments[0]), (2, &lane_segments[1])];
    let bus = bus_segments(&input, 10);
    assert_eq!(
        bus,
        vec![
            BusSegment::Value {
                from: 0,
                to: 4,
                value: 0
            },
            BusSegment::Change { column: 4, x: 5.0 },
            BusSegment::Value {
                from: 5,
                to: 10,
                value: 0b101
            },
        ]
    );
}

#[test]
fn a_line_not_known_makes_the_bus_not_known_there() {
    let segments_a = [Segment::Level {
        from: 0,
        to: 10,
        high: true,
    }];
    let segments_b = [
        Segment::Level {
            from: 0,
            to: 3,
            high: false,
        },
        Segment::Gap { from: 3, to: 6 },
        Segment::Level {
            from: 6,
            to: 10,
            high: false,
        },
    ];
    let input: Vec<(u8, &[Segment])> = vec![(0, &segments_a), (1, &segments_b)];
    assert_eq!(
        bus_segments(&input, 10),
        vec![
            BusSegment::Value {
                from: 0,
                to: 3,
                value: 1
            },
            BusSegment::Unknown { from: 3, to: 6 },
            BusSegment::Value {
                from: 6,
                to: 10,
                value: 1
            },
        ]
    );
}
