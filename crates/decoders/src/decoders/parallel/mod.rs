//! The Parallel bus decoder (`specs/029-parallel-bus-decoder/contracts/parallel-decoder.md`): the cycles of a
//! parallel bus over channels, physical or virtual, with data, address, strobes and control lines.

mod cycle;
pub mod text;

use la_core::Error;

use crate::descriptor::{
    BlockOutline, Bus, Descriptor, Input, OptionKind, OptionSpec, Preset, Signal,
};
use crate::run::Run;
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "parallel";

/// The item kind it produces.
pub const ITEM: &str = "parallel";

static BUSES: [Bus; 2] = [
    Bus {
        prefix: "d",
        label: "decoder-parallel-bus-d",
        min: 1,
        max: 32,
        names: &["D", "DB", "AD"],
    },
    Bus {
        prefix: "a",
        label: "decoder-parallel-bus-a",
        min: 0,
        max: 32,
        names: &["A"],
    },
];

const fn signal(role: &'static str, label: &'static str, names: &'static [&'static str]) -> Signal {
    Signal {
        role,
        label,
        required: false,
        may_share: false,
        names,
    }
}

static SIGNALS: [Signal; 12] = [
    signal(
        "rd",
        "decoder-parallel-signal-rd",
        &["RD", "OE", "MRDC", "MEMR"],
    ),
    signal(
        "wr",
        "decoder-parallel-signal-wr",
        &["WR", "WE", "MWTC", "MEMW"],
    ),
    signal(
        "iord",
        "decoder-parallel-signal-iord",
        &["IORD", "IORC", "IOR"],
    ),
    signal(
        "iowr",
        "decoder-parallel-signal-iowr",
        &["IOWR", "IOWC", "IOW"],
    ),
    signal("e", "decoder-parallel-signal-e", &["E", "EN"]),
    signal("psen", "decoder-parallel-signal-psen", &["PSEN"]),
    signal("ale", "decoder-parallel-signal-ale", &["ALE"]),
    signal("rw", "decoder-parallel-signal-rw", &["RW"]),
    signal("cs", "decoder-parallel-signal-cs", &["CS", "CE"]),
    signal("io_m", "decoder-parallel-signal-io-m", &["IOM"]),
    signal("rs", "decoder-parallel-signal-rs", &["RS", "DC"]),
    signal(
        "ready",
        "decoder-parallel-signal-ready",
        &["READY", "RDY", "XACK"],
    ),
];

const LOW_HIGH: &[(&str, &str)] = &[
    ("low", "decoder-parallel-choice-low"),
    ("high", "decoder-parallel-choice-high"),
];

const HIGH_LOW: &[(&str, &str)] = &[
    ("high", "decoder-parallel-choice-high"),
    ("low", "decoder-parallel-choice-low"),
];

const fn level(id: &'static str, label: &'static str, default: &'static str) -> OptionSpec {
    OptionSpec {
        id,
        label,
        kind: OptionKind::Choice {
            choices: LOW_HIGH,
            default,
        },
    }
}

const fn edge(id: &'static str, label: &'static str) -> OptionSpec {
    OptionSpec {
        id,
        label,
        kind: OptionKind::Choice {
            choices: &[
                ("end", "decoder-parallel-choice-end"),
                ("start", "decoder-parallel-choice-start"),
            ],
            default: "end",
        },
    }
}

/// The presets, in the order of the preset option.
static PRESETS: [Preset; 7] = [
    Preset {
        id: "memory",
        label: "decoder-parallel-preset-memory",
        options: &[
            ("rd_level", "low"),
            ("wr_level", "low"),
            ("cs_level", "low"),
            ("rd_edge", "end"),
            ("wr_edge", "end"),
        ],
        names: &[],
    },
    Preset {
        id: "i8080",
        label: "decoder-parallel-preset-i8080",
        options: &[
            ("rd_level", "low"),
            ("wr_level", "low"),
            ("io_m_io", "high"),
        ],
        names: &[],
    },
    Preset {
        id: "m6800",
        label: "decoder-parallel-preset-m6800",
        options: &[("e_level", "high"), ("e_edge", "end"), ("rw_read", "high")],
        names: &[],
    },
    Preset {
        id: "i8051",
        label: "decoder-parallel-preset-i8051",
        options: &[
            ("rd_level", "low"),
            ("wr_level", "low"),
            ("psen_level", "low"),
            ("ale_level", "high"),
        ],
        names: &[("d", &["AD"]), ("a", &["A"])],
    },
    Preset {
        id: "multibus",
        label: "decoder-parallel-preset-multibus",
        options: &[
            ("rd_level", "low"),
            ("wr_level", "low"),
            ("iord_level", "low"),
            ("iowr_level", "low"),
        ],
        names: &[("ready", &["XACK"])],
    },
    Preset {
        id: "hd44780",
        label: "decoder-parallel-preset-hd44780",
        options: &[("e_level", "high"), ("e_edge", "end"), ("rw_read", "high")],
        names: &[("d", &["DB", "D"])],
    },
    Preset {
        id: "hd44780_backpack",
        label: "decoder-parallel-preset-hd44780-backpack",
        options: &[("e_level", "high"), ("e_edge", "end"), ("rw_read", "high")],
        names: &[
            ("rs", &["P0"]),
            ("rw", &["P1"]),
            ("e", &["P2"]),
            ("d", &["P4"]),
        ],
    },
];

