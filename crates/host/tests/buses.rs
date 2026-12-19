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
use la_host::Activity;
use la_host::buses::{BusMode, LaneAction};
use la_host::notices::NoticeContent;
use la_host::plan::{BusSegment, LaneSlot};
use la_host::presentation::{Colour, LaneEdit};
use la_host::window::ViewSize;
use la_host::{BusFrom, Command, Outcome, Shell};
use la_host::{ConfigEdit, SelectLaneHow};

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

/// The position of the lane `name` (as [`lanes`] writes it) among the shown lanes.
fn at(shell: &Shell, name: &str) -> usize {
    let lanes = lanes(shell);
    lanes
        .iter()
        .position(|l| l == name)
        .unwrap_or_else(|| panic!("no lane {name} in {lanes:?}"))
}

fn select(shell: &mut Shell, name: &str, how: SelectLaneHow) -> Outcome {
    let lane = at(shell, name);
    shell.apply(Command::SelectLane { lane, how })
}

/// The selected lanes, by identifier, in channel order.
fn selected(shell: &Shell) -> Vec<String> {
    shell
        .state()
        .lane_selection
        .lanes
        .iter()
        .map(|c| shell.channel_identifier(*c))
        .collect()
}

/// The style of channel `index`.
fn style(shell: &Shell, index: u8) -> &la_host::presentation::ChannelStyle {
    let channels = &shell.state().presentation.channels;
    channels.iter().find(|s| s.index == index).unwrap()
}

/// Records again, with the channels of `mask`.
fn capture(shell: &mut Shell, mask: u32) {
    done(
        shell,
        Command::EditConfig(ConfigEdit::Channels(la_devices::ChannelSet::from_u32(mask))),
    );
    if let Outcome::NeedsDecision(_) = shell.apply(Command::StartCapture) {
        done(shell, Command::Decide(la_host::Decision::Discard));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell.state().activity != Activity::Idle {
        shell.poll(std::time::Instant::now());
        assert!(
            std::time::Instant::now() < deadline,
            "the capture did not end"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn lanes_are_selected_alone_toggled_and_by_range_over_channel_lanes_only() {
    let dir = TempDir::new("bus-select");
    let mut shell = named(
        &dir,
        ["X0", "X1", "Y0", "Y1", "Y2", "Z", "W", "Q", "R", "S"],
    );
    assert!(matches!(make_run(&mut shell, "Y1"), Outcome::Done(_)));
    assert_eq!(
        lanes(&shell),
        ["X0", "X1", "[Y]", "Y0", "Y1", "Y2", "Z", "W", "Q", "R", "S"]
    );
    for (descriptor, create) in la_decoders::testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: "i2c".into(),
        },
    );
    let i2c = shell.state().decoders.instances[0].id;
    for (role, index) in [("scl", 8), ("sda", 9)] {
        done(
            &mut shell,
            Command::SetDecoderChannel {
                id: i2c,
                role: role.into(),
                channel: Some(ChannelRef::Physical(index)),
            },
        );
    }
    // Its lane is shown once it has decoded.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell
        .state()
        .decoders
        .instances
        .iter()
        .any(|i| i.state == la_host::decoders::InstanceState::Running)
    {
        shell.poll(std::time::Instant::now());
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let decoder = format!("decoder {i2c}");
    // The decoder lane between W and Q.
    let (from, to) = (at(&shell, &decoder), at(&shell, "Q"));
    done(&mut shell, Command::MoveLane { from, to });
    assert_eq!(at(&shell, &decoder) + 1, at(&shell, "Q"));

    assert!(matches!(
        select(&mut shell, "X1", SelectLaneHow::Replace),
        Outcome::Done(_)
    ));
    assert_eq!(selected(&shell), ["X1"]);
    // A range from the anchor skips the header of the bus and the decoder lane.
    assert!(matches!(
        select(&mut shell, "Q", SelectLaneHow::Range),
        Outcome::Done(_)
    ));
    assert_eq!(selected(&shell), ["X1", "Y0", "Y1", "Y2", "Z", "W", "Q"]);
    assert_eq!(
        shell.state().lane_selection.anchor,
        Some(channel(&shell, "X1"))
    );
    // Backwards from the same anchor.
    assert!(matches!(
        select(&mut shell, "X0", SelectLaneHow::Range),
        Outcome::Done(_)
    ));
    assert_eq!(selected(&shell), ["X0", "X1"]);
    // Toggle takes a lane out and puts one in, and moves the anchor.
    assert!(matches!(
        select(&mut shell, "X0", SelectLaneHow::Toggle),
        Outcome::Done(_)
    ));
    assert!(matches!(
        select(&mut shell, "S", SelectLaneHow::Toggle),
        Outcome::Done(_)
    ));
    assert_eq!(selected(&shell), ["X1", "S"]);
    assert_eq!(
        shell.state().lane_selection.anchor,
        Some(channel(&shell, "S"))
    );
    // The header of a bus and a decoder lane are not selected; the same selection is no change.
    for name in ["[Y]", decoder.as_str()] {
        assert!(matches!(
            select(&mut shell, name, SelectLaneHow::Toggle),
            Outcome::Ignored(_)
        ));
    }
    assert!(matches!(
        shell.apply(Command::SelectLane {
            lane: 99,
            how: SelectLaneHow::Replace
        }),
        Outcome::Ignored(_)
    ));
    assert_eq!(selected(&shell), ["X1", "S"]);
    done(&mut shell, Command::ClearLaneSelection);
    assert!(selected(&shell).is_empty());
    assert!(matches!(
        shell.apply(Command::ClearLaneSelection),
        Outcome::Ignored(_)
    ));

    // Cleared by a reset, by hiding a lane it holds, and by a capture.
    let _ = select(&mut shell, "Z", SelectLaneHow::Replace);
    done(&mut shell, Command::ResetPresentation);
    assert!(selected(&shell).is_empty());
    let _ = select(&mut shell, "Channel 5", SelectLaneHow::Replace);
    let _ = select(&mut shell, "Channel 6", SelectLaneHow::Toggle);
    done(
        &mut shell,
        Command::SetChannelVisible {
            channel: 6,
            visible: false,
        },
    );
    assert!(selected(&shell).is_empty());
    let _ = select(&mut shell, "Channel 5", SelectLaneHow::Replace);
    // Hiding a lane it does not hold keeps it.
    done(
        &mut shell,
        Command::SetChannelVisible {
            channel: 7,
            visible: false,
        },
    );
    assert_eq!(selected(&shell), ["Channel 5"]);
    capture(&mut shell, 0x3FF);
    assert!(selected(&shell).is_empty());
}

#[test]
fn a_bus_from_the_selection_holds_exactly_it_with_missing_bits_at_0() {
    let dir = TempDir::new("bus-selection");
    let mut shell = finished_shell(&dir, 0x7FFF, 2_000, 11);
    let names: Vec<String> = (0..=12)
        .map(|n| format!("A{n}"))
        .chain(["A14".to_owned(), "CLK".to_owned()])
        .collect();
    for (channel, name) in names.iter().enumerate() {
        done(
            &mut shell,
            Command::RenameChannel {
                channel: u8::try_from(channel).unwrap(),
                name: name.clone(),
            },
        );
    }
    // A4 to A7 among A0 to A12: exactly those four.
    let _ = select(&mut shell, "A4", SelectLaneHow::Replace);
    let _ = select(&mut shell, "A7", SelectLaneHow::Range);
    // The menu of a selected lane makes the bus of the selection; of another lane, its run.
    let menu = |shell: &Shell, name: &str| {
        let plan = shell.frame_plan(SIZE);
        shell.lane_menu(plan.order()[at(shell, name)])[0].action
    };
    assert_eq!(menu(&shell, "A5"), LaneAction::MakeBus(BusFrom::Selection));
    assert_eq!(
        menu(&shell, "A9"),
        LaneAction::MakeBus(BusFrom::Run(channel(&shell, "A9")))
    );
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Selection,
        },
    );
    assert!(selected(&shell).is_empty());
    let plan = shell.frame_plan(SIZE);
    assert_eq!(plan.buses[0].short, "A[7:4]");
    assert_eq!(plan.buses[0].lines.len(), 4);
    let id = plan.buses[0].id;
    done(&mut shell, Command::UngroupBus(id));

    // A0 to A12 and A14: fifteen bits, bit 13 missing and read as 0.
    let _ = select(&mut shell, "A0", SelectLaneHow::Replace);
    let _ = select(&mut shell, "A14", SelectLaneHow::Range);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Selection,
        },
    );
    let bus = shell.state().presentation.buses[0].clone();
    assert_eq!((bus.low, bus.width, bus.lines.len()), (0, 15, 14));
    assert!(bus.lines.iter().all(|l| l.bit != 13));
    let plan = shell.frame_plan(SIZE);
    assert_eq!(plan.buses[0].missing, ["A13"]);
    done(
        &mut shell,
        Command::SetBusMode {
            bus: bus.id,
            mode: BusMode::Hex,
        },
    );
    done(&mut shell, Command::ZoomToRange { start: 0, end: 50 });
    let plan = shell.frame_plan(SIZE);
    let values: Vec<u32> = plan.buses[0]
        .segments
        .iter()
        .filter_map(|s| match s {
            BusSegment::Value { value, .. } => Some(*value),
            _ => None,
        })
        .collect();
    assert!(!values.is_empty());
    assert!(values.iter().all(|v| v & (1 << 13) == 0 && *v < 1 << 15));

    // A selection the rule refuses names the channel.
    done(&mut shell, Command::UngroupBus(bus.id));
    let _ = select(&mut shell, "A3", SelectLaneHow::Replace);
    let _ = select(&mut shell, "CLK", SelectLaneHow::Toggle);
    assert!(matches!(
        shell.apply(Command::MakeBus {
            from: BusFrom::Selection
        }),
        Outcome::Failed(_)
    ));
    assert_eq!(
        last_notice(&shell),
        ("bus.no_number".to_owned(), Some("CLK".to_owned()))
    );
    let plan = shell.frame_plan(SIZE);
    let entry = &shell.lane_menu(plan.order()[at(&shell, "CLK")])[0];
    assert!(!entry.enabled);
    // An empty selection makes nothing.
    done(&mut shell, Command::ClearLaneSelection);
    assert!(matches!(
        shell.apply(Command::MakeBus {
            from: BusFrom::Selection
        }),
        Outcome::Ignored(_)
    ));
}

