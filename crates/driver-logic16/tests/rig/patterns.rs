//! Pure checkers of the rig's sixteen-pin patterns (spec 012, task T027): functions over a
//! captured sequence of sample words (bit `c` is channel `c`), the enabled channels, the rate and
//! the step. They need no hardware; their unit tests always run.
//!
//! The Nano's clock is independent of the analyzer's, so a run of equal samples is accepted when
//! its length is within -20 % to +25 % of `step * rate`. The first and the last run of a capture
//! are cut by the start and the end of the capture and are not measured. A 16-bit value is written
//! to three ports one after the other, so a change may show one intermediate value for one sample:
//! runs shorter than two samples are dropped (the rig contract).
#![allow(dead_code)]

/// The runs of equal words: `(value, length)`.
pub fn runs(samples: &[u16]) -> Vec<(u16, usize)> {
    let mut out: Vec<(u16, usize)> = Vec::new();
    for sample in samples {
        match out.last_mut() {
            Some((value, length)) if *value == *sample => *length += 1,
            _ => out.push((*sample, 1)),
        }
    }
    out
}

/// The runs without the intermediate values of a three-port write: runs shorter than two samples
/// are dropped, and neighbours that become equal merge.
pub fn clean_runs(samples: &[u16]) -> Vec<(u16, usize)> {
    let mut out: Vec<(u16, usize)> = Vec::new();
    for (value, length) in runs(samples) {
        if length < 2 {
            continue;
        }
        match out.last_mut() {
            Some((last, total)) if *last == value => *total += length,
            _ => out.push((value, length)),
        }
    }
    out
}

/// The run length a step should give, in samples.
fn expected_run(rate: u64, step_us: u64) -> f64 {
    rate as f64 * step_us as f64 / 1_000_000.0
}

fn check_lengths(runs: &[(u16, usize)], rate: u64, step_us: u64) -> Result<(), String> {
    let expected = expected_run(rate, step_us);
    let (low, high) = (expected * 0.8, expected * 1.25);
    // The first and the last run are cut by the capture.
    let interior = runs.get(1..runs.len().saturating_sub(1)).unwrap_or(&[]);
    for (index, (value, length)) in interior.iter().enumerate() {
        let length = *length as f64;
        if length < low || length > high {
            return Err(format!(
                "run {} (value {value:#06x}) is {length} samples long; expected {expected:.1} \
                 (accepted {low:.1} to {high:.1})",
                index + 1
            ));
        }
    }
    Ok(())
}

fn bits(value: u16) -> String {
    format!("{value:#018b}")
}

fn channels(mask: u16) -> Vec<u8> {
    (0..16).filter(|c| mask >> c & 1 == 1).collect()
}

/// `HOLD16`: every sample equals `expected` restricted to the enabled channels (`mask`); the
/// channels that are not enabled are zero.
pub fn check_hold16(samples: &[u16], expected: u16, mask: u16) -> Result<(), String> {
    if samples.is_empty() {
        return Err("the capture is empty".to_owned());
    }
    let want = expected & mask;
    match samples.iter().position(|s| *s != want) {
        None => Ok(()),
        Some(at) => Err(format!(
            "sample {at} is {} but {} is held on channels {:?} (bits that differ: {})",
            bits(samples[at]),
            bits(want),
            channels(mask),
            bits(samples[at] ^ want)
        )),
    }
}

/// The enabled channel after `channel` in the walk, cyclically.
fn next_enabled(channel: u32, mask: u16) -> u32 {
    (1..=16)
        .map(|k| (channel + k) % 16)
        .find(|c| mask >> c & 1 == 1)
        .unwrap_or(channel)
}

