//! Virtual channels in the host: choices, lanes, removal, names, buses and pick mode.
//!
//! The channel choices (spec 027, T038, FR-009): the host reads the registry of channels for the
//! picker, with groups, identifiers, names, `used_by`, and no channel that would close a cycle.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::{TempDir, finished_shell};
use la_decoders::ChannelRef;
use la_decoders::setup::Source;
use la_decoders::testing::{self, COPY};
use la_host::channels::{ChannelChoice, ChoiceGroup};
use la_host::{Command, Outcome, Shell};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn add(shell: &mut Shell, decoder: &str) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: decoder.into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

fn assign(shell: &mut Shell, id: u32, role: &str, channel: ChannelRef) {
    done(
        shell,
        Command::SetDecoderChannel {
            id,
            role: role.into(),
            channel: Some(channel),
        },
    );
}

fn virt(instance: u32, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

/// A finished capture of channels 0 to 3 with the test fixtures registered.
fn shell(dir: &TempDir) -> Shell {
    let mut shell = finished_shell(dir, 0b1111, 10_000, 3);
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    shell
}

/// I2C, the expander stacked on it, and SPI: their ids.
fn expander_and_spi(shell: &mut Shell) -> (u32, u32, u32) {
    let i2c = add(shell, "i2c");
    let expander = add(shell, "pcf8574");
    done(
        shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    let spi = add(shell, "spi");
    (i2c, expander, spi)
}

/// The SPI instance, if one was added (0 otherwise).
fn spi_id(shell: &Shell) -> u32 {
    shell
        .state()
        .decoders
        .instances
        .iter()
        .find(|i| i.setup.decoder == "spi")
        .map_or(0, |i| i.id)
}

fn channels(choices: &[ChannelChoice]) -> Vec<Option<ChannelRef>> {
    choices.iter().map(|c| c.channel).collect()
}

fn find(choices: &[ChannelChoice], channel: ChannelRef) -> &ChannelChoice {
    choices
        .iter()
        .find(|c| c.channel == Some(channel))
        .unwrap_or_else(|| panic!("{channel:?} is not offered"))
}

#[test]
fn the_expander_pins_are_offered_to_an_spi_role_in_their_own_group() {
    let dir = TempDir::new("choices-expander");
    let mut shell = shell(&dir);
    let (_, expander, spi) = expander_and_spi(&mut shell);
    let choices = shell.channel_choices(spi, "mosi");
    let pins: Vec<&ChannelChoice> = choices
        .iter()
        .filter(|c| c.group == ChoiceGroup::Instance(expander))
        .collect();
    assert_eq!(pins.len(), 8);
    for (n, pin) in pins.iter().enumerate() {
        let n = u8::try_from(n).unwrap();
        assert_eq!(pin.channel, Some(virt(expander, n)));
        assert_eq!(pin.identifier, format!("pcf8574_1.P{n}"));
        assert_eq!(pin.name, format!("P{n}"));
        assert!(pin.group_label.contains("pcf8574_1"), "{}", pin.group_label);
        assert!(pin.used_by.is_none());
        assert!(!pin.recognised);
    }
    // The order: none (MOSI is optional), the constants, the recorded channels, the instances.
    let mut expected = vec![
        None,
        Some(ChannelRef::Constant(false)),
        Some(ChannelRef::Constant(true)),
    ];
    expected.extend((0..4).map(|c| Some(ChannelRef::Physical(c))));
    expected.extend((0..8).map(|n| Some(virt(expander, n))));
    assert_eq!(channels(&choices), expected);
    assert_eq!(choices[0].group, ChoiceGroup::None);
    // CLK is required: no "none" row.
    let clock = shell.channel_choices(spi, "clk");
    assert_eq!(clock[0].channel, Some(ChannelRef::Constant(false)));
    // A second expander is a second group with its own identifiers.
    let second = add(&mut shell, "pcf8574");
    let choices = shell.channel_choices(spi, "mosi");
    assert_eq!(find(&choices, virt(second, 3)).identifier, "pcf8574_2.P3");
}

#[test]
fn an_instance_is_not_offered_its_own_channels_nor_those_of_its_readers() {
    let dir = TempDir::new("choices-cycles");
    let mut shell = shell(&dir);
    let first = add(&mut shell, COPY.id);
    let second = add(&mut shell, COPY.id);
    let third = add(&mut shell, COPY.id);
    // second reads first, third reads second.
    assign(&mut shell, second, "in", virt(first, 0));
    assign(&mut shell, third, "in", virt(second, 0));
    let offered = |shell: &Shell, id: u32| -> Vec<u32> {
        let role = if id == spi_id(shell) { "clk" } else { "in" };
        shell
            .channel_choices(id, role)
            .iter()
            .filter_map(|c| match c.group {
                ChoiceGroup::Instance(i) => Some(i),
                _ => None,
            })
            .collect()
    };
    // first: its own channel and those of its readers (directly and through second) would close a
    // cycle.
    assert_eq!(offered(&shell, first), Vec::<u32>::new());
    assert_eq!(offered(&shell, second), vec![first]);
    assert_eq!(offered(&shell, third), vec![first, second]);
    // Decoders that publish nothing are not groups.
    let spi = add(&mut shell, "spi");
    assert_eq!(offered(&shell, spi), vec![first, second, third]);
    // An instance without channel roles (the expander reads items) or an unknown role: no list.
    let expander = add(&mut shell, "pcf8574");
    assert!(shell.channel_choices(expander, "clk").is_empty());
    assert!(shell.channel_choices(spi, "nothing").is_empty());
    assert!(shell.channel_choices(999, "clk").is_empty());
}

#[test]
fn every_kind_of_channel_has_an_identifier_and_a_name() {
    let dir = TempDir::new("choices-names");
    let mut shell = shell(&dir);
    let (_, expander, spi) = expander_and_spi(&mut shell);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 2,
            name: "SCK".into(),
        },
    );
    let choices = shell.channel_choices(spi, "clk");
    let named = find(&choices, ChannelRef::Physical(2));
    assert_eq!(
        (named.identifier.as_str(), named.name.as_str()),
        ("SCK", "SCK")
    );
    assert!(named.colour.is_some());
    assert!(named.recorded);
    let unnamed = find(&choices, ChannelRef::Physical(1));
    assert_eq!(unnamed.identifier, unnamed.name);
    assert!(unnamed.identifier.contains('1'), "{}", unnamed.identifier);
    for (high, text) in [(false, "0"), (true, "1")] {
        let constant = find(&choices, ChannelRef::Constant(high));
        assert_eq!(constant.group, ChoiceGroup::Constants);
        assert_eq!(
            (constant.identifier.as_str(), constant.name.as_str()),
            (text, text)
        );
    }
    let pin = virt(expander, 7);
    // A pin without a lane already has the colour its lane will get.
    assert_eq!(
        find(&choices, pin).colour,
        Some(la_host::presentation::virtual_lane_colour(pin))
    );
    assert_eq!(shell.channel_identifier(pin), "pcf8574_1.P7");
    assert_eq!(shell.channel_name(pin), "P7");
    assert_eq!(shell.channel_identifier(ChannelRef::Physical(2)), "SCK");
    // A channel the decoder does not declare, or of an instance that is gone.
    assert_eq!(shell.channel_identifier(virt(expander, 8)), "?");
    assert_eq!(shell.channel_name(virt(77, 0)), "?");
}