#[test]
fn ungrouped_the_lines_keep_their_place_names_colours_and_heights() {
    let dir = TempDir::new("bus-ungroup");
    let mut shell = named(&dir, SCATTERED);
    done(
        &mut shell,
        Command::SetChannelColour {
            channel: 2,
            colour: Colour::Palette(5),
        },
    );
    done(
        &mut shell,
        Command::SetChannelHeight {
            channel: 3,
            height: 90,
        },
    );
    let _ = select(&mut shell, "D1", SelectLaneHow::Replace);
    let _ = select(&mut shell, "D3", SelectLaneHow::Range);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Selection,
        },
    );
    assert_eq!(
        lanes(&shell),
        [
            "D0", "A", "[D]", "D1", "D2", "D3", "D4", "D5", "D6", "B", "D7"
        ]
    );
    let id = shell.state().presentation.buses[0].id;
    done(&mut shell, Command::UngroupBus(id));
    assert_eq!(
        lanes(&shell),
        ["D0", "A", "D1", "D2", "D3", "D4", "D5", "D6", "B", "D7"]
    );
    let d1 = style(&shell, 2);
    assert_eq!((d1.name.as_str(), d1.colour), ("D1", Colour::Palette(5)));
    assert_eq!(style(&shell, 3).height, 90);
}

#[test]
fn a_line_not_recorded_stays_in_its_bus_as_missing_and_comes_back() {
    let dir = TempDir::new("bus-not-recorded");
    let mut shell = finished_shell(&dir, 0b1111, 2_000, 5);
    for channel in 0..4_u8 {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            },
        );
    }
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    let id = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Hex,
        },
    );
    // D2 is not recorded.
    capture(&mut shell, 0b1011);
    let bus = &shell.state().presentation.buses[0];
    assert_eq!((bus.width, bus.lines.len()), (4, 4));
    done(&mut shell, Command::ZoomToRange { start: 0, end: 50 });
    let plan = shell.frame_plan(SIZE);
    assert_eq!(plan.buses[0].missing, ["D2"]);
    assert!(plan.buses[0].segments.iter().all(|s| match s {
        BusSegment::Value { value, .. } => value & 0b100 == 0,
        _ => true,
    }));
    // Recorded again, it is a line again.
    capture(&mut shell, 0b1111);
    let plan = shell.frame_plan(SIZE);
    assert!(plan.buses[0].missing.is_empty());
    assert_eq!(plan.buses[0].lines.len(), 4);
}

