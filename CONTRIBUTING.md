# Contributing

This guide is enough to build the project, name a branch, write a commit message and
run the checks that CI runs. The rules come from the project constitution
([.specify/memory/constitution.md](.specify/memory/constitution.md)); where this guide
and the constitution disagree, the constitution wins.

Supported operating systems: **Windows 10/11** and **Debian 13**. Every change must
work on both.

## 1. Build and test

Install [`rustup`](https://rustup.rs). The development toolchain is pinned in
`rust-toolchain.toml` and installed automatically.

- **Debian 13**: `sudo apt install build-essential git curl`, then install `rustup`.
- **Windows 10/11**: install the Visual Studio Build Tools ("Desktop development with
  C++"), Git, then `rustup`.

```text
cargo build --workspace
cargo test --workspace
```

Run these before you push; CI runs the same commands on Windows and Debian 13 and a
failure on either blocks the merge:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo deny --all-features check      # install once: cargo install cargo-deny --locked
```

`main` is protected and requires the branch to be up to date with it. When `main` has moved on
and the merge button is disabled, merge or rebase `origin/main` into your branch, push, and wait
for CI to pass again before merging. Do not bypass the protection with administrator rights.

### Minimum supported Rust version (MSRV)

The MSRV is **1.85**, declared as `rust-version` in the workspace `Cargo.toml`. CI also
compiles every crate except `la-app` (tests included) with exactly that toolchain, so the claim is
verified; the tests themselves run on the pinned toolchain. To check locally:

```text
rustup toolchain install 1.85
cargo +1.85 check --workspace --exclude la-app --all-targets --all-features
```

Raising the MSRV or the pinned toolchain is a deliberate change in its own commit.

## 2. Stability rules (non-negotiable)

The primary goal of the project is a program that does not crash and does not lose
data. Production code therefore MUST NOT panic on external input (device data, files,
user input, scripts).

- Return errors as `la_core::Error` (typed `ErrorKind`, stable `code`, English
  `detail`); do not put user-visible text in errors.
- Do not use `unwrap`, `expect`, direct indexing (`v[i]`), unchecked arithmetic,
  `panic!`, `todo!`, `unimplemented!` or `unreachable!` in production code. The
  workspace lints deny them; use `get`, `checked_*`, `?` and pattern matching.
  Tests may use them.
- `unsafe` is denied. A module that really needs it must opt in with
  `#[allow(unsafe_code)]`, a `// SAFETY:` comment on every block, and a review.
- A genuinely safe exception to a lint is allowed only locally and with a reason:

  ```rust
  #[allow(clippy::indexing_slicing, reason = "index is proven in bounds by the loop bound")]
  ```

- Never log captured signal data, only sizes, counts and identifiers.
- Background work uses `la_diagnostics::spawn_worker`, so a panic is contained, logged
  and reported instead of ending the application. Update shared state transactionally
  (build the new value, then swap it in under the lock) and lock with
  `lock_recover`.

## 3. Language

All project documentation is **English**: specifications, plans, tasks, README, this
guide, code comments, commit messages, and the description of any API contract or
script. Log text is English and is not translated. User interface text is never
hardcoded: it lives in the localization resources in six languages (see section 8 and the
constitution, section "Localization Requirements").

## 4. Branches

All work happens in feature branches named in the Spec Kit format
`NNN-short-name`, for example `001-workspace-ci-foundation`. Merging into `main`
happens only after all checks pass. `main` always builds and passes all tests.

## 5. Commits

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org) and
name the component:

```text
<type>(<scope>): <description>
```

- Types: `feat`, `fix`, `perf`, `refactor`, `test`, `style` (scope required) and
  `docs`, `chore`, `build`, `ci`, `revert` (scope optional).
- Scope is the component, for example `core`, `diagnostics`, `ui`, `drivers/logic16`.
- Description in English, imperative mood, no trailing period.
- Examples: `feat(diagnostics): add size-bounded log writer`,
  `fix(drivers/logic16): handle short USB reads`, `docs: update contributor guide`.
- One commit is one logical change. A change to the host API contract and its
  implementation on all platforms land in `main` together.

Checking the subjects before a push is mandatory. The repository ships a `pre-push` hook that runs
`scripts/check-commits.sh` on the commits being pushed and refuses the push if one does not conform. Enable it
once in each clone:

```text
git config core.hooksPath .githooks
```

You can run the same check by hand:

```text
bash scripts/check-commits.sh origin/main..HEAD
```

The same hook also runs, before the push, what CI would run on the code: `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` and
`cargo deny --all-features check` (skipped with a warning when `cargo-deny` is not installed:
`cargo install cargo-deny --locked`). A push that changes only descriptions (the specifications, the notes in the
root, the licence, the settings of the tools: the files CI also skips the code checks for) skips them. The checks
build into `target/pre-push`, so a running program or the editor's analyzer cannot lock the files they need; the first
run builds everything, later runs are incremental.

- `LA_SKIP_CHECKS=1 git push` keeps the commit subject check and skips the code checks, for example to put a
  work in progress on the server.
- `git push --no-verify` skips the hook altogether.
- The Debian, MSRV and firmware jobs of CI are not run here; they are what is left for CI to find.

A change that can affect the Windows package (a new resource or library, the icon, the version, `installer/`) is also
checked with `pwsh scripts/check-installer.ps1`: it builds, packs, installs silently, starts the installed program and
uninstalls in about a minute. It needs [Inno Setup](https://jrsoftware.org/isinfo.php) (`winget install
JRSoftware.InnoSetup`) and a Windows desktop session; see the README for its switches.

A change that can affect the Debian package (a new library the window loads, the icon, the desktop entry, the device
rule, `packaging/`) is also checked with `bash scripts/check-package.sh`: it builds, packages, lints, installs in a clean
`debian:trixie` container, starts the installed program and removes it. It needs Docker (or Podman); on Windows run it
from Git Bash or from the WSL Debian. See the README for its switches.

### Making a release

Releases are published by `.github/workflows/release.yml`
([contract](specs/024-release-publishing/contracts/release-workflow.md)); nothing is built or uploaded by hand.

1. Set `version` in `crates/app/Cargo.toml` (`X.Y.Z`, or `X.Y.Z-rc.1` for a pre-release) in a pull request and merge it.
2. Optionally, a trial run: Actions → Release → Run workflow on `main` with *publish* off. It builds and checks both
   packages and keeps them, with their `.sha256` files, as run artifacts for 14 days. A pull request that changes the
   release files (`release.yml`, the check scripts, `installer/`, `packaging/`) gets a trial run by itself.
3. Tag the merged commit and push the tag:

   ```text
   git tag vX.Y.Z <commit on main>
   git push origin vX.Y.Z
   ```

The run checks that the tag equals the crate version and is on `main`, runs the whole CI gate again, builds and checks
the installer on Windows and the package on Debian 13, and only if everything passed publishes the release with the four
files. If it fails, nothing is published: the failed job says why. Fix the cause, then delete the tag (`git push origin
:refs/tags/vX.Y.Z`, `git tag -d vX.Y.Z`) and tag again. To replace the files of a release that was published, run the
workflow by hand on the tag with *publish* and *replace* on.

## 6. Dependencies

Prefer the standard library. A new dependency needs a justification in the plan
(purpose, maintenance status, license). `cargo deny` rejects known vulnerabilities,
unmaintained or yanked crates and licenses that are incompatible with GPL-3.0; its
output names the crate and the reason. The project is licensed under GPL-3.0.

## 7. Working with Spec Kit

Features go through `/speckit-specify`, `/speckit-plan`, `/speckit-tasks` and
`/speckit-implement`; the feature documents live in `specs/NNN-short-name/`. Every plan
passes the Constitution Check before research and again after design. The order of
planned features is in [roadmap.md](roadmap.md).

## 8. Working on the application (`la-host` and `la-app`)

The application is split on purpose. **`la-host`** holds everything the program knows how to do:
commands, state, the frame plan, markers, settings, session files, text. **`la-app`** (iced) only
draws what the host describes and turns input into host commands. **`la-app` contains no domain
logic**: if a rule can be tested without a window, it belongs in `la-host`, with its test.

### Adding a command

1. Add the variant to `Command` (`crates/host/src/command.rs`), a short name in `Command::name`,
   and, if it changes the capture or what is being saved, to `Command::waits_for_operation`.
2. Execute it in `Shell::execute` (`crates/host/src/shell.rs`); validate every argument, return
   `Reject::Ignored` for a command that is not allowed now and never panic.
3. Make it reachable from the keyboard: a row in the shortcut table
   (`crates/host/src/shortcuts.rs`) with a menu path and, where it makes sense, an accelerator that
   does not clash with one the desktops keep. The test `shortcut_coverage` fails until the command
   is in the table or in one of its justified lists.
4. Add a row to the command table of [docs/host-api.md](docs/host-api.md); the test
   `host_api_doc` fails if the table and the enum differ. A change that existing shells cannot
   ignore changes `HOST_API_VERSION` and the version line in the document.
5. Write the test first, in `crates/host/tests/`. The random walk (`random_walk`) will pick the
   command up when you add it to its action list; add it there.

### Adding a decoder

A decoder is built into the application and described by data; the interface, the setup form, the
lane and the saved setup are all made from that description, so **`la-app` needs no change** (a test,
`a_registered_test_decoder_appears_without_changing_the_shell`, checks this). The contract is
[docs/decoder-api.md](docs/decoder-api.md); the I2C decoder ([docs/decoders/i2c.md](docs/decoders/i2c.md))
is a worked example.

1. Write the descriptor (`crates/decoders/src/decoders/<name>.rs`): a stable id, a version, the
   signal roles, the options with their types and defaults, what it reads (`Signals` or the items of
   another decoder) and what it produces. Every text is a **message key written as a string
   literal** in the source (`decoder-<id>-name`, `-description`, `-signal-<role>`, `-option-<id>`,
   `-choice-<option>-<value>`, and `ann-<id>-<kind>` for annotations), so that the parity check finds
   it; add the keys to `ui.ftl` in all six languages.
2. Write the state machine (`Run::process` and `finish`). It is called with one chunk after another,
   keeps its own state, never blocks or loops, never reads the clock or random numbers, and reports a
   problem **in the signal** as an error annotation; only a decoder that cannot continue returns an
   error. A decoder that reads items implements `process_items`.
3. Write the tests first, in `crates/decoders/tests/`: hand-drawn captures with the exact expected
   annotations, malformed and truncated input, gaps, and the same output for every chunk size.
4. If the decoder can be tried without hardware, write its generator (a deterministic function of the
   position, see `generators/clocked_bits.rs`) with `expected()`, and a round-trip test over many
   seeds with deliberate errors, as `tests/round_trip.rs` does (constitution Principle XI).
5. Register it in `Registry::builtin` (`crates/decoders/src/registry.rs`). Registration validates the
   descriptor; an invalid one is refused and logged.
   **Raise its `version`** on any change of its interface (signals, buses, options and their meaning, item
   kinds, virtual channels) or of its results for the same input, and update its row in
   `crates/decoders/tests/version_guard.rs`; that test fails when the results change and the version does not.
6. Run `cargo test -p la-decoders -p la-host -p la-i18n`; `error_sweep` and the parity check fail for
   a missing message.

### Adding or changing a user interface string

Every text the user sees is a message in `resources/i18n/<language>/ui.ftl`, in all six languages
(English, German, French, Spanish, Japanese, Ukrainian); the parity test fails if a key is missing
in one, if placeholders differ, or if a key is unused. Keys start with the area they belong to:
`menu-`, `toolbar-`, `status-`, `dialog-`, `settings-`, `panel-`, `notice-`, and a title ends in
`-title`. Put a comment above the message that says where it is shown and what each argument is.
Do not build sentences from pieces: one message per sentence, with arguments for numbers and
names. Texts in menus, buttons, labels and titles also have a length budget in every language
(`crates/host/tests/string_budget.rs`) so that they fit at the minimum window size of 800 by 560.
How to write the messages and a worked example are in [docs/localization.md](docs/localization.md).
User-typed text (channel and marker names) is never translated and is sanitized by the host.

### Building and running the application

`cargo run -p la-app` starts it. No system package is needed to build beyond `build-essential`,
`git` and `curl` on Debian 13 (the CI job installs exactly these). To run it you need a graphics
driver and a desktop session (see [docs/user-guide.md](docs/user-guide.md)). `la-app` needs a newer
Rust compiler than the rest of the workspace; the MSRV job builds everything else.

### Tests that need a window

Pictures of the interface are rendered without a window by the toolkit test support. Set
`LA_SNAPSHOT_DIR` to a folder to get them as PNG files for a person to look at (an existing file is
kept, so delete the old one first). The tests that render take turns because several software
renderers at once crashed the Windows CI runner. `LA_FRAME_STATS=1` makes the running application
log how long building and drawing a frame take.
