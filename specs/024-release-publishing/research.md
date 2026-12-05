# Research: publishing releases on GitHub

Items marked **to verify** are confirmed by a trial run in the implementation and the result is written back here.

## R1. Triggers and modes

- **Decision**: `on: push: tags: ['v*']` and `on: workflow_dispatch` with two inputs, `publish` (boolean, default
  `false`) and `replace` (boolean, default `false`). Modes:
  - *release*: a tag push, or a hand start on a tag ref with `publish: true`;
  - *trial*: a hand start with `publish: false` on any ref (branch or tag).
  The `verify` job computes the mode; a hand start with `publish: true` on a branch fails in `verify`.
- **Rationale**: FR-001, FR-008, FR-009. One workflow, one set of jobs, so a trial proves exactly what a release does.
  GitHub's tag filter is a glob, so the exact form (`v` + `X.Y.Z` + optional `-suffix` of letters, digits and dots) is
  checked by a regular expression in `verify`.
- **Alternatives**: a release on a GitHub "release created" event (the maintainer would create the release by hand
  first, which is the manual step the spec removes); a separate trial workflow (two copies).

- **Found in the implementation**: a hand start is possible only once the workflow is on the default branch, so a
  `pull_request` trigger limited to the release files (`release.yml`, the check scripts, `installer/`, `packaging/`) was
  added; it always runs in trial mode and skips `checks` (the pull request runs CI itself). This is also how a change to
  the release machinery is tried before it is merged (spec edge case).
- **Actions** (T001): `actions/upload-artifact` v7.0.2 `cf430e030ddbb5b0abf93d22962f4752f3646cd9`,
  `actions/download-artifact` v8.0.2 `9000827ccba6bdab643e8b6fd33ac0654aef8333`, `actions/checkout` v7.0.1 as in `ci.yml`.
- **Lint**: `actionlint` (with `shellcheck`) reports nothing on `release.yml` and `ci.yml`.

## R2. The version and the branch checks

- **Decision**: in `verify`, check out with full history; the version is the `version` of `[package]` in
  `crates/app/Cargo.toml`. The tag must equal `v<version>`. The commit must be an ancestor of `origin/main`
  (`git merge-base --is-ancestor "$GITHUB_SHA" origin/main`). A suffix `-...` sets `prerelease=true`.
- **Reader**: `sed` on `crates/app/Cargo.toml` (`[package]` section, first `version =`), the same
  fallback `check-package.sh` already uses; a static test asserts that the crate has a literal version (not
  `version.workspace = true`), so the reader cannot silently miss it.
- **Rationale**: FR-002. Fast: `cargo pkgid` would first download the toolchain pinned in `rust-toolchain.toml`.

## R3. Reusing the CI gate

- **Decision**: add `workflow_call:` to the triggers of `ci.yml`; `release.yml` has a job `checks: uses:
  ./.github/workflows/ci.yml`. Publish `needs` it.
- **To verify**: the `changes` job of `ci.yml` treats the call as "code" (its event is the caller's `push` of a tag, whose
  `before` is all zeros, which it already counts as "range unknown → code"). The `concurrency` group of `ci.yml` uses
  `github.workflow` and `github.ref`; in a call they are the caller's, so the group is `ci-Release-refs/tags/vX.Y.Z`,
  distinct from the normal CI runs: no cancellation between them.
- **Rationale**: FR-004 without duplicating the gate (Principle III); the release does not trust an earlier run.
- **Alternative**: query the check runs of the commit with `gh api` (fragile: a tag pushed before CI finished; the
  scheduled and PR runs are of other commits).

## R4. The Windows job

- **Decision**: `windows-latest`, `scripts/check-installer.ps1 -Release -WorkDir <dir>`; then the real installer from the
  executable that check built: `ISCC /DAppVersion=<v> /DSourceExe=target\installer\release\logic-analyzer.exe
  installer\logic-analyzer.iss` → `target\installer-out\logic-analyzer-setup-<v>.exe`; then
  `sha256sum logic-analyzer-setup-<v>.exe > logic-analyzer-setup-<v>.exe.sha256` in Git Bash from that folder.
- **Inno Setup**: the check finds `ISCC.exe` in the standard places; if it is absent on the image, the step installs it
  (`choco install innosetup -y --no-progress`, Chocolatey is preinstalled on the hosted Windows images). **To verify**
  which one the current image needs.
- **Start check**: the hosted Windows runner logs on a user session with a desktop, so a window gets a handle. **To
  verify** with a trial run; if the window never appears there, a switch `-NoStart` is added to the script, the job
  uses it, the finding is recorded here, and the start check stays a local step.
- **Rationale**: FR-003/FR-004; the release exe is the one the check installed and started. The test product of the check
  (other AppId and name) is never published.

## R5. The Debian job

