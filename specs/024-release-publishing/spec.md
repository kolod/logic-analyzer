# Feature Specification: Publishing releases on GitHub (Windows and Debian)

**Feature Branch**: `024-release-publishing`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "github action for publishing on github releases (windows and debian)"

## Clarifications

### Session 2026-12-05

- Q: In what form are the checksums published? → A: a separate file `<file name>.sha256` next to each package (the
  SHA-256 of that one file, in the format `sha256sum` writes and checks).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A maintainer publishes a release with one action (Priority: P1)

The maintainer decides that the code on `main` is a release. They set the version of the application, merge it, and
mark that commit as version `X.Y.Z` (a version tag). Without any other step, the project's automation builds the
Windows installer (feature 022) and the Debian package (feature 023) from exactly that commit, checks both, and
publishes a GitHub release named after the version with the two files attached. Nothing is built on the maintainer's
own machine and nothing is uploaded by hand.

**Why this priority**: Today a release would mean building on two operating systems by hand and uploading files one by
one, which is slow and error-prone; the files a user downloads must come from a known commit. This is the whole value of
the feature.

**Independent Test**: Push a version tag for a test version on a fork or on the repository; within the expected time a
release page for that version exists with the Windows installer, the Debian package and a checksum file for each attached.

**Acceptance Scenarios**:

1. **Given** the version of the application on `main` is `X.Y.Z` and every check of that commit passed, **When** the
   maintainer pushes the tag `vX.Y.Z` on that commit, **Then** a release `X.Y.Z` is published with
   `logic-analyzer-setup-X.Y.Z.exe`, `logic-analyzer_X.Y.Z_amd64.deb`, and next to each its checksum file
   (`logic-analyzer-setup-X.Y.Z.exe.sha256`, `logic-analyzer_X.Y.Z_amd64.deb.sha256`).
2. **Given** a release was published, **When** a user downloads either file, **Then** it is the same file the
   automation built and checked for that tag (its SHA-256 matches the one in its `.sha256` file).
3. **Given** a release was published, **When** anyone looks at the release page, **Then** it names the commit it was
   built from and lists the changes since the previous release.

---

### User Story 2 - A broken release is never published (Priority: P1)

If anything goes wrong — the tag does not match the version in the code, the build or the check of either package fails,
or the tag is not on `main` — nothing is published: no release, and no release with only one of the two files. The
maintainer sees which step failed and why.

**Why this priority**: A release with a missing or broken file, or with files that do not match their version, reaches
users and is hard to take back. Being all-or-nothing is as important as publishing at all.

**Independent Test**: Push a tag whose version differs from the one in the code; the run fails at its first step with a
message that names both versions, and no release appears. Repeat with a deliberately failing package check.

**Acceptance Scenarios**:

1. **Given** the code says version `X.Y.Z`, **When** a tag `vX.Y.W` is pushed, **Then** the run stops before building,
   names both versions, and publishes nothing.
2. **Given** the Windows installer check fails, **When** the run ends, **Then** no release exists for that tag, even
   though the Debian package was built successfully (and vice versa).
3. **Given** a tag points to a commit that is not on `main`, **When** the run starts, **Then** it stops and publishes
   nothing.
4. **Given** a release for `X.Y.Z` already exists with files, **When** the tag is pushed again or the run is restarted,
   **Then** the existing files are not replaced silently; the run stops and says so, unless the maintainer explicitly
   asks to replace them.

---

### User Story 3 - A trial run without publishing (Priority: P2)

Before a real release, the maintainer can start the same process by hand on any branch and get the two files as
downloadable results of the run, without creating a tag or a release. This shows that a release would succeed and lets
someone try the files first.

**Why this priority**: It removes the risk of discovering a packaging problem only at release time, but releases can be
made without it.

**Independent Test**: Start the process by hand on a branch; it ends with both files available as results of the run,
and no tag or release is created.

**Acceptance Scenarios**:

1. **Given** any branch, **When** the maintainer starts the process by hand in trial mode, **Then** both files are built
   and checked exactly as for a release and offered as results of the run for a limited time, and no release is created.
2. **Given** the trial run's files, **When** they are compared with the ones a release of the same commit would publish,
   **Then** they are built the same way (same profile, same checks, same names).

---

### User Story 4 - Pre-release versions are marked as such (Priority: P3)

A version with a suffix (`X.Y.Z-beta.1`, `X.Y.Z-rc.1`) is published as a pre-release, so it is not shown to users as
the latest stable version.

**Why this priority**: Useful once there are testers; the first releases can be plain ones.

**Independent Test**: Push a tag `vX.Y.Z-rc.1` with the matching version in the code; the release is published and marked
as a pre-release, and the "latest" release stays the previous stable one.

**Acceptance Scenarios**:

1. **Given** the code version is `X.Y.Z-rc.1`, **When** the tag `vX.Y.Z-rc.1` is pushed, **Then** the release is marked
   as a pre-release and the files carry that version in their names.
2. **Given** a stable release exists, **When** a pre-release is published after it, **Then** the stable one stays marked as
   the latest.

---

### User Story 5 - The documentation says how to make a release and where to download (Priority: P3)

The README tells users where the released files are and which one to take; the contributing guide tells the maintainer
the steps of a release (set the version, merge, tag) and what to do when the run fails.

**Why this priority**: Needed once the first release exists, small.

**Independent Test**: A person who did not write the feature follows the contributing guide and makes a trial run and a
release; a user follows the README to the right download.

**Acceptance Scenarios**:

