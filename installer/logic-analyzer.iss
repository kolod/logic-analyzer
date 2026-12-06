; The installer of the Logic Analyzer for Windows 10/11 (specification 022).
;
; It installs for the current user, without administrator rights, registers in "Installed apps", upgrades in place
; and never touches the settings, logs or captures of the person (they are outside the program folder).
;
; Nothing is typed twice: the version and the executable come from the command line.
;
;   ISCC.exe /DAppVersion=<version> /DSourceExe=<path to logic-analyzer.exe> installer\logic-analyzer.iss
;
; Defines
;   AppVersion  required. The version of the la-app crate (scripts/check-installer.ps1 reads it with cargo metadata).
;   SourceExe   required. The release (or quick) executable to pack.
;   TestBuild   optional. Makes another product to Windows (another id, name, folder and Start menu group, no
;               desktop shortcut) so that the installer check can install and remove its copy without touching an
;               installation of the developer.
;
; Silent installation and the exit codes are described in specs/022-windows-installer/contracts/installer-cli.md.
; The script is checked as text by crates/app/tests/installer_files.rs and end to end by scripts/check-installer.ps1.

#ifndef AppVersion
  #error AppVersion is not defined. Run ISCC.exe with /DAppVersion=<version>.
#endif
#ifndef SourceExe
  #error SourceExe is not defined. Run ISCC.exe with /DSourceExe=<path to logic-analyzer.exe>.
#endif

#ifdef TestBuild
  #define AppName "Logic Analyzer (installer check)"
#else
  #define AppName "Logic Analyzer"
#endif

; The file type of saved sessions (spec 025, contracts/file-association.md). The test product registers a file type of
; its own and only offers itself in "Open with": it never takes `.lasession` from the developer's installation.
#ifdef TestBuild
  #define ProgId "LogicAnalyzerCheck.Session"
  #define FileTypeName "Logic Analyzer session (installer check)"
#else
  #define ProgId "LogicAnalyzer.Session"
  #define FileTypeName "Logic Analyzer session"
#endif

[Setup]
#ifdef TestBuild
AppId={{3B6E1C58-6F0A-4D7E-9A41-5C2D8E7B0F13}
OutputBaseFilename=logic-analyzer-check-{#AppVersion}
#else
AppId={{8D2F4A71-0C93-4B65-A1E8-7F3B9D5C2E46}
OutputBaseFilename=logic-analyzer-setup-{#AppVersion}
#endif
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Logic Analyzer project
AppPublisherURL=https://github.com/kolod/logic-analyzer
AppSupportURL=https://github.com/kolod/logic-analyzer/issues
AppUpdatesURL=https://github.com/kolod/logic-analyzer/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\crates\app\assets\icon\app.ico
UninstallDisplayIcon={app}\logic-analyzer.exe
UninstallDisplayName={#AppName}
OutputDir=..\target\installer-out
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=auto
UsePreviousLanguage=no
; The installer and the uninstaller tell Explorer that file associations changed, so icons and "Open with" update.
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "logic-analyzer.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\crates\app\assets\icon\session.ico"; DestDir: "{app}"; Flags: ignoreversion

[Tasks]
#ifndef TestBuild
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
#endif

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\logic-analyzer.exe"
#ifndef TestBuild
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\logic-analyzer.exe"; Tasks: desktopicon
#endif

[Registry]
; HKA is the current user's classes for a per-user installation. A double click on a `.lasession` file starts the
; program with the file; a running program takes it into a new tab (spec 025).
Root: HKA; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: ""; ValueData: "{#FileTypeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\session.ico"
Root: HKA; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\logic-analyzer.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.lasession\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue
#ifndef TestBuild
Root: HKA; Subkey: "Software\Classes\.lasession"; ValueType: string; ValueName: ""; ValueData: "{#ProgId}"; Flags: uninsdeletevalue
#endif

[Run]
Filename: "{app}\logic-analyzer.exe"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[CustomMessages]
; %1 is the version that is installed, %2 the version of this installer.
english.NewerVersionInstalled=A newer version (%1) is already installed. Installing the older version %2 will replace it. Continue?
german.NewerVersionInstalled=Eine neuere Version (%1) ist bereits installiert. Die Installation der älteren Version %2 ersetzt sie. Fortfahren?
french.NewerVersionInstalled=Une version plus récente (%1) est déjà installée. L'installation de la version plus ancienne %2 la remplacera. Continuer ?
spanish.NewerVersionInstalled=Ya hay instalada una versión más reciente (%1). Instalar la versión anterior %2 la reemplazará. ¿Desea continuar?
japanese.NewerVersionInstalled=新しいバージョン (%1) が既にインストールされています。古いバージョン %2 をインストールすると置き換えられます。続行しますか?
ukrainian.NewerVersionInstalled=Вже встановлено новішу версію (%1). Встановлення старішої версії %2 замінить її. Продовжити?

[Code]
procedure ExitProcess(ExitCode: Cardinal);
  external 'ExitProcess@kernel32.dll stdcall';

// Version strings are compared number by number, so 0.10.0 is above 0.9.0. A part that is not a number (a
// pre-release suffix) counts as 0.
function NextVersionPart(var Text: String): Integer;
var
  Dot: Integer;
begin
  Dot := Pos('.', Text);
  if Dot = 0 then
  begin
    Result := StrToIntDef(Text, 0);
    Text := '';
  end
  else
  begin
    Result := StrToIntDef(Copy(Text, 1, Dot - 1), 0);
    Text := Copy(Text, Dot + 1, MaxInt);
  end;
end;

function CompareVersionStrings(const A, B: String): Integer;
var
  RestA, RestB: String;
  PartA, PartB: Integer;
begin
  RestA := A;
  RestB := B;
  Result := 0;
  while (Result = 0) and ((RestA <> '') or (RestB <> '')) do
  begin
    PartA := NextVersionPart(RestA);
    PartB := NextVersionPart(RestB);
    if PartA > PartB then
      Result := 1
    else if PartA < PartB then
      Result := -1;
  end;
end;

// The version of this product that is installed, or an empty string. The uninstall key is named after the AppId
// (a literal brace is written doubled in the script, so it is undone here).
function InstalledVersion(): String;
var
  Key: String;
begin
  Key := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#SetupSetting("AppId")}_is1';
  StringChangeEx(Key, '{{', '{', True);
  if not RegQueryStringValue(HKCU, Key, 'DisplayVersion', Result) then
    if not RegQueryStringValue(HKLM, Key, 'DisplayVersion', Result) then
      Result := '';
end;

// An older installer over a newer installation asks first; a silent one changes nothing and ends with exit code 9.
function InitializeSetup(): Boolean;
var
  Installed: String;
begin
  Result := True;
  Installed := InstalledVersion();
  if (Installed <> '') and (CompareVersionStrings(Installed, '{#AppVersion}') > 0) then
  begin
    if WizardSilent then
    begin
      // Pascal Script has no way to choose the exit code of Setup, so the process ends here with it. Nothing has
      // been installed yet; the loader that started this process passes the code on and removes its temporary files.
      ExitProcess(9);
      Result := False;
    end
    else
      Result := MsgBox(FmtMessage(CustomMessage('NewerVersionInstalled'), [Installed, '{#AppVersion}']),
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  end;
end;
