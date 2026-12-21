//! Round trips of the Parallel generator, for every preset on physical lines (spec 029, user story 6,
//! constitution Principle XI): the generator makes the signal, the decoder reads it, and the cycles,
//! the errors and what a decoder above receives must be what the generator says.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::parallel::{ADDRESS_KNOWN, DATA_KNOWN, Decoded, Fields, decode_capture};
use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::parallel::{DESCRIPTOR, ID};
use la_decoders::generators::parallel::{
    Expected, FRAME, PlantedError, claim, expected, expected_errors, expected_with, source,
};
use la_decoders::model::{Annotation, Item, Kind, Payload, Shape, Text};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Pass, Sink, run_item_pass, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};
use la_decoders::testing::{self, PARALLEL_READER};
use la_devices::SignalSource;

const RATE: u64 = 1_000_000;
const FRAMES: u64 = 120;

fn seeds() -> u64 {
    std::env::var("LA_ROUND_TRIP_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map_or(40, |n: u64| n.max(1))
}

/// The setup of a preset on physical lines: its options, its data and address lines and its roles.
fn preset(id: &str, data: &[u8], address: &[u8], roles: &[(&str, u8)]) -> Setup {
    let mut setup = Setup::new(1, ID);
    for (line, channel) in data.iter().enumerate() {
        setup
            .channels
            .insert(format!("d{line}"), ChannelRef::Physical(*channel));
    }
    for (line, channel) in address.iter().enumerate() {
        setup
            .channels
            .insert(format!("a{line}"), ChannelRef::Physical(*channel));
    }
    for (role, channel) in roles {
        setup
            .channels
            .insert((*role).into(), ChannelRef::Physical(*channel));
    }
    let chosen = DESCRIPTOR
        .presets
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("no preset {id}"));
    setup
        .options
        .insert("preset".into(), Value::Choice(id.into()));
    for (option, value) in chosen.options {
        setup
            .options
            .insert((*option).into(), Value::Choice((*value).into()));
    }
    setup
}

const D8: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const A8: [u8; 8] = [8, 9, 10, 11, 12, 13, 14, 15];

/// Every preset but the backpack, and two more wirings: a display on four lines and strobes that
/// sample at their start.
fn cases() -> Vec<(&'static str, Setup)> {
    let mut start = preset("memory", &D8, &A8, &[("rd", 16), ("wr", 17), ("cs", 18)]);
    for option in ["rd_edge", "wr_edge"] {
        start
            .options
            .insert(option.into(), Value::Choice("start".into()));
    }
    vec![
        (
            "memory",
            preset("memory", &D8, &A8, &[("rd", 16), ("wr", 17), ("cs", 18)]),
        ),
        (
            "i8080",
            preset("i8080", &D8, &A8, &[("rd", 16), ("wr", 17), ("io_m", 19)]),
        ),
        ("m6800", preset("m6800", &D8, &A8, &[("e", 22), ("rw", 23)])),
        (
            "i8051",
            preset(
                "i8051",
                &D8,
                &A8,
                &[("ale", 24), ("psen", 25), ("rd", 16), ("wr", 17)],
            ),
        ),
        (
            "multibus",
            preset(
                "multibus",
                &D8,
                &A8,
                &[
                    ("rd", 16),
                    ("wr", 17),
                    ("iord", 20),
                    ("iowr", 21),
                    ("ready", 26),
                ],
            ),
        ),
        (
            "hd44780",
            preset("hd44780", &D8, &[], &[("e", 22), ("rs", 27), ("rw", 23)]),
        ),
        (
            "hd44780 on four lines",
            preset(
                "hd44780",
                &[4, 5, 6, 7],
                &[],
                &[("e", 22), ("rs", 27), ("rw", 23)],
            ),
        ),
        ("memory sampled at the start", start),
    ]
}

fn generated(setup: &Setup, seed: u64) -> Vec<u32> {
    let mut words = vec![0_u32; (FRAMES * FRAME) as usize];
    source(setup, seed).unwrap().fill(0, &mut words);
    words
}

fn decode(setup: &Setup, words: Vec<u32>) -> Decoded {
    decode_capture(32, &[Part::Samples(words)], setup, &ChunkLimits::default())
}

/// An item as the test compares it: span, direction, space, strobe, address and width, data and width.
type Shown = ((u64, u64), u8, u8, u8, Option<(u32, u8)>, u32, u8);

