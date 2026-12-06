# Feature Specification: Tabs for working with several captures at once

**Feature Branch**: `026-capture-tabs`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description (translated from Ukrainian): "Add tabs at the bottom of the window for working with several
files at once. A new capture is made in the leftmost tab, replacing the data that was there. Between this tab and the
next ones there is a `>>` button that moves this tab to the right and puts an empty tab in its place, as in the first
version of Saleae Logic. The context menu of a tab lets you copy channel names and analyzers between tabs. Save saves the
current tab." A screenshot of Saleae Logic 1 shows the tab row: a **Capture** tab, a `>>` button, a tab labelled with
its capture settings ("500 MHz, 50 B…") and a cog that opens a menu with **Close** and **Copy →** *Analyzers (replace)*,
*Channel settings*, *All settings*, each with a submenu.

## Clarifications

### Session 2026-12-05

- Q: How many tabs keep their capture in memory? → A: only the two most recently used tabs; the others are unloaded.
- Q: What happens to an unloaded tab? → A: a tab whose data are saved in its file is simply unloaded and read back from
  that file when it is shown again; a tab with unsaved data is first written to a temporary file of the program and read
  back from there.
- Q: Are the tabs kept between runs? → A: yes; at start the program restores the tabs of the previous run (their order,
  which one was shown, their files and their unsaved data from the temporary files).
- Q: What happens when the window is closed while tabs have unsaved changes? → A: the window closes without a question;
  every unsaved tab (the **Capture** tab included) is written to a temporary file and restored at the next start; a running
  capture is stopped and kept the same way. Closing a single tab still asks **Save / Discard / Cancel**.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Keep a capture and make the next one (Priority: P1)

An engineer captures a bus, looks at it, and wants to capture again without losing the first one. They press `>>` next
to the **Capture** tab: the capture moves into its own tab to the right, and the **Capture** tab is empty and ready. The
next capture goes into the **Capture** tab. Now both captures are open; clicking a tab shows it, with its own channels,
decoders, markers and zoom. This can be repeated: every `>>` keeps one more capture.

**Why this priority**: Comparing captures (before and after a fix, two runs of the same bus) is the reason for tabs; it
is the core of the feature and works without files.

**Independent Test**: Capture with the simulated device, press `>>`, capture again with other settings; two tabs exist,
each shows its own capture and settings, and switching between them is instant and changes nothing in either.

**Acceptance Scenarios**:

1. **Given** the **Capture** tab holds a capture, **When** the person presses `>>`, **Then** a new tab appears just right of
   `>>` holding that capture with everything that belongs to it (channels, names, colours, decoders, markers, zoom, the
   unsaved state, the file if it had one), and the **Capture** tab is empty.
2. **Given** several tabs, **When** the person clicks one, **Then** the window shows that tab's capture and its settings,
   the window title shows its name, and the other tabs are unchanged.
3. **Given** the person starts a capture, **When** it runs and ends, **Then** it goes into the **Capture** tab, whichever tab
   was shown when it started, and the window switches to the **Capture** tab.
4. **Given** the **Capture** tab holds an unsaved capture, **When** a new capture is started, **Then** the person is asked
   **Save**, **Discard** or **Cancel** exactly as today (a remembered answer applies); the other tabs are never touched by
   a new capture.
5. **Given** a capture is running, **When** the person looks at `>>`, **Then** it is unavailable until the capture has
   ended (the running capture cannot be moved).

---

### User Story 2 - Open and save files in tabs (Priority: P1)

**File → Open** and **Recent files** open a file in a new tab to the right of the others, so a file never replaces the
capture in the **Capture** tab or another open file. **Save** and **Save as** act on the shown tab only. Each tab knows
its own file and its own unsaved state.

**Why this priority**: Working with several files is the second half of the request; saving the wrong tab or losing one
must be impossible.

**Independent Test**: Open two session files and make a capture; edit a channel name in one file's tab and save; only
that file changes, the capture stays unsaved, the other file is unchanged.

**Acceptance Scenarios**:

1. **Given** any tabs, **When** the person opens a file, **Then** it opens in a new tab at the right end and that tab is
   shown; no other tab changes.
2. **Given** a file is already open in a tab, **When** the person opens the same file again, **Then** its tab is shown
   instead of a second copy.
3. **Given** the shown tab has unsaved changes, **When** the person presses **Save**, **Then** that tab is written to its
   file (or **Save as** is asked when it has none) and only that tab's unsaved mark goes away.