#[test]
fn renames_keep_bus_and_channel_names_apart_and_lines_inside_the_rule() {
    let dir = TempDir::new("bus-renames");
    let mut shell = named(&dir, SCATTERED);
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    let id = shell.state().presentation.buses[0].id;
    let rename = |shell: &mut Shell, channel: u8, name: &str| {
        shell.apply(Command::RenameChannel {
            channel,
            name: name.to_owned(),
        })
    };
    // D3 is channel 4: a line keeps a name the rule allows.
    assert!(matches!(rename(&mut shell, 4, "CLK"), Outcome::Failed(_)));
    assert_eq!(last_notice(&shell).0, "bus.line_rename");
    assert_eq!(style(&shell, 4).name, "D3");
    assert!(matches!(rename(&mut shell, 4, "E3"), Outcome::Failed(_)));
    assert!(matches!(rename(&mut shell, 4, "D2"), Outcome::Failed(_)));
    // The prefix keeps its case: `d3` is not a line of `D`.
    assert!(matches!(rename(&mut shell, 4, "d3"), Outcome::Failed(_)));
    assert_eq!(last_notice(&shell).0, "bus.line_rename");
    assert_eq!(style(&shell, 4).name, "D3");
    assert_eq!(shell.frame_plan(SIZE).buses[0].missing.len(), 0);

    // Bus names.
    let rename_bus = |shell: &mut Shell, name: &str| {
        shell.apply(Command::RenameBus {
            bus: id,
            name: name.to_owned(),
        })
    };
    assert!(matches!(rename_bus(&mut shell, "Data"), Outcome::Done(_)));
    assert_eq!(shell.frame_plan(SIZE).buses[0].name, "Data");
    assert!(matches!(
        rename_bus(&mut shell, "Data"),
        Outcome::Ignored(_)
    ));
    // A channel cannot take it; the case counts.
    assert!(matches!(rename(&mut shell, 1, "Data"), Outcome::Failed(_)));
    assert_eq!(last_notice(&shell).0, "bus.name_taken");
    assert_eq!(style(&shell, 1).name, "A");
    assert!(matches!(rename(&mut shell, 1, "DATA"), Outcome::Done(_)));
    assert!(matches!(rename(&mut shell, 1, "A"), Outcome::Done(_)));
    // It cannot take a channel's name, nor a dot; `b` is not `B`.
    assert!(matches!(rename_bus(&mut shell, "b"), Outcome::Done(_)));
    assert!(matches!(rename_bus(&mut shell, "Data"), Outcome::Done(_)));
    assert!(matches!(rename_bus(&mut shell, "B"), Outcome::Failed(_)));
    assert_eq!(last_notice(&shell).0, "bus.name_taken");
    assert!(matches!(
        rename_bus(&mut shell, "Data.x"),
        Outcome::Failed(_)
    ));
    assert_eq!(last_notice(&shell).0, "bus.name_has_dot");
    assert_eq!(shell.frame_plan(SIZE).buses[0].name, "Data");
    // Empty gives the default back.
    assert!(matches!(rename_bus(&mut shell, "  "), Outcome::Done(_)));
    assert_eq!(shell.frame_plan(SIZE).buses[0].name, "D");
    assert!(matches!(
        shell.apply(Command::RenameBus {
            bus: 999,
            name: "X".into()
        }),
        Outcome::Ignored(_)
    ));
}

#[test]
fn a_bus_of_default_labels_is_named_in_the_language_shown() {
    let dir = TempDir::new("bus-language");
    let mut shell = finished_shell(&dir, 0b1111, 2_000, 5);
    let first = ChannelRef::Physical(0);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(first),
        },
    );
    let english = shell.frame_plan(SIZE).buses[0].name.clone();
    done(&mut shell, Command::SetLanguage(la_i18n::Language::De));
    let german = shell.frame_plan(SIZE).buses[0].name.clone();
    assert_ne!(english, german);
    assert_eq!(english, "Channel");
}

#[test]
fn the_selection_is_cleared_when_a_virtual_lane_it_holds_goes() {
    let dir = TempDir::new("bus-select-virtual");
    let mut shell = finished_shell(&dir, 0b1111, 10_000, 3);
    for (descriptor, create) in la_decoders::testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    let add = |shell: &mut Shell, decoder: &str| {
        done(
            shell,
            Command::AddDecoder {
                decoder: decoder.into(),
            },
        );
        shell.state().decoders.instances.last().unwrap().id
    };
    let i2c = add(&mut shell, "i2c");
    let expander = add(&mut shell, "pcf8574");
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: la_decoders::setup::Source::Instance(i2c),
        },
    );
    for channel in 0..2_u8 {
        done(
            &mut shell,
            Command::ShowVirtualChannel {
                id: expander,
                channel,
                shown: true,
            },
        );
    }
    let p0 = lanes(&shell)
        .into_iter()
        .find(|l| l.ends_with(".P0"))
        .unwrap();
    let p1 = p0.replace(".P0", ".P1");
    let _ = select(&mut shell, &p0, SelectLaneHow::Replace);
    let _ = select(&mut shell, &p1, SelectLaneHow::Toggle);
    assert_eq!(selected(&shell).len(), 2);
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 1,
            shown: false,
        },
    );
    assert!(selected(&shell).is_empty());
    // A removed instance takes its lanes, and the selection, with it.
    let _ = select(&mut shell, &p0, SelectLaneHow::Replace);
    assert_eq!(selected(&shell), [p0]);
    let _ = shell.apply(Command::RemoveDecoder(expander));
    if !shell
        .state()
        .decoders
        .instances
        .iter()
        .all(|i| i.id != expander)
    {
        done(&mut shell, Command::Decide(la_host::Decision::Discard));
    }
    assert!(selected(&shell).is_empty());
}

// ---- Buses kept with the capture (user story 4, T028) ------------------------------------------

fn save(shell: &mut Shell, path: &std::path::Path) {
    done(shell, Command::SaveSessionAs(path.to_path_buf()));
    common::wait_operation(shell);
}

