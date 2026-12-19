//! The commands of channel buses end to end (host API 5.0, `specs/028-channel-buses`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::{TempDir, finished_shell, shell_showing, snapshot_with_edges};
use la_decoders::ChannelRef;
use la_host::buses::{BusMode, LaneAction};
use la_host::notices::NoticeContent;
use la_host::plan::{BusSegment, LaneSlot};
use la_host::presentation::{Colour, LaneEdit};
use la_host::window::ViewSize;
use la_host::{BusFrom, Command, Outcome, Shell};

const SIZE: ViewSize = ViewSize {
    pixels: 800,
    scale: 1.0,
};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

/// A shell with ten channels, named in channel order.
fn named(dir: &TempDir, names: [&str; 10]) -> Shell {
    let mut shell = finished_shell(dir, 0x3FF, 2_000, 7);
    for (channel, name) in names.iter().enumerate() {
        done(
            &mut shell,
            Command::RenameChannel {
                channel: u8::try_from(channel).unwrap(),
                name: (*name).to_owned(),
            },
        );
    }
    shell
}

/// The channel named `name`.
fn channel(shell: &Shell, name: &str) -> ChannelRef {
    let style = shell
        .state()
        .presentation
        .channels
        .iter()
        .find(|s| s.name == name)
        .unwrap();
    ChannelRef::Physical(style.index)
}

/// The shown lanes from top to bottom: a channel by its identifier, a bus as `[name]`.
fn lanes(shell: &Shell) -> Vec<String> {
    let plan = shell.frame_plan(SIZE);
    plan.order()
        .iter()
        .map(|slot| match slot {
            LaneSlot::Channel(n) => {
                shell.channel_identifier(ChannelRef::Physical(plan.channels[*n].channel))
            }
            LaneSlot::Virtual(n) => plan.virtual_lanes[*n].identifier.clone(),
            LaneSlot::Decoder(n) => format!("decoder {}", plan.lanes[*n].instance),
            LaneSlot::Bus(n) => format!("[{}]", plan.buses[*n].name),
        })
        .collect()
}

/// The code and the text of the newest notice.
fn last_notice(shell: &Shell) -> (String, Option<String>) {
    match &shell.state().notices.iter().last().unwrap().content {
        NoticeContent::Error { code, text } => (code.clone(), text.clone()),
        other => panic!("not an error: {other:?}"),
    }
}

fn make_run(shell: &mut Shell, name: &str) -> Outcome {
    let from = BusFrom::Run(channel(shell, name));
    shell.apply(Command::MakeBus { from })
}

const SCATTERED: [&str; 10] = ["D0", "A", "D1", "D2", "D3", "D4", "D5", "D6", "B", "D7"];

#[test]
fn a_run_makes_one_bus_whose_lines_go_together_after_bit_0() {
    let dir = TempDir::new("bus-run");
    let mut shell = named(&dir, SCATTERED);
    assert!(matches!(make_run(&mut shell, "D3"), Outcome::Done(_)));
    let plan = shell.frame_plan(SIZE);
    assert_eq!(plan.buses.len(), 1);
    let bus = &plan.buses[0];
    assert_eq!(bus.name, "D");
    assert_eq!(bus.short, "D[7:0]");
    assert!(bus.missing.is_empty());
    assert_eq!(bus.lines.len(), 8);
    assert_eq!(bus.mode, BusMode::Lines);
    assert!(!bus.folded);
    assert_eq!(
        lanes(&shell),
        [
            "[D]", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "A", "B"
        ]
    );
    // Ungrouped, the lines stay where they are now.
    let id = bus.id;
    done(&mut shell, Command::UngroupBus(id));
    assert_eq!(
        lanes(&shell),
        ["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "A", "B"]
    );
    assert!(matches!(
        shell.apply(Command::UngroupBus(id)),
        Outcome::Ignored(_)
    ));
}

#[test]
fn a_second_run_of_the_same_prefix_takes_the_range_as_its_name() {
    let dir = TempDir::new("bus-names");
    let mut shell = named(
        &dir,
        ["D0", "D1", "D2", "D3", "D5", "D6", "D7", "D8", "A", "B"],
    );
    assert!(matches!(make_run(&mut shell, "D1"), Outcome::Done(_)));
    assert!(matches!(make_run(&mut shell, "D6"), Outcome::Done(_)));
    let plan = shell.frame_plan(SIZE);
    let names: Vec<&str> = plan.buses.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["D", "D[8:5]"]);
    assert_eq!(plan.buses[1].short, "D[8:5]");
    assert_ne!(plan.buses[0].id, plan.buses[1].id);
}

