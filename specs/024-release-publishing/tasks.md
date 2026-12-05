---

description: "Task list for publishing releases on GitHub (Windows and Debian)"
---

# Tasks: Publishing releases on GitHub (Windows and Debian)

**Input**: Design documents from `/specs/024-release-publishing/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R12), data-model.md, contracts/release-workflow.md, quickstart.md

**Tests**: Included. Constitution III requires tests first: the static test of the workflow (T003, extended in T010,
T014, T018) is written before the YAML it checks and must fail first. The end-to-end proof is trial runs and a test
release (quickstart S2–S4).

**Organization**: the workflow is one file, built up story by story. Phase 2 makes the shared skeleton (triggers,
`verify`, the two build jobs) that a trial run already exercises; US3 (trial) is therefore delivered with the skeleton,
then US1 adds publishing, US2 the refusals, US4 the pre-release flag, US5 the documents.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US5

All paths are relative to the repository root. Workflow changes are only tested by running them on GitHub: push the
branch and start the workflow by hand (`gh workflow run release.yml --ref 024-release-publishing -f publish=false`).

## Phase 1: Setup

- [X] T001 Look up the current full commit SHAs of `actions/upload-artifact` and `actions/download-artifact` (latest
  major release, from their GitHub release pages via `gh api repos/actions/<name>/releases/latest` and
  `gh api repos/actions/<name>/git/ref/tags/<tag>`) and note them with their version in `specs/024-release-publishing/research.md` R6; reuse the `actions/checkout` SHA already in `.github/workflows/ci.yml`
- [X] T002 [P] Confirm that `crates/app/Cargo.toml` has a literal `version = "..."` in `[package]` (not
  `version.workspace = true`) and that `gh` and Docker are on the hosted `ubuntu-latest` image and `gh`, Git Bash and
  Chocolatey on `windows-latest` (the runner image READMEs); record what was found in research R2, R4, R5

## Phase 2: Foundational (blocks every story)

- [X] T003 Write the static test `crates/app/tests/release_workflow.rs` first and watch it fail (the workflow does not
  exist): it reads `.github/workflows/release.yml` and `.github/workflows/ci.yml` as text and asserts: `release.yml` has
  `push` with `tags:` containing `v*` and `workflow_dispatch` with the inputs `publish` and `replace`; a top-level
  `permissions:` with `contents: read`; jobs `verify`, `checks`, `windows`, `debian`; every `uses:` that is not a local
  path (`./`) ends with `@` and 40 hex characters; `ci.yml` has `workflow_call:` in its `on:`; `crates/app/Cargo.toml`
  `[package]` has a literal version matching the tag form of data-model.md; no `run:` block contains `${{ github.ref`
  or `${{ inputs.` (they must go through `env:`). Plain string checks with `std::fs`, no YAML crate (Principle V); tests
  may use `unwrap`/`expect`
- [X] T004 Add `workflow_call:` to the `on:` of `.github/workflows/ci.yml`, with a comment that the release workflow calls
  it; check that the `changes` job counts a call from a tag push as "code" (its `push` branch with an all-zero or absent
  `before`) and adjust the condition if not (research R3)
- [X] T005 Create `.github/workflows/release.yml` part 1: header comment naming the contract; `name: Release`; the triggers
  of R1; `permissions: contents: read`; `concurrency: group: release-${{ github.ref }}`, `cancel-in-progress: false`;
  `env` as in `ci.yml` (`CARGO_TERM_COLOR`, `CARGO_INCREMENTAL`); job `verify` (ubuntu-latest, timeout 5): checkout
  with `fetch-depth: 0`, a bash step that reads `GITHUB_REF`, `GITHUB_REF_TYPE`, `GITHUB_REF_NAME`, `GITHUB_EVENT_NAME`
  and the inputs through `env:`, reads the version from `crates/app/Cargo.toml` (R2), sets outputs `mode` (`release` or
  `trial`), `version`, `tag`, `prerelease`; in trial mode the version is the crate's and no tag check is made
- [X] T006 Add job `checks` to `.github/workflows/release.yml`: `needs: verify`, `uses: ./.github/workflows/ci.yml`
  (permissions `contents: read`)
- [X] T007 Add job `windows` to `.github/workflows/release.yml` (windows-latest, timeout 40, `needs: verify`): checkout;
  `./.github/actions/setup-rust` as `ci.yml` uses it; install Inno Setup when `ISCC.exe` is not found (`choco install
  innosetup -y --no-progress`, R4); `pwsh scripts/check-installer.ps1 -Release -WorkDir "$env:RUNNER_TEMP\installer-check"`;
  then `ISCC.exe /DAppVersion=<version> /DSourceExe=target\installer\release\logic-analyzer.exe installer\logic-analyzer.iss`
  (version from `needs.verify.outputs.version` via `env:`); then in a bash step `sha256sum` of
  `target/installer-out/logic-analyzer-setup-<version>.exe` into `<file>.sha256` written from that folder (file name only,
  R10); upload artifact `windows-installer` (the exe and its `.sha256`, `if-no-files-found: error`, retention 14); on
  failure upload the check's work folder as `windows-installer-logs`
- [X] T008 Add job `debian` to `.github/workflows/release.yml` (ubuntu-latest, timeout 40, `needs: verify`): checkout;
  `bash scripts/check-package.sh --release --work-dir "$RUNNER_TEMP/package-check"`; `sha256sum` of
  `$RUNNER_TEMP/package-check/a/logic-analyzer_<version>_amd64.deb` into its `.sha256` written from that folder; upload
  artifact `debian-package` (deb and `.sha256`, `if-no-files-found: error`, retention 14); on failure upload
  `$RUNNER_TEMP/package-check/logs` as `debian-package-logs`
- [ ] T009 Make T003 pass (`cargo test -p la-app --test release_workflow`), push the branch and start a trial run;
  fix what it shows until `verify`, `checks`, `windows` and `debian` pass. Record in research R3, R4, R5: whether Inno
  Setup was preinstalled, whether the installer start check found the window on the hosted runner (if not: add a
  `-NoStart` switch to `scripts/check-installer.ps1` that skips the start step and prints that it did, use it in the job,
  and say so in R4), the `changes` behaviour of the call, and the time of each job

**Checkpoint**: a trial run builds and checks both packages and offers them as artifacts.

## Phase 3: User Story 3 - A trial run without publishing (Priority: P2) — delivered by Phase 2

**Goal**: start by hand on any branch, get both files and their checksums as run results, no tag, no release.

**Independent Test**: quickstart S2.

- [X] T010 [US3] Extend `crates/app/tests/release_workflow.rs`: the artifact names `windows-installer` and
  `debian-package`, `retention-days: 14`, and the four file name patterns `logic-analyzer-setup-`, `.exe.sha256`,
  `logic-analyzer_`, `_amd64.deb.sha256` appear in `release.yml`
- [ ] T011 [US3] Download the artifacts of the trial run of T009 (`gh run download <id>`), run `sha256sum -c` on both
  `.sha256` files, confirm that no tag and no release were created (`gh release list`, `git ls-remote --tags origin`), and
  record the result and times in `specs/024-release-publishing/quickstart.md`

**Checkpoint**: user story 3 works on its own.

## Phase 4: User Story 1 - A maintainer publishes a release with one action (Priority: P1) 🎯 MVP

**Goal**: a pushed version tag on `main` ends in a release with the four files, the commit and the changes since the
previous release.

**Independent Test**: quickstart S4.

- [X] T012 [US1] Add job `publish` to `.github/workflows/release.yml` (ubuntu-latest, timeout 10): `needs: [verify,
  checks, windows, debian]`, `if: needs.verify.outputs.mode == 'release'`, `permissions: contents: write`; download both
  artifacts into one folder; `sha256sum -c` each `.sha256` there (fail on mismatch); `gh release create "$TAG" <4 files>
  --verify-tag --title "Logic Analyzer $VERSION" --generate-notes --notes "Built from commit $GITHUB_SHA."` with
  `GH_TOKEN: ${{ github.token }}`, every value through `env:` (R7, R8)
- [ ] T013 [US1] Check the notes format of T012 against R7 (does `--notes` together with `--generate-notes` keep both?) on
  a test release of a fork or of the branch (the `main` check of US2 is not yet in place); if not, build the notes from
  `gh api repos/{owner}/{repo}/releases/generate-notes -f tag_name=$TAG` plus the commit line and pass them with
  `--notes-file`; record the outcome in research R7; delete the test release and tag
  (`gh release delete <tag> --yes --cleanup-tag`)
- [X] T014 [US1] Extend `crates/app/tests/release_workflow.rs`: `publish` is the only job with `contents: write`, it
  `needs` `verify`, `checks`, `windows` and `debian`, its `if:` tests the release mode, and it runs `sha256sum -c` before
  `gh release create`

**Checkpoint**: tagging a commit publishes a complete release (the MVP).

## Phase 5: User Story 2 - A broken release is never published (Priority: P1)

**Goal**: mismatch, not on `main`, a failing check, an existing release → nothing published, the failed step named.

**Independent Test**: quickstart S3.

- [X] T015 [US2] In the `verify` step of `.github/workflows/release.yml`: the tag form check of data-model.md (a regular
  expression; a tag of another form stops with "not a version tag"), tag equals `v<crate version>` (else a message naming
  both), `git merge-base --is-ancestor "$GITHUB_SHA" origin/main` (else "not on main"), and `publish: true` on a ref that is
  not a tag fails
- [X] T016 [US2] In the `publish` job of `.github/workflows/release.yml`: before creating, `gh release view "$TAG" --json
  assets`; if the release exists with assets and `replace` is not `true` → fail with "release <tag> already has files; run
  by hand with replace"; if `replace` is `true` → `gh release upload "$TAG" <4 files> --clobber` and stop; and wrap
  `gh release create` so that on its failure an existing half-made release is deleted with `gh release delete "$TAG" --yes`
  (the tag is kept) before the job fails (R7)
- [ ] T017 [US2] Run the refusal cases of quickstart S3 (mismatch, not on `main`, `publish` on a branch, a failing check on
  a throw-away branch, an existing release, replace) and record each result in `specs/024-release-publishing/quickstart.md`;
  delete every test tag and release afterwards
- [X] T018 [US2] Extend `crates/app/tests/release_workflow.rs`: `verify` contains `merge-base --is-ancestor`, the tag regular
  expression, and the existing-release check (`gh release view`) and the cleanup (`gh release delete`) are in `publish`

**Checkpoint**: every deliberate failure publishes nothing.

## Phase 6: User Story 4 - Pre-release versions are marked as such (Priority: P3)

**Goal**: a suffixed version is a pre-release and never the latest.

**Independent Test**: a test tag `v<version>-test.1` (quickstart S4).

- [X] T019 [US4] In `publish` of `.github/workflows/release.yml`: when `needs.verify.outputs.prerelease == 'true'` add
  `--prerelease --latest=false` to `gh release create`; extend `crates/app/tests/release_workflow.rs` to assert both flags
  appear
- [ ] T020 [US4] Verify with a suffixed test release (quickstart S4) that it is marked pre-release and `gh release list`
  shows no change of "Latest"; delete it afterwards; record in `specs/024-release-publishing/quickstart.md`

## Phase 7: User Story 5 - The documentation says how to make a release and where to download (Priority: P3)

**Goal**: users find and verify the files; the maintainer makes a release from the guide.

**Independent Test**: a person follows the documents only.

- [X] T021 [P] [US5] Update `README.md`: a section "Downloading" before "Installing on Windows": the releases page
  (`https://github.com/kolod/logic-analyzer/releases`), which file is for which system, the files are not signed, and
  how to verify one against its `.sha256` (Debian `sha256sum -c <file>.sha256`; Windows PowerShell comparing
  `(Get-FileHash <file>).Hash` with the first word of the `.sha256` file, R10); point the Windows and Debian install
  sections to it
- [X] T022 [P] [US5] Update `CONTRIBUTING.md`: a section "Making a release" (set `version` in `crates/app/Cargo.toml`,
  merge, a trial run from Actions → Release → Run workflow, `git tag vX.Y.Z <commit on main>` and `git push origin
  vX.Y.Z`, the pre-release suffix, what each failure means and how to recover: fix, delete the tag and tag again, or a hand
  start on the tag with `publish` and `replace`)
- [X] T023 [P] [US5] Update `roadmap.md`: a row 024 for this feature; the "as needed" row loses "publishing the
  installer" (signing stays)

## Phase 8: Polish & Cross-Cutting

- [ ] T024 Run the local gate (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D
  warnings`, `cargo test --workspace --all-features`, `cargo deny --all-features check`) and a final trial run of the
  finished workflow
- [ ] T025 Walk through quickstart S1–S4 once more, tick each, and list in the PR what is left for after the merge (the
  first real release from `main`); confirm that no test tag or release remains (`gh release list`, `git ls-remote --tags
  origin`) and that the commit subjects follow CONTRIBUTING.md section 5 (`ci(release): ...`, `test(app): ...`,
  `docs: ...`)

## Dependencies & Execution Order

- Phase 1: T001 and T002 in parallel.
- Phase 2: T003 first (red); T004 (ci.yml) beside T005; T005 → T006 → T007 → T008 (one file) → T009.
- US3 (T010–T011) needs Phase 2 only.
- US1 (T012–T014) needs Phase 2; T013 needs T012.
- US2 (T015–T018) edits `verify` and `publish`, so after US1; T017 needs T015 and T016.
- US4 (T019–T020) after US2 (same job).
- US5 (T021–T023) any time after US1's design is fixed; three different files, in parallel.
- Polish last.

### Parallel opportunities

- T001 with T002; T004 with T005.
- T021, T022, T023 together, and while the trial runs of T009, T017 and T020 are running on GitHub.

## Implementation Strategy

- **MVP**: Phases 1–2 (a trial run works) and US1 (publishing). Merge only after US2 too: a release workflow without the
  refusals is not safe to have on `main`.
- **Then**: US4 and US5, small; polish.
- Test releases before the merge are made on a fork or with the `main` check off on a branch commit, and always deleted;
  the first real release is made after the merge by the maintainer.

## Notes

- The only Rust change is a static test; the application, the installer script (unless `-NoStart` is needed) and the
  package script are unchanged.
- Things that only happen after the merge: the first real release from `main`, and a user downloading it.