/// The fields of an item a cycle gives, as far as the generator knows them.
fn wanted(cycle: &Expected) -> Shown {
    (
        (cycle.start, cycle.end),
        cycle.read.map_or(2, u8::from),
        cycle.space,
        cycle.strobe,
        cycle.address.map(|a| (a, cycle.address_width)),
        cycle.data,
        cycle.data_width,
    )
}

fn got(span: (u64, u64), f: &Fields) -> Shown {
    assert_ne!(f.flags & DATA_KNOWN, 0);
    (
        span,
        f.direction,
        f.space,
        f.strobe,
        (f.flags & ADDRESS_KNOWN != 0).then_some((f.address, f.address_width)),
        f.data,
        f.data_width,
    )
}

/// Row 1: the errors, as `(where, key, arguments)`.
fn row_1(lane: &[Annotation]) -> Vec<(u64, String, Vec<String>)> {
    lane.iter()
        .filter(|a| a.style.shape == Shape::Whole)
        .map(|a| {
            let Kind::Range { start, .. } = a.kind else {
                panic!("not a range");
            };
            let Text::Message { key, args } = &a.text else {
                panic!("not a message");
            };
            (start, (*key).to_owned(), args.clone())
        })
        .collect()
}

fn planted(errors: &[PlantedError]) -> Vec<(u64, String, Vec<String>)> {
    errors
        .iter()
        .map(|e| match e {
            PlantedError::Unstable { at, line } => {
                (*at, "ann-parallel-unstable".to_owned(), vec![line.clone()])
            }
            PlantedError::Overlap { at } => (*at, "ann-parallel-overlap".to_owned(), Vec::new()),
        })
        .collect()
}

#[test]
fn the_cycles_decoded_are_the_cycles_generated() {
    for (name, setup) in cases() {
        for seed in 0..seeds() {
            let decoded = decode(&setup, generated(&setup, seed));
            let want: Vec<_> = expected(&setup, seed, FRAMES * FRAME)
                .iter()
                .map(wanted)
                .collect();
            let have: Vec<_> = decoded
                .items
                .iter()
                .map(|i| got((i.start, i.end), &Fields::parse(i)))
                .collect();
            assert_eq!(have.len(), FRAMES as usize, "{name}, seed {seed}");
            assert_eq!(have, want, "{name}, seed {seed}");
            assert!(
                decoded.items.iter().all(|i| !i.error),
                "{name}, seed {seed}"
            );
            assert!(row_1(&decoded.lane).is_empty(), "{name}, seed {seed}");
        }
    }
}

#[test]
fn each_planted_error_is_reported_once_at_its_place() {
    let mut planted_kinds = [0_usize; 2];
    for (name, mut setup) in cases() {
        setup.generator.insert("errors".into(), 1);
        setup.generator.insert("error_rate".into(), 3);
        for seed in 0..seeds() {
            let decoded = decode(&setup, generated(&setup, seed));
            let errors = expected_errors(&setup, seed, FRAMES * FRAME);
            assert!(!errors.is_empty(), "{name}, seed {seed}: nothing planted");
            for e in &errors {
                planted_kinds[usize::from(matches!(e, PlantedError::Overlap { .. }))] += 1;
            }
            assert_eq!(
                row_1(&decoded.lane),
                planted(&errors),
                "{name}, seed {seed}"
            );
            // The cycles are still the ones generated, the overlapped ones with no direction.
            let want: Vec<_> = expected(&setup, seed, FRAMES * FRAME)
                .iter()
                .map(wanted)
                .collect();
            let have: Vec<_> = decoded
                .items
                .iter()
                .map(|i| got((i.start, i.end), &Fields::parse(i)))
                .collect();
            assert_eq!(have, want, "{name}, seed {seed}");
            // An item has the error flag in a frame with an error, and only there.
            for item in &decoded.items {
                let frame = item.start / FRAME;
                let in_error = errors.iter().any(|e| e.position() / FRAME == frame);
                assert_eq!(item.error, in_error, "{name}, seed {seed}, frame {frame}");
            }
        }
    }
    assert!(planted_kinds.iter().all(|n| *n > 0), "{planted_kinds:?}");
}

