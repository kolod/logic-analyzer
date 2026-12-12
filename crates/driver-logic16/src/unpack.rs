//! Turning the packed stream of the board into sample words.
//!
//! The stream is 16-bit little-endian words. The enabled channels take turns in ascending order,
//! one word each; a word is 16 consecutive samples of its channel, bit 15 first. A round (one word
//! per enabled channel) is therefore 16 samples of every enabled channel. A round may be split
//! across transfers; the unpacker keeps the part it has.

use la_core::Error;
use la_devices::error as device_error;

/// Samples in one word of the stream.
const SAMPLES_PER_WORD: u32 = 16;

/// The state of the unpacking of one capture.
#[derive(Debug, Clone)]
pub struct Unpacker {
    /// The enabled channels in ascending order.
    channels: Vec<u8>,
    /// The words of the current round received so far (fewer than `channels.len()`).
    round: Vec<u16>,
}

impl Unpacker {
    /// An unpacker for the channels in `enabled_mask` (bit `c` = channel `c`).
    #[must_use]
    pub fn new(enabled_mask: u16) -> Self {
        let channels: Vec<u8> = (0..16_u8)
            .filter(|c| enabled_mask.checked_shr(u32::from(*c)).unwrap_or(0) & 1 == 1)
            .collect();
        let round = Vec::with_capacity(channels.len());
        Self { channels, round }
    }

    /// Unpacks the bytes of one completed transfer and appends the sample words (bit `c` =
    /// channel `c`, the bits of disabled channels zero) to `out`. Returns how many were appended.
    ///
    /// # Errors
    ///
    /// `device.transport` for a transfer of odd length (the board sends whole words); nothing is
    /// appended then.
    pub fn push(&mut self, bytes: &[u8], out: &mut Vec<u32>) -> Result<usize, Error> {
        if bytes.len() % 2 != 0 {
            return Err(device_error::transport(format!(
                "a transfer of the stream has {} bytes, an odd number",
                bytes.len()
            )));
        }
        if self.channels.is_empty() {
            return Ok(0);
        }
        let before = out.len();
        for pair in bytes.chunks_exact(2) {
            let word = match pair {
                [low, high] => u16::from_le_bytes([*low, *high]),
                _ => continue,
            };
            self.round.push(word);
            if self.round.len() == self.channels.len() {
                self.emit_round(out);
                self.round.clear();
            }
        }
        Ok(out.len().saturating_sub(before))
    }

    /// Appends the 16 samples of the complete round: sixteen zero samples, then every set bit of
    /// every word is set in its sample (bit 15 of a word is the first sample). The work follows
    /// the set bits, not channels × samples.
    fn emit_round(&self, out: &mut Vec<u32>) {
        let base = out.len();
        out.resize(base.saturating_add(SAMPLES_PER_WORD as usize), 0);
        let Some(samples) = out.get_mut(base..) else {
            return;
        };
        for (channel, word) in self.channels.iter().zip(&self.round) {
            let bit = 1_u32.checked_shl(u32::from(*channel)).unwrap_or(0);
            let mut rest = *word;
            while rest != 0 {
                let position = (SAMPLES_PER_WORD - 1).saturating_sub(rest.trailing_zeros());
                if let Some(sample) = usize::try_from(position)
                    .ok()
                    .and_then(|k| samples.get_mut(k))
                {
                    *sample |= bit;
                }
                // Clear the lowest set bit.
                rest &= rest.wrapping_sub(1);
            }
        }
    }
}
