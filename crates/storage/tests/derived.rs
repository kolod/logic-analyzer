//! Derived channels: appends, not-known ranges, the watermark and viewport queries
//! (`specs/027-virtual-channels`, research R1 and R2, task T004).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::cast_possible_truncation
)]

mod common;

use common::Rng;
use la_storage::{
    Activity, Capture, CaptureConfig, DerivedChannels, Edge, LevelState, Limits, Snapshot, error,
};

/// A capture of one channel, `length` samples long, with an optional gap of `gap` positions
/// after the first `split` samples.
fn capture(length: u64, gap: Option<(u64, u64)>) -> Snapshot {
    let mut c = Capture::new(CaptureConfig {
        channels: 1,
        sample_rate_hz: 1_000_000,
        limits: Limits::default(),
    })
    .unwrap();
    match gap {
        None => c.append(0, &vec![0; length as usize]).unwrap(),
        Some((split, gap)) => {
            c.append(0, &vec![0; split as usize]).unwrap();
            c.record_gap(gap).unwrap();
            let rest = length - split - gap;
            if rest > 0 {
                c.append(split + gap, &vec![0; rest as usize]).unwrap();
            }
        }
    }
    c.reader().snapshot()
}

/// What a decoder wrote to one channel, at strictly increasing positions.
#[derive(Debug, Clone, Copy)]
enum Write {
    Level(u64, bool),
    Unknown(u64),
}

/// The naive model of one derived channel.
#[derive(Debug, Default, Clone)]
struct Model {
    writes: Vec<Write>,
}

impl Model {
    /// The level written for `x`, ignoring the watermark and the capture.
    fn written(&self, x: u64) -> Option<bool> {
        let mut state = None;
        for w in &self.writes {
            match *w {
                Write::Level(p, b) if p <= x => state = Some(b),
                Write::Unknown(p) if p <= x => state = None,
                _ => break,
            }
        }
        state
    }

    fn level(&self, capture: &Snapshot, watermark: u64, x: u64) -> LevelState {
        let known_until = watermark.min(capture.length());
        let in_gap = capture
            .gaps()
            .iter()
            .any(|g| g.start <= x && x < g.end().unwrap());
        if x >= known_until || in_gap {
            return LevelState::Missing;
        }
        match self.written(x) {
            Some(true) => LevelState::High,
            Some(false) => LevelState::Low,
            None => LevelState::Missing,
        }
    }

    /// Positions where the stored level changes: a level that differs from the last level
    /// ever written, whatever not-known range lies between them.
    fn all_transitions(&self) -> Vec<Edge> {
        let mut out = Vec::new();
        let mut stored: Option<bool> = None;
        for w in &self.writes {
            if let Write::Level(p, b) = *w {
                if stored == Some(!b) {
                    out.push(Edge {
                        position: p,
                        rising: b,
                    });
                }
                stored = Some(b);
            }
        }
        out
    }

    fn transitions(&self, watermark: u64) -> Vec<Edge> {
        self.all_transitions()
            .into_iter()
            .filter(|e| e.position < watermark)
            .collect()
    }

    /// Whether `x` is in a not-known range (or before the first level).
    fn unknown(&self, x: u64) -> bool {
        self.written(x).is_none()
    }
}

/// A random sequence of writes over `channels` channels, published at random watermarks;
/// checked against the model after every publication.
fn random_run(seed: u64, with_gap: bool) {
    let mut rng = Rng::new(seed);
    let length = 3_000;
    let gap = with_gap.then(|| (rng.range(200, 1_500), rng.range(1, 300)));
    let snap = capture(length, gap);
    let channels = 3_u8;
    let mut derived = DerivedChannels::new(channels);
    let mut models = vec![Model::default(); usize::from(channels)];
    let mut position = 0_u64;
    let mut watermark = 0_u64;
    let mut checks = 0;
    while position < length {
        position += rng.range(0, 25);
        if position >= length {
            break;
        }
        let ch = rng.below(u64::from(channels)) as u8;
        let model = &mut models[usize::from(ch)];
        if model.writes.last().is_some_and(|w| match *w {
            Write::Level(p, _) | Write::Unknown(p) => p >= position,
        }) {
            continue;
        }
        if rng.chance_per_mille(150) {
            derived.set_unknown(ch, position).unwrap();
            model.writes.push(Write::Unknown(position));
        } else {
            let high = rng.chance_per_mille(500);
            derived.set_level(ch, position, high).unwrap();
            model.writes.push(Write::Level(position, high));
        }
        if rng.chance_per_mille(80) {
            watermark = watermark.max(rng.range(watermark, position + 1));
            let published = derived.publish(watermark);
            check(&published, &snap, &models, watermark, &mut rng);
            checks += 1;
        }
    }
    watermark = length;
    let published = derived.publish(watermark);
    check(&published, &snap, &models, watermark, &mut rng);
    assert!(checks > 3, "seed {seed}: too few checks");
}

