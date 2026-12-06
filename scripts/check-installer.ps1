<#
.SYNOPSIS
    A quick check of the whole Windows installer path (specification 022).

.DESCRIPTION
    Makes a quick build, packs it into the installer (as the test product, which Windows sees as another program than
    the real one), installs it silently into a temporary folder, installs it again over the first, starts the
    installed program, checks the .lasession file type it registered, uninstalls, and checks that the file type is gone.
    Reports each step with its time and ends with PASS or FAIL.

    It never touches an installation of the real product, never stops a program by name (only the one it started)
    and never waits for input. Exit code 0 means every step that was meant to run passed; otherwise the exit code is
    the one of the first failed step: 10 prerequisites, 11 build, 12 pack, 13 install, 14 reinstall, 15 start,
    16 uninstall, 17 association, 18 association-gone. The contract is
    specs/022-windows-installer/contracts/check-script.md (the file type: specs/025-open-files-association).

.PARAMETER Release
    Build the release profile instead of the quick one.
.PARAMETER NoBuild
    Reuse the executable that is already in target/installer (fails the build step if there is none).
.PARAMETER InstallerOnly
    Stop after the installer is made and print its path.
.PARAMETER NoUninstall
    Do not uninstall at the end; print where the test installation is.
.PARAMETER NoClose
    Leave the started program running (it holds its files, so this also skips the uninstall); print its process id.
.PARAMETER NoReinstall
    Skip the second installation over the first.
.PARAMETER Iscc
    The Inno Setup compiler (ISCC.exe) to use when it is not found on its own.
.PARAMETER WorkDir
    Where the test installation and the logs go (default: a new folder under the temp folder).