4. **Given** the **Capture** tab is saved to a file, **When** the person continues, **Then** the tab keeps being the
   **Capture** tab (the next capture still goes there) and shows the file name; a new capture into it asks first if it has
   unsaved changes, as in user story 1.
5. **Given** a tab has unsaved changes, **When** its label is seen, **Then** it carries the unsaved mark (as the window title
   does today), and the window title shows the shown tab's name and mark.

---

### User Story 3 - Close tabs and the program without losing data (Priority: P1)

A tab other than **Capture** can be closed from its menu (a right click on the tab) or with the keyboard.
Closing a tab with unsaved changes asks **Save**, **Discard** or **Cancel**. Closing the program asks nothing: every tab
with unsaved changes is kept in a temporary file and comes back, with all the other tabs, at the next start. The
**Capture** tab is never closed; its menu offers to clear it instead.

**Why this priority**: The constitution forbids losing captured data silently; with several tabs this has to hold for
each of them.

**Independent Test**: Make three tabs with unsaved changes and close the program; no question is asked; start it again:
the same tabs are there in the same order with their unsaved data and marks. Close one of them: the question is asked and
each answer does exactly what it says.

**Acceptance Scenarios**:

1. **Given** a tab with unsaved changes, **When** the person closes it, **Then** the usual question is asked and **Cancel**
   keeps it open; a tab without unsaved changes closes at once.
2. **Given** several tabs with unsaved changes (and possibly a running capture), **When** the person closes the program,
   **Then** it closes without a question after writing every unsaved tab to a temporary file (a running capture is stopped
   and kept), and the next start restores all tabs as they were.
3. **Given** the **Capture** tab, **When** its menu is opened, **Then** it has no **Close**; **Clear** empties it after the
   same question when it has unsaved changes.
4. **Given** a remembered **Save** or **Discard** answer in the settings, **When** a tab is closed or the **Capture** tab is
   cleared or overwritten by a new capture, **Then** it applies as it does today; it plays no part when the program is
   closed (nothing is asked then).
5. **Given** the temporary files cannot be written when the program is closed (disk full), **When** the person closes it,
   **Then** the program does not close silently: it says which tabs could not be kept and offers **Save** for them,
   **Close anyway** or **Cancel**.

---

### User Story 4 - Copy channel settings and decoders between tabs (Priority: P2)

The menu of a tab has **Copy →** with three entries, each opening a list of the other tabs: **Decoders (replace)**,
**Channel settings** and **All settings**. Choosing a target tab copies from the tab whose menu was opened into the
target: the decoders (replacing those of the target), the channel settings (names, colours, on/off, heights, order), or
both.

**Why this priority**: It saves retyping names and setting up the same decoders for each capture of the same bus; useful
once tabs exist, but tabs are valuable without it.

**Independent Test**: Name the channels and add an I²C decoder in one tab, then copy **All settings** to a tab with a
fresh capture of the same bus; the target shows the same names and decodes the bus.

**Acceptance Scenarios**:

1. **Given** two tabs, **When** the person chooses **Copy → Channel settings → <target>**, **Then** the target's channels get
   the source's names, colours, on/off states, heights and order, channel by channel (by analyzer input number); channels
   that exist only in the target keep their settings; the samples are never changed.
2. **Given** two tabs, **When** the person chooses **Copy → Decoders (replace) → <target>**, **Then** the target's decoders
   are removed and the source's decoders, with their options and channel assignments, are added and run on the target's
   capture.
3. **Given** a decoder needs a channel that the target's capture does not have, **When** it is copied, **Then** it is
   added but reports the missing channel in the usual way, and the person is told which decoders could not run.
4. **Given** **Copy → All settings → <target>**, **When** chosen, **Then** both copies happen; markers, zoom and the samples
   are not copied.
5. **Given** a copy into a tab, **When** it is done, **Then** that tab is marked as changed (unsaved) and the copy can be
   undone with the existing undo, if the target tab supports undo for those changes.

---

### User Story 5 - Find your way among the tabs (Priority: P3)

Each tab shows a short label: **Capture** for the leftmost; for the others the file name, or for a capture moved out
without a file, its capture settings (sample rate and length, as in the screenshot). Hovering a tab shows the full file
path or the full settings. The keyboard switches tabs (next, previous) and closes the shown tab; every tab action is
also in a menu, so it can be reached without the mouse.

**Why this priority**: Comfort and accessibility; tabs work without it.

**Independent Test**: Open five tabs; identify each by its label and tooltip; switch through all of them and close one
with the keyboard only.

**Acceptance Scenarios**:

1. **Given** several tabs, **When** the person presses the "next tab" or "previous tab" shortcut, **Then** the shown tab
   changes in order (wrapping at the ends).
2. **Given** more tabs than fit the width of the window, **When** the person looks at the tab row, **Then** every tab can
   still be reached (scrolling the row or a list of all tabs).
3. **Given** the interface language is changed, **When** the tab row is seen, **Then** **Capture**, the menu entries and the
   questions are in that language.

### Edge Cases

- Only the **Capture** tab exists and it is empty: `>>` is unavailable (there is nothing to keep).
- `>>` on a **Capture** tab that was saved to a file: the new tab keeps the file; the **Capture** tab becomes empty with no
  file.
- Decoders are still running in a tab when it is moved by `>>`, switched away from, or a copy targets it: decoding goes on
  (or restarts for a copy) in the background and never blocks the window (Principle IV); its results stay with its tab.
- A tab is closed while its decoders run or its file is being saved: decoding is cancelled; a save in progress finishes or
  is cancelled with the existing progress dialog before the tab closes.
- Memory: only the two most recently used tabs hold their capture in memory; showing an unloaded tab reads it back (from
  its file or its temporary file) with the existing progress dialog, and the least recently used loaded tab is unloaded in
  turn. The existing per-capture limits still apply; when a capture cannot be held, the existing handled error is shown and
  the other tabs are untouched.
- The file of an unloaded tab was changed or deleted outside the program: showing the tab reads the file as it is now, or,
  if it is gone or unreadable, shows the tab empty with the usual message and keeps the tab so the person can close it.
- A temporary file cannot be written (disk full, no permission): the tab stays in memory (more than two may then be
  loaded), the person is told once, and nothing is lost.
- A temporary file is damaged or missing at start: that tab is restored empty with a message naming it; the other tabs are
  restored.
- A file open in one tab is deleted or moved outside the program: the tab keeps working; **Save** writes it again (or asks
  where if the folder is gone).
- **Save as** in one tab chooses a file that is open in another tab: the person is warned and must confirm (the other tab
  then shows a file that was replaced).
- The copy menu of a tab with no other tabs: **Copy** is unavailable.
- Copy from the **Capture** tab while a capture runs: allowed for settings that already exist; the running capture is not
  disturbed.
- The first start (no tabs from a previous run) shows only an empty **Capture** tab, as today; a file opened from the
  command line later (feature 025) opens in a new tab after the restored ones.
- The program ends without closing normally (crash, power failure): the next start restores the tabs as they were at the
  last moment their list and temporary files were written; nothing the person saved to a file is affected.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The window MUST show a row of tabs along its bottom edge, above the status line; the leftmost is always the
  **Capture** tab, followed by the `>>` button, followed by the other tabs.
- **FR-002**: Each tab MUST hold its own capture and everything saved with it in a session (channels and their settings,
  decoders and their results, markers, zoom and position), its own file and its own unsaved state; showing a tab MUST NOT
  change any tab.
- **FR-003**: Every new capture MUST go into the **Capture** tab and show it; replacing an unsaved capture there MUST ask
  first as today; no other tab is ever changed by a capture.
- **FR-004**: `>>` MUST move the content of the **Capture** tab into a new tab placed directly to the right of `>>`, and leave
  the **Capture** tab empty; it MUST be unavailable while a capture runs or when the **Capture** tab is empty.
- **FR-005**: **Open** and **Recent files** MUST open a file in a new tab at the right end (or show the tab that already has
  that file); **Save**, **Save as** and the unsaved question MUST act on the shown tab only.
- **FR-006**: Closing a tab (menu, keyboard) MUST ask **Save / Discard / Cancel** when it has unsaved changes. Closing the
  program MUST NOT ask: it MUST stop a running capture, write every unsaved tab (loaded or not) to its temporary file, save
  the tab list, and only then end; if a temporary file cannot be written it MUST name the tabs and offer **Save**, **Close
  anyway** or **Cancel**. The existing close-time question of the program is replaced by this. The **Capture** tab MUST
  NOT be closable; it offers **Clear** (with the same question).