fn check(
    d: &la_storage::DerivedSnapshot,
    snap: &Snapshot,
    models: &[Model],
    watermark: u64,
    rng: &mut Rng,
) {
    assert_eq!(d.watermark(), watermark);
    let length = snap.length();
    for (ch, model) in models.iter().enumerate() {
        let ch = ch as u8;
        for x in (0..length + 5).step_by(7) {
            assert_eq!(
                d.level_at(snap, ch, x).unwrap(),
                model.level(snap, watermark, x),
                "level of {ch} at {x}"
            );
        }
        let all = model.transitions(watermark);
        assert_eq!(d.transition_count(ch).unwrap(), all.len() as u64);
        let got: Vec<Edge> = d.transitions(ch, 0, u64::MAX - 1).unwrap().collect();
        assert_eq!(got, all, "transitions of {ch}");
        for _ in 0..20 {
            let from = rng.below(length + 10);
            assert_eq!(
                d.next_transition(ch, from).unwrap(),
                all.iter().copied().find(|e| e.position > from),
                "next of {ch} from {from}"
            );
            assert_eq!(
                d.previous_transition(ch, from).unwrap(),
                all.iter().copied().rev().find(|e| e.position < from),
                "previous of {ch} before {from}"
            );
            let start = rng.below(length);
            let end = start + 1 + rng.below(length);
            let window: Vec<Edge> = d.transitions(ch, start, end).unwrap().collect();
            let expected: Vec<Edge> = all
                .iter()
                .copied()
                .filter(|e| e.position > start && e.position <= end)
                .collect();
            assert_eq!(window, expected, "window ({start}, {end}] of {ch}");
        }
        for _ in 0..4 {
            let start = rng.below(length);
            let end = start + 1 + rng.below(length + 40 - start);
            let pixels = 1 + rng.below(64) as u32;
            viewport_matches(d, snap, model, ch, watermark, start, end, pixels);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn viewport_matches(
    d: &la_storage::DerivedSnapshot,
    snap: &Snapshot,
    model: &Model,
    ch: u8,
    watermark: u64,
    start: u64,
    end: u64,
    pixels: u32,
) {
    let result = d.viewport(snap, ch, start, end, pixels).unwrap();
    let length = snap.length();
    let known_until = watermark.min(length);
    let len = end - start;
    let bound = |i: u64| start + (u128::from(len) * u128::from(i) / u128::from(pixels)) as u64;
    let transitions = model.transitions(watermark);
    for (i, column) in result.pixels.iter().enumerate() {
        let a = bound(i as u64);
        let b = bound(i as u64 + 1);
        let what = format!("column {i} [{a}, {b}] of {ch}, window [{start}, {end}) / {pixels}");
        assert_eq!(
            column.start_level,
            model.level(snap, watermark, a),
            "{what}"
        );
        assert_eq!(column.end_level, model.level(snap, watermark, b), "{what}");
        let inside: Vec<Edge> = transitions
            .iter()
            .copied()
            .filter(|e| e.position > a && e.position <= b)
            .collect();
        let expected = match inside.len() {
            0 => Activity::None,
            1 => Activity::One(inside[0]),
            n => Activity::Many { count: n as u32 },
        };
        assert_eq!(column.activity, expected, "{what}");
        let in_gap = snap
            .gaps()
            .iter()
            .any(|g| g.start <= b && a < g.end().unwrap());
        let unknown = (a..=b).any(|x| model.unknown(x));
        let past = b >= known_until && known_until < length;
        assert_eq!(column.missing_data, in_gap || unknown || past, "{what}");
        assert_eq!(column.beyond_end, a >= length, "{what}");
    }
}

#[test]
fn random_writes_match_the_model() {
    for seed in 1..=40 {
        random_run(seed, false);
    }
}

#[test]
fn random_writes_over_a_capture_with_a_gap_match_the_model() {
    for seed in 100..=140 {
        random_run(seed, true);
    }
}

#[test]
fn a_published_snapshot_never_changes() {
    let snap = capture(1_000, None);
    let mut d = DerivedChannels::new(1);
    d.set_level(0, 0, false).unwrap();
    d.set_level(0, 10, true).unwrap();
    let first = d.publish(20);
    d.set_level(0, 30, false).unwrap();
    d.set_unknown(0, 40).unwrap();
    for p in 41..2_000 {
        d.set_level(0, p, p % 2 == 0).unwrap();
    }
    let _second = d.publish(1_000);
    assert_eq!(first.watermark(), 20);
    assert_eq!(first.transition_count(0).unwrap(), 1);
    assert_eq!(first.level_at(&snap, 0, 15).unwrap(), LevelState::High);
    assert_eq!(first.level_at(&snap, 0, 20).unwrap(), LevelState::Missing);
    assert_eq!(first.level_at(&snap, 0, 35).unwrap(), LevelState::Missing);
    assert_eq!(first.next_transition(0, 10).unwrap(), None);
}

#[test]
fn an_equal_level_adds_no_transition() {
    let snap = capture(100, None);
    let mut d = DerivedChannels::new(1);
    d.set_level(0, 5, true).unwrap();
    d.set_level(0, 8, true).unwrap();
    d.set_level(0, 9, true).unwrap();
    let p = d.publish(100);
    assert_eq!(p.transition_count(0).unwrap(), 0);
    assert_eq!(p.level_at(&snap, 0, 4).unwrap(), LevelState::Missing);
    assert_eq!(p.level_at(&snap, 0, 5).unwrap(), LevelState::High);
    assert_eq!(p.level_at(&snap, 0, 99).unwrap(), LevelState::High);
}

#[test]
fn the_first_level_after_unknown_closes_the_range_whatever_the_level() {
    let snap = capture(100, None);
    let mut d = DerivedChannels::new(1);
    d.set_level(0, 0, true).unwrap();
    d.set_unknown(0, 10).unwrap();
    // The same level as before the range: no transition, but the range closes.
    d.set_level(0, 20, true).unwrap();
    d.set_unknown(0, 30).unwrap();
    // A different level: a transition at the end of the range.
    d.set_level(0, 40, false).unwrap();
    let p = d.publish(100);
    assert_eq!(p.level_at(&snap, 0, 15).unwrap(), LevelState::Missing);
    assert_eq!(p.level_at(&snap, 0, 20).unwrap(), LevelState::High);
    assert_eq!(p.level_at(&snap, 0, 35).unwrap(), LevelState::Missing);
    assert_eq!(p.level_at(&snap, 0, 40).unwrap(), LevelState::Low);
    let edges: Vec<Edge> = p.transitions(0, 0, 100).unwrap().collect();
    assert_eq!(
        edges,
        vec![Edge {
            position: 40,
            rising: false
        }]
    );
    assert_eq!(p.unknown_ranges(0).unwrap().len(), 2);
}

#[test]
fn a_position_that_goes_back_is_refused() {
    let mut d = DerivedChannels::new(2);
    d.set_level(0, 10, true).unwrap();
    let err = d.set_level(0, 9, false).unwrap_err();
    assert_eq!(err.code(), error::DERIVED_OUT_OF_ORDER);
    let err = d.set_unknown(0, 3).unwrap_err();
    assert_eq!(err.code(), error::DERIVED_OUT_OF_ORDER);
    // A change of level at the position of the last transition is a position going back too.
    d.set_level(0, 20, false).unwrap();
    let err = d.set_level(0, 20, true).unwrap_err();
    assert_eq!(err.code(), error::DERIVED_OUT_OF_ORDER);
    // Another channel is independent.
    d.set_level(1, 1, true).unwrap();
    // A channel that does not exist.
    let err = d.set_level(2, 1, true).unwrap_err();
    assert_eq!(err.code(), error::CHANNEL_OUT_OF_RANGE);
    let p = d.publish(30);
    assert_eq!(p.transition_count(0).unwrap(), 1);
    assert_eq!(p.channels(), 2);
}

#[test]
fn memory_grows_with_the_transitions_like_a_recorded_channel() {
    let mut d = DerivedChannels::new(1);
    let empty = d.memory_used();
    for p in 1..=5_000_u64 {
        d.set_level(0, p, p % 2 == 1).unwrap();
    }
    let used = d.memory_used();
    // 4 999 transitions: about 4 bytes each plus the block headers and segments.
    assert!(used > empty + 4 * 4_999, "{used}");
    assert!(used < empty + 4 * 4_999 + 8_192, "{used}");
    let p = d.publish(5_001);
    assert_eq!(p.memory_used(), used);
}

#[test]
fn ended_is_published() {
    let mut d = DerivedChannels::new(1);
    assert_eq!(d.publish(0).ended(), None);
    d.end(true);
    assert_eq!(d.publish(10).ended(), Some(true));
}