#[test]
fn the_claim_covers_the_channels_of_the_roles() {
    let (_, setup) = &cases()[3];
    let claim = claim(setup).unwrap();
    let mut channels: Vec<u8> = (0..32).filter(|c| claim.channels >> c & 1 == 1).collect();
    channels.sort_unstable();
    let mut wanted: Vec<u8> = (0..16).collect();
    wanted.extend([16, 17, 24, 25]);
    assert_eq!(channels, wanted);
    // A role on a virtual channel: the generator cannot make it.
    let mut virtual_line = setup.clone();
    virtual_line.channels.insert(
        "rd".into(),
        ChannelRef::Virtual {
            instance: 9,
            channel: 0,
        },
    );
    assert!(claim_or_none(&virtual_line));
    // The registry knows the generator.
    assert_eq!(
        Registry::builtin()
            .claims(std::slice::from_ref(setup))
            .len(),
        1
    );
}

fn claim_or_none(setup: &Setup) -> bool {
    claim(setup).is_none()
}

/// A registry with the built-in decoders and the reader above Parallel with its stacked generator.
fn registry() -> Registry {
    let mut registry = Registry::builtin();
    for (descriptor, create) in testing::fixtures() {
        if descriptor.id == PARALLEL_READER.id {
            registry.register_decoder(descriptor, create).unwrap();
        }
    }
    registry.register_stacked_generator(PARALLEL_READER.id, testing::parallel_reader_claim);
    registry
}

/// What the reader shows for an item.
fn shown(item: &Item) -> (u64, u64, String) {
    let Payload::Bytes(bytes) = &item.payload else {
        panic!("not bytes");
    };
    let mut text: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    if item.error {
        text.push('!');
    }
    (item.start, item.end, text)
}

#[test]
fn the_content_of_a_decoder_above_goes_down_and_comes_back() {
    let registry = registry();
    for (name, setup) in cases() {
        let reader = testing::setup_above(&PARALLEL_READER, 2, setup.instance);
        let setups = vec![setup.clone(), reader.clone()];
        for seed in 0..seeds() {
            // The reader's claim takes the place of the Parallel generator's.
            let claims = registry.claims(&setups);
            assert_eq!(claims.len(), 1, "{name}");
            let mut words = vec![0_u32; (FRAMES * FRAME) as usize];
            (claims[0].make)(seed, RATE).unwrap().fill(0, &mut words);
            let mut capture = capture_from_parts(32, RATE, &[Part::Samples(words)]);
            capture.close().unwrap();
            let stream = ItemStream::new();
            let mut lower = Pass::new(
                &DESCRIPTOR,
                setup.clone(),
                registry.create(&setup).unwrap(),
                Sink::with_stream(Limits::default(), Budget::new(1 << 30), stream.clone()),
            );
            run_pass(
                &mut lower,
                &capture.reader(),
                &ChunkLimits::default(),
                &AtomicBool::new(false),
                &mut || false,
                &mut |_, _| {},
            )
            .unwrap();
            stream.end(true);
            let mut upper = Pass::new(
                &PARALLEL_READER,
                reader.clone(),
                registry.create(&reader).unwrap(),
                Sink::new(Limits::default(), Budget::new(1 << 30)),
            );
            run_item_pass(
                &mut upper,
                &mut ItemInput::new(vec![(0, stream.clone())]),
                &capture.reader(),
                &AtomicBool::new(false),
                &mut || false,
                &mut |_, _| {},
            )
            .unwrap();
            let results = upper.sink().results();
            let received: Vec<(u64, u64, String)> = results
                .lane
                .window(0, u64::MAX)
                .iter()
                .map(|e| {
                    let (start, end) = e.annotation.span();
                    let Text::Literal(text) = &e.annotation.text else {
                        panic!("not a literal");
                    };
                    (start, end, text.clone())
                })
                .collect();
            let items = lower.sink().items().to_vec();
            let sent: Vec<(u64, u64, String)> = items.iter().map(shown).collect();
            assert_eq!(received, sent, "{name}, seed {seed}: what the reader got");
            // And what it got is the reader's own content, not the Parallel generator's.
            let want: Vec<_> = expected_with(
                &setup,
                seed,
                testing::parallel_reader_content(seed),
                FRAMES * FRAME,
            )
            .iter()
            .map(wanted)
            .collect();
            let have: Vec<_> = items
                .iter()
                .map(|i| got((i.start, i.end), &Fields::parse(i)))
                .collect();
            assert_eq!(have, want, "{name}, seed {seed}");
            let own: Vec<_> = expected(&setup, seed, FRAMES * FRAME)
                .iter()
                .map(wanted)
                .collect();
            assert_ne!(
                have, own,
                "{name}, seed {seed}: the content is the generator's own"
            );
        }
    }
}