#[test]
fn a_refusal_of_the_rule_names_the_channel() {
    let dir = TempDir::new("bus-refusals");
    let mut shell = named(&dir, SCATTERED);
    // No number.
    assert!(matches!(make_run(&mut shell, "A"), Outcome::Failed(_)));
    assert_eq!(
        last_notice(&shell),
        ("bus.no_number".to_owned(), Some("A".to_owned()))
    );
    // Too few: B9 has no line next to it.
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 8,
            name: "B9".into(),
        },
    );
    assert!(matches!(make_run(&mut shell, "B9"), Outcome::Failed(_)));
    assert_eq!(
        last_notice(&shell),
        ("bus.too_few".to_owned(), Some("B9".to_owned()))
    );
    // Already in a bus.
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    assert!(matches!(make_run(&mut shell, "D4"), Outcome::Failed(_)));
    assert_eq!(
        last_notice(&shell),
        ("bus.in_bus".to_owned(), Some("D4".to_owned()))
    );
    assert_eq!(shell.state().presentation.buses.len(), 1);
    // The message names the channel.
    let notice = shell.state().notices.iter().last().unwrap().clone();
    assert!(shell.notice_text(&notice).contains("D4"));
}

#[test]
fn the_mode_and_folding_change_the_lanes() {
    let dir = TempDir::new("bus-mode");
    let mut shell = named(&dir, SCATTERED);
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    let id = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Hex,
        },
    );
    assert_eq!(lanes(&shell), ["[D]", "A", "B"]);
    assert!(!shell.frame_plan(SIZE).buses[0].segments.is_empty());
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Lines,
        },
    );
    assert!(shell.frame_plan(SIZE).buses[0].segments.is_empty());
    done(
        &mut shell,
        Command::FoldBus {
            bus: id,
            folded: true,
        },
    );
    assert_eq!(lanes(&shell), ["[D]", "A", "B"]);
    done(
        &mut shell,
        Command::FoldBus {
            bus: id,
            folded: false,
        },
    );
    assert_eq!(lanes(&shell).len(), 11);
}

#[test]
fn a_bus_takes_a_colour_and_a_height_and_is_never_hidden() {
    let dir = TempDir::new("bus-edit");
    let mut shell = named(&dir, SCATTERED);
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    let id = shell.state().presentation.buses[0].id;
    // The colour of its bit 0 until it is given one.
    let plan = shell.frame_plan(SIZE);
    let bit_0 = plan
        .channels
        .iter()
        .find(|c| c.channel == 0)
        .unwrap()
        .colour;
    assert_eq!(plan.buses[0].colour, bit_0);
    done(
        &mut shell,
        Command::EditBus {
            bus: id,
            edit: LaneEdit::Colour(Colour::Rgb(1, 2, 3)),
        },
    );
    done(
        &mut shell,
        Command::EditBus {
            bus: id,
            edit: LaneEdit::Height(10),
        },
    );
    let plan = shell.frame_plan(SIZE);
    assert_eq!(plan.buses[0].colour, Colour::Rgb(1, 2, 3));
    assert_eq!(plan.buses[0].height, la_host::presentation::MIN_HEIGHT);
    for edit in [LaneEdit::Visible(false), LaneEdit::Rename("X".into())] {
        assert!(matches!(
            shell.apply(Command::EditBus { bus: id, edit }),
            Outcome::Ignored(_)
        ));
    }
    done(&mut shell, Command::ResetPresentation);
    assert!(shell.state().presentation.buses.is_empty());
    assert!(shell.frame_plan(SIZE).buses.is_empty());
}

#[test]
fn a_bus_moves_whole_and_its_lines_never_move_alone() {
    let dir = TempDir::new("bus-move");
    let mut shell = named(&dir, SCATTERED);
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    // A line of the bus.
    assert!(matches!(
        shell.apply(Command::MoveLane { from: 3, to: 10 }),
        Outcome::Failed(_)
    ));
    assert_eq!(last_notice(&shell).0, "bus.line_moved");
    // The bus, after A and B (counted once the bus is taken out).
    done(&mut shell, Command::MoveLane { from: 0, to: 2 });
    assert_eq!(
        lanes(&shell),
        [
            "A", "B", "[D]", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"
        ]
    );
    // Another lane, into the place of the bus.
    done(&mut shell, Command::MoveLane { from: 1, to: 2 });
    assert_eq!(
        lanes(&shell),
        [
            "A", "[D]", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "B"
        ]
    );
    // Folded, the bus is one lane.
    let id = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::FoldBus {
            bus: id,
            folded: true,
        },
    );
    done(&mut shell, Command::MoveLane { from: 1, to: 0 });
    assert_eq!(lanes(&shell), ["[D]", "A", "B"]);
    done(
        &mut shell,
        Command::FoldBus {
            bus: id,
            folded: false,
        },
    );
    assert_eq!(
        lanes(&shell),
        [
            "[D]", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "A", "B"
        ]
    );
}