#[test]
fn a_channel_another_role_reads_is_marked_with_that_role() {
    let dir = TempDir::new("choices-used");
    let mut shell = shell(&dir);
    let (_, expander, spi) = expander_and_spi(&mut shell);
    assign(&mut shell, spi, "clk", virt(expander, 0));
    assign(&mut shell, spi, "mosi", ChannelRef::Physical(1));
    let clk_label = shell
        .state()
        .decoders
        .catalogue
        .iter()
        .find(|c| c.id == "spi")
        .unwrap()
        .signals
        .iter()
        .find(|s| s.role == "clk")
        .unwrap()
        .label
        .clone();
    let choices = shell.channel_choices(spi, "enable");
    assert_eq!(
        find(&choices, virt(expander, 0)).used_by.as_deref(),
        Some(clk_label.as_str())
    );
    assert!(find(&choices, ChannelRef::Physical(1)).used_by.is_some());
    assert!(find(&choices, virt(expander, 1)).used_by.is_none());
    // The role's own channel is not "used by" anyone else.
    let choices = shell.channel_choices(spi, "clk");
    assert!(find(&choices, virt(expander, 0)).used_by.is_none());
}

#[test]
fn an_assigned_channel_that_is_not_recorded_is_still_offered_flagged() {
    let dir = TempDir::new("choices-unrecorded");
    let mut shell = finished_shell(&dir, 0b0101, 10_000, 3);
    let spi = add(&mut shell, "spi");
    let physical = |shell: &Shell, role: &str| -> Vec<(u8, bool)> {
        shell
            .channel_choices(spi, role)
            .iter()
            .filter_map(|c| match c.channel {
                Some(ChannelRef::Physical(n)) => Some((n, c.recorded)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(physical(&shell, "clk"), vec![(0, true), (2, true)]);
    let total = shell.state().presentation.channels.len();
    if total > 1 {
        // Assign the unrecorded channel 1 through the setup, as a file opened from elsewhere would.
        let mut setup = shell.state().decoders.instance(spi).unwrap().setup.clone();
        setup.channels.insert("clk".into(), ChannelRef::Physical(1));
        done(&mut shell, Command::ConfigureDecoder { id: spi, setup });
        assert_eq!(
            physical(&shell, "clk"),
            vec![(0, true), (1, false), (2, true)]
        );
        // Not for another role.
        assert_eq!(physical(&shell, "mosi"), vec![(0, true), (2, true)]);
    }
}

// ---- Virtual lanes (spec 027, US2, T041) ---------------------------------------------------

use std::time::{Duration, Instant};

use la_host::decoders::InstanceState;
use la_host::markers::{Kind, Pointer, Shape};
use la_host::plan::{FramePlan, LaneSlot, Segment};
use la_host::presentation::{Colour, LaneEdit, MAX_HEIGHT};
use la_host::window::ViewSize;

const SIZE: ViewSize = ViewSize {
    pixels: 800,
    scale: 1.0,
};

fn settle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        shell.poll(Instant::now());
        let busy = shell.state().decoders.instances.iter().any(|i| {
            i.state == InstanceState::Running || (i.state == InstanceState::Waiting && i.ready)
        });
        if !busy {
            return;
        }
        assert!(Instant::now() < deadline, "a decoder did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The shown lanes from top to bottom: `C<channel>`, `D<instance>` or the identifier of a virtual
/// lane.
fn order(shell: &Shell) -> Vec<String> {
    let plan = shell.frame_plan(SIZE);
    plan.order()
        .iter()
        .map(|slot| match slot {
            LaneSlot::Channel(n) => format!("C{}", plan.channels[*n].channel),
            LaneSlot::Decoder(n) => format!("D{}", plan.lanes[*n].instance),
            LaneSlot::Virtual(n) => plan.virtual_lanes[*n].identifier.clone(),
            LaneSlot::Bus(n) => format!("B{}", plan.buses[*n].id),
        })
        .collect()
}

fn show(shell: &mut Shell, id: u32, channel: u8, shown: bool) -> Outcome {
    shell.apply(Command::ShowVirtualChannel { id, channel, shown })
}

/// I2C on channels 0 and 1 and the expander on it, both decoded: (shell, i2c, expander).
fn decoded_expander(dir: &TempDir) -> (Shell, u32, u32) {
    let mut shell = shell(dir);
    let (i2c, expander, spi) = expander_and_spi(&mut shell);
    done(&mut shell, Command::RemoveDecoder(spi));
    assign(&mut shell, i2c, "scl", ChannelRef::Physical(0));
    assign(&mut shell, i2c, "sda", ChannelRef::Physical(1));
    settle(&mut shell);
    (shell, i2c, expander)
}

fn pins(expander: u32, names: &[u8]) -> Vec<String> {
    let _ = expander;
    names.iter().map(|n| format!("pcf8574_1.P{n}")).collect()
}

#[test]
fn a_shown_channel_goes_under_its_instance_after_its_lower_shown_channels() {
    let dir = TempDir::new("vlanes-order");
    let (mut shell, i2c, expander) = decoded_expander(&dir);
    let lanes = |extra: &[String]| -> Vec<String> {
        let mut all: Vec<String> = ["C0", "C1", "C2", "C3"].map(String::from).to_vec();
        all.push(format!("D{i2c}"));
        all.push(format!("D{expander}"));
        all.extend(extra.iter().cloned());
        all
    };
    assert_eq!(order(&shell), lanes(&[]));
    for (pin, expected) in [
        (3, vec![3]),
        (1, vec![1, 3]),
        (0, vec![0, 1, 3]),
        (2, vec![0, 1, 2, 3]),
    ] {
        assert!(matches!(
            show(&mut shell, expander, pin, true),
            Outcome::Done(_)
        ));
        assert_eq!(order(&shell), lanes(&pins(expander, &expected)), "P{pin}");
    }
    // The expander's lane moved to the top: the next pin still goes under its channels.
    let from = order(&shell)
        .iter()
        .position(|l| *l == format!("D{expander}"))
        .unwrap();
    done(&mut shell, Command::MoveLane { from, to: 0 });
    for pin in [5, 4] {
        done(
            &mut shell,
            Command::ShowVirtualChannel {
                id: expander,
                channel: pin,
                shown: true,
            },
        );
    }
    let mut expected = vec![format!("D{expander}")];
    expected.extend(["C0", "C1", "C2", "C3"].map(String::from));
    expected.push(format!("D{i2c}"));
    expected.extend(pins(expander, &[0, 1, 2, 3, 4, 5]));
    assert_eq!(order(&shell), expected);
    // The decoder menu lists every pin with its check mark.
    let menu = shell.virtual_channels(expander);
    assert_eq!(menu.len(), 8);
    let entry = |m: &la_host::decoders::VirtualChannel| (m.channel, m.name.clone(), m.shown);
    assert_eq!(entry(&menu[4]), (4, "P4".to_owned(), true));
    assert_eq!(entry(&menu[6]), (6, "P6".to_owned(), false));
    // Shown or not, each pin has the colour of its lane, or the one its lane will get.
    let colour = |channel| {
        shell
            .state()
            .presentation
            .virtual_lane(virt(expander, channel))
            .map(|l| l.colour)
    };
    assert_eq!(Some(menu[4].colour), colour(4));
    assert_eq!(
        menu[6].colour,
        la_host::presentation::virtual_lane_colour(virt(expander, 6))
    );
    assert!(shell.virtual_channels(i2c).is_empty());
}

#[test]
fn unchecking_removes_the_lane_and_assignments_stay() {
    let dir = TempDir::new("vlanes-uncheck");
    let (mut shell, _, expander) = decoded_expander(&dir);
    let spi = add(&mut shell, "spi");
    assign(&mut shell, spi, "clk", virt(expander, 0));
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    assert!(order(&shell).contains(&"pcf8574_1.P0".to_owned()));
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: false,
        },
    );
    assert!(!order(&shell).iter().any(|l| l.starts_with("pcf8574_1.")));
    assert!(shell.state().presentation.virtual_lanes.is_empty());
    let clk = shell.state().decoders.instance(spi).unwrap().setup.channels["clk"];
    assert_eq!(clk, virt(expander, 0));
    // Nothing to remove, a channel the decoder does not declare, an instance without channels.
    assert!(matches!(
        show(&mut shell, expander, 0, false),
        Outcome::Ignored(_)
    ));
    assert!(matches!(
        show(&mut shell, expander, 8, true),
        Outcome::Ignored(_)
    ));
    assert!(matches!(
        show(&mut shell, spi, 0, true),
        Outcome::Ignored(_)
    ));
}

fn lane_of(plan: &FramePlan, channel: ChannelRef) -> Option<&la_host::plan::VirtualLanePlan> {
    plan.virtual_lanes.iter().find(|l| l.channel == channel)
}

#[test]
fn a_virtual_lane_is_renamed_recoloured_resized_hidden_and_moved_like_a_channel() {
    let dir = TempDir::new("vlanes-edit");
    let (mut shell, _, expander) = decoded_expander(&dir);
    let p0 = virt(expander, 0);
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    let edit = |shell: &mut Shell, edit: LaneEdit| {
        shell.apply(Command::EditVirtualLane { channel: p0, edit })
    };
    let plan = shell.frame_plan(SIZE);
    let lane = lane_of(&plan, p0).unwrap();
    assert_eq!(
        (lane.name.as_str(), lane.identifier.as_str()),
        ("P0", "pcf8574_1.P0")
    );
    assert!(matches!(
        edit(&mut shell, LaneEdit::Rename("SCK".into())),
        Outcome::Done(_)
    ));
    assert!(matches!(
        edit(&mut shell, LaneEdit::Colour(Colour::Palette(9))),
        Outcome::Done(_)
    ));
    assert!(matches!(
        edit(&mut shell, LaneEdit::Height(1_000)),
        Outcome::Done(_)
    ));
    let plan = shell.frame_plan(SIZE);
    let lane = lane_of(&plan, p0).unwrap();
    assert_eq!(
        (lane.name.as_str(), lane.identifier.as_str()),
        ("SCK", "pcf8574_1.P0")
    );
    assert_eq!((lane.colour, lane.height), (Colour::Palette(9), MAX_HEIGHT));
    // An empty name gives the channel's own back.
    edit(&mut shell, LaneEdit::Rename(String::new()));
    assert_eq!(lane_of(&shell.frame_plan(SIZE), p0).unwrap().name, "P0");
    // Moved to the top like any lane.
    let from = order(&shell)
        .iter()
        .position(|l| l == "pcf8574_1.P0")
        .unwrap();
    done(&mut shell, Command::MoveLane { from, to: 0 });
    assert_eq!(order(&shell)[0], "pcf8574_1.P0");
    // Hidden: out of the plan, kept in the list and in its place.
    edit(&mut shell, LaneEdit::Visible(false));
    assert!(lane_of(&shell.frame_plan(SIZE), p0).is_none());
    let menu = shell.virtual_channels(expander);
    // A hidden lane keeps the colour the user gave it, in the menu too.
    assert_eq!((menu[0].shown, menu[0].colour), (false, Colour::Palette(9)));
    assert_eq!(shell.state().presentation.virtual_lanes.len(), 1);
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    assert_eq!(order(&shell)[0], "pcf8574_1.P0");
    // A lane that is not in the list.
    let outcome = shell.apply(Command::EditVirtualLane {
        channel: virt(expander, 1),
        edit: LaneEdit::Visible(true),
    });
    assert!(matches!(outcome, Outcome::Ignored(_)));
}

#[test]
fn removing_the_instance_removes_its_lanes() {
    let dir = TempDir::new("vlanes-remove");
    let (mut shell, i2c, expander) = decoded_expander(&dir);
    for pin in [0, 1] {
        done(
            &mut shell,
            Command::ShowVirtualChannel {
                id: expander,
                channel: pin,
                shown: true,
            },
        );
    }
    done(&mut shell, Command::RemoveDecoder(expander));
    assert!(shell.state().presentation.virtual_lanes.is_empty());
    assert!(shell.frame_plan(SIZE).virtual_lanes.is_empty());
    assert_eq!(
        order(&shell),
        ["C0", "C1", "C2", "C3", &format!("D{i2c}")]
            .map(String::from)
            .to_vec()
    );
}

/// A copy of channel 0 (the `COPY` fixture) decoded, and its channel shown: (shell, copy).
fn shown_copy(dir: &TempDir, input: Option<u8>) -> (Shell, u32) {
    let mut shell = shell(dir);
    let copy = add(&mut shell, COPY.id);
    if let Some(input) = input {
        assign(&mut shell, copy, "in", ChannelRef::Physical(input));
    }
    settle(&mut shell);
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: copy,
            channel: 0,
            shown: true,
        },
    );
    (shell, copy)
}

#[test]
fn the_lane_of_a_copy_of_a_channel_is_drawn_as_that_channel_at_every_zoom() {
    let dir = TempDir::new("vlanes-summary");
    let (mut shell, copy) = shown_copy(&dir, Some(0));
    let length = shell.state().capture.as_ref().unwrap().snapshot.length();
    let windows = [
        None,
        Some((0, length)),
        Some((1_000, 1_800)),
        Some((4_321, 4_400)),
        Some((length - 50, length)),
    ];
    for window in windows {
        if let Some((start, end)) = window {
            done(&mut shell, Command::ZoomToRange { start, end });
        }
        let plan = shell.frame_plan(SIZE);
        let channel = plan.channels.iter().find(|c| c.channel == 0).unwrap();
        let lane = lane_of(&plan, virt(copy, 0)).unwrap();
        assert_eq!(lane.segments, channel.segments, "{window:?}");
        assert_eq!(
            (lane.edge_before, lane.edge_after),
            (channel.edge_before, channel.edge_after),
            "{window:?}"
        );
    }
}

#[test]
fn what_is_not_decoded_is_missing() {
    let dir = TempDir::new("vlanes-missing");
    // The copy has no input: it never runs, and its channel is not known anywhere.
    let (shell, copy) = shown_copy(&dir, None);
    let plan = shell.frame_plan(SIZE);
    let lane = lane_of(&plan, virt(copy, 0)).unwrap();
    assert!(
        lane.segments
            .iter()
            .all(|s| matches!(s, Segment::Gap { .. } | Segment::Beyond { .. })),
        "{:?}",
        lane.segments
    );
    assert!(!lane.edge_before && !lane.edge_after);
}

/// The transitions of channel 0 of the capture.
fn edges_of_channel_0(shell: &Shell) -> Vec<u64> {
    let snapshot = &shell.state().capture.as_ref().unwrap().snapshot;
    let mut edges = Vec::new();
    let mut at = 0;
    while let Some(edge) = snapshot.next_transition(0, at).unwrap() {
        edges.push(edge.position);
        at = edge.position;
    }
    edges
}

/// Two edges of channel 0 with no other edge within 20 samples of either.
fn lone_edges(edges: &[u64]) -> (u64, u64) {
    let lone: Vec<u64> = (1..edges.len().saturating_sub(1))
        .filter(|i| {
            edges[*i] > 500 && edges[*i] - edges[i - 1] > 20 && edges[i + 1] - edges[*i] > 20
        })
        .map(|i| edges[i])
        .collect();
    assert!(lone.len() >= 2, "{edges:?}");
    (lone[0], lone[1])
}

fn pointer(shell: &Shell, sample: u64, lane: ChannelRef) -> Pointer {
    Pointer {
        lane: Some(lane),
        bus: None,
        ..common::pointer_at(shell, sample)
    }
}

#[test]
fn markers_snap_to_the_edges_of_a_virtual_lane_and_measure_between_them() {
    let dir = TempDir::new("vlanes-snap");
    let (mut shell, copy) = shown_copy(&dir, Some(0));
    let q = virt(copy, 0);
    let (first, second) = lone_edges(&edges_of_channel_0(&shell));
    // One sample to a pixel: the snapping distance is 12 samples.
    done(
        &mut shell,
        Command::ZoomToRange {
            start: first - 400,
            end: first + 400,
        },
    );
    let resolved = shell.resolve_pointer(pointer(&shell, first + 5, q));
    assert_eq!(resolved.position, first);
    assert_eq!(resolved.snapped.unwrap().channel, q);
    assert_eq!(
        shell
            .resolve_pointer(pointer(&shell, first + 5, ChannelRef::Physical(0)))
            .position,
        first
    );
    // Beyond the snapping distance (12 samples) of this edge.
    assert_ne!(
        shell
            .resolve_pointer(pointer(&shell, first + 16, q))
            .snapped
            .map(|s| s.position),
        Some(first)
    );
    // Two markers on edges of the lane measure the distance between them.
    let mut positions = Vec::new();
    for edge in [first, second] {
        done(
            &mut shell,
            Command::ZoomToRange {
                start: edge - 400,
                end: edge + 400,
            },
        );
        done(&mut shell, Command::BeginPlacement(Kind::Single));
        let at = pointer(&shell, edge + 6, q);
        done(&mut shell, Command::FixPlacement { pointer: at });
        let id = shell.state().markers.selected.unwrap();
        let marker = shell.state().markers.get(id).unwrap();
        let Shape::Point(at) = marker.shape else {
            panic!("{marker:?}")
        };
        positions.push(at);
    }
    assert_eq!(positions, vec![first, second]);
    assert_eq!(positions[1] - positions[0], second - first);
}

#[test]
fn next_and_previous_edge_go_through_a_virtual_lane_as_through_its_channel() {
    let dir = TempDir::new("vlanes-scroll");
    let (mut shell, copy) = shown_copy(&dir, Some(0));
    let edges = edges_of_channel_0(&shell);
    let (first, _) = lone_edges(&edges);
    for direction in [
        la_host::EdgeDirection::Next,
        la_host::EdgeDirection::Previous,
    ] {
        let mut windows = Vec::new();
        for channel in [ChannelRef::Physical(0), virt(copy, 0)] {
            done(
                &mut shell,
                Command::ZoomToRange {
                    start: first - 100,
                    end: first + 100,
                },
            );
            done(
                &mut shell,
                Command::ScrollToEdge {
                    target: la_host::EdgeTarget::Channel(channel),
                    direction,
                },
            );
            windows.push(shell.state().window);
        }
        assert_eq!(windows[0], windows[1], "{direction:?}");
    }
    // A hidden lane, or a lane that is not shown, is not a place to scroll from.
    done(
        &mut shell,
        Command::EditVirtualLane {
            channel: virt(copy, 0),
            edit: LaneEdit::Visible(false),
        },
    );
    let outcome = shell.apply(Command::ScrollToEdge {
        target: la_host::EdgeTarget::Channel(virt(copy, 0)),
        direction: la_host::EdgeDirection::Next,
    });
    assert!(matches!(outcome, Outcome::Ignored(_)));
}

#[test]
fn nothing_snaps_to_a_channel_that_is_not_known() {
    let dir = TempDir::new("vlanes-unknown");
    let (mut shell, copy) = shown_copy(&dir, None);
    let (first, _) = lone_edges(&edges_of_channel_0(&shell));
    done(
        &mut shell,
        Command::ZoomToRange {
            start: first - 400,
            end: first + 400,
        },
    );
    let resolved = shell.resolve_pointer(pointer(&shell, first + 2, virt(copy, 0)));
    assert_eq!(resolved.snapped, None);
    assert_eq!(resolved.position, first + 2);
}

// ---- Keeping the chain consistent (spec 027, US6, T049) ------------------------------------

use la_decoders::setup::Value;
use la_decoders::testing::COPY_FAILS;
use la_host::notices::NoticeContent;

/// I2C → expander → SPI reading P0 (clock) and P1 (data), all decoded: (shell, expander, spi).
fn decoded_chain(dir: &TempDir) -> (Shell, u32, u32) {
    let (mut shell, _, expander) = decoded_expander(dir);
    let spi = add(&mut shell, "spi");
    assign(&mut shell, spi, "clk", virt(expander, 0));
    assign(&mut shell, spi, "mosi", virt(expander, 1));
    settle(&mut shell);
    (shell, expander, spi)
}

fn instance(shell: &Shell, id: u32) -> la_host::decoders::InstanceView {
    shell.state().decoders.instance(id).unwrap().clone()
}

#[test]
fn removing_a_source_unassigns_its_readers_and_says_which_source_went() {
    let dir = TempDir::new("chain-remove");
    let (mut shell, expander, spi) = decoded_chain(&dir);
    assert_eq!(instance(&shell, spi).state, InstanceState::Finished);
    // Nothing reads the expander's items: it goes at once, without a question, and SPI stays.
    done(&mut shell, Command::RemoveDecoder(expander));
    assert!(shell.state().pending_decision.is_none());
    assert!(shell.state().decoders.instance(expander).is_none());
    let reader = instance(&shell, spi);
    assert!(!reader.setup.channels.contains_key("clk"));
    assert!(!reader.setup.channels.contains_key("mosi"));
    assert!(!reader.ready);
    assert_eq!(reader.fault, Some(la_decoders::error::SOURCE_REMOVED));
    assert_eq!(reader.annotations, 0, "its results are cleared");
    let named: Vec<String> = shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info {
                key: "notice-source-removed",
                text,
            } => text.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(named[0].contains("pcf8574_1"), "{named:?}");
    // Assigning again decodes again and the reason goes.
    let i2c = shell.state().decoders.instances[0].id;
    assign(&mut shell, spi, "clk", ChannelRef::Physical(0));
    assign(&mut shell, spi, "mosi", ChannelRef::Physical(1));
    settle(&mut shell);
    let reader = instance(&shell, spi);
    assert_eq!(reader.fault, None);
    assert_eq!(reader.state, InstanceState::Finished);
    assert!(shell.state().decoders.instance(i2c).is_some());
}

#[test]
fn removing_an_item_source_still_removes_what_is_stacked_on_it_and_unassigns_the_rest() {
    let dir = TempDir::new("chain-remove-items");
    let (mut shell, expander, spi) = decoded_chain(&dir);
    let i2c = shell.state().decoders.instances[0].id;
    // The expander reads I2C's items: removing I2C asks first, then removes both.
    let outcome = shell.apply(Command::RemoveDecoder(i2c));
    assert!(matches!(outcome, Outcome::NeedsDecision(_)), "{outcome:?}");
    done(&mut shell, Command::Decide(la_host::Decision::Discard));
    assert!(shell.state().decoders.instance(i2c).is_none());
    assert!(shell.state().decoders.instance(expander).is_none());
    let reader = instance(&shell, spi);
    assert!(reader.setup.channels.is_empty());
    assert_eq!(reader.fault, Some(la_decoders::error::SOURCE_REMOVED));
}

#[test]
fn changing_the_expander_address_decodes_the_reader_again() {
    let dir = TempDir::new("chain-address");
    let (mut shell, expander, spi) = decoded_chain(&dir);
    done(
        &mut shell,
        Command::SetDecoderOption {
            id: expander,
            option: "address".into(),
            value: Value::Integer(5),
        },
    );
    let reader = instance(&shell, spi);
    assert_ne!(reader.state, InstanceState::Finished, "{reader:?}");
    settle(&mut shell);
    assert_eq!(instance(&shell, spi).state, InstanceState::Finished);
    assert_eq!(instance(&shell, expander).state, InstanceState::Finished);
}

#[test]
fn a_failing_source_cuts_its_reader_with_the_reason() {
    let dir = TempDir::new("chain-fails");
    let mut shell = shell(&dir);
    shell.set_decoder_chunk_limits(la_decoders::run::ChunkLimits {
        max_edges: 50,
        max_span: 500,
    });
    let source = add(&mut shell, COPY_FAILS.id);
    assign(&mut shell, source, "in", ChannelRef::Physical(0));
    let reader = add(&mut shell, COPY.id);
    assign(&mut shell, reader, "in", virt(source, 0));
    settle(&mut shell);
    assert_eq!(instance(&shell, source).state, InstanceState::Failed);
    let cut = instance(&shell, reader);
    assert!(cut.incomplete, "{cut:?}");
    assert_eq!(cut.fault, Some(la_decoders::error::SOURCE_INCOMPLETE));
}

#[test]
fn an_expander_read_by_two_decoders_is_decoded_once() {
    let dir = TempDir::new("chain-two-readers");
    let (mut shell, expander, first) = decoded_chain(&dir);
    let covered = instance(&shell, expander).covered;
    let second = add(&mut shell, "spi");
    assign(&mut shell, second, "clk", virt(expander, 0));
    assign(&mut shell, second, "mosi", virt(expander, 1));
    // The expander is not decoded again for its new reader.
    let source = instance(&shell, expander);
    assert_eq!(source.state, InstanceState::Finished);
    assert_eq!(source.covered, covered);
    settle(&mut shell);
    assert_eq!(instance(&shell, expander).state, InstanceState::Finished);
    let (a, b) = (instance(&shell, first), instance(&shell, second));
    assert_eq!(b.state, InstanceState::Finished);
    assert_eq!(a.annotations, b.annotations);
}

#[test]
fn a_new_instance_after_a_deletion_gets_the_next_ordinal() {
    let dir = TempDir::new("chain-ordinals");
    let mut shell = shell(&dir);
    let _first = add(&mut shell, "pcf8574");
    let second = add(&mut shell, "pcf8574");
    assert_eq!(instance(&shell, second).identifier_prefix(), "pcf8574_2");
    done(&mut shell, Command::RemoveDecoder(second));
    let third = add(&mut shell, "pcf8574");
    assert_eq!(instance(&shell, third).identifier_prefix(), "pcf8574_3");
}

// --- Renaming (T053): names identify channels, so they are unique and have no dot (FR-007, FR-008).

/// Renames physical channel `channel` and gives the code of the refusal, if any.
fn rename(shell: &mut Shell, channel: u8, name: &str) -> Option<String> {
    match shell.apply(Command::RenameChannel {
        channel,
        name: name.into(),
    }) {
        Outcome::Done(_) => None,
        Outcome::Failed(_) => match &shell.state().notices.iter().last().unwrap().content {
            NoticeContent::Error { code, .. } => Some(code.clone()),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

fn physical(shell: &Shell, channel: u8) -> String {
    shell.channel_identifier(ChannelRef::Physical(channel))
}

#[test]
fn a_name_already_used_is_refused_ignoring_case_and_default_labels() {
    let dir = TempDir::new("rename-taken");
    let mut shell = shell(&dir);
    assert_eq!(rename(&mut shell, 0, "CLK"), None);
    assert_eq!(
        rename(&mut shell, 1, "clk").as_deref(),
        Some("channel.name_taken")
    );
    assert_eq!(physical(&shell, 1), "Channel 1");
    // The default label of an unnamed channel is taken too, in any case.
    assert_eq!(
        rename(&mut shell, 1, "channel 2").as_deref(),
        Some("channel.name_taken")
    );
    // A channel may keep its own name in another case, or take its own default label.
    assert_eq!(rename(&mut shell, 0, "Clk"), None);
    assert_eq!(physical(&shell, 0), "Clk");
    assert_eq!(rename(&mut shell, 1, "Channel 1"), None);
    // Once channel 2 is named, its default label is free.
    assert_eq!(rename(&mut shell, 2, "DATA"), None);
    assert_eq!(rename(&mut shell, 3, "Channel 2"), None);
    // Clearing a name gives back the default label: refused when another channel holds it.
    assert_eq!(
        rename(&mut shell, 2, "").as_deref(),
        Some("channel.name_taken")
    );
    assert_eq!(physical(&shell, 2), "DATA");
}

#[test]
fn a_name_with_a_dot_is_refused_and_0_and_1_are_accepted() {
    let dir = TempDir::new("rename-dot");
    let mut shell = shell(&dir);
    assert_eq!(
        rename(&mut shell, 0, "bus.clk").as_deref(),
        Some("channel.name_has_dot")
    );
    assert_eq!(physical(&shell, 0), "Channel 0");
    assert_eq!(rename(&mut shell, 0, "0"), None);
    assert_eq!(rename(&mut shell, 1, "1"), None);
    assert_eq!(
        (physical(&shell, 0), physical(&shell, 1)),
        ("0".to_owned(), "1".to_owned())
    );
    // The constants keep their own identity: a channel named 1 is not the level 1.
    assert_eq!(shell.channel_identifier(ChannelRef::Constant(true)), "1");
}

#[test]
fn assignments_follow_a_renamed_channel_and_its_identifier_changes() {
    let dir = TempDir::new("rename-follow");
    let mut shell = shell(&dir);
    let i2c = add(&mut shell, "i2c");
    assign(&mut shell, i2c, "scl", ChannelRef::Physical(0));
    assert_eq!(rename(&mut shell, 0, "SCL"), None);
    let setup = &instance(&shell, i2c).setup;
    assert_eq!(setup.channels.get("scl"), Some(&ChannelRef::Physical(0)));
    let choice = find(&shell.channel_choices(i2c, "sda"), ChannelRef::Physical(0)).clone();
    assert_eq!(
        (choice.identifier.as_str(), choice.name.as_str()),
        ("SCL", "SCL")
    );
    // The role that reads it is still marked, under the channel's new name.
    assert!(choice.used_by.is_some());
}

#[test]
fn renaming_an_instance_keeps_the_identifiers_and_names_the_group_and_the_lanes() {
    let dir = TempDir::new("rename-instance");
    let (mut shell, _, expander) = decoded_expander(&dir);
    let spi = add(&mut shell, "spi");
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    done(
        &mut shell,
        Command::RenameDecoder {
            id: expander,
            name: "Port A".into(),
        },
    );
    assert_eq!(shell.channel_identifier(virt(expander, 0)), "pcf8574_1.P0");
    let choice = find(&shell.channel_choices(spi, "clk"), virt(expander, 0)).clone();
    assert_eq!(choice.identifier, "pcf8574_1.P0");
    assert!(
        choice.group_label.contains("Port A"),
        "{}",
        choice.group_label
    );
    assert!(
        choice.group_label.contains("pcf8574_1"),
        "{}",
        choice.group_label
    );
    let plan = shell.frame_plan(SIZE);
    let lane = lane_of(&plan, virt(expander, 0)).unwrap();
    assert_eq!(lane.identifier, "pcf8574_1.P0");
    assert_eq!(lane.source, "Port A");
}

// --- Pick mode (T058): a role takes the channel of a lane clicked in the view.

use la_host::PickState;

/// The place of a lane in the frame plan: the first slot `which` accepts.
fn slot_where(shell: &Shell, which: impl Fn(&FramePlan, &LaneSlot) -> bool) -> LaneSlot {
    let plan = shell.frame_plan(SIZE);
    plan.order()
        .into_iter()
        .find(|slot| which(&plan, slot))
        .expect("no such lane")
}

fn begin_pick(shell: &mut Shell, id: u32, role: &str) {
    done(
        shell,
        Command::BeginChannelPick {
            id,
            role: role.into(),
        },
    );
    assert_eq!(
        shell.state().pick,
        PickState::Picking {
            instance: id,
            role: role.into()
        }
    );
    assert!(shell.frame_plan(SIZE).picking);
}

#[test]
fn picking_a_channel_lane_or_a_virtual_lane_assigns_its_channel() {
    let dir = TempDir::new("pick-lanes");
    let (mut shell, _, expander) = decoded_expander(&dir);
    let spi = add(&mut shell, "spi");
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    begin_pick(&mut shell, spi, "clk");
    let lane = slot_where(
        &shell,
        |plan, slot| matches!(slot, LaneSlot::Virtual(n) if plan.virtual_lanes[*n].channel == virt(expander, 0)),
    );
    done(&mut shell, Command::PickLane(lane));
    assert_eq!(shell.state().pick, PickState::None);
    assert!(!shell.frame_plan(SIZE).picking);
    let channels = &instance(&shell, spi).setup.channels;
    assert_eq!(channels.get("clk"), Some(&virt(expander, 0)));

    begin_pick(&mut shell, spi, "mosi");
    let lane = slot_where(
        &shell,
        |plan, slot| matches!(slot, LaneSlot::Channel(n) if plan.channels[*n].channel == 2),
    );
    done(&mut shell, Command::PickLane(lane));
    let channels = &instance(&shell, spi).setup.channels;
    assert_eq!(channels.get("mosi"), Some(&ChannelRef::Physical(2)));
    assert_eq!(shell.state().pick, PickState::None);
}

#[test]
fn a_decoder_lane_is_refused_and_pick_mode_waits_for_a_channel() {
    let dir = TempDir::new("pick-decoder");
    let (mut shell, i2c, _) = decoded_expander(&dir);
    let spi = add(&mut shell, "spi");
    begin_pick(&mut shell, spi, "clk");
    let lane = slot_where(
        &shell,
        |plan, slot| matches!(slot, LaneSlot::Decoder(n) if plan.lanes[*n].instance == i2c),
    );
    let _ = shell.apply(Command::PickLane(lane));
    assert_eq!(
        shell.state().decoders.refusal.as_ref().map(|r| r.code),
        Some("decoder.pick_not_a_channel")
    );
    assert!(!instance(&shell, spi).setup.channels.contains_key("clk"));
    // Still waiting for a channel; cancelling leaves the mode.
    assert!(shell.frame_plan(SIZE).picking);
    done(&mut shell, Command::CancelChannelPick);
    assert_eq!(shell.state().pick, PickState::None);
    assert!(!shell.frame_plan(SIZE).picking);
    // Without pick mode there is nothing to pick or cancel.
    assert!(matches!(
        shell.apply(Command::PickLane(lane)),
        Outcome::Ignored(_)
    ));
    assert!(matches!(
        shell.apply(Command::CancelChannelPick),
        Outcome::Ignored(_)
    ));
}

#[test]
fn pick_mode_needs_a_known_role_and_ends_with_a_change_of_tab() {
    let dir = TempDir::new("pick-tab");
    let (mut shell, _, _) = decoded_expander(&dir);
    let spi = add(&mut shell, "spi");
    for (id, role) in [(spi, "nothing"), (999, "clk")] {
        let outcome = shell.apply(Command::BeginChannelPick {
            id,
            role: role.into(),
        });
        assert!(matches!(outcome, Outcome::Ignored(_)), "{outcome:?}");
    }
    assert_eq!(shell.state().pick, PickState::None);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    begin_pick(&mut shell, spi, "clk");
    done(&mut shell, Command::ShowTab(kept));
    assert_eq!(shell.state().pick, PickState::None);
    assert!(!shell.frame_plan(SIZE).picking);
}

// --- Constants (T064): `0` and `1` in a group of their own, offered to every role.

#[test]
fn the_constants_are_offered_to_every_role_in_their_own_group() {
    let dir = TempDir::new("constants-group");
    let mut shell = shell(&dir);
    let (i2c, expander, spi) = expander_and_spi(&mut shell);
    // A physical channel named 0 is not the constant 0.
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 0,
            name: "0".into(),
        },
    );
    let _ = expander;
    for (id, role) in [(spi, "clk"), (spi, "mosi"), (spi, "enable"), (i2c, "scl")] {
        let choices = shell.channel_choices(id, role);
        let groups: Vec<ChoiceGroup> = choices.iter().map(|c| c.group).collect();
        let constants: Vec<&ChannelChoice> = choices
            .iter()
            .filter(|c| c.group == ChoiceGroup::Constants)
            .collect();
        assert_eq!(
            constants.iter().map(|c| c.channel).collect::<Vec<_>>(),
            vec![
                Some(ChannelRef::Constant(false)),
                Some(ChannelRef::Constant(true))
            ],
            "{role}"
        );
        // After "none" (when the role may be left unassigned), before the physical channels.
        let first_constant = groups
            .iter()
            .position(|g| *g == ChoiceGroup::Constants)
            .unwrap();
        let first_physical = groups
            .iter()
            .position(|g| *g == ChoiceGroup::Physical)
            .unwrap();
        assert!(first_constant < first_physical, "{role}: {groups:?}");
        assert!(
            groups[..first_constant]
                .iter()
                .all(|g| *g == ChoiceGroup::None),
            "{role}: {groups:?}"
        );
        assert_ne!(
            constants[0].group_label,
            find(&choices, ChannelRef::Physical(1)).group_label
        );
        // The channel named 0 is a physical channel with that name, apart from the constant.
        let named = find(&choices, ChannelRef::Physical(0));
        assert_eq!(
            (named.group, named.name.as_str()),
            (ChoiceGroup::Physical, "0")
        );
    }
    // Assigning the constant keeps it a constant, whatever channel 0 is named.
    assign(&mut shell, spi, "enable", ChannelRef::Constant(false));
    let setup = &shell.state().decoders.instance(spi).unwrap().setup;
    assert_eq!(
        setup.channels.get("enable"),
        Some(&ChannelRef::Constant(false))
    );
}

// --- Buses (T070): the lines of a bus are assigned from the first with no gap, and the bus can be
// filled from its first line (FR-027, FR-028).

use la_host::FillBy;

/// A finished capture of 16 channels with an instance of the test bus decoder (lines `d0` to
/// `d7`): the shell and the instance.
fn bus_shell(dir: &TempDir) -> (Shell, u32) {
    let mut shell = finished_shell(dir, 0xFFFF, 10_000, 3);
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    let id = add(&mut shell, "test.bus_value");
    (shell, id)
}

/// Sets or clears a line and gives the code of the refusal, if any.
fn set_line(
    shell: &mut Shell,
    id: u32,
    role: &str,
    channel: Option<ChannelRef>,
) -> Option<&'static str> {
    let _ = shell.apply(Command::SetDecoderChannel {
        id,
        role: role.into(),
        channel,
    });
    shell.state().decoders.refusal.as_ref().map(|r| r.code)
}

/// Fills the bus `d` and gives the code of the refusal, if any.
fn fill(shell: &mut Shell, id: u32, by: FillBy) -> Option<&'static str> {
    let _ = shell.apply(Command::FillBus {
        id,
        prefix: "d".into(),
        by,
    });
    shell.state().decoders.refusal.as_ref().map(|r| r.code)
}