/// A new shell, with the test decoders, that opened `path`.
fn open(dir: &TempDir, name: &str, path: &std::path::Path) -> Shell {
    let home = dir.path().join(name);
    std::fs::create_dir_all(&home).unwrap();
    let mut shell = Shell::new(la_host::ShellConfig::for_tests(&home));
    for (descriptor, create) in la_decoders::testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    done(&mut shell, Command::OpenSession(path.to_path_buf()));
    common::wait_operation(&mut shell);
    shell
}

/// The keys and codes of the notices.
fn notices(shell: &Shell) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .map(|n| match &n.content {
            NoticeContent::Error { code, .. } => code.clone(),
            NoticeContent::Info { key, .. } => (*key).to_owned(),
        })
        .collect()
}

/// Writes a file like `source` where each `(tag, payload)` replaces that section (`None` removes
/// it).
fn with_sections(
    source: &std::path::Path,
    target: &std::path::Path,
    changes: &[(&str, Option<Vec<u8>>)],
) {
    use la_session::{Control, LoadLimits, Section, SectionTag, SessionData};
    let session =
        la_session::load_blocking(source, &LoadLimits::default(), &Control::new()).unwrap();
    let mut data = SessionData::new(session.description().clone(), session.snapshot());
    for section in session.extras() {
        if !changes.iter().any(|(tag, _)| section.tag.as_str() == *tag) {
            data = data.with_section(section.clone()).unwrap();
        }
    }
    for (tag, payload) in changes {
        if let Some(payload) = payload {
            data = data
                .with_section(Section {
                    tag: SectionTag::new(tag).unwrap(),
                    critical: false,
                    payload: payload.clone(),
                })
                .unwrap();
        }
    }
    la_session::save_blocking(target, &data, &Control::new()).unwrap();
}

fn section(path: &std::path::Path, tag: &str) -> Option<Vec<u8>> {
    use la_session::{Control, LoadLimits};
    let session = la_session::load_blocking(path, &LoadLimits::default(), &Control::new()).unwrap();
    session
        .extras()
        .iter()
        .find(|s| s.tag.as_str() == tag)
        .map(|s| s.payload.clone())
}

/// Two buses in different states: `D` (D0 to D7, scattered, as a value, red, 90 px) and `X`
/// (X0, X1, renamed `Pair`, folded).
fn two_buses(dir: &TempDir) -> Shell {
    let mut shell = named(
        dir,
        ["D0", "X0", "D1", "D2", "D3", "D4", "D5", "X1", "D6", "D7"],
    );
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    assert!(matches!(make_run(&mut shell, "X0"), Outcome::Done(_)));
    let ids: Vec<u32> = shell
        .state()
        .presentation
        .buses
        .iter()
        .map(|b| b.id)
        .collect();
    for command in [
        Command::SetBusMode {
            bus: ids[0],
            mode: BusMode::Hex,
        },
        Command::EditBus {
            bus: ids[0],
            edit: LaneEdit::Colour(Colour::Rgb(200, 10, 10)),
        },
        Command::EditBus {
            bus: ids[0],
            edit: LaneEdit::Height(90),
        },
        Command::RenameBus {
            bus: ids[1],
            name: "Pair".into(),
        },
        Command::FoldBus {
            bus: ids[1],
            folded: true,
        },
    ] {
        done(&mut shell, command);
    }
    shell
}

/// The buses without their ids, which are not saved.
fn without_ids(shell: &Shell) -> Vec<la_host::buses::Bus> {
    let mut buses = shell.state().presentation.buses.clone();
    for bus in &mut buses {
        bus.id = 0;
    }
    buses
}

#[test]
fn buses_are_saved_and_come_back_as_they_were() {
    let dir = TempDir::new("bus-save");
    let mut shell = two_buses(&dir);
    let before = (without_ids(&shell), lanes(&shell));
    let path = dir.path().join("buses.lasession");
    save(&mut shell, &path);
    let reopened = open(&dir, "reopen", &path);
    assert_eq!((without_ids(&reopened), lanes(&reopened)), before);
    let ids: Vec<u32> = reopened
        .state()
        .presentation
        .buses
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(ids, [1, 2]);
    assert_eq!(reopened.state().presentation.next_bus_id, 3);
    assert!(
        !notices(&reopened).iter().any(|n| n.contains("bus")),
        "{:?}",
        notices(&reopened)
    );
    // Saved again, the section is the same.
    let again = dir.path().join("again.lasession");
    let mut reopened = reopened;
    save(&mut reopened, &again);
    assert_eq!(section(&again, "BUSS"), section(&path, "BUSS"));
}

#[test]
fn a_file_without_buses_opens_with_none_and_no_notice() {
    let dir = TempDir::new("bus-old-file");
    let mut shell = named(&dir, SCATTERED);
    let path = dir.path().join("plain.lasession");
    save(&mut shell, &path);
    assert_eq!(section(&path, "BUSS"), None);
    let reopened = open(&dir, "reopen", &path);
    assert!(reopened.state().presentation.buses.is_empty());
    assert!(notices(&reopened).is_empty(), "{:?}", notices(&reopened));
}

#[test]
fn the_buses_come_along_in_a_tab_copy_and_a_restored_tab() {
    let dir = TempDir::new("bus-tabs");
    let mut shell = two_buses(&dir);
    let before = without_ids(&shell);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    capture(&mut shell, 0x3FF);
    // The new capture keeps the presentation; take the buses away, then copy them back.
    let ids: Vec<u32> = shell
        .state()
        .presentation
        .buses
        .iter()
        .map(|b| b.id)
        .collect();
    for id in ids {
        done(&mut shell, Command::UngroupBus(id));
    }
    let target = shell.state().tabs[0].id;
    done(
        &mut shell,
        Command::CopyToTab {
            from: kept,
            to: target,
            what: la_host::tabs::CopyWhat::ChannelSettings,
        },
    );
    assert_eq!(without_ids(&shell), before);

    // A tab restored from its temporary file.
    let home = dir.path().join("persist");
    std::fs::create_dir_all(&home).unwrap();
    let mut config = la_host::ShellConfig::for_tests(&home);
    config.persist_tabs = true;
    let mut shell = Shell::new(config.clone());
    for edit in [
        ConfigEdit::Realtime(false),
        ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1111)),
        ConfigEdit::SampleRate(1_000_000),
        ConfigEdit::Length(2_000),
        ConfigEdit::Seed(Some(3)),
    ] {
        shell.apply(Command::EditConfig(edit));
    }
    capture(&mut shell, 0b1111);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let before = without_ids(&shell);
    done(&mut shell, Command::RequestClose);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !shell.state().closing_done {
        shell.poll(std::time::Instant::now());
        assert!(std::time::Instant::now() < deadline, "closing did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    drop(shell);
    let mut shell = Shell::new(config);
    common::wait_operation(&mut shell);
    assert_eq!(without_ids(&shell), before);
}

#[test]
fn a_physical_line_not_recorded_stays_in_the_saved_bus_as_missing() {
    let dir = TempDir::new("bus-save-unrecorded");
    let mut shell = finished_shell(&dir, 0b1111, 2_000, 5);
    for channel in 0..4_u8 {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            },
        );
    }
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    capture(&mut shell, 0b1011);
    let path = dir.path().join("unrecorded.lasession");
    save(&mut shell, &path);
    let reopened = open(&dir, "reopen", &path);
    let bus = &reopened.state().presentation.buses[0];
    assert_eq!(bus.lines.len(), 4);
    assert_eq!(reopened.frame_plan(SIZE).buses[0].missing, ["D2"]);
    assert!(
        !notices(&reopened).contains(&"notice-buses-changed".to_owned()),
        "{:?}",
        notices(&reopened)
    );
}

