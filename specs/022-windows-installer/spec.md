# Feature Specification: Windows installer and a quick installer check

**Feature Branch**: `022-windows-installer`

**Created**: 2026-12-03

**Status**: Draft

**Input**: User description: "022: make an installer with Inno Setup (update the README), and a PowerShell script for a quick check: a quick build, packing it into the installer, running the installer in silent mode, running the installed application."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Install the application on Windows like any other program (Priority: P1)

A person who is not a developer downloads one installer file, runs it, answers a few questions at most, and
afterwards finds the Logic Analyzer in the Start menu (and, if they chose it, on the desktop). They start it, it
works, and it is listed under "Installed apps" where they can remove it later. Nothing needs the Rust toolchain,
a command line or administrator rights.

**Why this priority**: Without an installer the application can only be used by people who build it from source.
This is the whole value of the feature.

**Independent Test**: Run the installer on a clean Windows 10/11 account, start the application from the Start menu,
then uninstall it from "Installed apps".

**Acceptance Scenarios**:

1. **Given** a Windows 10/11 account that has no copy of the application, **When** the person runs the installer and
   accepts the defaults, **Then** the application is installed for that account without a request for administrator
   rights, and it appears in the Start menu with its own icon and name.
2. **Given** the application is installed, **When** the person starts it from the Start menu, **Then** it opens its
   main window and works as it does when run from a build folder (the simulated device can capture and the six
   interface languages are present).
3. **Given** the application is installed, **When** the person opens "Installed apps" and removes it, **Then** the
   program files, the Start menu entries and the uninstall entry are gone, and the captures, session files and
   settings of the person are not deleted.
4. **Given** the installer is run on a system whose language is one the application supports, **When** it starts,
   **Then** its own pages are shown in that language, and in English for any other language.

---

### User Story 2 - Upgrade or reinstall over an existing installation (Priority: P2)

A person who has an older version installed runs the installer of a newer version. The installer recognises the
existing installation, replaces the program files in place, keeps the settings and files of the person, and leaves
one entry in "Installed apps" showing the new version. Running the same version again repairs the installation.

**Why this priority**: Every release after the first is an upgrade; an installer that leaves duplicates or loses
settings would be worse than none.

**Independent Test**: Install the version N, change a setting, install version N+1 (or the same version) over it,
check that the application starts, the setting is kept and there is one entry in "Installed apps".

**Acceptance Scenarios**:

1. **Given** version N is installed, **When** the installer of version N+1 is run, **Then** the application is
   replaced by N+1, one uninstall entry shows N+1, and the settings of the person are unchanged.
2. **Given** the application is running, **When** the installer is run, **Then** the person is told to close it (or
   it is closed with their consent) and files are not left half replaced.
3. **Given** a newer version is installed, **When** an installer of an older version is run, **Then** the person is
   warned before anything is replaced.

---

### User Story 3 - Check the whole installation path with one command (Priority: P2)

A developer changes something that could affect the package (a new resource, a new library, the icon, the version)
and wants to know within minutes whether the installer still builds, installs and starts the program. They run one
script. It makes a quick build, packs it into the installer, installs it silently into a temporary place, starts the
installed application, checks that it came up, and reports a clear pass or fail with the step that failed. The
installed copy and the settings the developer already has are not touched.

**Why this priority**: The installer is a part of the product only if it is exercised often; a slow or manual
check would be skipped, and a broken installer would be found by a user.

**Independent Test**: Run the script on a developer machine with the prerequisites; it ends with a pass and no
leftovers. Break something on purpose (remove a file the installer lists) and see that it ends with a fail naming
the packing step.

**Acceptance Scenarios**:

1. **Given** a machine with the prerequisites, **When** the developer runs the script with no arguments, **Then**
   it builds, packs, installs silently, starts the installed application, confirms that it is running, closes it,
   and reports success with the time each step took.
2. **Given** any step fails, **When** the script stops, **Then** it names the step, shows the reason and returns a
   failing exit code, so that it can be used in an automated job.
3. **Given** the script has finished (passed or failed), **When** the developer looks at the machine, **Then** the
   test installation is removed (unless they asked to keep it) and no program of theirs is left running.
4. **Given** a required tool is missing, **When** the script starts, **Then** it says which tool and how to get it
   before doing any work.
5. **Given** the developer asks for the installer only, or to keep the installation, **When** the script runs,
   **Then** it does that and nothing more.

---

### User Story 4 - The documentation says how to install and how to build the installer (Priority: P3)

The README tells a user how to install the application from the installer, and tells a developer how to build the
installer and how to run the quick check.

**Why this priority**: The feature is not usable without it, but it follows from the other stories.

**Independent Test**: A person who has not seen the project follows the README only, and gets an installed
application; a developer follows it and gets the installer and a passing check.

**Acceptance Scenarios**:

1. **Given** the README, **When** a user looks for how to install on Windows, **Then** they find the steps, the
   supported Windows versions and what to do about the USB driver of a device.
2. **Given** the README, **When** a developer looks for how to make the installer, **Then** they find the tool to
   install, the command, where the result is written and how to run the quick check.

### Edge Cases

- The installation folder path contains spaces, or non-Latin letters (for example in the account name).
- The application is running when the installer, or the uninstaller, is run.
- The installer is cancelled half-way: nothing is left half installed and no entry is added to "Installed apps".
- There is not enough free disk space.
- The installer is run twice at the same time.
- The installed application is started on a machine where the graphics driver is old: it fails in the same
  actionable way as the unpackaged build (this feature does not change that).
