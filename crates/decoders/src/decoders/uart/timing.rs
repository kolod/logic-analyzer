//! The exact instants of a UART frame (`specs/020-uart-decoder/research.md`, R2).
//!
//! The baud rate seldom divides the sample rate (115200 at 1 MHz is 8.68 samples to a bit), so the bit
//! times are never rounded to whole samples: every instant is worked out from the start edge, the baud
//! rate and the sample rate in 128-bit integers, in **half bits** so that a middle of a bit and one and
//! a half stop bits are whole numbers. Nothing here can overflow or divide by zero.

/// The least number of samples to a bit at which a frame is read (research R3).
pub const MIN_SAMPLES_PER_BIT: u64 = 3;

/// The baud rate and the sample rate of a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    rate: u64,
    baud: u64,
}

impl Timing {
    /// The timing for a sample rate and a baud rate; `None` when the baud rate is 0 or the sample rate
    /// leaves fewer than [`MIN_SAMPLES_PER_BIT`] samples to a bit.
    #[must_use]
    pub fn new(sample_rate_hz: u64, baud: u64) -> Option<Self> {
        if baud == 0 || sample_rate_hz < baud.saturating_mul(MIN_SAMPLES_PER_BIT) {
            return None;
        }
        Some(Self {
            rate: sample_rate_hz,
            baud,
        })
    }

    /// How many samples after the start edge `half_bits` half bits end: `half_bits · R / (2 · B)`,
    /// rounded down.
    #[must_use]
    pub fn offset(&self, half_bits: u64) -> u64 {
        let wide = u128::from(half_bits)
            .saturating_mul(u128::from(self.rate))
            .checked_div(u128::from(self.baud).saturating_mul(2))
            .unwrap_or(0);
        u64::try_from(wide).unwrap_or(u64::MAX)
    }

    /// The sample at which bit `n` of a frame whose start edge is `edge` is read: the middle of the
    /// bit (the start bit is bit 0).
    #[must_use]
    pub fn bit_instant(&self, edge: u64, n: u64) -> u64 {
        edge.saturating_add(self.offset(n.saturating_mul(2).saturating_add(1)))
    }

    /// The sample at which a frame of `half_bits` half bits ends (the first sample after it).
    #[must_use]
    pub fn frame_end(&self, edge: u64, half_bits: u64) -> u64 {
        edge.saturating_add(self.offset(half_bits))
    }

    /// The least time the line must have been idle before a start edge is accepted: one bit time,
    /// rounded down (so that frames sent back to back, whose stop bit is one bit long, are accepted).
    #[must_use]
    pub fn idle_needed(&self) -> u64 {
        self.offset(2)
    }
}
