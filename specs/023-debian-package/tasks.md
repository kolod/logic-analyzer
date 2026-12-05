---

description: "Task list for the Debian package and the quick package check"
---

# Tasks: Debian package

**Input**: Design documents from `/specs/023-debian-package/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R15), data-model.md, contracts/package.md,
contracts/check-script.md, quickstart.md

**Tests**: Included. Constitution III requires tests first: the static test (T003) and its extension (T013) are written
before the files they check and must fail first. The end-to-end proof is the check script itself (US4) and the
quickstart scenarios.

**Organization**: grouped by user story. Phase 2 makes `build-deb.sh` produce a first, minimal package that every story
needs. US1 is the MVP (a package that installs, starts and removes). US2 (device rule) is as important but small. US4 (the
check script) comes after US1 to US3 because it exercises all of them.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US5

All paths are relative to the repository root. The scripts run on Debian 13: on this machine that is the WSL
distribution `Debian` (`wsl -d Debian -- bash scripts/...`, user `alex`, `x86_64`), with Docker Desktop's WSL integration
for the containers. Keep the Cargo target folder on the Linux file system (`CARGO_TARGET_DIR` under `~/.cache`), never on
`/mnt/c`. The repository's `.gitattributes` already forces LF, which the scripts need. `cargo test -p la-app --test
debian_package` runs the static test on Windows too.

## Phase 1: Setup

- [X] T001 Create the folder `packaging/debian/` and add `*.deb` under `target/` handling check: confirm that `/target` in `.gitignore` already covers `target/package` (FR-017) and that no package file can be committed by accident (`git status` after a build must show nothing under `target/`)
- [X] T002 Prepare the WSL Debian for the work and record what was needed in `specs/023-debian-package/research.md` R9: `sudo apt-get install -y build-essential curl ca-certificates git dpkg-dev lintian binutils`, install `rustup` and the pinned toolchain (`rust-toolchain.toml`), start Docker Desktop and check `docker version` and `docker run --rm debian:trixie true` from inside the WSL Debian (enable the WSL integration for the `Debian` distribution if it is off)

## Phase 2: Foundational (blocks every story)

- [X] T003 Write the static test `crates/app/tests/debian_package.rs` first and watch it fail (the templates and scripts do not exist yet). It reads files as text and asserts (research R9 of plan, contracts/package.md): `packaging/debian/control.in` has `Package: logic-analyzer`, `Architecture: amd64`, `Section: electronics`, a `Maintainer:` line with an address that is not a personal one (a `noreply` address), `Homepage:`, `Recommends:` and a placeholder for the version and the dependencies that the script replaces; `packaging/debian/copyright` starts with the DEP-5 `Format:` URL and names `GPL-3`, `GPL-2+`, `OFL-1.1` and `MIT`; `packaging/debian/lintian-overrides` has a comment line before every override line; `scripts/build-deb.sh` and `scripts/check-package.sh` start with `#!/usr/bin/env bash` and `set -euo pipefail`, contain no CRLF and no tab-indented heredoc terminators; the repository files the script copies exist (`packaging/linux/logic-analyzer.desktop`, `packaging/linux/60-logic-analyzer-weact.rules`, `crates/app/assets/icon/app-{16,32,48,64,128,256}.png`, `app.svg`, `LICENSE`, `docs/third-party-notices.md`); the desktop file has `Exec=logic-analyzer`, `Icon=logic-analyzer`, `Type=Application` and a `Categories=` line; where `bash` is on the `PATH` the test runs `bash -n` on both scripts and skips quietly where it is not. Use `std::fs` and `std::process::Command`, no new dependency; tests may use `unwrap`/`expect` (CONTRIBUTING section 2)
- [X] T004 [P] Create `packaging/debian/control.in` (research R2, contracts/package.md): the fields with `@VERSION@`, `@DEPENDS@` and `@INSTALLED_SIZE@` placeholders, the one-line description and a short paragraph (the simulated device, the WeAct LogicAnalyzer V1, decoders, six interface languages), in English
- [X] T005 Create `scripts/build-deb.sh` part 1: the header comment naming the contract; `set -euo pipefail`; argument parsing for `--release`, `--no-build`, `--package-version`, `--output`, `--no-container` (unknown argument: usage and exit 1); the repository root from `${BASH_SOURCE[0]}`; the helper `step`/`fail` that prints `[ok]`/`[FAIL]` with the time; Debian 13 detection from `/etc/os-release` (`ID=debian`, `VERSION_ID=13`); the re-run inside `docker run --rm debian:trixie` (or `podman`) when the machine is not Debian 13, with the repository mounted, the named volumes `la-package-cargo` and `la-package-target`, and the container installing `build-essential curl ca-certificates git dpkg-dev lintian binutils` and the pinned Rust toolchain first; exit 10 with the message when neither is possible
- [X] T006 Extend `scripts/build-deb.sh` part 2: the version from `cargo pkgid -p la-app` (research R2: the text after `@`, falling back to after `#`), overridden by `--package-version`; `SOURCE_DATE_EPOCH` from `git log -1 --format=%ct` (fallback: the modification time of `Cargo.lock`); the build `cargo build -p la-app --profile quick` (or `--release`) with `CARGO_TARGET_DIR` set (default `~/.cache/la-package/target` on Debian, the volume in the container), `RUSTFLAGS` with the two `--remap-path-prefix` options of research R11; `strip --strip-unneeded --remove-section=.comment --remove-section=.note` on a copy; the staging tree `target/package/stage/<version>/` removed and rebuilt each run with `install -D -m` and every file and directory touched to `@$SOURCE_DATE_EPOCH`; `dpkg-deb --root-owner-group --build` into `target/package/logic-analyzer_<version>_amd64.deb`; the path printed on the last line; exits 11 and 12 as in the contract
- [X] T007 Run `cargo test -p la-app --test debian_package` until it passes (create the remaining files it names as empty-but-valid starters if needed), then run `wsl -d Debian -- bash scripts/build-deb.sh --no-container` once and look at the result with `dpkg-deb --info` and `dpkg-deb --contents`; fix what the first run shows

