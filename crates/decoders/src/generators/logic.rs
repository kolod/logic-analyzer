//! The generator of the Logic expressions decoder: random levels on the input lines no other generator
//! drives (`specs/030-logic-expressions/research.md` R9, `contracts/logic-decoder.md` "Generator").
//!
//! Each line it claims is a random walk: from a seed of the instance and the channel, the line holds its level
//! for [`MIN_HOLD`] to [`MAX_HOLD`] samples, drawn uniformly, then toggles; the first level is drawn too. A line
//! on a virtual channel or a constant is not driven, and neither is a channel another generator claims.

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use crate::ChannelRef;
use crate::decoders::logic::DESCRIPTOR;
use crate::setup::Setup;

/// The fewest samples a line holds its level.
pub const MIN_HOLD: u64 = 16;
/// The most samples a line holds its level.
pub const MAX_HOLD: u64 = 4096;

/// The physical channels (below 32) of the free inputs of `setup`, as a bit mask.
#[must_use]
pub fn input_channels(setup: &Setup) -> u32 {
    setup
        .channels
        .iter()
        .filter(|(role, _)| DESCRIPTOR.free_line(role).is_some())
        .filter_map(|(_, channel)| match channel {
            ChannelRef::Physical(c) => 1_u32.checked_shl(u32::from(*c)),
            _ => None,
        })
        .fold(0, |mask, bit| mask | bit)
}

/// The claim for `setup`: the physical channels of its inputs that are not in `taken` (the channels the other
/// generators claim, registered before this one). `None` when none is left.
#[must_use]
pub fn claim(setup: &Setup, taken: u32) -> Option<Claim> {
    let channels = input_channels(setup) & !taken;
    if channels == 0 {
        return None;
    }
    let instance = setup.instance;
    Some(Claim {
        channels,
        make: Arc::new(move |seed, _sample_rate_hz| {
            Some(
                Box::new(Walks::new(channels, instance_seed(seed, instance)))
                    as Box<dyn SignalSource>,
            )
        }),
    })
}

/// The random walk of one line.
struct Walk {
    bit: u32,
    state: u64,
    high: bool,
    /// The first position of the next level.
    until: u64,
}

impl Walk {
    fn new(channel: u8, seed: u64) -> Self {
        let mut walk = Self {
            bit: 1_u32.checked_shl(u32::from(channel)).unwrap_or(0),
            state: mix(seed ^ mix(u64::from(channel).wrapping_add(1))),
            high: false,
            until: 0,
        };
        walk.high = walk.next() & 1 == 1;
        walk.until = walk.hold();
        walk
    }

    fn next(&mut self) -> u64 {
        self.state = mix(self.state);
        self.state
    }

    /// A hold, [`MIN_HOLD`] to [`MAX_HOLD`] samples.
    fn hold(&mut self) -> u64 {
        let span = MAX_HOLD.saturating_sub(MIN_HOLD).saturating_add(1);
        MIN_HOLD.saturating_add(self.next().checked_rem(span).unwrap_or(0))
    }

    /// The level at `position`; positions come in increasing order.
    fn at(&mut self, position: u64) -> bool {
        while position >= self.until {
            self.high = !self.high;
            let hold = self.hold();
            self.until = self.until.saturating_add(hold);
        }
        self.high
    }
}

/// The random walks of the claimed lines.
struct Walks {
    lines: Vec<Walk>,
}

impl Walks {
    fn new(channels: u32, seed: u64) -> Self {
        let lines = (0..32_u8)
            .filter(|c| channels & 1_u32.wrapping_shl(u32::from(*c)) != 0)
            .map(|c| Walk::new(c, seed))
            .collect();
        Self { lines }
    }
}

impl SignalSource for Walks {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        for (position, word) in (start..).zip(out.iter_mut()) {
            *word = self.lines.iter_mut().fold(
                0,
                |w, line| if line.at(position) { w | line.bit } else { w },
            );
        }
    }
}
