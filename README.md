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
[WeAct LogicAnalyzer V1](docs/drivers/weact.md) (8 channels, up to 24 MHz) or the
[mcupro Logic16 clone](docs/drivers/logic16.md) (16 channels, up to 100 MHz, channels × rate up to 300 MHz); other hardware drivers
arrive in later features. See the [user guide](docs/user-guide.md), the
[host API](docs/host-api.md), the [decoder API](docs/decoder-api.md) and [roadmap.md](roadmap.md).

Supported operating systems: Windows 10/11 and Debian 13.

## Downloading

The released files are on the [releases page](https://github.com/kolod/logic-analyzer/releases). Each release has:

| File | For |
|---|---|
| `logic-analyzer-setup-<version>.exe` | Windows 10 and 11, 64-bit |
| `logic-analyzer_<version>_amd64.deb` | Debian 13, `amd64` |
| `<file>.sha256` | the SHA-256 checksum of the file of the same name |

Each file is built and checked by the project's automation from the commit the release names. The files are not signed;
to make sure a download is complete and unchanged, compare it with its checksum file:

```text
# Debian (prints "OK")
sha256sum -c logic-analyzer_<version>_amd64.deb.sha256

# Windows PowerShell (prints True)
(Get-FileHash .\logic-analyzer-setup-<version>.exe).Hash -eq (Get-Content .\logic-analyzer-setup-<version>.exe.sha256).Split(' ')[0]
```

A version with a suffix (`-rc.1`, `-beta.1`) is a pre-release, for testing.

## Installing on Windows

Windows 10 and 11 (64-bit) have an installer, `logic-analyzer-setup-<version>.exe`. Run it and press Next: it
installs for your own account, so it does not ask for administrator rights, puts the program in
`%LOCALAPPDATA%\Programs\Logic Analyzer`, adds **Logic Analyzer** to the Start menu (a desktop shortcut is offered, off by
default), lists it under **Installed apps** and makes `.lasession` files open with it: they show with their own icon, a
double click opens the file in a tab of the program (in the window that is already open, if there is one), and **Open
with** lists it. Its own pages are in the language of the system when that is one of English, German, French, Spanish,
Japanese or Ukrainian, and in English otherwise.

- **Upgrading**: run the installer of a newer version, or of the same one to repair; it replaces the program in place and
  keeps your settings. Close the program first: if it is running, the installer lists it and asks you to close it, and a
  silent installation stops without changing anything. An older installer over a newer version asks before it goes on.
- **Removing**: **Installed apps** → Logic Analyzer → Uninstall. The `.lasession` association is removed too. Your
  settings, logs, captures and session files are not deleted (they are outside the program folder, see the [user guide](docs/user-guide.md)).
- **Silent installation**: `logic-analyzer-setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER
  /DIR="<folder>" /LOG="<file>"`; the exit codes are in
  [the installer contract](specs/022-windows-installer/contracts/installer-cli.md).
- **The installer is not signed**, so Windows SmartScreen may warn the first time: choose *More info* → *Run anyway*.
- **A device needs its driver**: the installer does not install USB drivers. The WeAct LogicAnalyzer V1 and the mcupro Logic16
  clone need WinUSB, installed once with Zadig; the steps are in [docs/drivers/weact.md](docs/drivers/weact.md) and
  [docs/drivers/logic16.md](docs/drivers/logic16.md). The simulated device needs
  nothing.

## Installing on Debian

Debian 13 on `amd64` has a package, `logic-analyzer_<version>_amd64.deb`. Install it with one command; `apt` fetches
the libraries it needs and asks nothing:

```text
sudo apt install ./logic-analyzer_<version>_amd64.deb
```

**Logic Analyzer** then appears in the applications menu with its icon, and `logic-analyzer` starts it from a terminal
(`logic-analyzer FILE…` opens session files, each in a tab of its own). `.lasession` files show as Logic Analyzer
sessions with their icon and open with the program by a double click, in the window that is already open if there is
one.
The package also installs the access rules for the WeAct LogicAnalyzer V1 and the mcupro Logic16 clone, so the user who
is logged in opens the board
without `sudo`; if the board was already plugged in, unplug it and plug it in once more.

- **Upgrading and reinstalling**: install the newer file (or the same one again) the same way; it replaces the program
  in place and keeps one entry in `dpkg -l logic-analyzer`.
- **Removing**: `sudo apt remove logic-analyzer` (or `purge`) removes the program, the menu entry, the file type and the rule. Your
  settings, logs, captures and session files are in your home folder and are not touched (see the
  [user guide](docs/user-guide.md)).
- **Other systems**: the package is for Debian 13 only. On Debian 12 or Ubuntu 24.04 `apt` refuses it and names the
  libraries that are too old; on another architecture it refuses it outright. Build from source there.
- **The package is not signed and not in an apt repository**; it is a file you download and install.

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

### Building the installer (Windows)

The installer is made with [Inno Setup](https://jrsoftware.org/isinfo.php) 6 or 7 (`winget install JRSoftware.InnoSetup`)
from `installer/logic-analyzer.iss`. The version and the executable are given on the command line, so nothing is typed
twice; the version is the one of the `la-app` crate:

```text
cargo build --release -p la-app
iscc /DAppVersion=<version> /DSourceExe=target\release\logic-analyzer.exe installer\logic-analyzer.iss
```

The result is `target\installer-out\logic-analyzer-setup-<version>.exe` (about 6 MB; `target` is not committed).
`ISCC.exe` is in the Inno Setup folder (`C:\Program Files\Inno Setup 7`) and is not on the `PATH` by default.

To check the whole path in under a minute, run the check script (needs a Windows desktop session):

```text
pwsh scripts/check-installer.ps1
```

It makes a quick build (`--profile quick`, in `target/installer`, so a running program does not lock it), packs it as
a *test product* that Windows treats as another program than the real one (so your own installation is never touched),
installs it silently into a temporary folder with a space and a non-Latin letter in its name, installs it again over
the first, starts the installed program, waits for its window, and uninstalls. It prints one line per step with its
time and ends with `PASS` or `FAIL (step <name>)`; the exit code is 0, or 10 to 16 for the first failed step
(prerequisites, build, pack, install, reinstall, start, uninstall), and it never waits for input. Switches:
`-Release` (the release profile), `-NoBuild` (reuse the last build), `-InstallerOnly` (stop after the installer is made),
`-NoReinstall`, `-NoClose` (leave the started program running; this also skips the uninstall), `-NoUninstall` (alias `-Keep`; leave the test installation and print how to remove it), `-Iscc <path>`, `-WorkDir <path>`. The
logs of every step are in the folder it names at the end. On the development machine the whole check takes about 45
seconds from a clean build folder and about 10 seconds with a warm build. The contract is in
[specs/022-windows-installer/contracts/check-script.md](specs/022-windows-installer/contracts/check-script.md).

### Building the Debian package

The package is made by `scripts/build-deb.sh` and checked by `scripts/check-package.sh`; both are `bash` scripts for
Debian 13. On any other machine with Docker (or Podman) they run the build in a `debian:trixie` container (a builder
image is made once; two named volumes, `la-package-cargo` and `la-package-target`, keep the build warm), so a developer
on Windows needs only Docker Desktop and Git Bash, or the WSL Debian with Docker.

```text
bash scripts/build-deb.sh --release        # the package of a release: target/package/logic-analyzer_<version>_amd64.deb
bash scripts/check-package.sh              # the quick check of the whole path
```

The package is made without `debhelper`: `scripts/build-deb.sh` stages the files (program, desktop entry, icons, device
rule, copyright, changelog) and calls `dpkg-deb`; the templates are in `packaging/debian/`. It runs `lintian` on the
result and fails on any warning that is not in `packaging/debian/lintian-overrides` (each override has its reason).
The same sources give the same file, byte for byte.

The check builds a quick package (`--profile quick`), builds it again and compares the two files, then in a fresh
`debian:trixie` container installs it with `apt`, checks the files, their modes, the udev rule and the desktop entry,
installs it again and a newer version over it, starts the installed program on a virtual display and waits for its
window, then removes and purges it and confirms that the user's file is still there. It prints one line per step with
its time and ends with `PASS` or `FAIL (step <name>)`; the exit code is 0, or 10 to 18 for the first failed step
(prerequisites, build, package, lint, install, reinstall, start, remove, reproducible), and it never waits for input.
Switches: `--release`, `--no-build` (reuse the last build), `--package-only` (stop after the package is made and
linted), `--keep` (leave the container and print how to enter it), `--no-reinstall`, `--no-container` (on a
throw-away Debian 13 as root, as the CI job does), `--work-dir <dir>`. The logs are in
`target/package-check/<time>/logs`. The contracts are in
[specs/023-debian-package/contracts/](specs/023-debian-package/contracts/).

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