/// The lines of the bus `d`, in order.
fn bus(shell: &Shell, id: u32) -> Vec<ChannelRef> {
    let setup = &instance(shell, id).setup;
    (0..)
        .map_while(|line| setup.channels.get(&format!("d{line}")).copied())
        .collect()
}

fn physicals(channels: &[u8]) -> Vec<ChannelRef> {
    channels.iter().map(|c| ChannelRef::Physical(*c)).collect()
}

#[test]
fn a_bus_line_is_appended_replaced_and_cleared_only_from_the_end() {
    let dir = TempDir::new("bus-lines");
    let (mut shell, id) = bus_shell(&dir);
    let p = |c| Some(ChannelRef::Physical(c));
    assert_eq!(set_line(&mut shell, id, "d0", p(0)), None);
    // A gap is refused.
    assert_eq!(
        set_line(&mut shell, id, "d2", p(2)),
        Some("decoder.bus_size")
    );
    assert_eq!(set_line(&mut shell, id, "d1", p(1)), None);
    // An assigned line is replaced.
    assert_eq!(set_line(&mut shell, id, "d1", p(3)), None);
    assert_eq!(bus(&shell, id), physicals(&[0, 3]));
    // Only the last line can be cleared.
    assert_eq!(
        set_line(&mut shell, id, "d0", None),
        Some("decoder.bus_size")
    );
    assert_eq!(bus(&shell, id), physicals(&[0, 3]));
    assert_eq!(set_line(&mut shell, id, "d1", None), None);
    assert_eq!(bus(&shell, id), physicals(&[0]));
    // Up to the maximum of 8 lines, and no further.
    for line in 1..8u8 {
        assert_eq!(set_line(&mut shell, id, &format!("d{line}"), p(line)), None);
    }
    assert_eq!(
        set_line(&mut shell, id, "d8", p(8)),
        Some("decoder.bus_size")
    );
    assert_eq!(bus(&shell, id), physicals(&[0, 1, 2, 3, 4, 5, 6, 7]));
}