- **Decision**: `ubuntu-latest` (Docker is preinstalled), `bash scripts/check-package.sh --release --work-dir
  "$RUNNER_TEMP/package-check"`; the package is `…/a/logic-analyzer_<v>_amd64.deb`, the same file the install, start and
  remove steps used; then `sha256sum` beside it. On failure, the `logs/` folder is uploaded as an artifact.
- **Rationale**: the same path a developer runs (container route), no special CI mode. The job container route
  (`--no-container` in `debian:trixie`) was the alternative; it would install the package into the job's own container,
  which is acceptable but differs from what developers run.
- **Time**: the builder image (about 1 minute) and a cold release build (about 4–6 minutes on 4 cores) dominate. **To
  verify**: the whole job under 20 minutes.

## R6. Hand-over between jobs, and trial results

- **Decision**: `actions/upload-artifact` and `actions/download-artifact` (GitHub's own, pinned by full commit SHA, the
  SHAs taken from their release pages at implementation time), one artifact per system:
  `windows-installer` (exe + `.sha256`) and `debian-package` (deb + `.sha256`), retention 14 days. The publish job
  downloads both. A trial run's results are these same artifacts.
- **Rationale**: FR-009; the checksum is computed in the job that checked the file and verified again in publish with
  `sha256sum -c`, so a file changed in transit is not published.

## R7. Publishing

- **Decision**: `gh release create "$TAG" <four files> --verify-tag --title "Logic Analyzer $VERSION" --generate-notes
  --notes "<built from commit SHA>"` (gh prepends `--notes` to the generated notes: **to verify**; otherwise the notes are
  generated with `gh api repos/.../releases/generate-notes` and joined), plus `--prerelease --latest=false` for a suffixed
  version. Token: `GITHUB_TOKEN` with `permissions: contents: write` on this job only.
- **Existing release**: `gh release view "$TAG" --json assets`; if it exists and has assets and `replace` is false → fail
  with a message; if `replace` is true → `gh release upload "$TAG" <files> --clobber` and leave the notes alone.
- **All-or-nothing**: if `gh release create` fails after the release was created (an asset upload error), the step
  deletes the release (`gh release delete "$TAG" --yes`, keeping the tag) and fails.
- **Rationale**: FR-005 to FR-008, FR-010; no third-party release action (Principle V).

## R8. Permissions and security

- **Decision**: workflow-level `permissions: contents: read`; publish job `contents: write`. No `pull_request_target`,
  no secrets. Third-party actions pinned by SHA. The tag ref is passed to scripts through `env:`, never interpolated
  into `run:` text (script injection).
- **Rationale**: FR-010, and the existing practice of `ci.yml`.

## R9. Concurrency and time limits

- **Decision**: `concurrency: group: release-${{ github.ref }}`, `cancel-in-progress: false` (a second push of the same tag
  waits instead of racing). `timeout-minutes`: verify 5, windows 40, debian 40, publish 10.
- **Rationale**: FR-011, SC-001.

## R10. Checksum format

- **Decision**: `<64 hex>  <file name>\n` (two spaces, binary-safe text form of `sha256sum`), LF line end, one file per
  package (clarification of 2026-12-05). Verification commands for the README: Debian `sha256sum -c
  logic-analyzer_<v>_amd64.deb.sha256`; Windows PowerShell `(Get-FileHash .\logic-analyzer-setup-<v>.exe).Hash` compared
  with the first word of the `.sha256` file (a one-line comparison is given).

## R11. Documentation

- README: "Downloading" before the installing sections: the releases page, which file is for which system, the
  verification commands of R10, unsigned files.
- CONTRIBUTING: "Making a release": set `version` in `crates/app/Cargo.toml`, merge, `git tag vX.Y.Z <commit on main>`,
  `git push origin vX.Y.Z`; a trial run first (Actions → Release → Run workflow); what each failure means and how to
  recover (fix, delete the tag, tag again; or re-run with `replace`).

## R12. Out of scope

Signing, a package repository, other architectures, publishing the `quick` builds, changelog files in the repository,
automatic version bumps.

## Results of the first trial run (2026-12-05, PR #67, run 47552964425)

- `verify` 4 s; `windows` 19.6 min; `debian` 6.2 min; `checks` and `publish` skipped (a pull request: trial mode).
- **Inno Setup (R4)**: already on the `windows-latest` image (`C:\ProgramData\Chocolateyin\ISCC.exe`); the install
  branch of the step was not needed but stays for a future image without it.
- **Start check (R4)**: works on the hosted Windows runner (window after 0.1 s); no `-NoStart` switch is needed.
- **Time (R5, SC-001)**: the Windows job is dominated by the cold release build (1,128 s); the Debian one by the builder
  image and its release build (292 s). The jobs run in parallel with the CI gate, so a release takes about 20 minutes,
  within the 30 of SC-001. A Cargo cache for the release profile would shorten it but is left out: releases are rare and a
  cold build is the safer proof.
- **Files**: the artifacts `windows-installer` and `debian-package` each hold the package and its `.sha256`;
  `sha256sum -c` of both passes after download.
