//! References to the channels a signal role reads: physical, constant or virtual
//! (`specs/027-virtual-channels/contracts/decoder-api-2.0.md`).
//!
//! A setup refers to a channel by a [`ChannelRef`], which survives renaming a physical channel or
//! a decoder instance. The identifier shown to the user is computed from it: the name of a
//! physical channel, `0` or `1` for a constant, `{decoder}_{n}.{channel}` for a virtual one.

use crate::setup::InstanceId;

/// The channel a signal role (or a line of a bus) reads.
///
/// Ordered physical first, then the constants, then the virtual channels, each by its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRef {
    /// A channel of the capture, by its index.
    Physical(u8),
    /// A level that never changes: `false` is the constant `0`, `true` the constant `1`.
    Constant(bool),
    /// Channel `channel` of the virtual channels that instance `instance` publishes.
    Virtual {
        /// The instance that publishes the channel.
        instance: InstanceId,
        /// The index of the channel in that decoder's `virtual_channels`.
        channel: u8,
    },
}

impl ChannelRef {
    /// The index of a physical channel.
    #[must_use]
    pub fn physical(self) -> Option<u8> {
        match self {
            Self::Physical(index) => Some(index),
            _ => None,
        }
    }

    /// The instance that publishes a virtual channel.
    #[must_use]
    pub fn instance(self) -> Option<InstanceId> {
        match self {
            Self::Virtual { instance, .. } => Some(instance),
            _ => None,
        }
    }

    /// Whether a physical reference lies below the capture's `channels`; the other kinds are
    /// checked against the instances, not the capture.
    #[must_use]
    pub fn fits(self, channels: u8) -> bool {
        match self {
            Self::Physical(index) => index < channels,
            Self::Constant(_) | Self::Virtual { .. } => true,
        }
    }

    /// The identifier shown for this channel. `physical` gives the name of a physical channel
    /// (or its default label); `virtual_channel` gives, for an instance and a channel index, the
    /// decoder id, the instance's ordinal and the channel's name. `None` when a virtual reference
    /// names an instance or channel that `virtual_channel` does not know.
    #[must_use]
    pub fn identifier<'a>(
        self,
        physical: &dyn Fn(u8) -> String,
        virtual_channel: &dyn Fn(InstanceId, u8) -> Option<(&'a str, u32, &'a str)>,
    ) -> Option<String> {
        match self {
            Self::Physical(index) => Some(physical(index)),
            Self::Constant(high) => Some(constant_identifier(high).to_owned()),
            Self::Virtual { instance, channel } => virtual_channel(instance, channel)
                .map(|(decoder, ordinal, name)| virtual_identifier(decoder, ordinal, name)),
        }
    }
}

/// The identifier of a constant channel: `0` or `1`.
#[must_use]
pub fn constant_identifier(high: bool) -> &'static str {
    if high { "1" } else { "0" }
}

/// The prefix of the identifiers of an instance's virtual channels: `{decoder}_{ordinal}`.
#[must_use]
pub fn virtual_prefix(decoder: &str, ordinal: u32) -> String {
    format!("{decoder}_{ordinal}")
}

/// The identifier of a virtual channel: `{decoder}_{ordinal}.{channel}`, e.g. `pcf8574_1.P0`.
#[must_use]
pub fn virtual_identifier(decoder: &str, ordinal: u32, channel: &str) -> String {
    format!("{}.{channel}", virtual_prefix(decoder, ordinal))
}