#[test]
fn filling_with_following_channels_stops_at_the_maximum_or_the_end() {
    let dir = TempDir::new("bus-following");
    let (mut shell, id) = bus_shell(&dir);
    assign(&mut shell, id, "d0", ChannelRef::Physical(2));
    assert_eq!(fill(&mut shell, id, FillBy::Following), None);
    assert_eq!(bus(&shell, id), physicals(&[2, 3, 4, 5, 6, 7, 8, 9]));
    // From near the end, the bus ends with the last channel; the lines beyond are cleared.
    assign(&mut shell, id, "d0", ChannelRef::Physical(12));
    assert_eq!(fill(&mut shell, id, FillBy::Following), None);
    assert_eq!(bus(&shell, id), physicals(&[12, 13, 14, 15]));
}

#[test]
fn filling_by_names_follows_the_numbers_ignoring_case_and_stops_at_a_missing_one() {
    let dir = TempDir::new("bus-names");
    let (mut shell, id) = bus_shell(&dir);
    for (channel, name) in [
        (0, "D0"),
        (5, "d1"),
        (2, "D2"),
        (9, "D3"),
        (4, "D5"),
        (10, "DB4"),
        (11, "db5"),
        (12, "DB6"),
    ] {
        assert_eq!(rename(&mut shell, channel, name), None);
    }
    assign(&mut shell, id, "d0", ChannelRef::Physical(0));
    assert_eq!(fill(&mut shell, id, FillBy::Names), None);
    // D4 is missing: D5 is not taken.
    assert_eq!(bus(&shell, id), physicals(&[0, 5, 2, 9]));
    assign(&mut shell, id, "d0", ChannelRef::Physical(10));
    assert_eq!(fill(&mut shell, id, FillBy::Names), None);
    assert_eq!(bus(&shell, id), physicals(&[10, 11, 12]));
}

