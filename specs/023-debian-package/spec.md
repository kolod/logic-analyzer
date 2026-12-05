# Feature Specification: Debian package

**Feature Branch**: `023-debian-package`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "debian package"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Install the application on Debian 13 like any other program (Priority: P1)

A person who is not a developer downloads one `.deb` file on Debian 13 and installs it with the package manager (a
double click in the software centre, `apt install ./file.deb`, or `dpkg -i`). Everything the program needs from the
system is fetched automatically. Afterwards **Logic Analyzer** is in the applications menu with its icon, it starts, it
works with the simulated device, and it is listed with the other installed packages where it can be removed later.
Nothing needs the Rust toolchain or a build step.

**Why this priority**: Without a package the application can only be used by people who build it from source. This is
the whole value of the feature.

**Independent Test**: On a clean Debian 13 desktop (or a clean Debian 13 container with a virtual display), install
the file, find the program in the menu, start it, then remove the package.

**Acceptance Scenarios**:

1. **Given** a Debian 13 system that has no copy of the application, **When** the person installs the package with
   the package manager, **Then** the installation succeeds without any manual step and without a request to install
   anything else by hand.
2. **Given** the package is installed, **When** the person opens the applications menu, **Then** "Logic Analyzer" is
   listed with its own icon and name, in the right category, and starting it opens the main window.
3. **Given** the package is installed, **When** the person starts the program from a terminal, **Then** it runs
   as the unpackaged build does (the simulated device captures, the six interface languages are present).
4. **Given** the package is installed, **When** the person removes it, **Then** the program files, the menu entry
   and the other files the package put are gone, and the settings, logs, captures and session files of the person are
   not deleted.

---

### User Story 2 - A plugged-in WeAct analyzer works without administrator rights (Priority: P1)

A person plugs in the WeAct LogicAnalyzer V1 after installing the package. The package has put the access rule for it
in place, so the board can be opened by the logged-in user without `sudo`, without editing system files by hand and
without logging out. A person who installs the package while the board is already plugged in only has to unplug it and
plug it in again.

**Why this priority**: The project's constitution requires the documentation to say how to get device access on
each operating system; a package that does it by itself is the best form of that, and without it the first real
capture fails with an access error.

**Independent Test**: Install the package, plug in the board (or replay the rule on a test device node), start
the program, and see the board listed as usable instead of reporting an access problem.

**Acceptance Scenarios**:

1. **Given** the package is installed, **When** the person plugs in the WeAct analyzer, **Then** the logged-in user can
   open it with no additional step and no administrator rights.
2. **Given** the package is installed while the board is plugged in, **When** the installation finishes, **Then** the
   system's device rules are reloaded, so that unplugging and plugging in again is enough.
3. **Given** the package is removed, **When** the person looks at the system's device rules, **Then** the rule the
   package added is gone and no other rule is touched.

---

### User Story 3 - Upgrade over an older version and reinstall (Priority: P2)

A person who has an older version installed installs a newer package. It replaces the program in place, keeps the
settings and files of the person, and the package manager shows one entry with the new version. Installing the same
version again repairs the installation. Installing an older package over a newer one is allowed by the package
manager only as an explicit downgrade, and nothing about the person's data changes either way.

**Why this priority**: Every release after the first is an upgrade; an upgrade that loses settings or leaves stray
files would be worse than no package.

**Independent Test**: Install version N, change a setting, install version N+1 (or the same version) over it, check
that the program starts and the setting is kept, and that the package manager lists one entry.

**Acceptance Scenarios**:

1. **Given** version N is installed, **When** the package of version N+1 is installed, **Then** the program is
   replaced by N+1, the package manager lists N+1, and the settings of the person are unchanged.
2. **Given** the program is running, **When** the package is upgraded, **Then** the installation completes and
   the running program keeps working until the person restarts it, with no half replaced file.

---

### User Story 4 - Check the whole packaging path with one command (Priority: P2)

A developer changes something that could affect the package (a new resource, a new library, the icon, the version,
the device rule) and wants to know within minutes whether the package still builds, installs on a clean Debian 13 and
starts the program. They run one script. It builds the program, makes the package, checks it with the usual package
checking tools, installs it in a clean Debian 13 environment, starts the installed program on a virtual display,
confirms that it came up, removes the package, and reports a clear pass or fail with the step that failed. The
developer's own system is not changed.

**Why this priority**: The package is a part of the product only if it is exercised often; a slow or manual check
would be skipped, and a broken package would be found by a user. It mirrors the check of the Windows installer.

