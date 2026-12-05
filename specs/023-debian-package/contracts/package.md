# Contract: the package

The file `logic-analyzer_<version>_amd64.deb`. Installing it with `apt install ./file.deb` (or a double click in a
software centre, or `dpkg -i` followed by `apt install -f`) is the supported way.

## Control fields

```text
Package: logic-analyzer
Version: <version of the la-app crate>
Architecture: amd64
Maintainer: Logic Analyzer project <logic-analyzer@users.noreply.github.com>
Section: electronics
Priority: optional
Homepage: https://github.com/kolod/logic-analyzer
Depends: <computed by dpkg-shlibdeps> , <fixed run-time list>
Recommends: xdg-desktop-portal
Description: logic analyzer: capture, view and decode digital signals
 <a short paragraph: the simulated device, the WeAct LogicAnalyzer V1, decoders, six interface languages>
```

The fixed run-time list is the one confirmed by the clean start (research R3). It includes the X11 and Wayland client
libraries, `libxkbcommon0`, `libvulkan1` and `mesa-vulkan-drivers | vulkan-icd`.

## Files

| Path | Mode | Notes |
|---|---|---|
| `/usr/bin/logic-analyzer` | 0755 | the release program, stripped |
| `/usr/share/applications/logic-analyzer.desktop` | 0644 | the project's file: name, comment, `Exec=logic-analyzer %f`, `Icon=logic-analyzer`, category |
| `/usr/share/icons/hicolor/{16x16,32x32,48x48,64x64,128x128,256x256}/apps/logic-analyzer.png` | 0644 | from `crates/app/assets/icon/` |
| `/usr/share/icons/hicolor/scalable/apps/logic-analyzer.svg` | 0644 | |
| `/usr/lib/udev/rules.d/60-logic-analyzer-weact.rules` | 0644 | the project's rule for USB `1d50:608c` |
| `/usr/share/doc/logic-analyzer/copyright` | 0644 | DEP-5; references `/usr/share/common-licenses/GPL-3` |
| `/usr/share/doc/logic-analyzer/changelog.gz` | 0644 | one entry, generated from the version and the commit |
| `/usr/share/doc/logic-analyzer/README.md.gz`, `third-party-notices.md.gz` | 0644 | |
| `/usr/share/lintian/overrides/logic-analyzer` | 0644 | the accepted warnings, each with its reason |

There is no file under `/etc`, so the package has no conffiles. No mime-type definition is installed (research R14).

## Maintainer scripts

| Script | When | What it does | What it never does |
|---|---|---|---|
| `postinst` | `configure` | when `udevadm` exists and `/run/udev` exists: reload the rules and replay `add` for this one device; else print one line | fail the installation because udev could not be reloaded; touch any user file |
| `postrm` | `remove`, `purge` | after the rule file is gone: reload the rules when udev runs | remove anything but what dpkg removes; touch any user file |

Both are POSIX `sh` with `set -e`, exit 0 on every path that is not a real error, and are idempotent.

## Behaviour that the check verifies

- Install on a clean `debian:trixie` with `apt-get install -y ./file.deb`: exit 0, `dpkg -s` says `installed`, the
  files of the table exist with the right modes and owner, `udevadm verify` accepts the rule, `desktop-file-validate`
  accepts the entry.
- Install the same file again, then a file of version `<version>+check`: exit 0 each, one `dpkg -l` entry, the version of
  the last one, a marker file under `~/.config/logic-analyzer/` still there.
- Start: the installed program shows a window titled "Logic Analyzer" under `xvfb-run` and stays alive 3 seconds.
- `apt-get remove`: every path of `dpkg -L` (taken before) is gone except directories other packages own; the marker
  file is still there. `apt-get purge`: the same.
- `lintian --fail-on error,warning`: exit 0 with the overrides of the package.

## Versioning

The version of the package is the version of the `la-app` crate; a change to the layout or the maintainer scripts is a
change to this contract in the same commit.
