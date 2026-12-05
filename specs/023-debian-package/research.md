# Research: Debian package

No `NEEDS CLARIFICATION` remained in the plan; these are the decisions and the facts they rest on. Items marked
**to verify** are measured in the implementation and the result is written back here.

## R1. How the package is made

- **Decision**: a staging tree and `dpkg-deb --root-owner-group --build`, driven by `scripts/build-deb.sh`; no
  `debhelper`, no `cargo-deb`.
- **Rationale**: the package is one program and a few data files, so a short script is smaller than a `debian/` directory
  with `rules`, `compat` and a `debhelper` build chain, and it needs nothing beyond what Debian ships (`dpkg-dev`). The
  script is the single place that knows the layout, which also makes the check simple. `cargo-deb` is a good tool but a new
  Rust tool to install and pin, and its asset list would duplicate the layout in `Cargo.toml` metadata.
- **Alternatives**: `debhelper` and `dpkg-buildpackage` (right for the Debian archive, which is out of scope, and slower to
  build in a clean environment); `cargo-deb` (new tool, see above); `checkinstall` or `fpm` (not reproducible, extra
  dependencies).

## R2. Name, version, architecture, maintainer

- **Decision**: `Package: logic-analyzer`, `Architecture: amd64`, `Section: electronics`, `Priority: optional`,
  `Homepage` the repository URL, `Version` equal to the version of the `la-app` crate with no Debian revision (a native
  package: the project is its own upstream and packager), `Maintainer: Logic Analyzer project
  <logic-analyzer@users.noreply.github.com>` (a role address, so that no personal address is written into a published
  file; the owner may replace it in `packaging/debian/control.in`).
- **Version source**: `cargo pkgid -p la-app` prints `...#la-app@0.1.0`; the part after `@` (or after `#` in the old
  form) is the version. No `jq` and no Python are needed on a minimal Debian.
- **Rationale**: FR-009. A native version avoids the `-1` revision that would have to be typed or counted somewhere.
- **To verify**: `lintian` accepts a native package whose changelog is generated; the warnings that remain are the ones
  listed in R8.

## R3. Dependencies

- **Decision**: `Depends` = what `dpkg-shlibdeps` finds for the executable (the C library, `libgcc-s1`, and whatever else
  the linker records) plus a fixed list of what the windowing and graphics libraries open at run time, which the linker
  cannot see: the X11 and Wayland client libraries and `libxkbcommon0`, the Vulkan loader `libvulkan1`, and
  `mesa-vulkan-drivers | vulkan-icd`. `Recommends`: `xdg-desktop-portal` (the native file dialogs go through it), and
  `udev` is not a dependency (the rule is inert without it; the maintainer script checks for `udevadm`).
- **Rationale**: FR-002 and the edge case of a missing library. A hand-kept list alone drifts; the computed list alone
  misses the `dlopen` ones.
- **To verify**: start the installed program in a clean `debian:trixie` container with only the declared dependencies
  and a virtual display; add what is missing until it starts, then remove anything that is not needed. Record the final
  list here. `ldd` on the executable and the names of the libraries in the `winit` and `wgpu` sources are the starting
  points.

## R4. Where the files go

| File | Destination | Source in the repository |
|---|---|---|
| program | `/usr/bin/logic-analyzer` (stripped) | the release build |
| desktop entry | `/usr/share/applications/logic-analyzer.desktop` | `packaging/linux/logic-analyzer.desktop` |
| icons | `/usr/share/icons/hicolor/<n>x<n>/apps/logic-analyzer.png`, `n` = 16, 32, 48, 64, 128, 256 | `crates/app/assets/icon/app-<n>.png` |
| scalable icon | `/usr/share/icons/hicolor/scalable/apps/logic-analyzer.svg` | `crates/app/assets/icon/app.svg` |
| device rule | `/usr/lib/udev/rules.d/60-logic-analyzer-weact.rules` | `packaging/linux/60-logic-analyzer-weact.rules` |
| licence | `/usr/share/doc/logic-analyzer/copyright` | `packaging/debian/copyright` |
| notices | `/usr/share/doc/logic-analyzer/third-party-notices.md.gz`, `README.md.gz`, `changelog.gz` | `docs/third-party-notices.md`, `README.md`, generated |
| full GPL text | referenced from `copyright` as `/usr/share/common-licenses/GPL-3` (present on every Debian system) | none |
| lintian overrides | `/usr/share/lintian/overrides/logic-analyzer` | `packaging/debian/lintian-overrides` |