/// The items, the lanes and the errors do not depend on how the capture is cut into chunks, also when
/// an item is held back for a pulse that began before it ended.
#[test]
fn the_results_do_not_depend_on_the_chunks() {
    for (name, mut setup) in cases() {
        setup.generator.insert("errors".into(), 1);
        setup.generator.insert("error_rate".into(), 3);
        for seed in 0..seeds().min(10) {
            let words = generated(&setup, seed);
            let whole = decode(&setup, words.clone());
            for limits in [
                ChunkLimits {
                    max_edges: 1,
                    max_span: 1_000_000,
                },
                ChunkLimits {
                    max_edges: 1_000,
                    max_span: 5,
                },
            ] {
                let cut = decode_capture(32, &[Part::Samples(words.clone())], &setup, &limits);
                assert_eq!(cut.items, whole.items, "{name}, seed {seed}, {limits:?}");
                assert_eq!(cut.lane, whole.lane, "{name}, seed {seed}, {limits:?}");
                assert_eq!(cut.refused, 0, "{name}, seed {seed}, {limits:?}");
            }
        }
    }
}

/// T031: a display behind an I2C backpack. The generator of Parallel gives the expander's generator the
/// states of its cycles; I2C, the expander and Parallel decode them as the application does, each in
/// its own job, Parallel reading the expander's pins.
mod backpack {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::{RATE, Shown, got, planted, row_1, wanted};
    use crate::common::parallel::Fields;
    use crate::common::{Part, capture_from_parts};
    use la_decoders::ChannelRef;
    use la_decoders::decoders::{i2c, parallel, pcf8574};
    use la_decoders::descriptor::Descriptor;
    use la_decoders::generators::parallel::{expected_errors_in, expected_in};
    use la_decoders::model::Annotation;
    use la_decoders::registry::Registry;
    use la_decoders::run::{
        ChunkLimits, Deadlines, DerivedSource, Ended, Job, JobEnd, JobSpec, Outcome,
    };
    use la_decoders::setup::{InstanceId, Setup, Source, Value};
    use la_decoders::stack::ItemStream;
    use la_decoders::store::{Budget, Limits};
    use la_storage::Capture;

    const LENGTH: usize = 40_000;

