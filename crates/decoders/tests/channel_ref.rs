//! `ChannelRef`: ordering, equality and the identifier helpers (`specs/027-virtual-channels`,
//! contracts/decoder-api-2.0.md, task T009).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeSet;

use la_decoders::ChannelRef;
use la_decoders::channel_ref::{constant_identifier, virtual_identifier, virtual_prefix};

#[test]
fn references_are_ordered_physical_then_constant_then_virtual() {
    let set: BTreeSet<ChannelRef> = [
        ChannelRef::Virtual {
            instance: 2,
            channel: 0,
        },
        ChannelRef::Constant(true),
        ChannelRef::Physical(3),
        ChannelRef::Virtual {
            instance: 1,
            channel: 7,
        },
        ChannelRef::Constant(false),
        ChannelRef::Physical(0),
    ]
    .into_iter()
    .collect();
    let ordered: Vec<ChannelRef> = set.into_iter().collect();
    assert_eq!(
        ordered,
        vec![
            ChannelRef::Physical(0),
            ChannelRef::Physical(3),
            ChannelRef::Constant(false),
            ChannelRef::Constant(true),
            ChannelRef::Virtual {
                instance: 1,
                channel: 7
            },
            ChannelRef::Virtual {
                instance: 2,
                channel: 0
            },
        ]
    );
}

#[test]
fn equality_is_by_kind_and_value() {
    assert_eq!(ChannelRef::Physical(1), ChannelRef::Physical(1));
    assert_ne!(ChannelRef::Physical(0), ChannelRef::Constant(false));
    assert_ne!(ChannelRef::Physical(1), ChannelRef::Constant(true));
    assert_ne!(
        ChannelRef::Virtual {
            instance: 1,
            channel: 0
        },
        ChannelRef::Virtual {
            instance: 1,
            channel: 1
        }
    );
}

#[test]
fn the_identifiers_of_virtual_and_constant_channels() {
    assert_eq!(virtual_prefix("pcf8574", 1), "pcf8574_1");
    assert_eq!(virtual_identifier("pcf8574", 1, "P0"), "pcf8574_1.P0");
    assert_eq!(virtual_identifier("pcf8574", 12, "P7"), "pcf8574_12.P7");
    assert_eq!(constant_identifier(false), "0");
    assert_eq!(constant_identifier(true), "1");
}

#[test]
fn the_identifier_of_any_reference() {
    let physical = |index: u8| format!("CH{index}");
    let virtual_channel = |instance: u32, channel: u8| match instance {
        5 => Some(("pcf8574", 2, ["P0", "P1"][usize::from(channel)])),
        _ => None,
    };
    assert_eq!(
        ChannelRef::Physical(3).identifier(&physical, &virtual_channel),
        Some("CH3".to_owned())
    );
    assert_eq!(
        ChannelRef::Constant(true).identifier(&physical, &virtual_channel),
        Some("1".to_owned())
    );
    assert_eq!(
        ChannelRef::Virtual {
            instance: 5,
            channel: 1
        }
        .identifier(&physical, &virtual_channel),
        Some("pcf8574_2.P1".to_owned())
    );
    assert_eq!(
        ChannelRef::Virtual {
            instance: 9,
            channel: 0
        }
        .identifier(&physical, &virtual_channel),
        None
    );
}

#[test]
fn physical_bounds() {
    assert!(ChannelRef::Physical(15).fits(16));
    assert!(!ChannelRef::Physical(16).fits(16));
    assert!(ChannelRef::Constant(false).fits(0));
    assert!(
        ChannelRef::Virtual {
            instance: 1,
            channel: 31
        }
        .fits(1)
    );
    assert_eq!(ChannelRef::Physical(4).physical(), Some(4));
    assert_eq!(ChannelRef::Constant(true).physical(), None);
    assert_eq!(
        ChannelRef::Virtual {
            instance: 3,
            channel: 1
        }
        .instance(),
        Some(3)
    );
    assert_eq!(ChannelRef::Physical(4).instance(), None);
}