- **FR-007**: Each tab MUST have a context menu (a right click on the tab; no cog button, by the user's decision on 2026-12-05) with **Close** (not on **Capture**), **Clear**
  (only on **Capture**) and **Copy →** **Decoders (replace)**, **Channel settings**, **All settings**, each listing the
  other tabs as targets.
- **FR-008**: **Copy → Channel settings** MUST copy names, colours, on/off states, heights and order by analyzer input
  number, leaving channels that exist only in the target unchanged; **Copy → Decoders (replace)** MUST replace the target's
  decoders with copies of the source's (options and channel assignments) and run them; **All settings** MUST do both. No
  copy changes samples, markers or zoom, and every copy marks the target as unsaved.
- **FR-009**: A tab label MUST show **Capture**, or the file name, or (no file) **Untitled N** (a number that stays with the
  tab; user's decision on 2026-12-05, replacing the capture's settings); the tooltip shows the full path or settings; an unsaved tab shows the unsaved mark; the window title follows the shown tab.
- **FR-010**: Keyboard shortcuts MUST switch to the next and previous tab and close the shown tab; all tab actions MUST be
  reachable from a menu; every new text MUST be translated into the six interface languages.
- **FR-011**: Background work (decoding, loading, saving) MUST stay with its tab and MUST NOT block the window; closing a
  tab cancels its work safely.
- **FR-012**: The session file format MUST NOT change: a tab is saved to and opened from a `.lasession` file exactly as
  the single capture is today.
- **FR-013**: The user guide MUST describe the tabs, `>>`, the tab menu, copying, saving and closing, the unloading of
  tabs and the restoring of tabs at start.
- **FR-014**: At most the two most recently used tabs MUST hold their capture in memory; any other tab MUST be unloaded:
  a tab with no unsaved changes simply drops its data (its file is the copy), a tab with unsaved changes is first written to
  a temporary file of the program. Showing an unloaded tab MUST read it back from its file or temporary file and show it
  exactly as it was (channels, decoders, markers, view, unsaved state). An unloaded tab MUST keep in memory the picture
  it showed last, ready to draw (not its capture data): showing the tab draws that picture at once, and the tab becomes
  usable when its capture has been read back (user's decision of 2026-12-06).
- **FR-015**: Temporary files MUST be written atomically (Principle I), kept in the program's own data folder (not next to
  the user's files), and deleted when their tab is saved, discarded, cleared or closed.
- **FR-016**: At start the program MUST restore the tabs of the previous run: their order, the shown tab, each tab's file
  or temporary file and its unsaved state; a tab that cannot be restored is reported and the rest are restored.

### Key Entities

- **Tab**: one open capture: its samples, channel settings, decoders and results, markers, view (zoom, position), its file
  (optional), its unsaved state, its label, whether it is loaded in memory, and its temporary file (when unsaved and
  unloaded).
- **Tab list**: the order of the tabs, the shown tab and, per tab, its file or temporary file; kept between runs so the tabs
  can be restored.
- **Capture tab**: the leftmost, permanent tab that receives every new capture; can be cleared, not closed.
- **Channel settings**: per analyzer input: name, colour, on/off, height, place in the order.
- **Decoder set**: the decoders of a tab with their options and channel assignments (their results are recomputed in the
  target).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A person can keep a capture and start the next one with one click (`>>`) and then capture; keeping ten
  captures this way takes no more than ten clicks besides the captures themselves.
- **SC-002**: Switching between tabs shows the other capture in under 0.2 seconds for captures of the size the program
  already handles smoothly, and changes nothing in either tab.
- **SC-003**: In every tested path (new capture, `>>`, close tab, close and restart the program, open, save) no unsaved capture is lost or
  overwritten without the person's answer.
- **SC-004**: Copying all settings to a fresh capture of the same bus gives the target the same channel names and the same
  decoded results as the source in one menu action.
- **SC-005**: **Save** in a tab changes only that tab's file in 100% of tests.
- **SC-006**: Every tab action can be done with the keyboard alone.
- **SC-007**: With any number of tabs, the memory used for captures is no more than that of the two largest loaded tabs
  (plus the program itself).
- **SC-008**: After closing and starting the program again, 100% of the tabs come back in the same order with the same
  content, including unsaved captures.

## Assumptions

- The tab row replaces nothing that exists; it is added along the bottom edge, above the status line.
- There is no fixed maximum number of tabs: only two are in memory, the others cost disk space (their files, or temporary
  files for unsaved ones).
- Unloading and reloading reuse the existing session format and loading; a temporary file is a session file in the
  program's data folder.
- Markers and zoom are not part of what can be copied (they belong to one capture's timeline), as in Saleae Logic 1.
- Undo history, where it exists, belongs to each tab.
- Feature 025 (opening files from the command line and the `.lasession` association) is postponed; when it is done, a file
  given from outside opens in a new tab, which also answers its open question about a running program.
- Saleae Logic 1 is a reference for the behaviour only; no design or code is copied (Principle XII).
