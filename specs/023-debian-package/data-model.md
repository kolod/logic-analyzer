# Data Model: Debian package

There is no application data model; this feature has three things with fields and states.

## Package (the output of `build-deb.sh`)

| Field | Source | Rule |
|---|---|---|
| `Package` | fixed | `logic-analyzer` |
| `Version` | `cargo pkgid -p la-app` | digits and dots; `--package-version` may override it (the check uses `<version>+check`) |
| `Architecture` | fixed | `amd64` |
| `Maintainer`, `Homepage`, `Section`, `Priority` | `packaging/debian/control.in` | `Maintainer` is a role address (research R2) |
| `Depends` | `dpkg-shlibdeps` plus the fixed run-time list | never empty; reviewed against a clean start (research R3) |
| `Recommends` | `control.in` | `xdg-desktop-portal` |
| `Installed-Size` | computed from the staging tree | in KiB |
| `Description` | `control.in` | one line and a short paragraph, English |
| Files | the staging tree of [contracts/package.md](contracts/package.md) | owned by `root:root`, directories `0755`, files `0644`, the program `0755` |
| File name | computed | `logic-analyzer_<version>_amd64.deb` in `target/package/` |

The staging tree is `target/package/stage/<version>/`, rebuilt from scratch each run, so nothing from an earlier run
can end up in the package.

## Installation (what exists on a system after the package)

- The files of the table in research R4, all owned by the package (`dpkg -L logic-analyzer` lists them).
- The entry in the package database: name, version, architecture, status `install ok installed`.
- **Not part of it** (never created, never removed): `~/.config/logic-analyzer/settings.json`, the log files, the
  captures and session files of any user.

States and transitions:

```text
absent --install--> installed(N)                       postinst reloads the device rules when udev runs
installed(N) --install N or N+1--> installed(N or N+1)  one database entry, user data untouched
installed(N+1) --install N (explicit downgrade)--> installed(N)
installed(N) --remove--> config-files? no: absent       same files go on purge; nothing under /home is touched
installed(N) --purge--> absent
unmet dependencies --dpkg -i--> unpacked, not configured --apt install -f--> installed(N)
```

## Quick check run (output of `check-package.sh`)

| Field | Meaning |
|---|---|
| `Step` | `prerequisites`, `build`, `package`, `lint`, `install`, `reinstall`, `start`, `remove` |
| `Result` | passed, failed, skipped |
| `Seconds` | the time the step took |
| `Detail` | the reason, and the log path, when failed |
| Exit code | 0 all passed; otherwise the code of the first failed step ([contracts/check-script.md](contracts/check-script.md)) |

Validation rules: a step runs only if every earlier step passed; `remove` (and the removal of the test container) always
runs once an install happened, unless `--keep`, whatever the result of the steps between.
