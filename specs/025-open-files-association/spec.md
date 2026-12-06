# Feature Specification: Opening files from the command line and the `.lasession` association

**Feature Branch**: `025-open-files-association`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "відкриття файлів з командного рядка та асоціація .lasession" (opening files from the command
line and the `.lasession` association)

## Clarifications

### Session 2026-12-06

- Q: What happens when a file is opened from outside while the program is already running? → A: only one copy of the
  program runs; a second start hands its files to the running window, which opens each in a new tab (or shows the tab
  that already has it) and comes to the front. Unsaved tabs are not touched, so nothing is asked. (Since feature 026 the
  tabs of a run and their temporary files live in one shared folder, which two copies would overwrite.)
- Q: What happens with several files on the command line (or several files opened together from the file manager)? →
  A: each opens in its own tab, in the order given, and the last one is shown; a file that cannot be opened gets the usual
  message and the others still open.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open a saved session by double-clicking it (Priority: P1)

A person has saved a capture as a `.lasession` file. In the file manager (Windows Explorer, or the file manager of the
Debian desktop) the file shows as a Logic Analyzer session, and a double click opens the program with that capture
in a tab of its own: the signals, channel names, colours, markers and zoom as they were saved. The tabs of the previous
run are restored as at any start (feature 026); the file's tab is added at the end and shown. "Open with" also offers Logic
Analyzer. This works after installing the program with the Windows installer or the Debian package, with no manual
setting.

**Why this priority**: This is how people expect to open their documents; today a double click does nothing useful, and
the installer and the package had to leave the association out because of it.

**Independent Test**: Install the program, save a session, close the program, double-click the file: the program starts
with that capture shown in its tab, labelled with the file's name, and the file's name in the window title.

**Acceptance Scenarios**:

1. **Given** the program is installed and a valid `.lasession` file exists, **When** the person double-clicks it,
   **Then** the program starts and shows that session in a new tab, as **File → Open** would.
2. **Given** the program is installed, **When** the person looks at a `.lasession` file in the file manager, **Then** it is
   described as a Logic Analyzer session and "Open with" lists Logic Analyzer.
3. **Given** a session was opened by a double click, **When** the person saves, **Then** the same file is written (it is
   the current file) and it appears at the top of **Recent files**.
4. **Given** the program is uninstalled (Windows) or the package removed (Debian), **When** the person looks at a
   `.lasession` file, **Then** no association to the removed program remains, and the file itself is untouched.

---

### User Story 2 - Open a file named on the command line (Priority: P1)

A person (or a script, or another program) starts `logic-analyzer <path to a .lasession file>`. The program starts with
that file open in a tab. A relative path is taken from the folder the command was started in. Several files open in
several tabs. Without a file name the program starts as today.

**Why this priority**: The double click of user story 1 is built on it, and it is useful on its own (scripts, shortcuts,
terminal work).

**Independent Test**: From a terminal, start the program with a session file as its argument; the session is shown.
Start it with a missing file; the program opens with a clear message and no capture.

**Acceptance Scenarios**:

1. **Given** a valid session file, **When** the program is started with its path (absolute or relative, with spaces or
   non-Latin letters in it), **Then** the session is shown in a new tab.
2. **Given** a path that does not exist, cannot be read, or is not a valid session, **When** the program is started with it,
   **Then** the window opens as for a start without a file (with the tabs of the previous run), and the same message
   that **File → Open** gives for that file says what is wrong; nothing else is lost or changed.
3. **Given** no argument, **When** the program starts, **Then** it behaves exactly as before this feature.
4. **Given** several file names, **When** the program starts, **Then** each file opens in its own tab, in the order
   given, and the last one is shown; a file that cannot be opened gets its message and the others still open.
5. **Given** a file that is already open in a tab (restored from the previous run), **When** the program is started with
   it, **Then** that tab is shown and no second tab is made for it.

---

### User Story 3 - Opening a file while the program is already running (Priority: P2)

The program is open, perhaps with unsaved tabs, and the person double-clicks another session file (or starts the
program again with a file from a terminal).

**Why this priority**: It happens often once double clicks work; the behaviour must never lose an unsaved capture, but
the first two stories work without it.

**Independent Test**: With the program open and an unsaved capture, double-click a session file; the running window
comes to the front with the file in a new tab, the unsaved capture is untouched in its tab, and no second window
appears.

**Acceptance Scenarios**:

1. **Given** the program is running, **When** the person double-clicks a session file, **Then** no second copy of the
   program stays running: the running window opens the file in a new tab at the end, shows it and comes to the front.
2. **Given** the program is running with unsaved tabs, **When** a file is opened this way, **Then** nothing is asked and
   every other tab stays as it was.
3. **Given** the file is already open in a tab, **When** it is opened this way, **Then** that tab is shown and the window
   comes to the front.
4. **Given** the running window is busy (a capture runs, a file is being saved or read), **When** a file is opened this
   way, **Then** it is opened as soon as tabs can be switched again, in the order the files came; nothing is dropped.
5. **Given** the program is started again without a file while it runs, **When** the second start happens, **Then** the
   running window comes to the front and nothing else changes.

---

### User Story 4 - The checks and the documentation cover it (Priority: P3)

The quick installer check and the quick package check verify the association, and the user guide says how to open a file
by double click and from the command line.

**Why this priority**: Keeps the feature working through later changes; small.

**Independent Test**: Run both quick checks; they pass and report the association. Read the user guide.

**Acceptance Scenarios**:

1. **Given** the quick installer check, **When** it runs, **Then** it verifies that the installed program is registered for
   `.lasession` and that uninstalling removes the registration.
