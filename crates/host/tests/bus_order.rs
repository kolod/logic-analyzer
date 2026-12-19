//! Where buses and their lines are among the lanes (FR-006, FR-007, FR-011, FR-018; research R3).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_host::buses::{BusMode, group_lanes};
use la_host::plan::{BusLinePlan, BusPlan, LaneSlot};
use la_host::presentation::Colour;

/// A bus over physical channels `(bit, channel)`.
fn bus(id: u32, lines: &[(u8, u8)], mode: BusMode, folded: bool) -> BusPlan {
    BusPlan {
        id,
        name: format!("B{id}"),
        short: String::new(),
        missing: Vec::new(),
        lines: lines
            .iter()
            .map(|(bit, channel)| BusLinePlan {
                bit: *bit,
                channel: ChannelRef::Physical(*channel),
            })
            .collect(),
        mode,
        folded,
        colour: Colour::Palette(0),
        height: 0,
        width: 8,
        edge_before: false,
        edge_after: false,
        segments: Vec::new(),
    }
}

/// The order of eight channel lanes (`Channel(n)` shows channel `channels[n]`) and a decoder lane
/// at position 3, grouped.
fn grouped(channels: &[u8], buses: &[BusPlan]) -> Vec<String> {
    let mut order: Vec<LaneSlot> = (0..channels.len()).map(LaneSlot::Channel).collect();
    order.insert(3.min(order.len()), LaneSlot::Decoder(0));
    let channel_of = |slot: LaneSlot| match slot {
        LaneSlot::Channel(n) => channels.get(n).map(|c| ChannelRef::Physical(*c)),
        _ => None,
    };
    group_lanes(order, channel_of, buses)
        .into_iter()
        .map(|slot| match slot {
            LaneSlot::Channel(n) => format!("c{}", channels[n]),
            LaneSlot::Decoder(n) => format!("d{n}"),
            LaneSlot::Virtual(n) => format!("v{n}"),
            LaneSlot::Bus(n) => format!("B{}", buses[n].id),
        })
        .collect()
}

#[test]
fn a_bus_shown_as_lines_is_at_its_bit_0_with_its_lines_after_it_in_bit_order() {
    // Channels 0..8 in order; a bus of channels 2, 4 and 6 (bits 0, 1, 2).
    let channels = [0, 1, 2, 3, 4, 5, 6, 7];
    let bus = bus(1, &[(0, 2), (1, 4), (2, 6)], BusMode::Lines, false);
    assert_eq!(
        grouped(&channels, &[bus]),
        ["c0", "c1", "B1", "c2", "c4", "c6", "d0", "c3", "c5", "c7"]
    );
}

#[test]
fn the_place_follows_bit_0_even_when_it_is_not_the_top_line() {
    // Bit 0 is channel 6, shown after bits 1 and 2.
    let channels = [0, 1, 2, 3, 4, 5, 6, 7];
    let bus = bus(1, &[(0, 6), (1, 1), (2, 2)], BusMode::Lines, false);
    assert_eq!(
        grouped(&channels, &[bus]),
        ["c0", "d0", "c3", "c4", "c5", "B1", "c6", "c1", "c2", "c7"]
    );
}

#[test]
fn folded_or_as_a_value_only_the_bus_is_listed() {
    let channels = [0, 1, 2, 3];
    for (mode, folded) in [
        (BusMode::Lines, true),
        (BusMode::Hex, false),
        (BusMode::Hex, true),
    ] {
        let bus = bus(1, &[(0, 1), (1, 2)], mode, folded);
        assert_eq!(grouped(&channels, &[bus]), ["c0", "B1", "d0", "c3"]);
    }
}

#[test]
fn a_bus_with_bit_0_missing_sits_at_its_lowest_present_line() {
    // Bit 0's channel is not shown (not recorded): bit 1 (channel 5) gives the place.
    let channels = [0, 1, 2, 3, 4, 5, 6, 7];
    let bus = bus(1, &[(0, 9), (1, 5), (2, 6)], BusMode::Lines, false);
    assert_eq!(
        grouped(&channels, &[bus]),
        ["c0", "c1", "c2", "d0", "c3", "c4", "B1", "c5", "c6", "c7"]
    );
    // A bus with no line shown is not listed.
    let gone = self::bus(2, &[(0, 9), (1, 10)], BusMode::Lines, false);
    assert_eq!(grouped(&[0, 1], &[gone]), ["c0", "c1", "d0"]);
}

#[test]
fn two_buses_and_the_other_lanes_keep_their_places() {
    let channels = [0, 1, 2, 3, 4, 5];
    let low = bus(1, &[(0, 0), (1, 1)], BusMode::Hex, false);
    let high = bus(2, &[(0, 4), (1, 5)], BusMode::Lines, false);
    assert_eq!(
        grouped(&channels, &[low, high]),
        ["B1", "c2", "d0", "c3", "B2", "c4", "c5"]
    );
}

#[test]
fn virtual_lines_are_grouped_like_physical_ones() {
    let pin = |channel| ChannelRef::Virtual {
        instance: 3,
        channel,
    };
    let order = vec![
        LaneSlot::Channel(0),
        LaneSlot::Virtual(0),
        LaneSlot::Decoder(0),
        LaneSlot::Virtual(1),
    ];
    let channel_of = |slot: LaneSlot| match slot {
        LaneSlot::Channel(_) => Some(ChannelRef::Physical(0)),
        LaneSlot::Virtual(n) => Some(pin(u8::try_from(n).unwrap())),
        _ => None,
    };
    let mut bus = bus(1, &[], BusMode::Lines, false);
    bus.lines = vec![
        BusLinePlan {
            bit: 0,
            channel: pin(0),
        },
        BusLinePlan {
            bit: 1,
            channel: pin(1),
        },
    ];
    assert_eq!(
        group_lanes(order, channel_of, &[bus]),
        [
            LaneSlot::Channel(0),
            LaneSlot::Bus(0),
            LaneSlot::Virtual(0),
            LaneSlot::Virtual(1),
            LaneSlot::Decoder(0),
        ]
    );
}