#[test]
fn a_bus_whose_names_no_longer_make_it_is_dropped_with_one_notice() {
    let dir = TempDir::new("bus-save-broken");
    let mut shell = two_buses(&dir);
    let path = dir.path().join("buses.lasession");
    save(&mut shell, &path);
    // The same buses over names where X1 is now CLK.
    let pair = shell.state().presentation.buses[1].id;
    done(&mut shell, Command::UngroupBus(pair));
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 7,
            name: "CLK".into(),
        },
    );
    let renamed = dir.path().join("renamed.lasession");
    save(&mut shell, &renamed);
    let broken = dir.path().join("broken.lasession");
    with_sections(&renamed, &broken, &[("BUSS", section(&path, "BUSS"))]);
    let reopened = open(&dir, "reopen", &broken);
    let buses = &reopened.state().presentation.buses;
    assert_eq!(buses.len(), 1);
    assert_eq!((buses[0].id, buses[0].lines.len()), (1, 8));
    let changed: Vec<_> = reopened
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info {
                key: "notice-buses-changed",
                text,
            } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(changed, [Some("Pair".to_owned())]);
}

#[test]
fn a_bus_of_an_instance_gone_from_the_file_is_dropped_with_one_notice() {
    let dir = TempDir::new("bus-save-virtual");
    let mut shell = finished_shell(&dir, 0b1111, 10_000, 3);
    for (descriptor, create) in la_decoders::testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    let mut ids = Vec::new();
    for decoder in ["i2c", "pcf8574"] {
        done(
            &mut shell,
            Command::AddDecoder {
                decoder: decoder.into(),
            },
        );
        ids.push(shell.state().decoders.instances.last().unwrap().id);
    }
    done(
        &mut shell,
        Command::StackDecoder {
            id: ids[1],
            source: la_decoders::setup::Source::Instance(ids[0]),
        },
    );
    for channel in 0..3_u8 {
        done(
            &mut shell,
            Command::ShowVirtualChannel {
                id: ids[1],
                channel,
                shown: true,
            },
        );
    }
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Virtual {
                instance: ids[1],
                channel: 0,
            }),
        },
    );
    assert_eq!(shell.state().presentation.buses[0].lines.len(), 3);
    let path = dir.path().join("virtual.lasession");
    save(&mut shell, &path);
    // Opened as it is, the bus comes back.
    let reopened = open(&dir, "same", &path);
    assert_eq!(reopened.state().presentation.buses.len(), 1);
    // Without its instances, its lines go, and so does the bus.
    let gone = dir.path().join("gone.lasession");
    with_sections(&path, &gone, &[("DECO", None), ("DANN", None)]);
    let reopened = open(&dir, "gone", &gone);
    assert!(reopened.state().presentation.buses.is_empty());
    let keys = notices(&reopened);
    assert_eq!(
        keys.iter().filter(|k| *k == "notice-buses-changed").count(),
        1,
        "{keys:?}"
    );
}

#[test]
fn a_newer_section_is_kept_and_written_back() {
    let dir = TempDir::new("bus-save-newer");
    let mut shell = named(&dir, SCATTERED);
    let path = dir.path().join("plain.lasession");
    save(&mut shell, &path);
    let newer = dir.path().join("newer.lasession");
    with_sections(&path, &newer, &[("BUSS", Some(vec![2, 9, 9]))]);
    let mut reopened = open(&dir, "reopen", &newer);
    assert!(reopened.state().presentation.buses.is_empty());
    assert!(notices(&reopened).contains(&"notice-buses-newer".to_owned()));
    let again = dir.path().join("again.lasession");
    save(&mut reopened, &again);
    assert_eq!(section(&again, "BUSS"), Some(vec![2, 9, 9]));
}

// ---- A bus for a decoder (user story 3, T032) ---------------------------------------------------

