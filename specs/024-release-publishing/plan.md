# Implementation Plan: Publishing releases on GitHub (Windows and Debian)

**Branch**: `024-release-publishing` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/024-release-publishing/spec.md`

## Summary

A new GitHub Actions workflow, `.github/workflows/release.yml`, starts on a pushed tag `vX.Y.Z[-suffix]` and by hand
(trial mode, or a re-publication that may replace files). Its jobs:

1. **verify** (Ubuntu, read-only): the tag has the accepted form, equals the version of `la-app` in the tagged commit,
   and the commit is on `main`; it decides release or trial, pre-release or not.
2. **checks**: the existing CI gate, called as a reusable workflow (`ci.yml` gets an `on: workflow_call` trigger), so the
   quality checks run on the tagged commit with no second copy of them.
3. **windows** (Windows runner, read-only): `scripts/check-installer.ps1 -Release` (build, pack a test product, install,
   reinstall, start, uninstall), then the real installer from the same executable with `iscc`, then its `.sha256`.
4. **debian** (Ubuntu runner with Docker, read-only): `scripts/check-package.sh --release --work-dir ...` (build in
   `debian:trixie`, package, reproducible, lint, install, reinstall, start, remove), then its `.sha256`.
5. **publish** (Ubuntu, the only job with `contents: write`, only in release mode): needs all of the above; downloads the
   four files, re-checks each against its `.sha256`, refuses an existing release with files unless asked to replace, and
   creates the release with `gh release create` (notes generated since the previous tag plus the commit, `--prerelease`
   and `--latest=false` for a suffixed version). If the creation fails after the release appeared, it deletes it so
   nothing partial remains.

In trial mode jobs 1 to 4 run the same way and the four files are run artifacts kept 14 days; there is no publish job.
README and CONTRIBUTING get the download, verification and release instructions.

## Technical Context

**Language/Version**: GitHub Actions workflow YAML; `bash` steps (on Windows the runner's Git Bash) and `pwsh` for the
existing installer check. No Rust change except a static test.

**Primary Dependencies**: the runners' preinstalled `gh` (GitHub CLI) and `git`; `actions/checkout` (already pinned in
`ci.yml`), `actions/upload-artifact` and `actions/download-artifact` pinned by full commit SHA; Inno Setup on the Windows
runner (preinstalled or installed by the step, research R4); Docker on the Ubuntu runner (preinstalled). The scripts of
features 022 and 023.

**Storage**: none. Run artifacts (trial and hand-over between jobs) and the release assets on GitHub.

**Testing**: a Rust static test `crates/app/tests/release_workflow.rs` (reads the workflow as text: the triggers, the
tag pattern, the job permissions, the pinned actions, the four asset names, the `needs` of publish); trial runs on the
feature branch; a release of a test tag on the branch (deleted afterwards) to prove publishing, the pre-release flag and
the refusals (quickstart).

**Target Platform**: GitHub-hosted runners `windows-latest` and `ubuntu-latest`; the products are for Windows 10/11
x64 and Debian 13 amd64 as before.

**Project Type**: desktop-app (Rust workspace); this feature adds CI configuration and documentation only.

**Performance Goals**: tag to published release under 30 minutes (SC-001); the Windows and Debian jobs run in parallel
with the checks.

**Constraints**: least privilege (only publish writes); every third-party action pinned by commit SHA as `ci.yml` does;
no secret beyond `GITHUB_TOKEN`; the workflow never pushes, tags or edits code (FR-013); all-or-nothing publication.

**Scale/Scope**: one workflow (about 200 lines), a three-line trigger addition to `ci.yml`, two small changes to the
existing scripts if research shows they are needed (an output path), one test file, README and CONTRIBUTING sections.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: no application change. A release is all-or-nothing and existing release files
  are never replaced silently, so a published file is never half updated.
- [x] **II. Hardware**: drivers untouched; a release ships the same program that CI tests, with all three devices.
- [x] **III. Test-First & Verified Merges**: the static test is written before the workflow; the CI gate (fmt, clippy,
  test on Windows and Debian, deny) runs again on the tagged commit before publishing; trial runs and a test release are
  done before merging.
- [x] **IV. Architecture**: not affected.
- [x] **V. Simplicity & Minimal Dependencies**: no new crate; `gh` is preinstalled; the two artifact actions are
  GitHub's own, pinned by SHA (research R6). The release reuses the existing build definitions instead of describing
  the packages again.
- [x] **VI. Observability**: each job fails with a message naming the check; the logs of the package checks are uploaded
  as artifacts on failure.
- [x] **VII. Localization**: not affected (documents in English).
- [x] **VIII–XI**: not affected.
- [x] **XII. Original design & third-party code**: no code copied; the released files carry their licences as features
  022 and 023 arranged.
- [x] **Platforms**: both supported systems get their release file; nothing is dropped.

Re-check after design: unchanged, all PASS. No Complexity Tracking needed.

## Project Structure

### Documentation (this feature)

```text
specs/024-release-publishing/
├── plan.md              # this file
├── research.md          # R1–R12
├── data-model.md        # tag, run mode, release, assets
├── quickstart.md        # trial run, test release, deliberate refusals
├── contracts/
│   └── release-workflow.md   # triggers, inputs, jobs, permissions, outputs, failures
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
.github/workflows/
├── ci.yml               # + on: workflow_call (so the release can call it)
└── release.yml          # new
crates/app/tests/
└── release_workflow.rs  # new static test
scripts/
├── check-installer.ps1  # unchanged, or an output path option if needed (research R4)
└── check-package.sh     # unchanged (already has --release and --work-dir)
README.md                # "Downloading" with the verification commands
CONTRIBUTING.md          # "Making a release"
roadmap.md               # row 024
```

**Structure Decision**: one new workflow beside `ci.yml`; the build and checks stay in the scripts of 022 and 023 so a
developer runs locally exactly what the release runs.

## Complexity Tracking

None.