#[test]
fn the_lane_menu_offers_a_bus_or_says_why_not() {
    let dir = TempDir::new("bus-menu");
    let mut shell = named(&dir, SCATTERED);
    let plan = shell.frame_plan(SIZE);
    let slot_of = |plan: &la_host::plan::FramePlan, index: u8| {
        plan.order()
            .into_iter()
            .find(|s| matches!(s, LaneSlot::Channel(n) if plan.channels[*n].channel == index))
            .unwrap()
    };
    // D3 (channel 4) makes a bus of its run.
    let menu = shell.lane_menu(slot_of(&plan, 4));
    assert_eq!(menu.len(), 1);
    assert_eq!(
        menu[0].action,
        LaneAction::MakeBus(BusFrom::Run(ChannelRef::Physical(4)))
    );
    assert!(menu[0].enabled);
    // A (channel 1) has no number.
    let menu = shell.lane_menu(slot_of(&plan, 1));
    assert!(!menu[0].enabled);
    assert_eq!(
        menu[0].reason,
        Some(NoticeContent::Error {
            code: "bus.no_number".into(),
            text: Some("A".into()),
        })
    );
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(4)),
        },
    );
    let actions = |shell: &Shell| -> Vec<LaneAction> {
        shell
            .lane_menu(LaneSlot::Bus(0))
            .into_iter()
            .map(|e| e.action)
            .collect()
    };
    assert_eq!(
        actions(&shell),
        [
            LaneAction::ShowAsValue,
            LaneAction::Fold,
            LaneAction::RenameBus,
            LaneAction::Ungroup
        ]
    );
    let id = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Hex,
        },
    );
    assert_eq!(
        actions(&shell),
        [
            LaneAction::ShowAsLines,
            LaneAction::RenameBus,
            LaneAction::Ungroup
        ]
    );
    // A line of the bus: "Make a bus" says it is in a bus.
    let plan = shell.frame_plan(SIZE);
    let line = LaneSlot::Channel(plan.channels.iter().position(|c| c.channel == 4).unwrap());
    let menu = shell.lane_menu(line);
    assert!(!menu[0].enabled);
    assert!(
        matches!(&menu[0].reason, Some(NoticeContent::Error { code, .. }) if code == "bus.in_bus")
    );
}

/// The byte held over `[100·k, 100·(k + 1))`.
const BYTES: [u32; 12] = [
    0x00, 0xA5, 0x5A, 0xFF, 0x01, 0x80, 0x7E, 0x3C, 0xC3, 0x10, 0x08, 0x42,
];

#[test]
fn shown_as_a_value_a_port_reads_its_bytes_at_every_zoom() {
    let dir = TempDir::new("bus-value");
    let length = 100 * BYTES.len() as u64;
    let initial: Vec<bool> = (0..8).map(|bit| BYTES[0] >> bit & 1 == 1).collect();
    let flips: Vec<Vec<u64>> = (0..8)
        .map(|bit| {
            (1..BYTES.len())
                .filter(|k| (BYTES[*k] ^ BYTES[*k - 1]) >> bit & 1 == 1)
                .map(|k| 100 * k as u64)
                .collect()
        })
        .collect();
    let mut shell = shell_showing(&dir, snapshot_with_edges(&initial, &flips, length), 8);
    // The default labels `Channel 0` to `Channel 7` make a run.
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(5)),
        },
    );
    let id = shell.state().presentation.buses[0].id;
    assert_eq!(shell.frame_plan(SIZE).buses[0].name, "Channel");
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Hex,
        },
    );
    for pixels in [800_u32, 333, 64] {
        let plan = shell.frame_plan(ViewSize { pixels, scale: 1.0 });
        let segments = &plan.buses[0].segments;
        let values: Vec<u32> = segments
            .iter()
            .filter_map(|s| match s {
                BusSegment::Value { value, .. } => Some(*value),
                _ => None,
            })
            .collect();
        assert_eq!(values, BYTES, "{pixels} px");
        // Lines that change in the same sample make one change.
        let changes = segments
            .iter()
            .filter(|s| matches!(s, BusSegment::Change { .. }))
            .count();
        assert_eq!(changes, BYTES.len() - 1, "{pixels} px");
    }
}