/// Adds an instance of `decoder` (the test decoders are registered) and gives its id.
fn add_decoder(shell: &mut Shell, decoder: &str) -> u32 {
    let registered = shell
        .state()
        .decoders
        .catalogue
        .iter()
        .any(|d| d.id == "test.bus_value");
    if !registered {
        for (descriptor, create) in la_decoders::testing::fixtures() {
            shell.register_decoder(descriptor, create).unwrap();
        }
    }
    done(
        shell,
        Command::AddDecoder {
            decoder: decoder.into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

/// The channels of the lines `d0` to `d7` of instance `id`.
fn bus_lines(shell: &Shell, id: u32) -> Vec<Option<ChannelRef>> {
    let setup = &shell.state().decoders.instance(id).unwrap().setup;
    (0..8)
        .map(|n| setup.channels.get(&format!("d{n}")).copied())
        .collect()
}

fn phys(n: u8) -> Option<ChannelRef> {
    Some(ChannelRef::Physical(n))
}

/// Ten channels `D0` to `D9`, and the bus of `D0` to `D7` made from a selection.
fn ten_lines(dir: &TempDir) -> Shell {
    let mut shell = named(
        dir,
        ["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9"],
    );
    let _ = select(&mut shell, "D0", SelectLaneHow::Replace);
    let _ = select(&mut shell, "D7", SelectLaneHow::Range);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Selection,
        },
    );
    shell
}

#[test]
fn only_the_first_line_of_a_bus_role_is_offered_the_buses() {
    let dir = TempDir::new("bus-choices");
    let mut shell = ten_lines(&dir);
    let id = add_decoder(&mut shell, "test.bus_value");
    let i2c = add_decoder(&mut shell, "i2c");
    let choices = shell.bus_choices(id, "d0");
    assert_eq!(choices.len(), 1);
    let choice = &choices[0];
    assert_eq!(
        (choice.name.as_str(), choice.lines, choice.width),
        ("D", 8, 8)
    );
    assert_eq!(choice.bus, shell.state().presentation.buses[0].id);
    assert!(shell.bus_choices(id, "d3").is_empty());
    assert!(shell.bus_choices(i2c, "scl").is_empty());
    assert!(shell.bus_choices(999, "d0").is_empty());
}

#[test]
fn a_bus_fills_the_role_from_bit_0_with_missing_bits_low_and_the_rest_cleared() {
    let dir = TempDir::new("bus-assign");
    let mut shell = ten_lines(&dir);
    let id = add_decoder(&mut shell, "test.bus_value");
    let bus = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::AssignBus {
            id,
            prefix: "d".into(),
            bus,
        },
    );
    assert_eq!(bus_lines(&shell, id), (0..8).map(phys).collect::<Vec<_>>());

    // A bus of D0, D1 and D3: bit 2 is low, d4 to d7 are cleared.
    done(&mut shell, Command::UngroupBus(bus));
    let _ = select(&mut shell, "D0", SelectLaneHow::Replace);
    let _ = select(&mut shell, "D1", SelectLaneHow::Toggle);
    let _ = select(&mut shell, "D3", SelectLaneHow::Toggle);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Selection,
        },
    );
    let gappy = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::AssignBus {
            id,
            prefix: "d".into(),
            bus: gappy,
        },
    );
    assert_eq!(
        bus_lines(&shell, id),
        [
            phys(0),
            phys(1),
            Some(ChannelRef::Constant(false)),
            phys(3),
            None,
            None,
            None,
            None
        ]
    );
    // An unknown bus or role is ignored.
    for (prefix, bus) in [("d", 999), ("x", gappy)] {
        assert!(matches!(
            shell.apply(Command::AssignBus {
                id,
                prefix: prefix.into(),
                bus
            }),
            Outcome::Ignored(_)
        ));
    }
}

#[test]
fn a_bus_wider_than_the_role_fills_it_and_names_the_lines_left_out() {
    let dir = TempDir::new("bus-assign-wide");
    let mut shell = named(
        &dir,
        ["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9"],
    );
    assert!(matches!(make_run(&mut shell, "D0"), Outcome::Done(_)));
    let id = add_decoder(&mut shell, "test.bus_value");
    let bus = shell.state().presentation.buses[0].id;
    assert_eq!(shell.state().presentation.buses[0].width, 10);
    done(
        &mut shell,
        Command::AssignBus {
            id,
            prefix: "d".into(),
            bus,
        },
    );
    assert_eq!(bus_lines(&shell, id), (0..8).map(phys).collect::<Vec<_>>());
    let left_out: Vec<_> = shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info {
                key: "notice-bus-lines-left-out",
                text,
            } => text.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(left_out, ["D8, D9"]);
}

#[test]
fn a_picked_bus_fills_the_first_line_and_a_value_lane_is_no_single_channel() {
    let dir = TempDir::new("bus-pick");
    let mut shell = ten_lines(&dir);
    let id = add_decoder(&mut shell, "test.bus_value");
    let i2c = add_decoder(&mut shell, "i2c");
    let header = LaneSlot::Bus(0);
    done(
        &mut shell,
        Command::BeginChannelPick {
            id,
            role: "d0".into(),
        },
    );
    done(&mut shell, Command::PickLane(header));
    assert_eq!(bus_lines(&shell, id), (0..8).map(phys).collect::<Vec<_>>());
    assert_eq!(shell.state().pick, la_host::PickState::None);

    // A single role and a bus shown as a value: refused, and the pick goes on.
    let bus = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::SetBusMode {
            bus,
            mode: BusMode::Hex,
        },
    );
    done(
        &mut shell,
        Command::BeginChannelPick {
            id: i2c,
            role: "scl".into(),
        },
    );
    done(&mut shell, Command::PickLane(header));
    let refusal = shell.state().decoders.refusal.clone().unwrap();
    assert_eq!(refusal.code, "bus.pick_value_lane");
    assert!(matches!(
        shell.state().pick,
        la_host::PickState::Picking { .. }
    ));
    assert!(
        !shell
            .state()
            .decoders
            .instance(i2c)
            .unwrap()
            .setup
            .channels
            .contains_key("scl")
    );
    // Shown as lines, its header is no channel either.
    done(
        &mut shell,
        Command::SetBusMode {
            bus,
            mode: BusMode::Lines,
        },
    );
    assert!(matches!(
        shell.apply(Command::PickLane(header)),
        Outcome::Ignored(_)
    ));
}

#[test]
fn a_bus_given_to_a_decoder_is_the_same_as_its_lines_and_later_changes_leave_the_setup() {
    let dir = TempDir::new("bus-assign-same");
    let mut shell = ten_lines(&dir);
    let by_bus = add_decoder(&mut shell, "test.bus_value");
    let by_lines = add_decoder(&mut shell, "test.bus_value");
    let bus = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::AssignBus {
            id: by_bus,
            prefix: "d".into(),
            bus,
        },
    );
    for n in 0..8_u8 {
        done(
            &mut shell,
            Command::SetDecoderChannel {
                id: by_lines,
                role: format!("d{n}"),
                channel: Some(ChannelRef::Physical(n)),
            },
        );
    }
    let channels = |shell: &Shell, id: u32| {
        shell
            .state()
            .decoders
            .instance(id)
            .unwrap()
            .setup
            .channels
            .clone()
    };
    assert_eq!(channels(&shell, by_bus), channels(&shell, by_lines));
    // Renaming and ungrouping the bus change no setup (FR-024).
    let before = channels(&shell, by_bus);
    done(
        &mut shell,
        Command::RenameBus {
            bus,
            name: "Port".into(),
        },
    );
    done(&mut shell, Command::UngroupBus(bus));
    assert_eq!(channels(&shell, by_bus), before);
}

