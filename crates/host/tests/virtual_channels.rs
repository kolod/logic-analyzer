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
