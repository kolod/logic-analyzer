//! Unpacking throughput of the Logic16 clone stream (spec 012, task T039).
//!
//! Dependency-free harness (`harness = false`). Run with
//! `cargo bench -p la-driver-logic16 --bench unpack`; add `-- --write-baseline` to record the
//! current machine in `benches/baseline.json`.
//!
//! The board sends at most 37.5 MB/s (channels × rate ≤ 300 MHz, one bit a sample). The unpacker
//! must keep up with room to spare: the target is twice that, 75 MB/s of stream bytes, for 16
//! channels (16 MHz) and for 3 channels (100 MHz), the two ends of the limit.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::print_stdout
)]

use std::path::PathBuf;
use std::time::Instant;

use la_driver_logic16::unpack::Unpacker;

/// Twice the most the board sends, in MB/s of stream bytes.
const TARGET_MBPS: f64 = 75.0;
/// A result more than this many times slower than the baseline fails the run.
const SLOWDOWN_LIMIT: f64 = 5.0;
/// The size of one transfer at 3 × 100 MHz (the largest buffer of the plan).
const TRANSFER: usize = 375_296;
/// Stream bytes unpacked per case.
const TOTAL: usize = 400_000_000;

struct Case {
    name: String,
    mbps: f64,
}

fn run_case(name: &str, mask: u16, every_bit_set: bool) -> Case {
    // A deterministic stream of random words (half the bits set), or the worst case for the
    // unpacker, whose work follows the set bits: every bit set.
    let mut state = 0x1016_u64;
    let transfer: Vec<u8> = (0..TRANSFER)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            if every_bit_set {
                0xFF
            } else {
                (state >> 33) as u8
            }
        })
        .collect();
    let mut unpacker = Unpacker::new(mask);
    let mut out = Vec::with_capacity(TRANSFER * 8);
    let mut samples = 0_u64;
    let started = Instant::now();
    let mut done = 0;
    while done < TOTAL {
        out.clear();
        samples += unpacker.push(&transfer, &mut out).unwrap() as u64;
        done += TRANSFER;
    }
    let seconds = started.elapsed().as_secs_f64();
    let mbps = done as f64 / seconds / 1e6;
    println!(
        "{name:<10} {mbps:>8.1} MB/s of stream ({:.1} MS/s, {samples} samples in {seconds:.2} s)",
        samples as f64 / seconds / 1e6
    );
    Case {
        name: name.to_owned(),
        mbps,
    }
}

/// Reads `"<name>": {"mbps": X` from a baseline without a JSON parser.
fn baseline_mbps(text: &str, name: &str) -> Option<f64> {
    let at = text.find(&format!("\"{name}\""))?;
    let rest = &text[at..];
    let key = rest.find("\"mbps\":")?;
    let number: String = rest[key + "\"mbps\":".len()..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    number.parse().ok()
}

fn machine() -> String {
    let cpu = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".to_owned());
    let cores = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    format!(
        "{{\"os\":\"{}\",\"arch\":\"{}\",\"cpu\":\"{cpu}\",\"cores\":{cores}}}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn main() {
    let write_baseline = std::env::args().any(|a| a == "--write-baseline");
    let cases = [
        run_case("16ch", 0xFFFF, false),
        run_case("3ch", 0x0007, false),
        run_case("16ch_ones", 0xFFFF, true),
        run_case("3ch_ones", 0x0007, true),
    ];
    let rows: Vec<String> = cases
        .iter()
        .map(|c| format!("    \"{}\": {{\"mbps\": {:.1}}}", c.name, c.mbps))
        .collect();
    let section = format!("\"unpack\": {{\n{}\n  }}", rows.join(",\n"));
    // The workspace target directory (a bench runs in the crate directory), so CI finds the file.
    let dir: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "target",
        "la-driver-logic16-bench",
    ]
    .iter()
    .collect();
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join("unpack.json"), format!("{{\n  {section}\n}}\n")).unwrap();
    println!("wrote {}", dir.join("unpack.json").display());

    let baseline_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("benches")
        .join("baseline.json");
    let existing = std::fs::read_to_string(&baseline_path).unwrap_or_default();
    if write_baseline {
        std::fs::write(
            &baseline_path,
            format!("{{\n  \"machine\": {},\n  {section}\n}}\n", machine()),
        )
        .unwrap();
        println!("baseline written to {}", baseline_path.display());
    }

    let mut failed = false;
    for c in &cases {
        println!("{:<10} {:.1} MB/s (target {TARGET_MBPS})", c.name, c.mbps);
        if c.mbps < TARGET_MBPS {
            println!(
                "FAIL: {} unpacks below twice the stream of the board",
                c.name
            );
            failed = true;
        }
        if !write_baseline {
            if let Some(base) = baseline_mbps(&existing, &c.name) {
                let ratio = base / c.mbps;
                println!("{:<10} {ratio:.2}x slower than baseline", c.name);
                if ratio > SLOWDOWN_LIMIT {
                    println!("FAIL: {} is {ratio:.1}x slower than the baseline", c.name);
                    failed = true;
                }
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