- **Rationale**: the paths follow the Filesystem Hierarchy and the Debian policy; `/usr/lib/udev/rules.d` is where a
  package puts rules on a merged-`/usr` system such as Debian 13 (`/etc/udev/rules.d` stays for the administrator, which
  is also where the device guide tells a source-build user to copy the rule, so the two never collide).
- **The rule file is the project's, not rewritten**: it carries `uaccess`, `MODE="0660"` and `GROUP="plugdev"`.
- **The icon name**: the desktop entry says `Icon=logic-analyzer`; the files are installed under that name, so
  nothing in `packaging/linux/` changes.

## R5. Maintainer scripts

- **Decision**: `postinst` (on `configure`) and `postrm` (on `remove` and `purge`), POSIX `sh`, `set -e`:
  - if `udevadm` exists and `/run/udev` exists: `udevadm control --reload-rules` and
    `udevadm trigger --action=add --subsystem-match=usb --attr-match=idVendor=1d50 --attr-match=idProduct=608c`, each
    followed by `|| true` (a failure to reload must not fail the installation); otherwise print one line that the rules
    will be read at the next boot or plug-in;
  - `postrm` does the reload only after the rule file is gone, and removes nothing else;
  - nothing touches `/home`, `/root` or any `~/.config`.
- **Menu and icon caches**: no code. dpkg triggers of `desktop-file-utils` and `gtk-update-icon-cache` (and the
  shared-mime-info trigger, unused here) fire by themselves for a package that installs into those directories.
- **Rationale**: FR-005, FR-006, and the edge cases of a server or a container without a desktop or without udev.
- **To verify**: the exact `udevadm trigger` arguments reload only this device; `udevadm verify` accepts the rule file in
  the test container; a removal on a system without `udevadm` ends with exit 0.

## R6. Upgrade, reinstall, removal and purge

- **Decision**: nothing special: dpkg replaces the files of the same package atomically and keeps one entry. The package
  has no conffiles (the rule and the desktop entry are not under `/etc`; an administrator who wants to change the rule
  puts a file of the same name in `/etc/udev/rules.d`, which wins), so `remove` and `purge` remove the same files.
- **Running program**: dpkg unpacks the new executable under a temporary name and renames it over the old one; the
  running process keeps the old file (this is how an upgrade of a running program works on Linux), so nothing is half
  replaced and no process is stopped.
- **Downgrade**: dpkg and apt allow it only when asked (`--force-downgrade`, or apt with an explicit version); the package
  does not add a guard of its own.
- **To verify**: the check installs the same package twice and a package of version `<version>+check` over it (`+check`
  sorts higher), counts the `dpkg -l` entries, and asserts that a marker file in `~/.config/logic-analyzer/` survives
  upgrade, removal and purge.

## R7. The copyright file

- **Decision**: DEP-5 format (`Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/`). Stanzas: the
  project (GPL-3.0-only, `/usr/share/common-licenses/GPL-3`), the embedded WeAct firmware (GPL-2+, with the LGPL-2.1+
  helper library, source recorded in `crates/driver-weact/firmware/SOURCE.md`), the bundled fonts (SIL OFL 1.1), and the
  statically linked Rust crates (MIT, Apache-2.0 and the other licences that `deny.toml` allows, listed in
  `third-party-notices.md` and by `cargo deny list`).
- **Rationale**: FR-008 and Constitution XII; the firmware and fonts are inside the executable, so their licences must
  travel with it.
- **To verify**: `lintian` reports no `copyright` errors; the licence names match the ones in `deny.toml`.

## R8. Lintian

- **Decision**: run `lintian --fail-on error,warning --tag-display-limit 0` on the package and keep what is accepted in
  `packaging/debian/lintian-overrides`, each line preceded by a comment that says why. Expected candidates, to be confirmed
  by the first run: `no-manual-page` (a GUI program started from the menu; a man page is a later nicety),
  `statically-linked-rust-libraries`-style notes, `binary-without-manpage`, `no-upstream-changelog`.
