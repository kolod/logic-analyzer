# Quickstart: validating the Debian package

A Debian 13 shell (a Debian host, or the WSL Debian on Windows) with Docker reachable from it. Prerequisites: `git`,
`curl`; the script installs `dpkg-dev`, `lintian` and the Rust toolchain where it needs them (inside the container) and
says what is missing on the machine itself.

## S1. The quick check (user story 4)

```text
bash scripts/check-package.sh
```

Expected: eight lines `[ok]` (prerequisites, build, package, lint, install, reinstall, start, remove), then `PASS`,
exit code 0, under 5 minutes with a warm build. Afterwards no container of the check is left (`docker ps -a`) and the
machine has no new installed package.

## S2. The package alone, then by hand (user stories 1 to 3)

```text
bash scripts/check-package.sh --package-only
```

Install the file it prints on a Debian 13 desktop:

```text
sudo apt install ./target/package/logic-analyzer_<version>_amd64.deb
```

Expected: no other manual step, "Logic Analyzer" in the applications menu with its icon, the program starts from the menu
and from a terminal, the simulated device captures. Install the same file again: still one entry in `dpkg -l
logic-analyzer`. Plug in the WeAct analyzer (or unplug and plug it in again): the logged-in user opens it without `sudo`.
Remove it with `sudo apt remove logic-analyzer`: the menu entry and `/usr/bin/logic-analyzer` are gone, and
`~/.config/logic-analyzer/settings.json` is still there.

## S3. The package of a release

```text
bash scripts/build-deb.sh --release
```

Expected: `target/package/logic-analyzer_<version>_amd64.deb` built with the release profile and the same layout.

## S4. Silent installation by hand (FR-002)

```text
docker run --rm -v "$PWD/target/package:/pkg:ro" debian:trixie sh -c 'apt-get update -qq && apt-get install -y -qq /pkg/logic-analyzer_*_amd64.deb && dpkg -s logic-analyzer | head -3'
```

Expected: exit 0 and `Status: install ok installed`, with no question asked.

## S5. Deliberate breaks (success criterion SC-007)

| Break | Expected |
|---|---|
| no `docker` and not on Debian 13 | step `prerequisites` fails, exit 10, the message says how to get Docker |
| a path in the script's staging list that does not exist | step `package` fails, exit 12, the missing path is named |
| a `Depends` entry that does not exist (for example `libnope0`) | step `install` fails, exit 14, apt's message is shown |
| a malformed line in the udev rule | step `install` fails, exit 14, `udevadm verify` names the line |
| a lintian finding added on purpose (a file with a bad mode) | step `lint` fails, exit 13, the tag is shown |
| `--no-build` with no earlier build | step `build` fails, exit 11 |
| `dpkg -i` on a system missing a library, then `apt install -f` | the missing package is named by dpkg; apt completes the installation |

## S6. Other systems

Install the file on Debian 12 or Ubuntu 24.04 (or in their containers): the package manager refuses it with a message
about the dependencies, instead of installing a program that cannot start. On another architecture it refuses it
outright.

## S7. Static checks (run by CI)

```text
cargo test -p la-app --test debian_package
```

Expected: pass on Windows and on Debian 13 (it only reads files and, where `bash` exists, checks the scripts' syntax).

## Times and results to record when implemented

The time of the quick and of the release package build, of the whole check, the size of the package, the final
`Depends` line and the lintian overrides; they go in the README and in research R3 and R8 so that SC-005 and SC-006 can
be checked.

## Recorded results (2026-12-05, Git Bash on Windows, Docker Desktop, `debian:trixie` 13.8)

- **S1**: `bash scripts/check-package.sh --no-build` passes in about 90 s: package 11 s, reproducible 23 s (two builds,
  identical SHA-256, then the `+check` package), install 42 s (most of it the test tools `udev`, `xvfb`, Mesa), reinstall
  3 s (the same file, then `+check`: one `dpkg -l` entry, the user's marker kept), start 6 s (window "Logic Analyzer", alive
  3 s later), remove 1 s (remove and purge: every file gone, marker kept). Afterwards `docker ps -a` is empty and only the
  volumes `la-package-cargo` and `la-package-target` remain (FR-013). A clean first build adds about 3 minutes.
- **S2/S4**: installing `target/package/logic-analyzer_0.1.0_amd64.deb` in a clean `debian:trixie` with `apt-get install -y`
  exits 0 with no question; the package is 6.3 MB.
- **S5**: no `docker` on the `PATH` gives step `prerequisites`, exit 10, with the message on how to get Docker; a missing
  icon gives step `package`, exit 12, naming the file; a malformed line in the udev rule gives step `install`, exit 14.
- **S6**: on `debian:bookworm` `apt-get install` of the file stops with "held broken packages" (exit 100) and installs
  nothing.
- **S7**: `cargo test -p la-app --test debian_package` passes (8 tests).
- **Not done here (for a person)**: the menu entry on a real Debian desktop, the board's permissions on real hardware
  (`udevadm trigger` has no effect in a container without `/run/udev`; the script prints its skip line), and S6 on Ubuntu
  and on another architecture.
