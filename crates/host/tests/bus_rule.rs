//! The rule of names of a bus (spec FR-001 to FR-004, FR-008; research R2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_host::buses::{BusRefusalReason, bus_rule, run_of};

fn physical(names: &[&str]) -> Vec<(ChannelRef, String)> {
    names
        .iter()
        .zip(0_u8..)
        .map(|(name, index)| (ChannelRef::Physical(index), (*name).to_owned()))
        .collect()
}

fn free(_: ChannelRef) -> bool {
    false
}

fn bits(lines: &la_host::buses::BusLines) -> Vec<(u8, ChannelRef)> {
    lines.lines.iter().map(|l| (l.bit, l.channel)).collect()
}

#[test]
fn eight_lines_named_alike_make_a_bus_with_the_lowest_number_as_bit_0() {
    let input = physical(&["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"]);
    let lines = bus_rule(&input, free).unwrap();
    assert_eq!((lines.prefix.as_str(), lines.low, lines.width), ("D", 0, 8));
    assert_eq!(bits(&lines)[3], (3, ChannelRef::Physical(3)));
    // In any order, bit 0 is the lowest number.
    let mut shuffled = input.clone();
    shuffled.reverse();
    assert_eq!(bits(&bus_rule(&shuffled, free).unwrap()), bits(&lines));

    let high = physical(&["A8", "A9", "A10", "A11", "A12", "A13", "A14", "A15"]);
    let lines = bus_rule(&high, free).unwrap();
    assert_eq!((lines.low, lines.width), (8, 8));
    assert_eq!(bits(&lines)[0], (0, ChannelRef::Physical(0)));

    let nibble = physical(&["DB4", "DB5", "DB6", "DB7"]);
    assert_eq!(bus_rule(&nibble, free).unwrap().prefix, "DB");
}

#[test]
fn the_prefix_keeps_its_case() {
    let input = physical(&["d0", "D1"]);
    let refusal = bus_rule(&input, free).unwrap_err();
    assert_eq!(refusal.channel, Some(ChannelRef::Physical(1)));
    assert!(matches!(refusal.reason, BusRefusalReason::OtherPrefix));
    let input = physical(&["d0", "d1"]);
    assert_eq!(bus_rule(&input, free).unwrap().prefix, "d");
}

#[test]
fn a_gap_in_the_numbers_is_a_missing_line() {
    let mut names: Vec<String> = (0..=12).map(|n| format!("A{n}")).collect();
    names.push("A14".into());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let lines = bus_rule(&physical(&refs), free).unwrap();
    assert_eq!((lines.low, lines.width, lines.lines.len()), (0, 15, 14));
    assert!(lines.lines.iter().all(|l| l.bit != 13));
    assert_eq!(lines.lines.last().unwrap().bit, 14);
}

#[test]
fn virtual_channels_and_default_labels_follow_the_rule() {
    let pins: Vec<(ChannelRef, String)> = (4_u8..8)
        .map(|channel| {
            (
                ChannelRef::Virtual {
                    instance: 2,
                    channel,
                },
                format!("pcf8574_1.P{channel}"),
            )
        })
        .collect();
    let lines = bus_rule(&pins, free).unwrap();
    assert_eq!((lines.prefix.as_str(), lines.low), ("pcf8574_1.P", 4));

    let labels = physical(&["Channel 0", "Channel 1", "Channel 2", "Channel 3"]);
    assert_eq!(bus_rule(&labels, free).unwrap().prefix, "Channel ");
}

fn refused(input: &[(ChannelRef, String)]) -> (Option<ChannelRef>, BusRefusalReason) {
    let refusal = bus_rule(input, free).unwrap_err();
    (refusal.channel, refusal.reason)
}

#[test]
fn every_broken_rule_names_the_channel_and_the_reason() {
    use BusRefusalReason::{NoNumber, OtherPrefix, Repeat, TooFew, TooWide};
    assert_eq!(
        refused(&physical(&["D1", "D01"])),
        (Some(ChannelRef::Physical(1)), Repeat)
    );
    assert_eq!(
        refused(&physical(&["D0", "D1", "A2"])),
        (Some(ChannelRef::Physical(2)), OtherPrefix)
    );
    assert_eq!(
        refused(&physical(&["CLK", "D1"])),
        (Some(ChannelRef::Physical(0)), NoNumber)
    );
    assert_eq!(
        refused(&physical(&["D0", "D99999999999"])),
        (Some(ChannelRef::Physical(1)), NoNumber)
    );
    assert_eq!(
        refused(&physical(&["D0", "D40"])),
        (Some(ChannelRef::Physical(1)), TooWide)
    );
    assert_eq!(
        refused(&physical(&["D0"])),
        (Some(ChannelRef::Physical(0)), TooFew)
    );
    assert_eq!(refused(&[]), (None, TooFew));
    // A span of exactly 32 bits is allowed.
    assert!(bus_rule(&physical(&["D0", "D31"]), free).is_ok());
    // A physical P4 and a virtual pcf8574_1.P5 have different prefixes.
    let mixed = vec![
        (ChannelRef::Physical(0), "P4".to_owned()),
        (
            ChannelRef::Virtual {
                instance: 1,
                channel: 5,
            },
            "pcf8574_1.P5".to_owned(),
        ),
    ];
    assert_eq!(
        refused(&mixed).1,
        OtherPrefix,
        "physical and virtual never share a prefix"
    );
}

#[test]
fn a_channel_already_in_a_bus_is_refused() {
    let input = physical(&["D0", "D1", "D2"]);
    let refusal = bus_rule(&input, |c| c == ChannelRef::Physical(1)).unwrap_err();
    assert_eq!(
        (refusal.channel, refusal.reason),
        (Some(ChannelRef::Physical(1)), BusRefusalReason::InBus)
    );
}

fn run_names(clicked: u8, shown: &[(ChannelRef, String)], in_bus: &[u8]) -> Vec<String> {
    run_of(ChannelRef::Physical(clicked), shown, |c| {
        in_bus.iter().any(|i| c == ChannelRef::Physical(*i))
    })
    .into_iter()
    .map(|(_, name)| name)
    .collect()
}

#[test]
fn the_run_of_one_lane_is_the_longest_unbroken_one_that_holds_it() {
    let port = physical(&["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "CLK"]);
    assert_eq!(run_names(3, &port, &[]).len(), 8);
    // D4 missing: D3 takes D0 to D3, D6 takes D5 to D7.
    let broken = physical(&["D0", "D1", "D2", "D3", "X", "D5", "D6", "D7"]);
    assert_eq!(run_names(3, &broken, &[]), ["D0", "D1", "D2", "D3"]);
    assert_eq!(run_names(6, &broken, &[]), ["D5", "D6", "D7"]);
    // A channel in a bus breaks the run.
    assert_eq!(run_names(3, &port, &[5]), ["D0", "D1", "D2", "D3", "D4"]);
    // A run stops at 32 bits.
    let wide: Vec<String> = (0..40).map(|n| format!("D{n}")).collect();
    let refs: Vec<&str> = wide.iter().map(String::as_str).collect();
    let run = run_names(35, &physical(&refs), &[]);
    assert_eq!(run.len(), 32);
    assert!(run.contains(&"D35".to_owned()));
    // A channel with no number is alone: the rule then says why.
    assert_eq!(run_names(8, &port, &[]), ["CLK"]);
}