**Independent Test**: Run the script on a developer machine with the prerequisites; it ends with a pass and no
leftovers. Break something on purpose (remove a file the package lists) and see that it ends with a fail naming the
packaging step.

**Acceptance Scenarios**:

1. **Given** a machine with the prerequisites, **When** the developer runs the script with no arguments, **Then**
   it builds, packages, checks, installs in a clean environment, starts the installed program, confirms that it is
   running, removes the package, and reports success with the time each step took.
2. **Given** any step fails, **When** the script stops, **Then** it names the step, shows the reason and returns a
   failing exit code, so that it can be used in an automated job.
3. **Given** the script has finished (passed or failed), **When** the developer looks at the machine, **Then** the
   test environment is removed (unless they asked to keep it) and the developer's own installed programs, settings
   and running programs are untouched.
4. **Given** a required tool is missing, **When** the script starts, **Then** it says which tool and how to get it
   before doing any work.
5. **Given** the developer asks for the package only, or to keep the test environment, **When** the script runs,
   **Then** it does that and nothing more.

---

### User Story 5 - The documentation says how to install and how to build the package (Priority: P3)

The README tells a user how to install the application from the package, including the device access, and tells a
developer how to build the package and how to run the check.

**Why this priority**: The feature is not usable without it, but it follows from the other stories.

**Independent Test**: A person who has not seen the project follows the README only and gets an installed
application; a developer follows it and gets the package and a passing check.

**Acceptance Scenarios**:

1. **Given** the README, **When** a user looks for how to install on Debian, **Then** they find the steps, the
   supported Debian version and architecture, and what to do about the USB device access.
2. **Given** the README, **When** a developer looks for how to make the package, **Then** they find the tools to
   install, the command, where the result is written and how to run the quick check.

### Edge Cases

- The package is installed on a system that is not Debian 13 (an older Debian, Ubuntu): the package manager says the
  dependencies cannot be met, instead of installing a program that cannot start.
- The package is installed on a system with a different processor architecture: the package manager refuses it.
- A needed library is missing and the person uses `dpkg -i` without the package manager: the missing packages are
  named, and `apt install -f` completes the installation.
- The package is installed or removed on a system with no desktop (a server, a container): the installation still
  succeeds; menu entries and icon caches are only refreshed where those tools exist.
- The device rule already exists because the person copied it by hand as the device documentation describes: the
  package does not fail or duplicate it, and removing the package does not leave the system in a broken state.
- The installed program is started on a machine where the graphics driver is old: it fails in the same actionable
  way as the unpackaged build (this feature does not change that).
- The version shown by the package manager, by the installer file name and by the application itself is the same one.
- The build is run twice from the same sources: the two packages carry the same content.
- The package is installed for a person whose language is not one of the six: the program starts in English, as
  before.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The project MUST provide a way to build one Debian package (`.deb`) of the application for Debian 13
  from a clean checkout, kept in the repository and reproducible: the same sources give a package with the same
  content.
- **FR-002**: The package MUST install and remove with the standard package tools, and MUST declare everything the
  program needs from the system so that the package manager fetches it; installing on a clean Debian 13 desktop MUST
  need no manual step.
- **FR-003**: The installed application MUST be the same program as the release build, with everything it needs to
  run (resources, six languages, icon); it MUST start and work after installation with no tool of the developer
  installed.
- **FR-004**: The package MUST add the application to the desktop menu with its name, a comment, its category and
  its icon in the sizes the project has, using the files the project already keeps for that
  (`packaging/linux/`), and MUST refresh what the desktop needs to show them only where those tools exist.
- **FR-005**: The package MUST install the access rule for the WeAct LogicAnalyzer V1 (the rule the project already
  keeps) so that the logged-in user can open the device without administrator rights, and MUST reload the device
  rules on installation and removal; it MUST NOT change any other rule.
- **FR-006**: Removing the package MUST remove everything the package installed, and MUST NOT delete the settings, logs,
  captures or session files of any user; a purge MUST NOT touch them either.
- **FR-007**: Installing a newer or the same version over an installed one MUST upgrade it in place, with one entry
  in the package list and the settings of the person kept; an upgrade while the program runs MUST NOT leave a half
  replaced file.
- **FR-008**: The package MUST carry the licence (GPL-3.0) and a copyright file that lists the licences of what it
  includes (the notices the project already keeps), and a changelog with the version.