1. **Given** the README, **When** a user wants the program, **Then** it points to the releases page and says which file is
   for Windows and which for Debian.
2. **Given** the contributing guide, **When** the maintainer makes a release, **Then** the steps and the recovery from a
   failed run are written there.

### Edge Cases

- The tag is pushed while the commit's normal checks are still running or have failed: the release process runs its own
  checks of both packages and does not publish on a failure; it does not rely on another run having passed.
- The tag is deleted and pushed again on another commit: a release left from the first attempt is not overwritten
  silently (User Story 2, scenario 4).
- A tag that is not a version (`vnext`, `test`) is pushed: the process does not start, or stops at once without publishing.
- One of the two build machines is unavailable or slow: the run waits up to a time limit, then fails as a whole.
- The release process is changed in a pull request: the change can be tried with a trial run before it is merged.
- A version contains build metadata or an unusual pre-release form that Debian and Windows version rules order
  differently: the process accepts only the forms both handle (`X.Y.Z` and `X.Y.Z-<suffix>` with letters, digits and dots).
- Someone without write access pushes a tag to a fork: nothing is published to the project's releases.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Pushing a tag `vX.Y.Z` (or `vX.Y.Z-<suffix>`) to the repository MUST start the release process; tags of other
  forms MUST NOT publish anything.
- **FR-002**: Before building, the process MUST check that the tag's version equals the version of the application in the
  tagged commit and that the commit is on `main`, and stop with a message naming the mismatch otherwise.
- **FR-003**: The process MUST build the Windows installer on Windows and the Debian package on Debian 13 from the tagged
  commit, with the release build settings, using the existing build definitions of features 022 and 023 (no second
  description of the package layout).
- **FR-004**: The process MUST run, before publishing, the existing checks of both packages (the installer is installed,
  started and removed; the Debian package is linted, installed, started and removed in a clean system) and the quality
  checks of the repository on the tagged commit.
- **FR-005**: The process MUST publish only when both packages were built and checked; a failure of either MUST leave no
  release and no partial release for that tag.
- **FR-006**: The published release MUST be named after the version, carry the two files with their standard names
  (`logic-analyzer-setup-<version>.exe`, `logic-analyzer_<version>_amd64.deb`) and, next to each, a checksum file
  `<file name>.sha256` holding the SHA-256 of that file in the format `sha256sum` writes and checks; the checksums MUST be
  computed from the very files that were checked and are published; the release MUST name the commit it was built from, and list the changes since the previous release.
- **FR-007**: A version with a pre-release suffix MUST be published as a pre-release and MUST NOT become the latest
  release.
- **FR-008**: If a release for the version already has files, the process MUST NOT replace them unless the maintainer
  explicitly asks for it when starting the run by hand.
- **FR-009**: The process MUST be startable by hand in a trial mode on any branch, building and checking both packages as
  for a release and offering them as downloadable results of the run, without creating a tag or a release.
- **FR-010**: Only the step that publishes MUST have permission to write to the repository's releases; every other step
  MUST run with read-only access, and no secret beyond what the hosting service gives every run is needed.
- **FR-011**: The whole process MUST end, successfully or not, within a time limit, and report which step failed with its
  log.
- **FR-012**: The README MUST point users to the releases page and say which file is for which system, and that the files
  are not signed, and how to check a downloaded file against its `.sha256` file on Windows and on Debian; the
  contributing guide MUST describe the release steps and the recovery from a failed run.
- **FR-013**: The process MUST NOT change the code, the version, the tags or any branch; it only reads the commit and
  writes the release.

### Key Entities

- **Version tag**: `v` followed by the version of the application; marks the commit of a release.
- **Release**: the published page for one version: name, notes (changes since the previous release, the commit), the
  pre-release flag, and its files.
- **Release files**: the Windows installer, the Debian package, and one checksum file `<file name>.sha256` for each
  (four files).
- **Trial run**: a run started by hand that produces the same files as run results with a limited lifetime, and no
  release.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From pushing a version tag to a published release with both files takes under 30 minutes, with no manual
  step in between.
- **SC-002**: In every deliberate failure tried (version mismatch, a failing check of either package, a tag not on `main`,
  an existing release), no release or partial release is published, and the failed step is named.
- **SC-003**: In 100% of releases, every downloaded package matches the SHA-256 in its own `.sha256` file, and a user
  can check it with one command on each system.
- **SC-004**: A trial run on a branch gives both files within 30 minutes and creates no tag and no release.
- **SC-005**: A maintainer who has not made a release before makes one by following the contributing guide alone.
- **SC-006**: The Windows installer from a release installs and starts on Windows 10/11, and the Debian package from a
  release installs and starts on Debian 13, as their own checks require.

## Assumptions

- The repository is hosted on GitHub and uses its own automation and releases; the files are published there and nowhere
  else (no package repository, no store).
- The version is set by hand in the application's crate before the release; the process checks it but does not change
  it. The first release will be whatever version the maintainer chooses (currently `0.1.0`).
- The files are not signed (signing is a later feature); the README already warns about SmartScreen for Windows.
- Only `amd64` is built for Debian and only 64-bit Windows, as in features 022 and 023.
- Release notes are generated from the merged changes since the previous version tag; the maintainer may edit them on the
  release page afterwards.
- The existing scripts of features 022 and 023 can run on the hosted build machines (Windows with Inno Setup available or
  installable, Debian 13 in a container); where they cannot (for example a desktop session for the installer start
  check), the plan records what replaces that check.
- Trial-run results are kept for the hosting service's default retention or a shorter fixed period.