// ---- A bus of virtual channels (user story 5, T036) --------------------------------------------

/// Waits until no instance is decoding.
fn settle(shell: &mut Shell) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        shell.poll(std::time::Instant::now());
        let busy = shell.state().decoders.instances.iter().any(|i| {
            i.state == la_host::decoders::InstanceState::Running
                || (i.state == la_host::decoders::InstanceState::Waiting && i.ready)
        });
        if !busy && shell.state().operation.is_none() {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "did not settle");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The bytes written to the expander, one write each.
const WRITES: [u8; 3] = [0x5A, 0xC3, 0xF0];

/// A capture of the writes of [`WRITES`], I2C on channels 0 and 1 with the expander stacked on
/// it and its `P4` to `P7` shown: (shell, expander).
fn expander(dir: &TempDir) -> (Shell, u32) {
    let writes: Vec<Vec<u8>> = WRITES.iter().map(|b| vec![*b]).collect();
    let path = common::expander_file(dir, &writes);
    let mut shell = open(dir, "home", &path);
    let i2c = add_decoder(&mut shell, "i2c");
    for (role, channel) in [("scl", 0), ("sda", 1)] {
        done(
            &mut shell,
            Command::SetDecoderChannel {
                id: i2c,
                role: role.into(),
                channel: Some(ChannelRef::Physical(channel)),
            },
        );
    }
    let expander = add_decoder(&mut shell, la_decoders::decoders::pcf8574::ID);
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: la_decoders::setup::Source::Instance(i2c),
        },
    );
    settle(&mut shell);
    for channel in 4..8_u8 {
        done(
            &mut shell,
            Command::ShowVirtualChannel {
                id: expander,
                channel,
                shown: true,
            },
        );
    }
    (shell, expander)
}

fn virt(instance: u32, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

#[test]
fn a_bus_of_expander_pins_reads_the_high_nibble_of_each_write() {
    let dir = TempDir::new("bus-virtual");
    let (mut shell, expander) = expander(&dir);
    let p4 = lanes(&shell)
        .into_iter()
        .find(|l| l.ends_with(".P4"))
        .unwrap();
    let prefix = p4.trim_end_matches('4').to_owned();
    assert!(matches!(
        shell.apply(Command::MakeBus {
            from: BusFrom::Run(virt(expander, 6)),
        }),
        Outcome::Done(_)
    ));
    let bus = shell.state().presentation.buses[0].clone();
    assert_eq!(shell.frame_plan(SIZE).buses[0].name, prefix);
    assert_eq!(bus.low, 4);
    assert_eq!(
        (bus.lines[0].bit, bus.lines[0].channel),
        (0, virt(expander, 4))
    );
    assert_eq!(bus.width, 4);
    done(
        &mut shell,
        Command::SetBusMode {
            bus: bus.id,
            mode: BusMode::Hex,
        },
    );
    let plan = shell.frame_plan(SIZE);
    let segments = &plan.buses[0].segments;
    let values: Vec<u32> = segments
        .iter()
        .filter_map(|s| match s {
            BusSegment::Value { value, .. } => Some(*value),
            _ => None,
        })
        .collect();
    let nibbles: Vec<u32> = WRITES.iter().map(|b| u32::from(b >> 4)).collect();
    assert_eq!(values, nibbles);
    // Before the first write the pins are not known.
    assert!(
        matches!(segments.first(), Some(BusSegment::Unknown { .. })),
        "{segments:?}"
    );
}

#[test]
fn a_line_of_a_bus_stays_shown_and_goes_with_its_decoder() {
    let dir = TempDir::new("bus-virtual-lines");
    let (mut shell, expander) = expander(&dir);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(virt(expander, 4)),
        },
    );
    // Unchecking a line is refused, in the decoder panel, and the lane stays.
    let before = lanes(&shell);
    let _ = shell.apply(Command::ShowVirtualChannel {
        id: expander,
        channel: 5,
        shown: false,
    });
    let refusal = shell.state().decoders.refusal.as_ref().unwrap();
    assert_eq!(refusal.code, "bus.line_in_bus");
    assert_eq!(lanes(&shell), before);
    // So is hiding it from its lane.
    assert!(matches!(
        shell.apply(Command::EditVirtualLane {
            channel: virt(expander, 5),
            edit: LaneEdit::Visible(false),
        }),
        Outcome::Failed(_)
    ));
    assert_eq!(last_notice(&shell).0, "bus.line_in_bus");
    assert_eq!(shell.state().presentation.buses.len(), 1);
    // Removing the expander takes the bus with one notice.
    let _ = shell.apply(Command::RemoveDecoder(expander));
    if shell
        .state()
        .decoders
        .instances
        .iter()
        .any(|i| i.id == expander)
    {
        done(&mut shell, Command::Decide(la_host::Decision::Discard));
    }
    assert!(shell.state().presentation.buses.is_empty());
    let removed = notices(&shell)
        .into_iter()
        .filter(|n| n == "notice-buses-decoder-removed")
        .count();
    assert_eq!(removed, 1);
}

#[test]
fn a_physical_and_a_virtual_line_are_of_other_prefixes() {
    let dir = TempDir::new("bus-virtual-prefix");
    let (mut shell, expander) = expander(&dir);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 0,
            name: "P4".into(),
        },
    );
    let p5 = shell.channel_identifier(virt(expander, 5));
    let _ = select(&mut shell, "P4", SelectLaneHow::Replace);
    let _ = select(&mut shell, &p5, SelectLaneHow::Toggle);
    assert!(matches!(
        shell.apply(Command::MakeBus {
            from: BusFrom::Selection,
        }),
        Outcome::Failed(_)
    ));
    let (code, text) = last_notice(&shell);
    assert_eq!(code, "bus.other_prefix");
    assert_eq!(text.as_deref(), Some(p5.as_str()));
    assert!(shell.state().presentation.buses.is_empty());
}

// ---- Measure on a bus (user story 6, T039) ------------------------------------------------------

