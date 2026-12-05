# Implementation Plan: Debian package

**Branch**: `023-debian-package` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/023-debian-package/spec.md`

## Summary

One binary `.deb` for Debian 13 on `amd64`, built from the release program with Debian's own tools (`dpkg-deb`,
`dpkg-shlibdeps`, `lintian`) and no packaging framework, plus one script that proves the whole path on a clean
Debian 13: build, package, lint, install, reinstall, start the installed program on a virtual display, remove.

The application is a single executable (the six languages, the firmware of the WeAct board and the fonts are compiled
in), so the package carries the executable, the desktop entry, the icons in six sizes, the udev rule that the project
already keeps, the licence and notice documents, and two small maintainer scripts. It installs into `/usr`, needs no
configuration file, and never touches the settings, logs and captures of any user (they live in the per-user folders).

Four decisions carry the design (details in [research.md](research.md)):

1. **`dpkg-deb` and a staging tree, no `debhelper`, no `cargo-deb`.** The package is made by a short script from files
   the repository already holds (`packaging/linux/`, `crates/app/assets/icon/`, `LICENSE`) and a few new templates in
   `packaging/debian/`. `Depends` is computed by `dpkg-shlibdeps` for what the executable links, plus a short fixed
   list for what the windowing libraries load at run time. No new Rust tool, no new crate (Constitution V).
2. **The version comes from the crate.** `cargo pkgid -p la-app` gives it; the control file, the changelog and the file
   name are generated from it (FR-009). The check builds a second package of a higher version
   (`<version>+check`) so that upgrade is exercised without a second source.
3. **Everything runs on Debian 13, in containers when the developer is not on it.** The program is built against the
   glibc of the target, so the build stage runs on the current machine when that is Debian 13 (a WSL Debian, a Debian
   host, the CI job container) and inside a `debian:trixie` container otherwise, with the Cargo and target folders in
   named volumes. The install stage always runs in a fresh `debian:trixie` container, thrown away at the end, so the
   developer's system is never changed (FR-013).
4. **A reproducible build.** File times come from `SOURCE_DATE_EPOCH` (the commit time), the archive is made with
   `--root-owner-group`, the file order is sorted, gzip runs with `-n`, and the program is built with its source paths
   remapped; the check builds twice and compares (SC-008).

## Technical Context

**Language/Version**: POSIX `sh`/`bash` for the scripts (Debian 13 `bash` 5.2, `dash` for the maintainer scripts),
Rust stable only for the build they call (the pinned toolchain of `rust-toolchain.toml`; `la-app` needs 1.92).

**Primary Dependencies**: Debian's `dpkg-dev` (`dpkg-deb`, `dpkg-shlibdeps`), `lintian`, `binutils` (`strip`),
`xvfb` and `x11-utils` and `mesa-vulkan-drivers` in the test container, Docker (or Podman) when the developer is not on
Debian 13. All are build or test tools, none is shipped; nothing new in the Rust crates.

**Storage**: none in the application. The package writes `/usr/bin`, `/usr/share/applications`,
`/usr/share/icons/hicolor`, `/usr/share/doc/logic-analyzer`, `/usr/lib/udev/rules.d`, `/usr/share/lintian/overrides`.

**Testing**: a Rust test in `la-app` that reads the templates and the repository files they depend on and checks the
shell scripts with `bash -n` and `sh -n` when those exist (runs on both operating systems in CI); the check script
itself (the end-to-end proof, on Debian 13 or with Docker); the manual scenarios of [quickstart.md](quickstart.md).

**Target Platform**: Debian 13 "trixie", `amd64`. Windows 10/11 is untouched (it has its installer, feature 022).

**Project Type**: desktop-app (Rust workspace) with packaging files outside the crates.

**Performance Goals**: the quick check finishes in under 5 minutes with a warm build and under 20 from a clean one
(SC-006); installing the package takes a few seconds beyond downloading its dependencies.

**Constraints**: no change to the application code; no root on the developer's machine; the check never waits for
input; the package file is never committed; the same sources give the same package bytes.

**Scale/Scope**: two scripts (about 150 and 250 lines), five small package templates, one Rust test file, README,
user guide, device guide, contributing guide, notices, roadmap.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: the package never removes user data (settings, logs, captures); the maintainer
  scripts are `set -e` with every step that can fail on a minimal system guarded (no `udevadm`, no running udev, no
  desktop tools) so that an installation or a removal never ends half done; an upgrade replaces files atomically
  (dpkg does). The application code is not changed, so no new panic path.
- [x] **II. Hardware**: the WeAct driver and its tests are untouched. The package installs the access rule the device
  documentation already describes, which is the "device access on each operating system" the constitution requires; the
  hardware verification procedure is unchanged and the package check replays the rule's syntax (`udevadm verify`).
- [x] **III. Test-First**: the Rust test of the templates is written before them; the check script is run against
  deliberate breaks (quickstart S5) before it is accepted; fmt, clippy and test run in CI as before.
- [x] **IV. Architecture**: no logic in the application; packaging lives outside the crates. No host API change.
- [x] **V. Simplicity**: no new crate and no new Rust tool; two Debian build tools (`dpkg-dev`, `lintian`) and Docker
  as an optional means of a clean environment, each justified in research R1, R3, R9: all are standard, maintained and
  free, none ends up in the package.
- [x] **VI. Observability**: every step of the check keeps a log and prints its location on failure; the maintainer
  scripts print nothing on success and a clear line when they skip a step.
- [x] **VII. Localization**: the package adds no application string; the desktop entry keeps the name "Logic Analyzer"
  and a comment in English (the entry's translated names are a possible later addition); the scripts and documents are
  English.
- [x] **VIII. Rendering**: not affected.
- [x] **IX. Decoding**: not affected.
- [x] **X. Export**: not affected.
- [x] **XI. Virtual device**: not affected; the installed program starts with the simulated device, which is what the
  start step relies on.
- [x] **XII. Original design & third-party code**: no code is copied. The `copyright` file lists the licences of what the
  executable includes (the project GPL-3.0-only, the WeAct firmware GPL-2.0-or-later with its LGPL helper, the fonts under
  the SIL Open Font License, the statically linked crates under MIT or Apache-2.0 as `cargo deny` allows) and points to
  `docs/third-party-notices.md`, which is shipped in the package.
- [x] **Platforms**: Debian 13 gets a package; Windows keeps its installer; CI keeps building and testing on both. The
  Linux-only files are isolated in `packaging/` and `scripts/`.

Re-check after design: unchanged, all PASS. No violation, so no Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/023-debian-package/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── package.md           # what the package declares, installs and does on install and removal
│   └── check-script.md      # build-deb.sh and check-package.sh: parameters, steps, exit codes, output
├── checklists/requirements.md
└── tasks.md                 # by /speckit-tasks
```