    /// I2C (1) on channels 0 and 1, an expander (2) on it, and Parallel (3) on the expander's pins with
    /// the backpack preset.
    fn setups(errors: bool) -> Vec<Setup> {
        let mut lower = Setup::new(1, i2c::ID);
        lower.channels.insert("scl".into(), ChannelRef::Physical(0));
        lower.channels.insert("sda".into(), ChannelRef::Physical(1));
        let mut expander = Setup::new(2, pcf8574::ID);
        expander.source = Source::Instance(1);
        expander.options.insert("address".into(), Value::Integer(7));
        let mut display = Setup::new(3, parallel::ID);
        let pin = |channel| ChannelRef::Virtual {
            instance: 2,
            channel,
        };
        for (role, channel) in [("rs", 0), ("rw", 1), ("e", 2)] {
            display.channels.insert(role.into(), pin(channel));
        }
        for line in 0..4_u8 {
            display.channels.insert(format!("d{line}"), pin(line + 4));
        }
        let preset = parallel::DESCRIPTOR
            .presets
            .iter()
            .find(|p| p.id == "hd44780_backpack")
            .unwrap();
        display
            .options
            .insert("preset".into(), Value::Choice(preset.id.into()));
        for (option, value) in preset.options {
            display
                .options
                .insert((*option).into(), Value::Choice((*value).into()));
        }
        if errors {
            display.generator.insert("errors".into(), 1);
            display.generator.insert("error_rate".into(), 3);
        }
        vec![lower, expander, display]
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn(
        capture: &Capture,
        setup: &Setup,
        descriptor: &'static Descriptor,
        output: ItemStream,
        inputs: Vec<(u8, ItemStream)>,
        sources: Vec<(InstanceId, DerivedSource)>,
        channels: Option<DerivedSource>,
    ) -> Job {
        Job::spawn(JobSpec {
            descriptor,
            run: Registry::builtin().create(setup).unwrap(),
            setup: setup.clone(),
            capture: Arc::new(capture.reader()),
            chunk_limits: ChunkLimits::default(),
            limits: Limits::default(),
            budget: Budget::new(1 << 30),
            deadlines: Deadlines::default(),
            output,
            inputs,
            channel_sources: sources,
            channel_output: channels,
        })
    }

    fn wait(job: &mut Job) -> JobEnd {
        let started = Instant::now();
        loop {
            if let Some(ended) = job.poll() {
                return match ended {
                    Ended::Done(end) => end,
                    Ended::Panicked { failure, .. } => panic!("{failure}"),
                };
            }
            assert!(started.elapsed() < Duration::from_secs(60), "did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Generates with the registry's claims and decodes the stack: Parallel's items and lane.
    fn round(all: &[Setup], seed: u64) -> (Vec<la_decoders::model::Item>, Vec<Annotation>) {
        let claims = Registry::builtin().claims(all);
        // One claim: Parallel's, through the expander, in place of the expander's and of I2C's.
        assert_eq!(claims.len(), 1);
        assert_eq!(claims[0].channels, 0b11);
        let mut words = vec![0_u32; LENGTH];
        (claims[0].make)(seed, RATE).unwrap().fill(0, &mut words);
        let mut capture = capture_from_parts(2, RATE, &[Part::Samples(words)]);
        capture.close().unwrap();
        let i2c_items = ItemStream::new();
        let pins = DerivedSource::new();
        let items = ItemStream::new();
        let mut jobs = [
            spawn(
                &capture,
                &all[0],
                &i2c::DESCRIPTOR,
                i2c_items.clone(),
                Vec::new(),
                Vec::new(),
                None,
            ),
            spawn(
                &capture,
                &all[1],
                &pcf8574::DESCRIPTOR,
                ItemStream::new(),
                vec![(0, i2c_items)],
                Vec::new(),
                Some(pins.clone()),
            ),
            spawn(
                &capture,
                &all[2],
                &parallel::DESCRIPTOR,
                items.clone(),
                Vec::new(),
                vec![(2, pins)],
                None,
            ),
        ];
        let mut ends: Vec<JobEnd> = jobs.iter_mut().map(wait).collect();
        for end in &ends {
            assert_eq!(end.outcome.as_ref().unwrap(), &Outcome::Complete);
        }
        let display = ends.pop().unwrap();
        let lane = display
            .results
            .lane
            .window(0, u64::MAX)
            .iter()
            .map(|e| e.annotation.clone())
            .collect();
        (items.items(), lane)
    }

    fn compared(items: &[la_decoders::model::Item]) -> Vec<Shown> {
        items
            .iter()
            .map(|i| got((i.start, i.end), &Fields::parse(i)))
            .collect()
    }

    #[test]
    fn the_cycles_come_back_through_the_expander() {
        let all = setups(false);
        for seed in 0..8_u64 {
            let (items, lane) = round(&all, seed);
            let want: Vec<Shown> = expected_in(&all[2], &all, seed, LENGTH as u64)
                .iter()
                .map(wanted)
                .collect();
            assert!(want.len() >= 10, "{} cycles", want.len());
            assert_eq!(compared(&items), want, "seed {seed}");
            assert!(row_1(&lane).is_empty(), "seed {seed}: {:?}", row_1(&lane));
        }
    }

    #[test]
    fn data_changed_with_the_fall_of_e_is_unstable_on_each_such_cycle() {
        let all = setups(true);
        let mut planted_any = false;
        for seed in 0..8_u64 {
            let (items, lane) = round(&all, seed);
            let errors = expected_errors_in(&all[2], &all, seed, LENGTH as u64);
            planted_any |= !errors.is_empty();
            assert_eq!(row_1(&lane), planted(&errors), "seed {seed}");
            let want: Vec<Shown> = expected_in(&all[2], &all, seed, LENGTH as u64)
                .iter()
                .map(wanted)
                .collect();
            assert_eq!(compared(&items), want, "seed {seed}");
        }
        assert!(planted_any);
    }
}
