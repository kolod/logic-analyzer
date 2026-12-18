//! The I2C generator gives the same samples after its frame drawing became `I2cFramer`
//! (`specs/027-virtual-channels`, task T066): a hash of the samples of several seeds and settings,
//! taken from the code before the change.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing
)]

use la_decoders::ChannelRef;
use la_decoders::generators::i2c;
use la_decoders::setup::Setup;
use la_devices::SignalSource;

/// FNV-1a over the sample words.
fn hash(words: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for word in words {
        for byte in word.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

fn setup(options: &[(&str, i64)]) -> Setup {
    let mut setup = Setup::new(3, "i2c");
    setup.channels.insert("scl".into(), ChannelRef::Physical(2));
    setup.channels.insert("sda".into(), ChannelRef::Physical(5));
    for (key, value) in options {
        setup.generator.insert((*key).to_owned(), *value);
    }
    setup
}

/// The hash of the first 300 000 samples, asked for in uneven pieces.
fn samples(options: &[(&str, i64)], seed: u64) -> u64 {
    let mut source = i2c::source(&setup(options), seed).unwrap();
    let mut words = vec![0_u32; 300_000];
    let mut at = 0;
    for piece in [1_usize, 17, 4_096, 65_536].iter().cycle() {
        if at >= words.len() {
            break;
        }
        let end = (at + piece).min(words.len());
        source.fill(at as u64, &mut words[at..end]);
        at = end;
    }
    hash(&words)
}

const SETTINGS: [&[(&str, i64)]; 6] = [
    &[],
    &[("errors", 1), ("error_rate", 2)],
    &[("startup", 1)],
    &[("ten_bit", 1)],
    &[("max_bytes", 6), ("errors", 1)],
    &[
        ("ten_bit", 1),
        ("errors", 1),
        ("error_rate", 3),
        ("startup", 1),
        ("max_bytes", 1),
    ],
];

const SEEDS: [u64; 4] = [0, 1, 42, 0xDEAD_BEEF];

/// Taken from the generator before `I2cFramer` (commit b9ff618), by settings then seed.
const EXPECTED: [[u64; 4]; 6] = [
    [
        0x300e_59d1_7012_e725,
        0x95f7_04ec_7e7c_a425,
        0xccfa_c2e5_6a9a_c725,
        0x65a3_603a_6ccf_8725,
    ],
    [
        0x2d59_4723_2f02_9425,
        0x05af_eed0_ff2f_c225,
        0x473b_4bfd_eeb9_e125,
        0x3b84_d086_fb43_c625,
    ],
    [
        0xef19_5b01_6934_b325,
        0x09a0_4418_09bc_b761,
        0x3bdf_79c2_fd2c_f725,
        0xda89_afab_6e75_eb25,
    ],
    [
        0x6933_f422_2650_0325,
        0x44c0_169e_762c_7025,
        0x3153_4637_e956_3125,
        0x6101_5970_17a0_1225,
    ],
    [
        0x908b_245c_7eec_3b25,
        0x710d_6316_970c_7025,
        0xd5db_aa2e_97b4_0e25,
        0xec5a_9d3a_5914_0125,
    ],
    [
        0x8dea_8c15_4d56_8d25,
        0xe51d_02b1_299b_1161,
        0xdb18_6221_40da_8625,
        0x8b4c_c303_312c_d825,
    ],
];

#[test]
fn the_samples_are_those_of_the_generator_before_the_framer() {
    let mut found = Vec::new();
    for settings in SETTINGS {
        found.push(SEEDS.map(|seed| samples(settings, seed)));
    }
    let found: [[u64; 4]; 6] = found.try_into().unwrap();
    assert_eq!(found, EXPECTED, "{found:#018x?}");
}