/// `WALK16` seen through the enabled channels `mask`: every value has exactly one bit set, the
/// values follow the walk over the enabled channels in ascending order (the steps on channels that
/// are not enabled read zero and are skipped), every enabled channel is seen, and the runs have the
/// length of the step.
pub fn check_walk16(samples: &[u16], mask: u16, rate: u64, step_us: u64) -> Result<(), String> {
    if samples.is_empty() {
        return Err("the capture is empty".to_owned());
    }
    if mask == 0 {
        return Err("no channel is enabled".to_owned());
    }
    let mut runs = clean_runs(samples);
    if mask != 0xFFFF {
        // The steps of the walk on channels that are not enabled read zero.
        runs.retain(|(value, _)| *value != 0);
    }
    let mut seen = 0_u16;
    for (index, (value, _)) in runs.iter().enumerate() {
        if value.count_ones() != 1 {
            return Err(format!(
                "run {index} has the value {}: not one bit set (a stuck or crossed channel)",
                bits(*value)
            ));
        }
        if value & !mask != 0 {
            return Err(format!(
                "run {index} has the value {}: a channel that is not enabled is high",
                bits(*value)
            ));
        }
        seen |= value;
    }
    for pair in runs.windows(2) {
        let expected = 1_u16 << next_enabled(pair[0].0.trailing_zeros(), mask);
        if pair[1].0 != expected {
            return Err(format!(
                "the walk went from {} to {} instead of {} (a channel is missing or crossed)",
                bits(pair[0].0),
                bits(pair[1].0),
                bits(expected)
            ));
        }
    }
    if seen != mask {
        let missing: Vec<u8> = channels(mask & !seen);
        return Err(format!("channel {missing:?} never seen"));
    }
    // Each remaining run is one step of the walk on one channel.
    check_lengths(&runs, rate, step_us)
}

/// `COUNTER16` on all sixteen channels: consecutive values differ by +1 modulo 65,536, the counter
/// moved at all, and the runs have the length of the step.
pub fn check_counter16(samples: &[u16], rate: u64, step_us: u64) -> Result<(), String> {
    if samples.is_empty() {
        return Err("the capture is empty".to_owned());
    }
    let runs = clean_runs(samples);
    if runs.len() < 3 {
        return Err(format!(
            "the counter took only {} value(s): it does not count (a stuck input or no signal)",
            runs.len()
        ));
    }
    for (index, pair) in runs.windows(2).enumerate() {
        let expected = pair[0].0.wrapping_add(1);
        if pair[1].0 != expected {
            return Err(format!(
                "the counter went from {:#06x} to {:#06x} at run {} instead of {expected:#06x} (a \
                 value was skipped, or a bit is stuck: bits that differ from the expected value are \
                 {})",
                pair[0].0,
                pair[1].0,
                index + 1,
                bits(pair[1].0 ^ expected)
            ));
        }
    }
    check_lengths(&runs, rate, step_us)
}

/// `SQUARE16` seen through `mask`: every enabled channel toggles together (the values are 0 and
/// `mask` in turn), and the runs have the length of the step.
pub fn check_square16(samples: &[u16], mask: u16, rate: u64, step_us: u64) -> Result<(), String> {
    if samples.is_empty() {
        return Err("the capture is empty".to_owned());
    }
    let runs = clean_runs(samples);
    for (index, (value, _)) in runs.iter().enumerate() {
        if *value != 0 && *value != mask {
            let odd = if value.count_ones() * 2 > mask.count_ones() {
                mask & !*value
            } else {
                *value
            };
            return Err(format!(
                "run {index} has the value {}: the channels do not toggle together (bits that are \
                 not at the level of the others: {})",
                bits(*value),
                bits(odd)
            ));
        }
    }
    if runs.len() < 2 {
        return Err("the capture never toggled".to_owned());
    }
    check_lengths(&runs, rate, step_us)
}

/// Parses the answer line of the Nano: `OK`, `ERR`, or the protocol version of `LA-RIG <n>`.
pub fn parse_answer(line: &str) -> Result<Answer, String> {
    let line = line.trim();
    if line == "OK" {
        return Ok(Answer::Ok);
    }
    if line == "ERR" {
        return Ok(Answer::Err);
    }
    if let Some(version) = line.strip_prefix("LA-RIG ") {
        return version
            .parse::<u32>()
            .map(Answer::Greeting)
            .map_err(|_| format!("`{line}` has no version number"));
    }
    Err(format!("`{line}` is not an answer of the rig"))
}