#>
[CmdletBinding()]
param(
    [switch]$Release,
    [switch]$NoBuild,
    [switch]$InstallerOnly,
    [Alias('Keep')]
    [switch]$NoUninstall,
    [switch]$NoClose,
    [switch]$NoReinstall,
    [string]$Iscc,
    [string]$WorkDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
$ScriptFile = Join-Path $Root 'installer\logic-analyzer.iss'
$BuildTarget = Join-Path $Root 'target\installer'
$OutDir = Join-Path $Root 'target\installer-out'
$Profile = if ($Release) { 'release' } else { 'quick' }

if (-not $WorkDir) {
    $WorkDir = Join-Path ([System.IO.Path]::GetTempPath()) ('la-installer-check\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
}
$LogDir = Join-Path $WorkDir 'logs'
# A folder name with a space and a non-Latin letter (built here so that this file stays plain ASCII): the installer
# has to cope with both.
$AppDir = Join-Path $WorkDir ('app ' + [char]0x0416)

$script:Failed = $null          # name and exit code of the first failed step
$script:Detail = ''             # what the running step wants to say
$script:Total = [System.Diagnostics.Stopwatch]::StartNew()
$script:Installed = $false      # an install happened, so the cleanup must run
$script:AppProcess = $null      # the program this script started and still has to close
$script:LeftRunning = $null     # the program left running on purpose (-NoClose)
$script:Version = $null
$script:ProductKey = $null
$script:Installer = $null
$script:Exe = $null
$script:IsccPath = $null

function Write-Line([string]$Text) { [Console]::Out.WriteLine($Text) }

function Set-Detail([string]$Text) { $script:Detail = $Text }

# Quotes one argument for a command line when it needs it.
function ConvertTo-Argument([string]$Text) {
    if ($Text -match '[\s"]') { return '"' + ($Text -replace '"', '\"') + '"' }
    return $Text
}

# Runs a program, waits, sends its output to files in the log folder and returns its exit code.
function Invoke-Program([string]$File, [string[]]$Arguments, [string]$LogName, [string]$WorkingDirectory) {
    New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
    $out = Join-Path $LogDir ($LogName + '.out.log')
    $err = Join-Path $LogDir ($LogName + '.err.log')
    $line = ($Arguments | ForEach-Object { ConvertTo-Argument $_ }) -join ' '
    $params = @{
        FilePath = $File
        PassThru = $true
        Wait = $true
        NoNewWindow = $true
        RedirectStandardOutput = $out
        RedirectStandardError = $err
    }
    if ($line) { $params['ArgumentList'] = $line }
    if ($WorkingDirectory) { $params['WorkingDirectory'] = $WorkingDirectory }
    $process = Start-Process @params
    return [int]$process.ExitCode
}

function Get-LogTail([string]$LogName, [int]$Lines = 15) {
    $parts = @()
    foreach ($suffix in '.err.log', '.out.log') {
        $path = Join-Path $LogDir ($LogName + $suffix)
        if (Test-Path -LiteralPath $path) {
            $parts += (Get-Content -LiteralPath $path -Tail $Lines -ErrorAction SilentlyContinue)
        }
    }
    return ($parts -join [Environment]::NewLine)
}

# Runs one step: times it, prints its line, and remembers the first failure. A step is skipped once one has failed,
# unless it is the cleanup.
function Invoke-Step([string]$Name, [int]$Code, [scriptblock]$Body, [switch]$Always) {
    if ($script:Failed -and -not $Always) { return }
    $script:Detail = ''
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    $failure = $null
    try { & $Body } catch { $failure = $_.Exception.Message }
    $seconds = $timer.Elapsed.TotalSeconds
    $note = if ($script:Detail) { '  (' + $script:Detail + ')' } else { '' }
    if ($failure) {
        Write-Line ('[FAIL] {0,-17}{1,6:N1} s  {2}' -f $Name, $seconds, $failure)
        # The first failure decides the exit code; a later one (the cleanup after it) is only printed.
        if (-not $script:Failed) { $script:Failed = @{ Name = $Name; Code = $Code } }
    } else {
        Write-Line ('[ok]   {0,-17}{1,6:N1} s{2}' -f $Name, $seconds, $note)
    }
}

# The file type the test product registers (installer\logic-analyzer.iss, TestBuild).
$ProgId = 'LogicAnalyzerCheck.Session'
$ClassesKey = 'HKCU:\Software\Classes'

# The default value of a registry key, or $null.
function Get-DefaultValue([string]$Key) {
    if (-not (Test-Path -LiteralPath $Key)) { return $null }
    return (Get-Item -LiteralPath $Key).GetValue('')
}

# Whether .lasession\OpenWithProgids lists the test product.
function Test-OpenWith {
    $key = Join-Path $ClassesKey '.lasession\OpenWithProgids'
    if (-not (Test-Path -LiteralPath $key)) { return $false }
    return $null -ne (Get-Item -LiteralPath $key).GetValue($ProgId, $null)
}

function Find-Iscc {
    if ($Iscc) {
        if (Test-Path -LiteralPath $Iscc) { return (Resolve-Path -LiteralPath $Iscc).Path }
        throw "the -Iscc path does not exist: $Iscc"
    }
    $onPath = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    $candidates = @(
        (Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 7\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) { return $candidate }
    }
    throw 'Inno Setup (ISCC.exe) was not found. Install it with: winget install JRSoftware.InnoSetup (or pass -Iscc <path>)'
}

# The id of the test product, read from the installer script so that it is written only there.
function Get-TestProductKey {
    $text = Get-Content -LiteralPath $ScriptFile -Raw -Encoding UTF8
    $match = [regex]::Match($text, '#ifdef\s+TestBuild\s+AppId=\{\{([0-9A-Fa-f\-]{36})\}')
    if (-not $match.Success) { throw "the test product's AppId was not found in $ScriptFile" }
    return '{' + $match.Groups[1].Value + '}_is1'
}

function Get-UninstallKeys {
    $base = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
    return @(Get-ChildItem -Path $base -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq $script:ProductKey })
}

function Invoke-Installer([string]$LogName) {
    $log = Join-Path $LogDir ($LogName + '.log')
    $arguments = @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/CLOSEAPPLICATIONS',
        ('/DIR=' + $AppDir), ('/LOG=' + $log)
    )
    return Invoke-Program $script:Installer $arguments ($LogName + '-run') $null
}

