# Contract: the `.lasession` file association

## Windows (installer, per user)

`[Setup]` gets `ChangesAssociations=yes`; `[Files]` installs `crates\app\assets\icon\session.ico` as `{app}\session.ico`.

| Key under `HKA\Software\Classes` (HKCU) | Value | Flag |
|---|---|---|
| `LogicAnalyzer.Session` (default) | `Logic Analyzer session` | `uninsdeletekey` |
| `LogicAnalyzer.Session\DefaultIcon` (default) | `{app}\session.ico` | |
| `LogicAnalyzer.Session\shell\open\command` (default) | `"{app}\logic-analyzer.exe" "%1"` | |
| `.lasession` (default) | `LogicAnalyzer.Session` | `uninsdeletevalue` |
| `.lasession\OpenWithProgids`, value `LogicAnalyzer.Session` | empty string | `uninsdeletevalue` |

Test build (`/DTestBuild`): ProgID `LogicAnalyzerCheck.Session` (name "Logic Analyzer session (installer check)"), the
same three ProgID keys, and only the `OpenWithProgids` value; the default of `.lasession` is not written.

**`scripts/check-installer.ps1` verifies** (each a named step that fails the check):

1. after install: the ProgID key exists; its open command is `"<install dir>\logic-analyzer.exe" "%1"`; the `DefaultIcon`
   file exists; `.lasession\OpenWithProgids` has the ProgID;
2. after uninstall: the ProgID key and the `OpenWithProgids` value are gone; nothing else under `.lasession` was changed.

## Debian (package)

| File | Content |
|---|---|
| `/usr/share/mime/packages/logic-analyzer.xml` | `packaging/linux/logic-analyzer-session.xml`: type `application/x-logic-analyzer-session`, comment "Logic analyzer session", glob `*.lasession`, icon `application-x-logic-analyzer-session` |
| `/usr/share/icons/hicolor/{16,32,48,64,128,256}x…/mimetypes/application-x-logic-analyzer-session.png` | `crates/app/assets/icon/session-<n>.png` |
| `/usr/share/icons/hicolor/scalable/mimetypes/application-x-logic-analyzer-session.svg` | `crates/app/assets/icon/session.svg` |
| `/usr/share/applications/logic-analyzer.desktop` | `MimeType=application/x-logic-analyzer-session;`, `Exec=logic-analyzer %F` |

The dpkg triggers of `shared-mime-info`, `desktop-file-utils` and `hicolor-icon-theme` update their databases on install
and removal; the maintainer scripts do not change.

**`scripts/check-package.sh` verifies** (each a named step):

1. after `apt install`: the XML is installed; `/usr/share/mime/globs2` maps `*.lasession` to the type;
   `/usr/share/applications/mimeinfo.cache` lists `logic-analyzer.desktop` for the type; the 48×48 mimetype icon exists;
2. after `apt remove`: none of these remain.
