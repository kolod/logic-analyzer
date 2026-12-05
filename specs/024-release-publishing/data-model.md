# Data model: publishing releases

No application data. These are the values the workflow computes and checks.

## Version tag

| Field | Rule |
|---|---|
| name | `v<version>`; `<version>` matches `^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$` |
| commit | an ancestor of `origin/main` |
| version | equals the `version` of `[package]` in `crates/app/Cargo.toml` of that commit |
| prerelease | true when the version has a `-suffix` |

## Run mode

| Mode | Started by | Publishes | Results |
|---|---|---|---|
| release | push of a version tag; or by hand on a tag ref with `publish: true` | yes | the release and its four files |
| trial | by hand with `publish: false` (any ref) | no | two run artifacts, 14 days |

`replace: true` is honoured only in release mode by hand.

## Release

| Field | Value |
|---|---|
| tag | the version tag |
| title | `Logic Analyzer <version>` |
| notes | "Built from commit `<sha>`." followed by the changes since the previous version tag |
| prerelease / latest | from the tag: a suffixed version is a pre-release and never latest |
| assets | the four files below |

States: absent → created with all four assets (success) | absent (failure: nothing created, or the created release
deleted). An existing release with assets → unchanged and the run fails, unless `replace` → assets replaced.

## Assets

| File | Built on | Checked by |
|---|---|---|
| `logic-analyzer-setup-<version>.exe` | Windows runner | `check-installer.ps1 -Release` (same executable) |
| `logic-analyzer-setup-<version>.exe.sha256` | same job | `sha256sum -c` in publish |
| `logic-analyzer_<version>_amd64.deb` | Debian 13 container on the Ubuntu runner | `check-package.sh --release` (same file) |
| `logic-analyzer_<version>_amd64.deb.sha256` | same job | `sha256sum -c` in publish |
