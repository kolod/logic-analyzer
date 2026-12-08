# Windows packaging notes

What the Windows installer (`installer/logic-analyzer.iss`, feature 022) installs, and what is still open. Nothing here
is installed by the application itself. The installer puts the program, the licence and an uninstaller in a per-user
folder, a Start menu entry, an "Installed apps" entry and the `.lasession` file association, and installs no driver
(see the README of the repository for installing and for building it).

- **Executable icon**: `crates/app/assets/icon/app.ico` (16, 32, 48 and 256 pixels). The build puts it
  into `logic-analyzer.exe` when the resource compiler is available (`crates/app/build.rs`).
- **File association** (feature 025): the installer registers, for the user (`HKCU\Software\Classes`), the ProgID
  `LogicAnalyzer.Session` ("Logic Analyzer session") with the icon `session.ico` (installed from
  `crates/app/assets/icon/session.ico` into the program folder) and the open command
  `"<install dir>\logic-analyzer.exe" "%1"`, makes it the default of the extension `.lasession` and lists it under
  `.lasession\OpenWithProgids`; the uninstaller removes them. A double click starts the program with the file, or hands
  the file to the running window, which opens it in a new tab. The installer check product registers
  `LogicAnalyzerCheck.Session` and only offers itself in "Open with". The entries are listed in
  `specs/025-open-files-association/contracts/file-association.md`.
- The artwork is original to the project (GPL-3.0); `tools/make_icons.py` regenerates every raster
  and `.ico` from the shapes of the two SVG files next to them.

## WeAct LogicAnalyzer V1

The analyzer (USB `1d50:608c`) is opened through the **WinUSB** driver. Windows does not bind WinUSB to
it by itself, and a board that was used with another tool is usually bound to libusb-win32 or libusbK,
which the application cannot use (it reports `weact.driver_missing` and names the driver it found).
The user installs WinUSB once with Zadig; the steps are in `docs/drivers/weact.md`. The application
and the installer install nothing for it. A later feature may ship an INF that binds WinUSB to this identity.

## mcupro Logic16 clone

The analyzer (USB `21A9 1001`, the ID of the original Logic16, which the clone copies) is opened through the
**WinUSB** driver as well. A board that was used with the vendor's software on the same computer is usually bound to
WinUSB already, by the driver package of that software; otherwise the user installs WinUSB once with Zadig, and a board
bound to another driver is reported with `logic16.driver_missing`, naming the driver. The steps are in
`docs/drivers/logic16.md`. The application and the installer install nothing for it and use nothing of the vendor's
software.