/// What the Nano says.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Err,
    Greeting(u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u64 = 1_000_000;
    const STEP: u64 = 100;

    /// One value per step of `STEP` µs at `RATE`.
    fn steps(values: impl IntoIterator<Item = u16>) -> Vec<u16> {
        values
            .into_iter()
            .flat_map(|v| std::iter::repeat_n(v, 100))
            .collect()
    }

    fn walk(count: usize) -> Vec<u16> {
        steps((0..count).map(|i| 1_u16 << (i % 16)))
    }

    /// What the analyzer stores of `samples` with only the channels of `mask`.
    fn masked(samples: &[u16], mask: u16) -> Vec<u16> {
        samples.iter().map(|s| s & mask).collect()
    }

    #[test]
    fn correct_captures_pass() {
        check_walk16(&walk(50), 0xFFFF, RATE, STEP).unwrap();
        check_counter16(
            &steps(0xFFF0..=0xFFFF)
                .into_iter()
                .chain(steps(0..40))
                .collect::<Vec<_>>(),
            RATE,
            STEP,
        )
        .unwrap();
        check_hold16(&[0xA5C3; 100], 0xA5C3, 0xFFFF).unwrap();
        check_square16(
            &steps((0..20).map(|i| if i % 2 == 0 { 0 } else { 0xFFFF })),
            0xFFFF,
            RATE,
            STEP,
        )
        .unwrap();
        // 20 % short and 25 % long are inside the tolerance.
        let cycle: Vec<u16> = (0..40)
            .zip([100_usize, 80, 125].iter().cycle())
            .flat_map(|(i, n)| std::iter::repeat_n(1_u16 << (i % 16), *n))
            .collect();
        check_walk16(&cycle, 0xFFFF, RATE, STEP).unwrap();
    }

    #[test]
    fn captures_of_some_channels_pass() {
        let full = walk(70);
        for mask in [0x00FF, 0xFF00, 0x5555, 0xAAAA, 0x0007, 0x8001, 0x0100] {
            check_walk16(&masked(&full, mask), mask, RATE, STEP)
                .unwrap_or_else(|m| panic!("mask {mask:#06x}: {m}"));
            check_hold16(&masked(&[0xA5C3; 50], mask), 0xA5C3, mask).unwrap();
            let square = steps((0..20).map(|i| if i % 2 == 0 { 0 } else { 0xFFFF }));
            check_square16(&masked(&square, mask), mask, RATE, STEP).unwrap();
        }
    }

    #[test]
    fn a_missing_channel_is_named() {
        // Channel 5 never goes high: the walk jumps from bit 4 to bit 6.
        let values = (0..40_u32)
            .map(|i| i % 16)
            .filter(|c| *c != 5)
            .map(|c| 1_u16 << c);
        let message = check_walk16(&steps(values), 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains(&bits(0x0010)), "{message}");
        assert!(message.contains(&bits(0x0020)), "{message}");
        // A walk that never reaches channel 15.
        let message =
            check_walk16(&steps((0..15).map(|c| 1_u16 << c)), 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains("[15]"), "{message}");
    }

    #[test]
    fn a_swapped_pair_of_channels_is_found() {
        // Channels 9 and 10 are crossed: the walk goes 8, 10, 9, 11.
        let order = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 9, 11, 12, 13, 14, 15];
        let values = (0..48).map(|i| 1_u16 << order[i % 16]);
        let message = check_walk16(&steps(values), 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains("crossed"), "{message}");
        // The same in a capture of channels 8..15 only.
        let values = (0..48).map(|i| 1_u16 << order[i % 16]);
        let full = steps(values);
        assert!(check_walk16(&masked(&full, 0xFF00), 0xFF00, RATE, STEP).is_err());
    }

    #[test]
    fn a_skipped_counter_value_is_named() {
        let values = (0..50_u16).map(|i| if i < 20 { 0x0100 + i } else { 0x0101 + i });
        let message = check_counter16(&steps(values), RATE, STEP).unwrap_err();
        assert!(message.contains("0x0113 to 0x0115"), "{message}");
    }

    #[test]
    fn a_stuck_bit_is_named() {
        // Bit 12 is stuck high in a walk.
        let values: Vec<u16> = (0..32).map(|i| (1_u16 << (i % 16)) | 0x1000).collect();
        let message = check_walk16(&steps(values), 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains("not one bit set"), "{message}");
        // Bit 11 is stuck low in a hold of 0xFFFF.
        let message = check_hold16(&[0xFFFF, 0xFFFF, 0xF7FF], 0xFFFF, 0xFFFF).unwrap_err();
        assert!(message.contains(&bits(0x0800)), "{message}");
        // Bit 14 is stuck low in a counter that crosses 0x4000.
        let values = (0x3FF0..0x4010_u16).map(|i| i & !0x4000);
        let message = check_counter16(&steps(values), RATE, STEP).unwrap_err();
        assert!(message.contains(&bits(0x4000)), "{message}");
        // One channel does not toggle with the others in a square wave.
        let samples = steps([0x0000, 0xFFFB, 0x0000, 0xFFFB]);
        let message = check_square16(&samples, 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains(&bits(0x0004)), "{message}");
        // A channel that is not enabled is high.
        let message = check_hold16(&[0x0101; 10], 0x0001, 0x00FF).unwrap_err();
        assert!(message.contains(&bits(0x0100)), "{message}");
    }

    #[test]
    fn a_counter_that_does_not_move_fails() {
        let message = check_counter16(&[0xFFFF; 50_000], RATE, STEP).unwrap_err();
        assert!(message.contains("does not count"), "{message}");
    }

    #[test]
    fn runs_twice_as_long_or_too_short_are_rejected() {
        let long: Vec<u16> = (0..40)
            .flat_map(|i| std::iter::repeat_n(1_u16 << (i % 16), 200))
            .collect();
        let message = check_walk16(&long, 0xFFFF, RATE, STEP).unwrap_err();
        assert!(message.contains("200"), "{message}");
        let short: Vec<u16> = (0..40)
            .flat_map(|i| std::iter::repeat_n(1_u16 << (i % 16), 70))
            .collect();
        assert!(check_walk16(&short, 0xFFFF, RATE, STEP).is_err());
        let long: Vec<u16> = (0..40)
            .flat_map(|i| std::iter::repeat_n(1_u16 << (i % 16), 200))
            .collect();
        assert!(check_walk16(&masked(&long, 0x00FF), 0x00FF, RATE, STEP).is_err());
    }

    #[test]
    fn an_intermediate_value_of_one_sample_passes_but_a_real_short_run_does_not() {
        // The values the real rig shows at the borders of the ports.
        let mut samples = steps([0x4000, 0x8000]);
        samples.push(0x8001);
        samples.extend(steps([0x0001, 0x0002, 0x0004, 0x0008, 0x0010, 0x0020]));
        samples.push(0x0000);
        samples.extend(steps([0x0040, 0x0080, 0x0100, 0x0200, 0x0400, 0x0800]));
        samples.push(0x0000);
        samples.extend(steps([0x1000, 0x2000, 0x4000]));
        samples.push(0xC000);
        samples.extend(steps([0x8000, 0x0001]));
        check_walk16(&samples, 0xFFFF, RATE, STEP).unwrap();
        // Forty samples is a run, not an intermediate value.
        let mut samples = steps([0x0010, 0x0020]);
        samples.extend(std::iter::repeat_n(0x0000, 40));
        samples.extend(steps([0x0040, 0x0080, 0x0100, 0x0200]));
        assert!(check_walk16(&samples, 0xFFFF, RATE, STEP).is_err());
    }

    #[test]
    fn an_empty_capture_fails_everywhere() {
        for result in [
            check_walk16(&[], 0xFFFF, RATE, STEP),
            check_counter16(&[], RATE, STEP),
            check_hold16(&[], 0, 0xFFFF),
            check_square16(&[], 0xFFFF, RATE, STEP),
        ] {
            assert_eq!(result.unwrap_err(), "the capture is empty");
        }
    }

    #[test]
    fn the_answers_of_the_nano_are_parsed() {
        assert_eq!(parse_answer("OK\r\n").unwrap(), Answer::Ok);
        assert_eq!(parse_answer("ERR").unwrap(), Answer::Err);
        assert_eq!(parse_answer("LA-RIG 2").unwrap(), Answer::Greeting(2));
        assert_eq!(parse_answer("LA-RIG 1").unwrap(), Answer::Greeting(1));
        assert!(parse_answer("LA-RIG x").is_err());
        assert!(parse_answer("").is_err());
        assert!(parse_answer("garbage \u{0}").is_err());
    }
}