static OPTIONS: [OptionSpec; 18] = [
    OptionSpec {
        id: "preset",
        label: "decoder-parallel-option-preset",
        kind: OptionKind::Choice {
            choices: &[
                ("none", "decoder-parallel-preset-none"),
                ("memory", "decoder-parallel-preset-memory"),
                ("i8080", "decoder-parallel-preset-i8080"),
                ("m6800", "decoder-parallel-preset-m6800"),
                ("i8051", "decoder-parallel-preset-i8051"),
                ("multibus", "decoder-parallel-preset-multibus"),
                ("hd44780", "decoder-parallel-preset-hd44780"),
                (
                    "hd44780_backpack",
                    "decoder-parallel-preset-hd44780-backpack",
                ),
            ],
            default: "none",
        },
    },
    level("rd_level", "decoder-parallel-option-rd-level", "low"),
    level("wr_level", "decoder-parallel-option-wr-level", "low"),
    level("iord_level", "decoder-parallel-option-iord-level", "low"),
    level("iowr_level", "decoder-parallel-option-iowr-level", "low"),
    level("psen_level", "decoder-parallel-option-psen-level", "low"),
    level("e_level", "decoder-parallel-option-e-level", "high"),
    level("ale_level", "decoder-parallel-option-ale-level", "high"),
    edge("rd_edge", "decoder-parallel-option-rd-edge"),
    edge("wr_edge", "decoder-parallel-option-wr-edge"),
    edge("iord_edge", "decoder-parallel-option-iord-edge"),
    edge("iowr_edge", "decoder-parallel-option-iowr-edge"),
    edge("psen_edge", "decoder-parallel-option-psen-edge"),
    edge("e_edge", "decoder-parallel-option-e-edge"),
    level("cs_level", "decoder-parallel-option-cs-level", "low"),
    OptionSpec {
        id: "rw_read",
        label: "decoder-parallel-option-rw-read",
        kind: OptionKind::Choice {
            choices: HIGH_LOW,
            default: "high",
        },
    },
    OptionSpec {
        id: "io_m_io",
        label: "decoder-parallel-option-io-m-io",
        kind: OptionKind::Choice {
            choices: HIGH_LOW,
            default: "high",
        },
    },
    OptionSpec {
        id: "settle",
        label: "decoder-parallel-option-settle",
        kind: OptionKind::Integer {
            min: 0,
            max: 1_000_000,
            default: 0,
        },
    },
];

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-parallel-name",
    description: "decoder-parallel-description",
    signals: &SIGNALS,
    options: &OPTIONS,
    input: Input::Signals,
    outputs: &[ITEM],
    generator: true,
    lane_rows: 2,
    needs_one_of: &[],
    block_outline: BlockOutline::Hexagon,
    buses: &BUSES,
    virtual_channels: &[],
    presets: &PRESETS,
    preset_option: Some("preset"),
    dynamic: None,
};

/// Creates a pass.
///
/// # Errors
///
/// `decoder.invalid_setup` when `d0` is not assigned or an option is not valid; `decoder.bus_size` when a bus
/// has a gap.
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    if !setup.channels.contains_key("d0") {
        return Err(crate::error::invalid_setup("channels.d0: missing"));
    }
    for bus in &BUSES {
        let assigned = |line: u8| setup.channels.contains_key(&bus.line_role(line));
        let length = (0..bus.max).take_while(|line| assigned(*line)).count();
        if (0..bus.max).filter(|line| assigned(*line)).count() != length {
            return Err(crate::error::bus_size(format!(
                "channels.{}{length}: line {length} is not assigned but a later line is",
                bus.prefix
            )));
        }
    }
    let choice = |id: &str| match setup.option_value(&DESCRIPTOR, id) {
        Some(Value::Choice(value)) => Ok(value),
        _ => Err(crate::error::invalid_setup(format!(
            "options.{id}: invalid"
        ))),
    };
    let mut strobes = Vec::new();
    for (role, code) in cycle::STROBES {
        let Some(channel) = setup.channels.get(role).copied() else {
            continue;
        };
        strobes.push(cycle::Strobe {
            role,
            code,
            channel,
            active_high: choice(&format!("{role}_level"))? == "high",
            at_start: choice(&format!("{role}_edge"))? == "start",
            pulse: None,
            overlapped: false,
        });
    }
    Ok(Box::new(cycle::Parallel {
        strobes,
        rw_read_high: choice("rw_read")? == "high",
        io_m_io_high: choice("io_m_io")? == "high",
        cs_active_high: choice("cs_level")? == "high",
        overlap: false,
        pending: Vec::new(),
        controls: cycle::CONTROLS
            .iter()
            .filter(|(role, _)| setup.channels.contains_key(*role))
            .fold(0, |mask, (_, bit)| mask | bit),
        settle: match setup.option_value(&DESCRIPTOR, "settle") {
            Some(Value::Integer(settle)) => u64::try_from(settle).unwrap_or(0),
            _ => 0,
        },
        change: None,
        ale: setup
            .channels
            .contains_key("ale")
            .then(|| -> Result<cycle::Ale, Error> {
                Ok(cycle::Ale {
                    active_high: choice("ale_level")? == "high",
                    pulse: None,
                    latch: None,
                })
            })
            .transpose()?,
    }))
}