**Checkpoint**: `build-deb.sh` produces a package from a clean checkout and the static test passes.

## Phase 3: User Story 1 - Install the application like any other program (Priority: P1) 🎯 MVP

**Goal**: one `.deb` that installs on a clean Debian 13 without a manual step, appears in the menu with its icon,
starts, and removes cleanly keeping the user's data.

**Independent Test**: quickstart S2 and S4 (install in a clean container, start under a virtual display, remove).

- [X] T008 [US1] Stage the desktop entry and the icons in `scripts/build-deb.sh`: `packaging/linux/logic-analyzer.desktop` to `usr/share/applications/`, `crates/app/assets/icon/app-<n>.png` to `usr/share/icons/hicolor/<n>x<n>/apps/logic-analyzer.png` for `n` = 16, 32, 48, 64, 128, 256, and `app.svg` to `usr/share/icons/hicolor/scalable/apps/logic-analyzer.svg` (research R4); do not install the mime-type file (research R14); fail with the missing path named (exit 12) when a source is absent
- [X] T009 [P] [US1] Write `packaging/debian/copyright` (research R7): DEP-5 header with `Upstream-Name`, `Source`; stanzas for the project (`GPL-3`, with `/usr/share/common-licenses/GPL-3`), the embedded WeAct firmware (`GPL-2+`, the LGPL-2.1+ helper library, source in `crates/driver-weact/firmware/SOURCE.md`), the fonts (`OFL-1.1`, Fira Sans and Noto Sans JP, text in `crates/app/assets/fonts/OFL-NotoSansJP.txt`) and the statically linked Rust crates (the licences `deny.toml` allows, pointing to the shipped `third-party-notices.md`); take the exact licence names from `deny.toml` and `docs/third-party-notices.md`
- [X] T010 [US1] Stage the documents in `scripts/build-deb.sh`: `usr/share/doc/logic-analyzer/copyright`, a generated `changelog.gz` (one entry in Debian changelog format: package, version, `unstable`, `urgency=medium`, a line naming the commit, and a trailer with the maintainer and the date from `SOURCE_DATE_EPOCH`), `README.md.gz` and `third-party-notices.md.gz` (all `gzip -9n`); `Installed-Size` from `du`; fill the `control.in` placeholders into `DEBIAN/control`
- [X] T011 [US1] Compute `Depends` in `scripts/build-deb.sh` (research R3): run `dpkg-shlibdeps -O -e<stripped program>` in a temporary directory that holds a minimal `debian/control`, take the `shlibs:Depends=` line, and append the fixed run-time list kept in one variable at the top of the script (start with `libxkbcommon0, libwayland-client0, libx11-6, libvulkan1, mesa-vulkan-drivers | vulkan-icd`); both are written into `DEBIAN/control`
- [X] T012 [US1] Run `lintian` from `scripts/build-deb.sh` (`lintian --fail-on error,warning --tag-display-limit 0`, exit 13) and write `packaging/debian/lintian-overrides` with every accepted tag preceded by a comment that says why (research R8); stage it to `usr/share/lintian/overrides/logic-analyzer`; fix in the package everything that is not a deliberate choice
- [X] T013 [US1] Install the package by hand in a clean container (quickstart S4: `docker run --rm -v ...:/pkg:ro debian:trixie sh -c 'apt-get update && apt-get install -y /pkg/*.deb'`), then in a second container with `xvfb x11-utils mesa-vulkan-drivers` installed start the program under `xvfb-run` and look for the window (`xwininfo -root -tree | grep "Logic Analyzer"`); add the libraries it needs until it starts, remove any that it does not need, and write the final `Depends` line, the container's graphics findings (does it need `ICED_BACKEND=tiny-skia` under Xvfb?) and the size of the package into `specs/023-debian-package/research.md` R3 and R10 and `quickstart.md`
- [X] T014 [US1] Verify removal by hand in the same container: `dpkg -L logic-analyzer` saved, `apt-get remove`, every listed file gone, a marker `~/.config/logic-analyzer/settings.json` created before is still there; then `apt-get purge` likewise; record the result in `specs/023-debian-package/quickstart.md`

