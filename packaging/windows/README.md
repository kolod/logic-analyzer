# Windows packaging notes

What the Windows installer (`installer/logic-analyzer.iss`, feature 022) installs, and what is still open. Nothing here
is installed by the application itself. The installer puts the program, the licence and an uninstaller in a per-user
folder, a Start menu entry and an "Installed apps" entry, and writes no file association and no driver (see the
README of the repository for installing and for building it).

- **Executable icon**: `crates/app/assets/icon/app.ico` (16, 32, 48 and 256 pixels). The build puts it
  into `logic-analyzer.exe` when the resource compiler is available (`crates/app/build.rs`).
- **File association** (not registered yet: the application does not open a file given on its command line, so a
  double click would only start it empty; add it to the installer together with that): the extension `.lasession` (a session file) with the ProgID
  `LogicAnalyzer.Session`, the description "Logic analyzer session", the icon
  `crates/app/assets/icon/session.ico` and the open command `"<install dir>\logic-analyzer.exe" "%1"`.
- The artwork is original to the project (GPL-3.0); `tools/make_icons.py` regenerates every raster
  and `.ico` from the shapes of the two SVG files next to them.

## WeAct LogicAnalyzer V1

The analyzer (USB `1d50:608c`) is opened through the **WinUSB** driver. Windows does not bind WinUSB to
it by itself, and a board that was used with another tool is usually bound to libusb-win32 or libusbK,
which the application cannot use (it reports `weact.driver_missing` and names the driver it found).
The user installs WinUSB once with Zadig; the steps are in `docs/drivers/weact.md`. The application
and the installer install nothing for it. A later feature may ship an INF that binds WinUSB to this identity.