### Source Code (repository root)

```text
packaging/
├── debian/
│   ├── control.in                  # the control file with the fields the script fills in (new)
│   ├── postinst                    # reload and replay the device rule when udev runs (new)
│   ├── postrm                      # reload the rules after the rule file is gone (new)
│   ├── copyright                   # machine-readable copyright (DEP-5) (new)
│   └── lintian-overrides           # the warnings that are accepted, each with its reason (new)
└── linux/                          # kept: .desktop, mime xml, udev rule (read by the script, not changed)

scripts/
├── build-deb.sh                    # build the program, stage the tree, make and lint the package (new)
└── check-package.sh                # the quick check: build-deb.sh, then install and start in a clean container (new)

crates/app/tests/
└── debian_package.rs               # static checks of the templates and the scripts (new)

.gitignore                          # nothing new: /target already covers the package output
README.md                           # install on Debian, build the package, the check (changed)
docs/user-guide.md                  # where things are after installing on Debian (changed)
docs/drivers/weact.md               # the package installs the rule; the manual copy stays for source builds (changed)
docs/third-party-notices.md         # dpkg-dev and lintian as build tools (changed)
CONTRIBUTING.md                     # one paragraph on the package check (changed)
roadmap.md                          # row 023 (changed)
```

**Structure Decision**: package templates in `packaging/debian/` beside the existing `packaging/linux/`; scripts in
`scripts/`; the output in `target/package/` (`/target` is already ignored, FR-017). The files the project already keeps
for Linux are used where they are, not copied, so there is one copy of the rule and of the desktop entry.

## Complexity Tracking

No violations.