#[test]
fn filling_by_names_stops_at_the_maximum() {
    let dir = TempDir::new("bus-names-max");
    let (mut shell, id) = bus_shell(&dir);
    for channel in 0..16u8 {
        assert_eq!(rename(&mut shell, channel, &format!("D{channel}")), None);
    }
    assign(&mut shell, id, "d0", ChannelRef::Physical(0));
    assert_eq!(fill(&mut shell, id, FillBy::Names), None);
    assert_eq!(bus(&shell, id), physicals(&[0, 1, 2, 3, 4, 5, 6, 7]));
}

#[test]
fn filling_is_refused_until_the_first_line_is_set() {
    let dir = TempDir::new("bus-fill-empty");
    let (mut shell, id) = bus_shell(&dir);
    for by in [FillBy::Following, FillBy::Names] {
        assert_eq!(fill(&mut shell, id, by), Some("decoder.bus_size"));
        assert!(bus(&shell, id).is_empty());
    }
}

#[test]
fn a_bus_survives_saving_and_reopening() {
    let dir = TempDir::new("bus-session");
    let (mut shell, id) = bus_shell(&dir);
    for (line, channel) in [7u8, 3, 11].into_iter().enumerate() {
        assign(
            &mut shell,
            id,
            &format!("d{line}"),
            ChannelRef::Physical(channel),
        );
    }
    let path = dir.path().join("bus.las");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.state().operation.is_some() {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "the save did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut reopened = Shell::new(la_host::ShellConfig::for_tests(dir.path()));
    for (descriptor, create) in testing::fixtures() {
        reopened.register_decoder(descriptor, create).unwrap();
    }
    done(&mut reopened, Command::OpenSession(path));
    while reopened.state().operation.is_some() || reopened.state().capture.is_none() {
        reopened.poll(Instant::now());
        assert!(Instant::now() < deadline, "the load did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    let instances = &reopened.state().decoders.instances;
    assert_eq!(instances.len(), 1);
    assert_eq!(bus(&reopened, instances[0].id), physicals(&[7, 3, 11]));
}

#[test]
fn the_catalogue_lists_the_buses_of_a_decoder() {
    let dir = TempDir::new("bus-catalogue");
    let (shell, _) = bus_shell(&dir);
    let catalogue = &shell.state().decoders.catalogue;
    let entry = catalogue.iter().find(|e| e.id == "test.bus_value").unwrap();
    let buses: Vec<(&str, u8, u8)> = entry
        .buses
        .iter()
        .map(|b| (b.prefix.as_str(), b.min, b.max))
        .collect();
    assert_eq!(buses, [("d", 1, 8)]);
    assert!(!entry.buses[0].label.is_empty());
    assert!(
        catalogue
            .iter()
            .find(|e| e.id == "i2c")
            .unwrap()
            .buses
            .is_empty()
    );
    // The channels a decoder publishes are listed by name.
    let expander = catalogue.iter().find(|e| e.id == "pcf8574").unwrap();
    assert_eq!(
        expander.virtual_channels,
        ["P0", "P1", "P2", "P3", "P4", "P5", "P6", "P7"]
    );
    assert!(entry.virtual_channels.is_empty());
}
