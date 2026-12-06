# Contract: `scripts/build-deb.sh` and `scripts/check-package.sh`

Both are `bash` scripts for Debian 13 (or any machine with Docker, which they use to get Debian 13). Run from anywhere;
they find the repository from their own location. They never wait for input.

## `build-deb.sh`

```text
scripts/build-deb.sh [--release] [--no-build] [--package-version <v>] [--output <dir>] [--no-container]
```

Builds the program (profile `release`, or `quick` unless `--release`), makes the staging tree, makes the package and runs
`lintian` on it, all on Debian 13: on the current machine when it is one, in a `debian:trixie` container (with named
volumes for the Cargo home and the target folder) when it is not, unless `--no-container` forbids that (then it stops
with exit 10 on a machine that is not Debian 13).

| Switch | Effect |
|---|---|
| `--release` | builds the distribution profile instead of the quick one (the package of a release is made this way) |
| `--no-build` | reuses the executable already in the target folder; fails if there is none |
| `--package-version <v>` | the version to write instead of the crate's (the check makes `<version>+check`) |
| `--output <dir>` | where the `.deb` goes (default `target/package/`) |
| `--no-container` | never use Docker; fail instead |

Prints the path of the package on its last line, and `lintian` findings on failure. Exit codes: 0 done; 10
prerequisites; 11 build; 12 package; 13 lint.

## `check-package.sh`

```text
scripts/check-package.sh [--release] [--no-build] [--package-only] [--keep] [--no-reinstall] [--no-container]
                         [--work-dir <dir>]
```

| Switch | Effect |
|---|---|
| `--release` | check the release profile instead of the quick one |
| `--no-build` | reuse the last build |
| `--package-only` | stop after the package is made and linted; print its path |
| `--keep` | leave the install container (and print how to enter it) instead of removing it |
| `--no-reinstall` | skip the second installation over the first |
| `--no-container` | do the install stage on this machine, which MUST be a throw-away Debian 13 and root (the CI job container) |
| `--work-dir <dir>` | where the logs go (default: a new folder under the temp folder) |

### Steps

| # | Step | What it does | Fails when | Exit code |
|---|---|---|---|---|
| 1 | `prerequisites` | finds `cargo`, `dpkg-deb`, `lintian` (or says that the container will bring them), and `docker` or `podman` unless `--no-container` | a tool is missing; the message says how to get it | 10 |
| 2 | `build` | the build part of `build-deb.sh` (profile `quick`, or `release`) | the build fails (its output is shown) | 11 |
| 3 | `package` | stages the tree and makes the package twice (SC-008) and a second one of version `<version>+check` | no file; the two builds differ | 12 |
| 4 | `lint` | `lintian --fail-on error,warning` on the package | any finding that is not in the overrides | 13 |
| 5 | `install` | in a fresh `debian:trixie` container: `apt-get install -y ./file.deb`; checks the files, modes, `udevadm verify`, `desktop-file-validate` | a non-zero exit, a missing file, a rule or entry that does not validate | 14 |
| 6 | `reinstall` | the same file again, then the `+check` version; one `dpkg -l` entry; the marker file in `~/.config/logic-analyzer/` kept | an exit not 0; zero or two entries; the marker lost | 15 |
| 7 | `start` | `xvfb-run` the installed program; waits up to 20 s for a window "Logic Analyzer"; watches 3 s more; closes it by its process id | the process exits, or no window appears | 16 |
| 8 | `remove` | `apt-get remove`, then `purge`; every path listed by `dpkg -L` before is gone; the marker is still there | something remains; user data lost | 17 |
| 5a | `file-type` | (spec 025, after `install`) the MIME XML is installed, `globs2` maps `*.lasession` to `application/x-logic-analyzer-session`, `mimeinfo.cache` lists `logic-analyzer.desktop` for it, the 48×48 mimetype icon exists | one is missing | 19 |
| 8a | `file-type-gone` | (spec 025, after `remove`) none of these remain | one remains | 20 |

`--package-only` ends after step 4 (exit 0). `--keep` skips the removal of the container, not step 8. `--no-reinstall`
skips step 6. Step 8 and the removal of the container run, in a `trap`, whenever step 5 happened, whatever happened
between; a failure of an earlier step keeps its own exit code even if the cleanup also fails (the cleanup failure is printed).

### Output

One line per step: `[ok]   build            41.2 s  (profile quick)` / `[FAIL] lint  3.1 s  <reason>  log: <path>`; at the end
`PASS` or `FAIL (step <name>)` and the total time. The logs of every step are in `<work-dir>/logs`. Plain text, no colour
codes when the output is redirected.

### Guarantees

- It never changes the system it runs on beyond the build and cache folders and the named Docker volumes
  (`la-package-cargo`, `la-package-target`); the install stage runs in a container that is removed.
- It never stops a program by name; only the process it started inside the container.
- Exit code 0 only if every step that was meant to run passed.
- Run from Windows it needs the WSL Debian (`wsl -d Debian -- bash scripts/check-package.sh`) with Docker reachable from
  it; the target folder is kept on the Linux file system.

## As implemented

The steps are `prerequisites` (10), `package` (build, package and lint in one call of `build-deb.sh`, which passes
through its own exit code 11, 12 or 13), `reproducible` (18: two builds, SHA-256 compared, then the `<version>+check`
package), `install` (14), `file-type` (19), `reinstall` (15), `start` (16), `remove` (17) and `file-type-gone` (20). The work folder defaults to
`target/package-check/<time>` (it must be a folder the container engine can mount). The start step runs `Xvfb` itself
(`xvfb-run` hides the display authority from the checking tools).