function Stop-StartedProgram {
    $process = $script:AppProcess
    if (-not $process) { return }
    try {
        if (-not $process.HasExited) {
            $null = $process.CloseMainWindow()
            if (-not $process.WaitForExit(5000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
            $null = $process.WaitForExit(5000)
        }
    } catch {
        # the process is gone already
    }
    $script:AppProcess = $null
}

try {
    Invoke-Step 'prerequisites' 10 {
        $cargo = Get-Command 'cargo' -ErrorAction SilentlyContinue
        if (-not $cargo) { throw 'cargo was not found. Install the Rust toolchain from https://rustup.rs' }
        $script:IsccPath = Find-Iscc
        $code = Invoke-Program $cargo.Source @('metadata', '--no-deps', '--format-version', '1') 'metadata' $Root
        if ($code -ne 0) { throw ('cargo metadata failed: ' + (Get-LogTail 'metadata')) }
        $json = Get-Content -LiteralPath (Join-Path $LogDir 'metadata.out.log') -Raw | ConvertFrom-Json
        $package = $json.packages | Where-Object { $_.name -eq 'la-app' } | Select-Object -First 1
        if (-not $package) { throw 'the package la-app was not found in the workspace' }
        $script:Version = [string]$package.version
        if ($script:Version -notmatch '^\d+(\.\d+)*$') { throw ('the version of la-app is not made of numbers and dots: ' + $script:Version) }
        $script:ProductKey = Get-TestProductKey
        Set-Detail ('version ' + $script:Version + ', ' + $script:IsccPath)
    }

    Invoke-Step 'build' 11 {
        $script:Exe = Join-Path $BuildTarget ($Profile + '\logic-analyzer.exe')
        if ($NoBuild) {
            if (-not (Test-Path -LiteralPath $script:Exe)) { throw "there is no executable at $script:Exe; run without -NoBuild" }
            Set-Detail ('profile ' + $Profile + ', reused')
        } else {
            $cargo = (Get-Command 'cargo').Source
            $arguments = @('build', '-p', 'la-app')
            if ($Release) { $arguments += '--release' } else { $arguments += @('--profile', 'quick') }
            $previous = $env:CARGO_TARGET_DIR
            $env:CARGO_TARGET_DIR = $BuildTarget
            try { $code = Invoke-Program $cargo $arguments 'build' $Root } finally { $env:CARGO_TARGET_DIR = $previous }
            if ($code -ne 0) { throw ("cargo build failed (exit $code), log: $LogDir\build.err.log" + [Environment]::NewLine + (Get-LogTail 'build')) }
            if (-not (Test-Path -LiteralPath $script:Exe)) { throw "the build did not produce $script:Exe" }
            Set-Detail ('profile ' + $Profile)
        }
    }

    Invoke-Step 'pack' 12 {
        New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
        $arguments = @(
            ('/DAppVersion=' + $script:Version), ('/DSourceExe=' + $script:Exe), '/DTestBuild',
            ('/O' + $OutDir), $ScriptFile
        )
        $code = Invoke-Program $script:IsccPath $arguments 'pack' $Root
        $script:Installer = Join-Path $OutDir ('logic-analyzer-check-' + $script:Version + '.exe')
        if ($code -ne 0) { throw ("the compiler failed (exit $code), log: $LogDir\pack.out.log" + [Environment]::NewLine + (Get-LogTail 'pack')) }
        if (-not (Test-Path -LiteralPath $script:Installer)) { throw "the installer was not produced at $script:Installer" }
        Set-Detail ('{0:N1} MB' -f ((Get-Item -LiteralPath $script:Installer).Length / 1MB))
    }

    if ($InstallerOnly -and -not $script:Failed) {
        Write-Line ('installer: ' + $script:Installer)
    }

    if (-not $InstallerOnly) {
        Invoke-Step 'install' 13 {
            $script:Installed = $true
            $code = Invoke-Installer 'install'
            if ($code -ne 0) { throw ("the installer exited with $code, log: $LogDir\install.log") }
            if (-not (Test-Path -LiteralPath (Join-Path $AppDir 'logic-analyzer.exe'))) { throw "logic-analyzer.exe is not in $AppDir after the installation" }
            if (@(Get-UninstallKeys).Count -ne 1) { throw 'the uninstall entry of the test product was not created' }
            Set-Detail $AppDir
        }

        if (-not $NoReinstall) {
            Invoke-Step 'reinstall' 14 {
                $code = Invoke-Installer 'reinstall'
                if ($code -ne 0) { throw ("the second installation exited with $code, log: $LogDir\reinstall.log") }
                $count = @(Get-UninstallKeys).Count
                if ($count -ne 1) { throw "there are $count uninstall entries of the test product, expected exactly 1" }
                Set-Detail 'one uninstall entry'
            }
        }

        Invoke-Step 'association' 17 {
            $progKey = Join-Path $ClassesKey $ProgId
            if (-not (Test-Path -LiteralPath $progKey)) { throw "the file type $ProgId was not registered" }
            $expected = '"' + (Join-Path $AppDir 'logic-analyzer.exe') + '" "%1"'
            $command = Get-DefaultValue (Join-Path $progKey 'shell\open\command')
            if ($command -ne $expected) { throw "the open command is '$command', expected '$expected'" }
            $icon = Get-DefaultValue (Join-Path $progKey 'DefaultIcon')
            if (-not $icon -or -not (Test-Path -LiteralPath $icon)) { throw "the icon of the file type is missing: '$icon'" }
            if (-not (Test-OpenWith)) { throw ".lasession\OpenWithProgids does not list $ProgId" }
            Set-Detail $ProgId
        }

        Invoke-Step 'start' 15 {
            $installed = Join-Path $AppDir 'logic-analyzer.exe'
            $process = Start-Process -FilePath $installed -PassThru -WorkingDirectory $AppDir
            $script:AppProcess = $process
            $waited = [System.Diagnostics.Stopwatch]::StartNew()
            while ($waited.Elapsed.TotalSeconds -lt 15) {
                $process.Refresh()
                if ($process.HasExited) {
                    # One copy runs per user: a start while Logic Analyzer runs hands over to it and ends with 0.
                    throw ('the program ended on its own with exit code ' + $process.ExitCode + ' (close a running Logic Analyzer first)')
                }
                if ($process.MainWindowHandle -ne [IntPtr]::Zero) { break }
                Start-Sleep -Milliseconds 100
            }
            if ($process.MainWindowHandle -eq [IntPtr]::Zero) { throw 'the program showed no window within 15 seconds' }
            $shown = $waited.Elapsed.TotalSeconds
            Start-Sleep -Seconds 3
            $process.Refresh()
            if ($process.HasExited) { throw ('the program ended 3 seconds after it showed its window, exit code ' + $process.ExitCode) }
            if ($NoClose) {
                $script:LeftRunning = $process
                $script:AppProcess = $null
                Set-Detail ('window after {0:N1} s, left running, process {1}' -f $shown, $process.Id)
            } else {
                Stop-StartedProgram
                Set-Detail ('window after {0:N1} s' -f $shown)
            }
        }
    }
}
finally {
    Stop-StartedProgram
    # A program left running holds its files, so it also keeps the installation.
    $keepInstalled = $NoUninstall -or $NoClose
    if ($script:Installed -and -not $keepInstalled) {
        Invoke-Step 'uninstall' 16 {
            $uninstaller = Join-Path $AppDir 'unins000.exe'
            if (-not (Test-Path -LiteralPath $uninstaller)) { throw "the uninstaller is missing: $uninstaller" }
            $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', ('/LOG=' + (Join-Path $LogDir 'uninstall.log')))
            $code = Invoke-Program $uninstaller $arguments 'uninstall-run' $null
            if ($code -ne 0) { throw "the uninstaller exited with $code" }
            # The uninstaller hands over to a copy of itself in the temp folder, so give it a moment to finish.
            $until = (Get-Date).AddSeconds(15)
            while ((Test-Path -LiteralPath $AppDir) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 200 }
            if (Test-Path -LiteralPath $AppDir) { throw "the folder is still there after the uninstallation: $AppDir" }
            if (@(Get-UninstallKeys).Count -ne 0) { throw 'the uninstall entry of the test product is still there' }
            Set-Detail 'folder and entry removed'
        } -Always
        Invoke-Step 'association-gone' 18 {
            if (Test-Path -LiteralPath (Join-Path $ClassesKey $ProgId)) { throw "the file type $ProgId is still registered" }
            if (Test-OpenWith) { throw ".lasession\OpenWithProgids still lists $ProgId" }
            Set-Detail 'file type removed'
        } -Always
    } elseif ($script:Installed) {
        Write-Line ('kept: ' + $AppDir)
        if ($script:LeftRunning) { Write-Line ('running: process ' + $script:LeftRunning.Id + ' (close it before uninstalling)') }
        Write-Line ('uninstall with: "' + (Join-Path $AppDir 'unins000.exe') + '" /VERYSILENT')
    }
}

$total = '{0:N1} s' -f $script:Total.Elapsed.TotalSeconds
if ($script:Failed) {
    Write-Line ('FAIL (step ' + $script:Failed.Name + '), ' + $total + ', logs: ' + $LogDir)
    exit $script:Failed.Code
}
Write-Line ('PASS, ' + $total + ', logs: ' + $LogDir)
exit 0
