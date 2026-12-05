# Contract: `.github/workflows/release.yml`

## Triggers

| Trigger | Inputs | Mode |
|---|---|---|
| `push` of a tag matching `v*` | — | release (after `verify`) |
| `pull_request` changing `release.yml`, the check scripts, `installer/` or `packaging/` | — | trial (`checks` skipped: the PR runs CI itself) |
| `workflow_dispatch` | `publish` (boolean, default false), `replace` (boolean, default false) | `publish: false` → trial on any ref; `publish: true` → release, only on a tag ref |

## Jobs

| Job | Runner | Permissions | Needs | Does | Fails when |
|---|---|---|---|---|---|
| `verify` | ubuntu-latest | `contents: read` | — | tag form, tag = crate version, commit on `main`; outputs `mode`, `version`, `prerelease` | wrong form, mismatch (names both), not on `main`, `publish: true` on a branch |
| `checks` | (calls `ci.yml`) | `contents: read` | `verify` | the whole CI gate on the commit | any CI job fails |
| `windows` | windows-latest | `contents: read` | `verify` | `check-installer.ps1 -Release`, real installer with `iscc` from the same exe, `.sha256`; artifact `windows-installer` | any check step, no installer file |
| `debian` | ubuntu-latest | `contents: read` | `verify` | `check-package.sh --release`, `.sha256`; artifact `debian-package` (logs uploaded on failure) | any check step |
| `publish` | ubuntu-latest | `contents: write` | `verify`, `checks`, `windows`, `debian`; runs only in release mode | download, `sha256sum -c` each, refuse an existing release with assets unless `replace`, `gh release create` | checksum mismatch, existing release, upload error (then the half-made release is deleted) |

Workflow-level `permissions: contents: read`. `concurrency: release-<ref>`, not cancelled. Time limits: verify 5,
windows 40, debian 40, publish 10 minutes.

## Outputs

- Release mode: the GitHub release `v<version>`, title `Logic Analyzer <version>`, notes beginning with the commit, the
  four files of [data-model.md](../data-model.md); a suffixed version is a pre-release and not latest.
- Trial mode: artifacts `windows-installer` and `debian-package` (each the package and its `.sha256`), 14 days; no tag,
  no release.

## Guarantees

- Nothing is published unless every job passed; never a release with fewer than four files.
- Existing release files are replaced only by a hand start with `publish: true` and `replace: true` on the tag.
- The workflow never pushes, tags, edits a branch or the code (FR-013).
- Every third-party action is pinned by a full commit SHA; the tag name reaches scripts only through `env:`.