**Checkpoint**: the package installs, starts and removes on a clean Debian 13 (the MVP).

## Phase 4: User Story 2 - A plugged-in WeAct analyzer works without administrator rights (Priority: P1)

**Goal**: the package installs the access rule and reloads the rules, so the logged-in user opens the board without `sudo`.

**Independent Test**: install, `udevadm verify` the rule, replay the device event, see the permissions (quickstart S2, S5).

- [X] T015 [US2] Extend the static test `crates/app/tests/debian_package.rs` first and watch it fail: `packaging/debian/postinst` and `postrm` exist, start with `#!/bin/sh` and `set -e`, mention `udevadm control --reload-rules`, guard it with `command -v udevadm` and `/run/udev`, end the reload commands with `|| true`, and contain no path under `/home`, `/root` or `~`; `postinst` replays `add` only for `idVendor=1d50` and `idProduct=608c`; where `sh` exists the test runs `sh -n` on both
- [X] T016 [US2] Write `packaging/debian/postinst` and `packaging/debian/postrm` (research R5, contracts/package.md): POSIX `sh`, `set -e`, `case "$1" in configure)` / `remove|purge)`, the guarded reload and the targeted trigger, one explanatory line when udev is not running, `exit 0`, idempotent; make T015 pass
- [X] T017 [US2] Stage the rule and the maintainer scripts in `scripts/build-deb.sh`: `packaging/linux/60-logic-analyzer-weact.rules` to `usr/lib/udev/rules.d/`, the two scripts to `DEBIAN/` with mode `0755`
- [X] T018 [US2] Verify in a container with `udev` installed (quickstart S2, S5): `udevadm verify /usr/lib/udev/rules.d/60-logic-analyzer-weact.rules` passes, a broken copy fails and names the line, the `postinst` prints its skip line in a container without `/run/udev` and exits 0, and `postrm` removes the rule file and exits 0; record the exact `udevadm trigger` arguments that were checked in `specs/023-debian-package/research.md` R5. Note in the same place that the permission result on real hardware (the WeAct board and `plugdev`/`uaccess`) is for a person to confirm once on a Debian desktop (the hardware verification procedure of `docs/drivers/weact-verification.md` is unchanged)

**Checkpoint**: the rule is installed, valid, reloaded when possible, and removed with the package.

## Phase 5: User Story 3 - Upgrade over an older version and reinstall (Priority: P2)

**Goal**: the same or a newer version replaces the old one in place, with one database entry and the user's data kept.

**Independent Test**: quickstart S2 (second run) and the upgrade steps of the check.

- [X] T019 [US3] Make `--package-version` complete in `scripts/build-deb.sh` (it changes the control `Version`, the changelog entry and the file name only; the program and the rest are the same) and add a case to the static test: a version containing `+check` sorts above the plain one (`dpkg --compare-versions` where it exists, skipped otherwise)
- [X] T020 [US3] Verify upgrade by hand in a container (research R6): install the package, create a marker under `~/.config/logic-analyzer/`, install the same file again, then install the `+check` file; `dpkg -l logic-analyzer` shows one entry with the last version, the marker is still there, and the files are the new ones; then start the program, install the `+check` file over it again and confirm the running process is not interrupted (it keeps its open executable) and the install exits 0; record the results in `specs/023-debian-package/quickstart.md`

**Checkpoint**: upgrade, reinstall and a downgrade-on-request behave as the contract says.

## Phase 6: User Story 4 - Check the whole packaging path with one command (Priority: P2)