- **Rationale**: FR-010 and SC-005; the overrides are the written record of what the project accepts.
- **To verify**: the first run's tag list; anything that is not a deliberate choice is fixed in the package, not
  overridden.

## R9. Building on Debian 13, and the clean environment

- **Decision**:
  - *Build stage*: runs on the current machine when `/etc/os-release` says Debian 13 (a WSL Debian, a Debian host, the CI
    job container); otherwise it re-runs itself inside `docker run --rm debian:trixie` with the repository mounted and two
    named volumes for the Cargo home and the target folder, so a warm build stays warm.
  - *Install stage*: always a fresh `docker run --rm debian:trixie` with the package folder mounted read-only; it
    installs with `apt-get install -y ./file.deb`, starts the program under `xvfb-run`, removes and purges, and checks the
    result; it ends with the container gone. On a machine that is itself a throw-away Debian 13 (the CI job container) the
    switch `--no-container` runs the stage in place.
  - Docker is the one prerequisite a developer may have to install; Podman works the same way and is accepted when
    `docker` is absent.
- **Rationale**: the program must be linked against the glibc and libraries of the target (a package built on another
  system would not run); a container is the cheapest clean environment, and CI already runs its Debian jobs in
  `debian:trixie`. A developer on Windows runs the script from the WSL Debian that is already on the machine, with Docker
  Desktop's WSL integration, and keeps the build folder on the Linux file system for speed (`CARGO_TARGET_DIR` under
  `~/.cache`, never `/mnt/c`).
- **Alternatives**: `mmdebstrap` (rootless clean root file system, no Docker, but one more tool and the app test needs
  extra set-up); `debootstrap` and `chroot` (needs root); installing on the developer's own system (not clean, and
  changes it).
- **Seen on the development machine (2026-12-05)**: WSL2 has a Debian 13 distribution on `x86_64`; Docker Desktop is
  installed but was stopped; the Debian distribution has no Rust, no `lintian` and no `dpkg-dev` yet, so the first run
  installs them.

## R10. Starting the installed program on a virtual display

- **Decision**: in the install container, `apt-get install xvfb x11-utils mesa-vulkan-drivers` (test tools, not
  dependencies of the package), then `xvfb-run -a logic-analyzer` in the background; the check waits up to 20 seconds for
  a window whose title is "Logic Analyzer" (`xwininfo -root -tree`), then watches 3 seconds more that the process is alive,
  then closes it by process id.
- **Rationale**: FR-011. The program draws with the graphics toolkit's GPU renderer; with Mesa's software Vulkan driver
  (`lavapipe`) it runs in a container. If the GPU renderer does not start there, the toolkit's own software renderer is
  chosen with its environment variable, which does not change what is packaged.
- **To verify**: the program starts under `xvfb-run` with `mesa-vulkan-drivers` only; if not, record the variable
  (`ICED_BACKEND=tiny-skia`) that makes it start and use it in the check only.
- **Not tested**: a Wayland session, and a real GPU; the check proves that the package is complete, not that every
  graphics stack works (the user guide already says what the window needs).

## R11. Reproducible content

- **Decision**: `SOURCE_DATE_EPOCH` is the commit time (`git log -1 --format=%ct`; for an unclean tree or a source
  without git the time of `Cargo.lock`); the staging tree is created with `install -m` and `touch -d @$SOURCE_DATE_EPOCH`
  on every file and directory; files go into the archive in sorted order (`dpkg-deb` takes them as found, so the script
  builds the tree in a fixed order and `tar` ordering is left to `dpkg-deb --root-owner-group`, which sorts); gzip files
  use `-n`; the program is built with `RUSTFLAGS="--remap-path-prefix=$PWD=/build --remap-path-prefix=$CARGO_HOME=/cargo"`
  and stripped with `strip --strip-unneeded --remove-section=.comment --remove-section=.note`.
- **Rationale**: SC-008. The check builds the package twice from the same tree and compares the SHA-256 of the two files.
- **To verify**: that the two files are byte-identical; if the Rust build is not (build scripts or timestamps), the
  success criterion is stated as "the same file list and the same checksums of every file inside", which is what
  `dpkg-deb --contents` plus `md5sums` give, and the plan records which of the two holds.