2. **Given** the quick package check, **When** it runs, **Then** it verifies that the file type is known after installing
   (a `.lasession` file is recognised as a Logic Analyzer session and associated with the program) and unknown after
   removal.
3. **Given** the user guide, **When** a person reads "Saving and opening", **Then** it describes the double click, the
   command line and what happens when the program is already open.

### Edge Cases

- The file is very large: the same progress dialog with **Cancel** as **File → Open** shows; cancelling leaves the program
  open with no capture.
- The file is on a removable drive or a network share that is slow or disappears during loading: the same error as
  **File → Open**, the program stays open.
- The file has the `.lasession` extension but another content (or is damaged): it is refused with the existing message;
  the program stays open.
- The argument is not a file name but looks like an option (starts with `-`): it is not treated as a file; unknown options
  are reported, not silently ignored.
- The path contains spaces, non-Latin letters (`Ж`, Japanese), or is very long: it opens.
- The person has another program associated with `.lasession` already: installing makes Logic Analyzer available in
  "Open with"; whether it becomes the default follows the system's rules (on Windows the user may be asked once).
- The running window is closing (its tabs are being kept) when a second start hands it a file: the second start does
  not lose the file; it waits for the first copy to end and then starts as a normal start with that file.
- The running copy does not answer (it hangs): after a short wait the second start tells the person so (message and log)
  instead of starting a second copy that would overwrite the shared tabs.
- Another user of the same computer runs the program: each user has their own copy and tabs (the single copy is per
  user).
- Many files are opened together (for example 50 selected in the file manager): each gets its tab; only the two tabs
  used last stay in memory, as for any tabs (feature 026).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The program MUST accept file paths as command-line arguments and open each at start as **File → Open**
  does: in a tab of its own (or the tab that already has the file), with the same loading, progress, cancel, errors,
  warnings, window title and recent-files entry. The tabs of the previous run are restored first.
- **FR-002**: A relative path MUST be resolved against the folder the program was started in; paths with spaces,
  non-Latin letters and long paths MUST work on both systems.
- **FR-003**: A path that cannot be opened MUST leave the program running in its normal empty state and show the same
  message **File → Open** would show for that file; the reason MUST also be logged.
- **FR-004**: With several paths the program MUST open each in its own tab, in the order given, and show the last one; a
  path that cannot be opened MUST NOT stop the others. An argument starting with `-` MUST NOT be taken as a file, and
  an unknown option MUST be reported (message and log).
- **FR-005**: Without arguments the program MUST behave exactly as before.
- **FR-006**: The Windows installer MUST register `.lasession` for the installing user (no administrator rights, as the
  installer is per user): a file type named "Logic Analyzer session" with an icon, opened by the installed program with the
  file as its argument, and listed in "Open with"; uninstalling MUST remove exactly this registration.
- **FR-007**: The Debian package MUST install the description of the file type (`application/x-logic-analyzer-session`,
  pattern `*.lasession`, the name "Logic Analyzer session") so that the desktop's file manager recognises the files and
  offers the program; removing the package MUST remove it.
- **FR-008**: At most one copy of the program MUST run per user. A second start MUST hand its paths (resolved against its
  own starting folder) to the running copy and end; the running window MUST open them as in FR-001 and FR-004 and come
  to the front. A path handed over while the window is busy MUST be opened as soon as tabs can be switched. No tab may be
  changed, closed or lost by this (Principle I).
- **FR-008a**: If the running copy cannot be reached or does not answer within a few seconds, the second start MUST tell
  the person and log it, and MUST NOT start a second copy that uses the same tabs folder.
- **FR-009**: The quick installer check and the quick package check MUST verify the association after installation and
  its absence after removal, and fail with a named step otherwise.
- **FR-010**: The user guide MUST describe opening by double click and from the command line, with the behaviour when the
  program is already open; the README's install sections MUST mention that `.lasession` files open with the program.
- **FR-011**: Every new message MUST be translated into the six interface languages (Principle VII).

### Key Entities

- **Session file**: a `.lasession` file as defined in feature 003; nothing in its format changes.
- **File-type registration**: what the installer (Windows) or the package (Debian) tells the system: the extension, the
  type name, the icon, the program that opens it, and how the file is passed to it.
- **Start request**: the program started with zero, one or more arguments, which become "nothing to open" or "open
  these files, each in a tab", together with the folder it was started in.
- **Running copy**: the one copy of the program of a user; it receives the start requests of later starts.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After a fresh installation on Windows 10/11 or Debian 13, a double click on a saved session opens it in the
  program in 100% of tries, with no setting changed by hand.
- **SC-002**: A session opened by a double click or from the command line shows exactly what **File → Open** shows for the
  same file (same channels, names, colours, markers, zoom).
- **SC-003**: A missing or damaged file given on the command line never prevents the program from starting; the person
  sees what is wrong within the same time **File → Open** needs to report it.
- **SC-004**: After uninstalling or removing the package, no association with the removed program remains, checked by
  both quick checks.
- **SC-005**: No unsaved capture is ever lost because a file was opened from outside the program.
- **SC-006**: A file double-clicked while the program runs is shown in the running window within 2 seconds plus the time
  **File → Open** needs to read it, and no second window appears.

## Assumptions

- Only `.lasession` is associated; other formats (`.sr` import, exports) are not, and nothing in the session format
  changes.
- The program has one window with tabs (feature 026); files opened from outside go into its tabs.
- The Windows registration is per user (like the installer); a system-wide installation is out of scope.
- On Debian the existing desktop entry already declares the type and `%f`; the type description file in
  `packaging/linux/logic-analyzer-session.xml` exists and only has to be installed. A dedicated icon for session files
  may reuse the program icon.
- macOS and other systems are out of scope, as for the whole project.
- Several windows are out of scope: one window per user, with tabs.