/// Four channels `Channel 0` to `Channel 3` made a bus shown as a value; the edges are line 2 at
/// 1,000, line 0 at 1,500, line 1 at 1,503 and line 3 at 1,800, in 10,000 samples.
fn measured(dir: &TempDir) -> (Shell, u32) {
    let flips = vec![vec![1_500], vec![1_503], vec![1_000], vec![1_800]];
    let snapshot = snapshot_with_edges(&[false; 4], &flips, 10_000);
    let mut shell = shell_showing(dir, snapshot, 4);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let id = shell.state().presentation.buses[0].id;
    done(
        &mut shell,
        Command::SetBusMode {
            bus: id,
            mode: BusMode::Hex,
        },
    );
    (shell, id)
}

fn zoom(shell: &mut Shell, start: u64, end: u64) {
    done(shell, Command::ZoomToRange { start, end });
}

fn scroll(shell: &mut Shell, bus: u32, direction: la_host::EdgeDirection) -> Outcome {
    shell.apply(Command::ScrollToEdge {
        target: la_host::EdgeTarget::Bus(bus),
        direction,
    })
}

fn window(shell: &Shell) -> (u64, u64) {
    let plan = shell.frame_plan(SIZE);
    (plan.window.start, plan.window.length)
}

#[test]
fn a_marker_over_a_bus_snaps_to_the_edge_of_the_line_that_changed() {
    let dir = TempDir::new("bus-snap");
    let (mut shell, id) = measured(&dir);
    // 2,000 samples on 800 pixels: the snapping distance is 30 samples.
    zoom(&mut shell, 0, 2_000);
    let over_bus = |shell: &Shell, sample: u64| la_host::markers::Pointer {
        bus: Some(id),
        ..common::pointer_at(shell, sample)
    };
    let resolved = shell.resolve_pointer(over_bus(&shell, 1_004));
    assert_eq!(resolved.position, 1_000);
    let snapped = resolved.snapped.unwrap();
    assert_eq!(
        (snapped.channel, snapped.position),
        (ChannelRef::Physical(2), 1_000)
    );
    assert!(!resolved.crowded);
    // Line 0 at 1,500 and line 1 at 1,503 are both within the distance.
    let resolved = shell.resolve_pointer(over_bus(&shell, 1_501));
    assert!(resolved.crowded);
    assert_eq!(
        resolved.snapped.map(|s| (s.channel, s.position)),
        Some((ChannelRef::Physical(0), 1_500))
    );
    // Far from every change it does not snap.
    let resolved = shell.resolve_pointer(over_bus(&shell, 1_200));
    assert_eq!((resolved.snapped, resolved.crowded), (None, false));
    // Over no lane nothing attracts it.
    let resolved = shell.resolve_pointer(common::pointer_at(&shell, 1_004));
    assert_eq!(resolved.snapped, None);
    // A marker placed there measures between the edges of the lines.
    done(
        &mut shell,
        Command::BeginPlacement(la_host::markers::Kind::Pair),
    );
    for sample in [1_004, 1_795] {
        let pointer = over_bus(&shell, sample);
        done(&mut shell, Command::FixPlacement { pointer });
    }
    let shape = shell.state().markers.list.last().unwrap().shape;
    assert_eq!((shape.start(), shape.end()), (1_000, 1_800));
}

#[test]
fn the_arrows_of_a_bus_jump_to_the_changes_of_any_line() {
    let dir = TempDir::new("bus-scroll");
    let (mut shell, id) = measured(&dir);
    zoom(&mut shell, 0, 400);
    let next = la_host::EdgeDirection::Next;
    let previous = la_host::EdgeDirection::Previous;
    // The earliest next change over the lines lands a quarter of the window from the left.
    assert!(matches!(scroll(&mut shell, id, next), Outcome::Done(_)));
    assert_eq!(window(&shell), (900, 400));
    scroll(&mut shell, id, next);
    assert_eq!(window(&shell), (1_400, 400));
    scroll(&mut shell, id, next);
    assert_eq!(
        window(&shell),
        (1_700, 400),
        "1,503 is in the window: 1,800"
    );
    // The latest previous change lands three quarters of the window from the left.
    scroll(&mut shell, id, previous);
    assert_eq!(window(&shell), (1_203, 400));
    // Past the last change there is nowhere to go.
    zoom(&mut shell, 9_000, 9_400);
    assert!(matches!(scroll(&mut shell, id, next), Outcome::Ignored(_)));
}

#[test]
fn the_arrows_of_a_bus_follow_the_edges_of_its_lines() {
    let dir = TempDir::new("bus-arrows");
    let (mut shell, _) = measured(&dir);
    let arrows = |shell: &Shell| {
        let plan = shell.frame_plan(SIZE);
        (plan.buses[0].edge_before, plan.buses[0].edge_after)
    };
    zoom(&mut shell, 0, 400);
    assert_eq!(arrows(&shell), (false, true));
    zoom(&mut shell, 1_100, 1_400);
    assert_eq!(arrows(&shell), (true, true));
    zoom(&mut shell, 9_000, 9_400);
    assert_eq!(arrows(&shell), (true, false));
}

#[test]
fn a_jump_on_a_bus_skips_the_edges_next_to_a_gap() {
    let dir = TempDir::new("bus-scroll-gap");
    // Line 0 is low before a gap at 3,000 and high after it (not a measured edge); line 1 changes
    // at 5,000.
    let mut capture = la_storage::Capture::new(la_storage::CaptureConfig {
        channels: 32,
        sample_rate_hz: 1_000_000,
        limits: la_storage::Limits::default(),
    })
    .unwrap();
    capture.append(0, &vec![0_u32; 3_000]).unwrap();
    capture.record_gap(100).unwrap();
    let words: Vec<u32> = (3_100..10_000_u32)
        .map(|p| 1 | (u32::from(p >= 5_000) << 1))
        .collect();
    capture.append(capture.length(), &words).unwrap();
    capture.close().unwrap();
    let mut shell = shell_showing(&dir, capture.reader().snapshot(), 2);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let id = shell.state().presentation.buses[0].id;
    zoom(&mut shell, 2_000, 2_400);
    scroll(&mut shell, id, la_host::EdgeDirection::Next);
    assert_eq!(window(&shell), (4_900, 400));
    zoom(&mut shell, 6_000, 6_400);
    scroll(&mut shell, id, la_host::EdgeDirection::Previous);
    assert_eq!(window(&shell), (4_700, 400));
    // Before 5,000 the only change is next to the gap: nowhere to go.
    assert!(matches!(
        scroll(&mut shell, id, la_host::EdgeDirection::Previous),
        Outcome::Ignored(_)
    ));
    assert_eq!(window(&shell), (4_700, 400));
}