## R12. The build profile of the check

- **Decision**: the check uses the `quick` profile of feature 022 (`inherits = "release"`, `opt-level = 1`,
  incremental) into its own target folder, so a repeated check after a source change takes seconds; the package built for
  distribution uses `release`. The script prints which one it used (FR-014).
- **Rationale**: 022 measured the edit-and-check cycle at 2 to 3 seconds with `quick` against 5 with `release`; the
  profile pays in repeated runs. The packaging is the same for both, so the check proves the same thing.

## R13. Documentation

- **Decision**: README gets "Installing on Debian" (the download, `sudo apt install ./logic-analyzer_<version>_amd64.deb`,
  the menu entry, the device access: nothing to do, unplug and plug in once if the board was already plugged in, removal,
  where the data are) and "Building the package" (the tools, the two commands, the output path, the check and its
  switches). `docs/drivers/weact.md` says that the package installs the rule and that the manual copy is for a build from
  source. `docs/user-guide.md` lists where the program and the data are on Debian. `CONTRIBUTING.md` mentions the check.
- **Rationale**: FR-016, and the constitution's device-access rule.

## R14. The `.lasession` association

- **Decision**: not registered. `packaging/linux/logic-analyzer.desktop` carries `MimeType=...` and `%f`, and the type
  is described in `packaging/linux/logic-analyzer-session.xml`, but the application does not open a file named on its
  command line (found in feature 022), so a double click would start it empty. The package installs the desktop entry
  as it is, and leaves the mime-type file out; the association is added together with the command-line open.
- **To verify**: with the `MimeType` key but no mime-type definition installed, the desktop entry validates
  (`desktop-file-validate`, part of the lintian run) and nothing is associated.

## R15. Out of scope, recorded

Other architectures and distributions, a source package, an apt repository, signing, a man page, translated entry names,
the `.lasession` association, CI publishing. Each can be added without changing what is built here.

## Results of the implementation (2026-12-05)

- **Environment (R9)**: the build and check ran from Git Bash on Windows with Docker Desktop (engine `linux`, `debian:trixie`
  13.8, `x86_64`); the WSL Debian was not used (its `sudo` needs a password). The first run builds the image
  `la-package-builder:<toolchain>` (Debian 13, build tools, `dpkg-dev`, `lintian`, `rustup` with the pinned toolchain);
  the Cargo home and target folder live in the volumes `la-package-cargo` and `la-package-target`. The package folder of a
  container run is a bind mount of the Windows folder, so the staging tree stays on the container's own file system.
- **Dependencies (R3)**: the names the program opens at run time (`grep -a` for `lib*.so` in the binary) are `libEGL`,
  `libX11`, `libX11-xcb`, `libxcb`, `libXcursor`, `libXi`, `libdbus-1`, `libvulkan`, `libwayland-client`, `libwayland-egl`,
  `libxkbcommon` and `libxkbcommon-x11`. The fixed list is those packages plus `mesa-vulkan-drivers | vulkan-icd`;
  `dpkg-shlibdeps` adds `libc6 (>= 2.39)` and `libgcc-s1 (>= 4.2)`. (`libxrandr2`, in the first guess, is not opened and
  was dropped.)
- **Start (R10)**: under `Xvfb` with only the declared dependencies the program shows the window "Logic Analyzer" within
  1 s and stays alive; no `ICED_BACKEND` variable is needed.
- **Lintian (R8)**: two overrides, both with reasons: `no-manual-page` and `appstream-metadata-missing-modalias-provide`.
  `copyright-without-copyright-notice` was fixed in the file (a year in the first stanza), not overridden.
- **Reproducible (R11)**: two builds from the same tree give byte-identical files (the check compares SHA-256).
- **Size and time**: the quick package is 6.3 MB; with a built program, `build-deb.sh` takes about 11 s, the whole check
  about 90 s (the packaging twice, the install container with `udev`, `xvfb` and the Mesa driver, about 40 s of it). A
  clean first build adds about 3 minutes for the builder image and the Rust build.