- The silent installation is run by an automated job with no desktop: it must not wait for input and must report
  an exit code.
- The version shown by the installer, by "Installed apps" and by the application itself is the same one.
- The installer file is not signed: Windows may show a warning on first run (see Assumptions).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The project MUST provide a script from which one installer file for Windows can be made (Inno Setup,
  as requested), kept in the repository and reproducible from a clean checkout and a release build.
- **FR-002**: The installer MUST install the application for the current user by default, without administrator
  rights, into a per-user program folder, and MUST offer the choice of a Start menu entry (always) and a desktop
  shortcut (optional, off by default).
- **FR-003**: The installed application MUST be the same program as the release build, with everything it needs to
  run (resources, six languages, icon); it MUST start and work after installation on Windows 10 and Windows 11
  with no tool of the developer installed.
- **FR-004**: The installer MUST register the application in "Installed apps" with its name, version, publisher,
  icon and a working uninstaller; the uninstaller MUST remove everything the installer put, and MUST NOT delete
  the captures, session files or settings of the person.
- **FR-005**: The name, the version and the licence shown by the installer MUST come from one source of truth in
  the repository (the workspace version and the licence file), not typed a second time.
- **FR-006**: The installer MUST show the licence (GPL-3.0) and MUST be shown in the language of the system when
  it is one of English, German, French, Spanish, Japanese, Ukrainian, and in English otherwise.
- **FR-007**: Running the installer of the same or a newer version over an existing installation MUST upgrade it
  in place (one "Installed apps" entry, settings kept); an older version over a newer one MUST warn first.
- **FR-008**: If the application is running, the installer and the uninstaller MUST ask the person to close it or
  close it with consent; they MUST NOT leave files half replaced.
- **FR-009**: The installer MUST support a silent mode that asks nothing, shows no window that waits for input,
  accepts a target folder, writes a log file and returns a non-zero exit code on failure.
- **FR-010**: The installer MUST NOT install or change a USB driver; the README MUST describe how to get device
  access on Windows (constitution, "Device access").
- **FR-011**: The project MUST provide a PowerShell script that, with one command and no required arguments,
  makes a quick build, packs it into the installer, installs it silently into a temporary folder, starts the
  installed application, confirms that it started and stayed running for a short time, closes it, removes the
  test installation and reports pass or fail.
- **FR-012**: The script MUST report each step with the time it took, MUST name the failing step with the reason,
  MUST return a non-zero exit code on failure and zero on success, and MUST NOT wait for input.
- **FR-013**: The script MUST NOT touch an installation, a setting or a running program that the developer has
  made outside the test; the test installation and its data folder MUST be separate, and MUST be removed at the
  end unless the developer asks to keep them.
- **FR-014**: A "quick build" MUST be a build that is faster than a full release build and is good enough to prove
  the packaging (the script says which one it used); the script MUST offer a switch for the full release build,
  a switch to reuse an existing build, and a switch to stop after the installer is made.
- **FR-015**: The script MUST check, before doing any work, that the tools it needs are present (the Rust
  toolchain, the installer compiler) and say how to get a missing one.
- **FR-016**: The README MUST describe the installation for users, the building of the installer, the quick check
  and the prerequisites; the user guide MUST mention where the application and its data are after installation.
- **FR-017**: The files for the installer MUST follow the repository rules for scripts and documents (English
  text, no tracked build output), and the installer file MUST NOT be committed.

### Key Entities

- **Installer**: the one file a user downloads; has a name, a version, a language list and an uninstaller.
- **Installation**: the program files in the per-user folder, the Start menu entries and the uninstall entry; does
  not include the captures, session files or settings of the person.
- **Quick check**: one run of the script; has steps (build, pack, install, start, verify, clean up), the time of
  each, and a result.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A person with a clean Windows 10 or 11 account goes from the downloaded installer to the running
  application in under 2 minutes and 5 clicks or fewer with the defaults, with no administrator prompt.
- **SC-002**: After uninstalling, no program file, shortcut or uninstall entry of the application remains, and
  100% of the captures, session files and settings of the person are still there.
- **SC-003**: Installing the same version again, and a newer version over an older one, each leave exactly one
  "Installed apps" entry and keep the settings, in 100% of the runs of the check.
- **SC-004**: The quick check of the whole path (build already done) finishes in under 3 minutes on a developer
  machine, and in under 15 minutes from a clean build.
- **SC-005**: A deliberate break in the package (a missing file, a wrong version) makes the quick check fail with
  the name of the step in 100% of the cases tried.
- **SC-006**: A person who has only the README can install the application, and a developer can make the
  installer and run the check, on the first attempt.

## Assumptions

- The installer is for Windows 10/11 on x86-64 only; Debian 13 has its own way of installing and is out of scope.
- The installer is not code-signed in this feature, so Windows SmartScreen may warn on first run; signing is a
  later decision (it needs a certificate the project does not have).
- Publishing the installer as a release asset in CI is a later feature; here it is made locally and by the check
  script. The installer does not check for updates on its own.
- The installed application writes its settings and files outside its program folder, so an upgrade or an
  uninstall does not touch them (to be confirmed in planning against where the application keeps them).
- The USB driver (WinUSB) is not installed by the installer; the device documentation already describes it, and
  the README will link to it. Bundling a driver is out of scope.
- Associating the `lasession` session files with the application (the session icon already exists) is out of
  scope here; it can be added later without changing the rest.
- The developer who runs the check has Inno Setup installed (the script says how); CI does not run the check yet.
- A quick build means the build profile and flags that give the shortest time that still produces a working
  executable; the exact choice is made in planning.