- **FR-009**: The name, the version, the maintainer, the description and the licence of the package MUST come from one
  source of truth in the repository (the application crate's version and the licence file), not typed a second time.
- **FR-010**: The package MUST pass the standard Debian package checks without errors (and with no warnings that the
  project has not explicitly accepted and written down).
- **FR-011**: The project MUST provide a script that, with one command and no required arguments, builds the program,
  makes the package, checks it, installs it into a clean Debian 13 environment, starts the installed program on a
  virtual display, confirms that it started and stayed running for a short time, removes the package, verifies that
  the removal left nothing behind, and reports pass or fail.
- **FR-012**: The script MUST report each step with the time it took, MUST name the failing step with the reason, MUST
  return a non-zero exit code on failure and zero on success, and MUST NOT wait for input.
- **FR-013**: The script MUST NOT change the developer's own system: the test installation happens in a throw-away
  environment that is removed at the end unless the developer asks to keep it, and no program of the developer's is
  stopped.
- **FR-014**: The script MUST offer switches to build the package only, to reuse an existing build, to keep the test
  environment and to use a faster build for the check; it MUST say which build it used.
- **FR-015**: The script MUST check, before doing any work, that the tools it needs are present (the Rust toolchain, the
  package build and check tools, the means to make the clean environment) and say how to get a missing one.
- **FR-016**: The README MUST describe the installation for users (steps, supported Debian version and architecture,
  the device access, how to remove), the building of the package, the quick check and the prerequisites; the user
  guide MUST say where the program, its settings and its logs are after installation.
- **FR-017**: The files for the package MUST follow the repository rules for scripts and documents (English text, no
  tracked build output), and the package file MUST NOT be committed.

### Key Entities

- **Package**: the one `.deb` file a user downloads; has a name, a version, an architecture, a list of what it needs
  from the system, the files it installs, and the actions it takes on installation and removal.
- **Installation**: the program files, the menu entry, the icon, the device rule and the documents the package put
  on a system; does not include the settings, logs, captures or session files of any person.
- **Quick check run**: one run of the script; has steps (prerequisites, build, package, lint, install, start, remove),
  the time of each, and a result.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A person on a clean Debian 13 desktop goes from the downloaded file to the running application in under
  2 minutes, with one install command (or one double click) and no other manual step.
- **SC-002**: After removing the package, no file, menu entry or device rule that the package installed remains, and
  100% of the settings, logs, captures and session files of the users are still there.
- **SC-003**: Installing the same version again, and a newer version over an older one, each leave exactly one entry
  in the package list and keep the settings, in 100% of the runs of the check.
- **SC-004**: After installation, a plugged-in WeAct analyzer is opened by the logged-in user without `sudo` and
  without any other step than plugging it in, on the first attempt.
- **SC-005**: The package checking tools report no errors and no unaccepted warnings for the package.
- **SC-006**: The quick check of the whole path finishes in under 5 minutes on a developer machine with a warm build,
  and in under 20 minutes from a clean build.
- **SC-007**: A deliberate break in the package (a missing file, a wrong version, a missing dependency) makes the
  quick check fail with the name of the step in 100% of the cases tried.
- **SC-008**: Two builds from the same sources give packages with identical content.
- **SC-009**: A person who has only the README can install the application, and a developer can make the package and
  run the check, on the first attempt.

## Assumptions

- The package is for Debian 13 ("trixie") on 64-bit x86 (`amd64`) only. Other architectures (for example `arm64` for a
  Raspberry Pi) and other distributions (Ubuntu, Fedora) are out of scope and can be added later without changing
  what is built here. The package is not meant to be uploaded to the Debian archive: it follows the Debian policy
  where that is cheap, not the whole procedure of becoming an official package.
- The package is built from the already compiled release program (a binary package built with the project's own
  build), not by a source package that the Debian build servers would rebuild.
- Publishing the package as a release asset or in an apt repository, and signing it, is a later feature; here it is made
  locally and by the check script.
- The check script runs on Debian 13 or in a Debian 13 container (which also lets a developer on another system run it);
  CI does not run it yet, but the Debian job of CI could later.
- The rule for the WeAct board is the one already in `packaging/linux/` and in the device documentation; the package
  only puts it where the system reads it. Devices of other drivers get their rules when those drivers need them.
- The desktop file, the icons and the session-file type already exist in `packaging/linux/` and
  `crates/app/assets/icon/`; whether the package registers the `.lasession` association depends on whether the
  application can open a file given on its command line, which it cannot yet, so the package leaves the association
  out unless that changes (decided in planning).
- The installed application writes its settings and logs outside the program folder, so an upgrade or a removal does not
  touch them.
- The developer who runs the check has what the script needs (it says how to get it); a fast build means the build
  profile the Windows installer check already introduced.