**Goal**: `scripts/check-package.sh` builds, packages, lints, installs in a clean container, reinstalls, starts the installed
program, removes, and reports pass or fail with a step name and an exit code.

**Independent Test**: quickstart S1 and the breaks of S5.

- [X] T021 [US4] Create `scripts/check-package.sh` with the header comment (naming the contract), `set -euo pipefail`, the switches `--release`, `--no-build`, `--package-only`, `--keep`, `--no-reinstall`, `--no-container`, `--work-dir` (unknown argument: usage, exit 1), the work folder under `${TMPDIR:-/tmp}/la-package-check/<timestamp>` with a `logs/` folder, the `run_step name code command...` helper that times a step, prints `[ok]`/`[FAIL]` lines in plain text (no colour when not on a terminal), keeps the exit code of the first failed step (10–17) and skips later steps, and the final `PASS` or `FAIL (step <name>)` line with the total time
- [X] T022 [US4] Implement the steps `prerequisites` (exit 10: `cargo` or the container route, `dpkg-deb` and `lintian` or the container route, `docker` or `podman` unless `--no-container`; the message names the missing tool and how to get it, for example `sudo apt install docker.io` or Docker Desktop with WSL integration), `build` (exit 11, calls `scripts/build-deb.sh` build part, prints the profile) and `package` (exit 12: build the package twice and compare the SHA-256 of the two files, then build the `<version>+check` package; if the two differ, print which files inside differ and fail unless research R11's fallback is recorded as the rule) in `scripts/check-package.sh`
- [X] T023 [US4] Implement the steps `lint` (exit 13, `lintian` on both packages, output to `logs/lint.log`) and the `--package-only` early end that prints the path (exit 0) in `scripts/check-package.sh`
- [X] T024 [US4] Implement the step `install` (exit 14) in `scripts/check-package.sh`: a fresh `debian:trixie` container started detached with the package folder mounted read-only (or in place with `--no-container`, requiring root and `/etc/debian_version`), `apt-get update` and `apt-get install -y ./file.deb`; then assert the files and modes of contracts/package.md (`dpkg -L`, `stat -c %a`), the owner `root:root`, `udevadm verify` on the rule (installing `udev` in the container first), `desktop-file-validate` on the entry (installing `desktop-file-utils`), and create the marker `~/.config/logic-analyzer/settings.json`
- [X] T025 [US4] Implement the steps `reinstall` (exit 15: the same file again, then the `+check` file; exactly one `dpkg -l` entry; the version of the last; the marker kept; skipped by `--no-reinstall`) and `start` (exit 16: install `xvfb x11-utils mesa-vulkan-drivers` as test tools, `xvfb-run -a logic-analyzer &`, wait up to 20 s for a window titled "Logic Analyzer" with `xwininfo -root -tree`, watch 3 s more that the process is alive, close it by its process id, using the variable found in T013 if the toolkit's software renderer is needed) in `scripts/check-package.sh`
- [X] T026 [US4] Implement the step `remove` (exit 17) and the cleanup in `scripts/check-package.sh`: `dpkg -L` saved before; `apt-get remove`, assert every listed file (not directories owned by others) is gone and the marker is still there; `apt-get purge`, the same; then `docker rm -f` of the container in a `trap` that runs whenever `install` happened, whatever happened between (unless `--keep`, which prints `docker exec -it <name> bash`); a failure of an earlier step keeps its own exit code even if the cleanup also fails (the cleanup failure is printed)
- [X] T027 [US4] Run the check (quickstart S1) and fix what it finds; then run every break of quickstart S5 and confirm the step name and the exit code in each (no container tool → 10, a missing staged path → 12, a `Depends` that does not exist → 14, a malformed udev rule → 14, a lintian finding → 13, `--no-build` without a build → 11, `dpkg -i` on a system missing a library then `apt install -f`); record the time of a warm and of a clean run and of the quick versus the release package build in `specs/023-debian-package/quickstart.md` (SC-006)
- [X] T028 [US4] Confirm that the check leaves the machine as it found it (FR-013): `docker ps -a` and `docker volume ls` before and after (only the two named volumes may remain), no new package installed on the WSL Debian itself (`dpkg -l` count before and after), and the developer's own running programs untouched

**Checkpoint**: one command proves the package path in minutes; failures name their step.

## Phase 7: User Story 5 - The documentation says how to install and how to build the package (Priority: P3)

**Goal**: a user can install from the README; a developer can build the package and run the check.

**Independent Test**: someone follows the README only (quickstart S1–S4).

- [X] T029 [P] [US5] Update `README.md`: a section "Installing on Debian" (download, `sudo apt install ./logic-analyzer_<version>_amd64.deb`, the menu entry, Debian 13 on `amd64` only and what happens elsewhere, the device access: nothing to do, unplug and plug in once if the board was already plugged in, removal and that the data are kept, the unsigned and unpublished package note), and a section "Building the Debian package" (the tools, `bash scripts/build-deb.sh --release`, the output path, `bash scripts/check-package.sh` and its switches, running from Windows through the WSL Debian with Docker, the recorded times from T027); keep the Windows installer text from feature 022 intact
- [X] T030 [P] [US5] Update `docs/user-guide.md` with the places on Debian after installing from the package (`/usr/bin/logic-analyzer`, `/usr/share/doc/logic-analyzer`, the settings in `~/.config/logic-analyzer/settings.json`, the logs where **Help → Show log location** opens), next to the Windows paragraph, and that removing the package keeps them
- [X] T031 [P] [US5] Update `docs/drivers/weact.md`, section "Access on Debian 13": the package installs the rule (nothing to do after installing it), the manual `sudo cp` stays for a build from source, and what to do if the board was plugged in during the installation
- [X] T032 [P] [US5] Update `docs/third-party-notices.md` (the "Build tools" table from feature 022): `dpkg-dev` and `lintian`, Debian's packaging tools, GPL, used to make and check the package, not shipped; Docker as an optional means of a clean environment, not shipped
- [X] T033 [P] [US5] Update `CONTRIBUTING.md`: one short paragraph next to the installer-check paragraph on `bash scripts/check-package.sh` (when to run it, what it needs, the WSL route); keep the English-only rule

## Phase 8: Polish & Cross-Cutting

- [X] T034 Run the whole gate locally as CI does: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`, `cargo deny --all-features check` (the pre-push hook does the same); the static test runs on Windows and in the Debian job
- [X] T035 Run quickstart S1–S7 end to end once more on a clean build folder and tick each scenario; fix anything that differs from the contracts or update the contract in the same commit. S6 (the package refused on Debian 12, Ubuntu 24.04 and another architecture) may be done with containers of those systems; what cannot be done from here (a real Debian desktop menu, a real WeAct board) is listed in the PR as left for a person
- [X] T036 Update `roadmap.md` (a row 023 for this feature, the "as needed" row loses "a `.deb` package"), confirm the commit subjects follow CONTRIBUTING.md section 5 with scopes (for example `build(debian): ...`, `test(app): ...`, `docs: ...`) and that no package output is staged (`git status`)

## Dependencies & Execution Order

- Phase 1 first (T001 and T002 are independent, T002 is a manual set-up of the machine). Phase 2: T003 first (red); T004 can
  run beside it; T005 → T006 → T007 in order (one file). Every story needs Phase 2.
- US1 (T008–T014): T008, T010, T011, T012 edit the same script, so they run one after the other; T009 (the copyright file) is
  independent of them; T013 needs T008–T012; T014 needs T013.
- US2 (T015–T018): T015 (red) then T016; T017 edits the script after US1's edits; T018 needs T016 and T017.
- US3 (T019–T020) needs US1 (the script) and follows US2 (same script, and T020 uses the package of T013).
- US4 (T021–T028) needs US1 to US3 complete, because the check installs, reinstalls and relies on the version option;
  T021 → T022 → T023 → T024 → T025 → T026 are one file in order; T027 and T028 need all of them.
- US5 (T029–T033) can start once T014 and T027 have produced the real commands and times; the five tasks edit different
  files and run in parallel.
- Polish last.

### Parallel opportunities

- T001 with T002; T003 with T004.
- T009 with the script work of T008 and T010 to T012.
- T029, T030, T031, T032, T033 together.
- While US4's script is written (T021–T026) the documents of US5 can be drafted, then filled with the times from T027.

## Implementation Strategy

- **MVP**: Phases 1 and 2 and US1 (T001–T014): a package that installs, starts and removes in a clean container. Stop and
  validate there.
- **Next**: US2 (the rule, small and P1 by its value), US3 (upgrade), then US4 which turns the manual validation of US1 to
  US3 into one command, then US5 (documents).
- Every script change is run in the WSL Debian at once; the static test guards the shape of the files on every operating
  system in CI.

## Notes

- Linux-only parts live in `packaging/` and `scripts/`; the only Rust file is the new static test, so the Windows build,
  the installer of feature 022 and the application are unaffected.
- The check builds with the `quick` profile; the package of a release is built with `--release` (T006, quickstart S3).
  Publishing it from CI is a later feature.
- Things that only a person can confirm, and the PR will say so: the menu entry on a real Debian desktop and the WeAct
  board's permissions on real hardware.
