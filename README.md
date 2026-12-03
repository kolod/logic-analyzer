# Logic Analyzer

A logic analyzer application written in Rust, functionally comparable to PulseView.
The main goal is a program that is stable: it does not crash and does not lose data.

**Status**: early development. The foundation (workspace, CI, error model, logging,
worker panic containment) and the signal storage core (`la-storage`: transition-based
storage, fast viewport queries, bounded memory, gaps), the device layer
(`la-devices`: device abstraction, background acquisition into the store, failure handling
that keeps captured data, an always-available seeded virtual device, and a hardware-free
test harness), the session file format (`la-session`: atomic, checksummed save and fuzzed, bounded load of
a capture with its description), the localization foundation (`la-i18n`: six languages, error
messages, plurals, locale formatting, a translation parity check) and the application itself
(`la-host`: the host API, frame plan, markers, settings and unsaved-data protection; `la-app`: the
window, signal view, markers, channels, saving and opening, settings and six languages) and the
decoder framework (`la-decoders`: decoders as resumable state machines run in the background, an
indexed annotation store, lanes and overlays on the signals, stacking, fault isolation, a generator
for the virtual device and the sample decoder "Clocked bits") exist so far. You can run the application and try it with the simulated device, or with the
[WeAct LogicAnalyzer V1](docs/drivers/weact.md) (8 channels, up to 24 MHz); other hardware drivers
arrive in later features. See the [user guide](docs/user-guide.md), the
[host API](docs/host-api.md), the [decoder API](docs/decoder-api.md) and [roadmap.md](roadmap.md).

Supported operating systems: Windows 10/11 and Debian 13.

## Building and testing

Requirements:

- [`rustup`](https://rustup.rs). The repository pins the development toolchain in
  `rust-toolchain.toml`; `rustup` installs it automatically on first use.
- The minimum supported Rust version (MSRV) is **1.85** (see `rust-version` in
  `Cargo.toml`). CI builds and tests with it.
- Debian 13: `sudo apt install build-essential git curl`, then install `rustup`.
- Windows 10/11: the Visual Studio Build Tools ("Desktop development with C++"), then
  install `rustup`.

```text
cargo build --workspace
cargo test --workspace
cargo run -p la-app
```

`cargo run -p la-app` uses the `dev` profile, which is not optimized: drawing a busy capture is many times
slower than in the application you ship. To try the application at its real speed, or to judge how smooth
zooming and panning are, run the release build:

```text
cargo run --release -p la-app
```

The first release build takes a few minutes; the program is `target/release/logic-analyzer` (`.exe` on Windows)
and can be started directly afterwards. To see how long the frames take, set `LA_FRAME_STATS=1`
(`$env:LA_FRAME_STATS = "1"` in PowerShell): every five seconds the median, the 95th percentile and the
maximum of the stages of a frame (plan, draw, overlay, view) are written to the log, never with signal data. While
you drag the view three more lines say how well the picture follows the pointer: `drag_age` (microseconds from the
pointer move the picture shows to the start of drawing it), `drag_behind` (how much older that move is than the newest
one) and `drag_offset` (the pixels between the pointer and the place of the point you grabbed).

```text
LA_FRAME_STATS=1 cargo run --release -p la-app
```

By default frames are drawn without waiting for the display, so that the hover line follows the pointer closely; on
Windows the newest picture is shown at the next refresh (`ICED_PRESENT_MODE=mailbox`, set by the program unless you
have set that variable yourself: `fifo`, `vsync`, `immediate` and the others of the toolkit are accepted). On
Windows that cut the lag of a drag from about 100 ms to about 20 ms. Set `LA_VSYNC=1` to wait for the display instead
(even frames at the refresh rate) and compare how smooth zooming and dragging feel and what `drag_offset` says.

To measure what you actually see (how far the picture is behind the pointer, including what the graphics card and the
display add), `scripts/frame-trace` records the screen while the mouse drags the view over generated data at several
zooms and speeds and reads the video: see its [README](scripts/frame-trace/README.md).

Checks that CI enforces on both operating systems:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo deny --all-features check
```

`cargo deny` is not part of the Rust toolchain: install it once with `cargo install cargo-deny --locked`. It checks the
dependencies against the RustSec advisories, the licence list, the banned crates and the allowed sources (`deny.toml`),
and it also fails on a dependency that has been yanked from crates.io; the fix for that is `cargo update -p <crate>`.

See [CONTRIBUTING.md](CONTRIBUTING.md) for conventions (English-only documentation,
Conventional Commits, branch naming) and the project constitution in
[.specify/memory/constitution.md](.specify/memory/constitution.md).

## License

GPL-3.0, see [LICENSE](LICENSE).
