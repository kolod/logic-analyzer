#!/usr/bin/env bash
# Quick check of the whole Debian packaging path (specs/023-debian-package/contracts/check-script.md).
#
#   scripts/check-package.sh [--release] [--no-build] [--package-only] [--keep] [--no-reinstall] [--no-container]
#                            [--work-dir <dir>]
#
# Steps: prerequisites, package (build, package, lint; scripts/build-deb.sh), reproducible, install, file-type,
# reinstall, start, remove, file-type-gone. The install stages run in a fresh debian:trixie container that is removed
# at the end. Exit codes: 0 pass, 1 bad arguments, 10 prerequisites, 11 build, 12 package, 13 lint, 14 install,
# 15 reinstall, 16 start, 17 remove, 18 reproducible, 19 file-type, 20 file-type-gone.
set -euo pipefail

usage() {
    sed -n '2,11p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

RELEASE=()
NO_BUILD=()
PACKAGE_ONLY=0
KEEP=0
REINSTALL=1
CONTAINER=1
WORK_DIR=
while [ $# -gt 0 ]; do
    case "$1" in
        --release) RELEASE=(--release) ;;
        --no-build) NO_BUILD=(--no-build) ;;
        --package-only) PACKAGE_ONLY=1 ;;
        --keep) KEEP=1 ;;
        --no-reinstall) REINSTALL=0 ;;
        --no-container) CONTAINER=0 ;;
        --work-dir) WORK_DIR="${2:?--work-dir needs a folder}"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 1 ;;
    esac
    shift
done

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
[ -n "$WORK_DIR" ] || WORK_DIR="$ROOT/target/package-check/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$WORK_DIR/logs" "$WORK_DIR/a" "$WORK_DIR/b"
WORK_DIR=$(cd "$WORK_DIR" && pwd)
PROFILE=quick
[ "${#RELEASE[@]}" -eq 0 ] || PROFILE=release
TOTAL_START=$SECONDS
FAILED_STEP=
CODE=0
ENGINE=
NAME="la-package-check-$$"
CONTAINER_STARTED=0

# The path of a folder as the container engine wants it (a Windows path under Git Bash).
host_path() { (cd "$1" && { pwd -W 2>/dev/null || pwd; }); }

run_step() { # run_step <name> <exit code> <function>
    local name=$1 code=$2 func=$3 start=$SECONDS log="$WORK_DIR/logs/$1.log"
    [ -z "$FAILED_STEP" ] || return 0
    if "$func" >"$log" 2>&1; then
        printf '[ok]   %-14s %4d s\n' "$name" $((SECONDS - start))
    else
        local status=$?
        # A step may pick its own code (build-deb.sh says 11, 12 or 13); otherwise the step's code.
        case "$status" in 11|12|13) code=$status ;; esac
        printf '[FAIL] %-14s %4d s  log: %s\n' "$name" $((SECONDS - start)) "$log"
        tail -n 15 "$log" | sed 's/^/       | /'
        FAILED_STEP=$name
        CODE=$code
    fi
}

# --- Container helpers -------------------------------------------------------------------------------------------
in_machine() { # runs a bash script from stdin where the install stages run
    if [ "$CONTAINER" = 1 ]; then
        "$ENGINE" exec -i -e DEBIAN_FRONTEND=noninteractive -e PKG=/pkg -e VERSION="$VERSION" -e CHECK_VERSION="$CHECK_VERSION" \
            "$NAME" bash -seuo pipefail
    else
        DEBIAN_FRONTEND=noninteractive PKG="$PKG_DIR" VERSION="$VERSION" CHECK_VERSION="$CHECK_VERSION" bash -seuo pipefail
    fi
}

cleanup() {
    local status=$?
    if [ "$CONTAINER_STARTED" = 1 ]; then
        if [ "$KEEP" = 1 ]; then
            echo "container kept: $ENGINE exec -it $NAME bash   (remove it with: $ENGINE rm -f $NAME)"
        elif ! "$ENGINE" rm -f "$NAME" >/dev/null 2>&1; then
            echo "warning: could not remove the container $NAME" >&2
        fi
    fi
    exit "$status"
}
trap cleanup EXIT

# --- Steps ------------------------------------------------------------------------------------------------------
step_prerequisites() {
    if [ "$CONTAINER" = 1 ]; then
        for candidate in docker podman; do
            if command -v "$candidate" >/dev/null 2>&1; then ENGINE=$candidate; break; fi
        done
        [ -n "$ENGINE" ] || { echo "neither docker nor podman is installed: install Docker Desktop (with WSL integration) or 'sudo apt install docker.io', or use --no-container on a throw-away Debian 13"; return 1; }
        "$ENGINE" info >/dev/null 2>&1 || { echo "$ENGINE is installed but not running: start it"; return 1; }
    else
        [ "$(id -u)" = 0 ] || { echo "--no-container needs root on a throw-away Debian 13"; return 1; }
        [ -r /etc/debian_version ] || { echo "--no-container needs Debian"; return 1; }
    fi
    echo "container engine: ${ENGINE:-none (in place)}; profile: $PROFILE"
}

step_package() {
    export MSYS_NO_PATHCONV=1
    local deb
    deb=$(bash "$ROOT/scripts/build-deb.sh" "${RELEASE[@]}" "${NO_BUILD[@]}" $([ "$CONTAINER" = 0 ] && echo --no-container) --output "$WORK_DIR/a" | tail -n 1)
    [ -f "$WORK_DIR/a/$(basename "$deb")" ] || { echo "no package was made"; return 12; }
    echo "$deb"
}

step_reproducible() {
    # The same sources give the same file (SC-008): build again without rebuilding the program, then the +check version.
    export MSYS_NO_PATHCONV=1
    local flags=("${RELEASE[@]}" --no-build)
    [ "$CONTAINER" = 1 ] || flags+=(--no-container)
    bash "$ROOT/scripts/build-deb.sh" "${flags[@]}" --output "$WORK_DIR/b" >/dev/null
    local first second
    first=$(sha256sum "$WORK_DIR/a/logic-analyzer_${VERSION}_amd64.deb" | cut -d' ' -f1)
    second=$(sha256sum "$WORK_DIR/b/logic-analyzer_${VERSION}_amd64.deb" | cut -d' ' -f1)
    echo "first : $first"
    echo "second: $second"
    [ "$first" = "$second" ] || { echo "the two packages differ"; return 18; }
    bash "$ROOT/scripts/build-deb.sh" "${flags[@]}" --package-version "$CHECK_VERSION" --output "$WORK_DIR/a" >/dev/null
}

step_install() {
    if [ "$CONTAINER" = 1 ]; then
        "$ENGINE" run -d --name "$NAME" -v "$(host_path "$WORK_DIR/a"):/pkg:ro" debian:trixie sleep 3600 >/dev/null
        CONTAINER_STARTED=1
    fi
    in_machine <<'EOF'
apt-get update -qq
# Test tools first, so that the package is installed on a system that has them but not the package.
# shared-mime-info, desktop-file-utils and hicolor-icon-theme update their caches through dpkg triggers (spec 025).
apt-get install -y -qq udev desktop-file-utils shared-mime-info hicolor-icon-theme xvfb x11-utils >/dev/null
apt-get install -y -qq "$PKG/logic-analyzer_${VERSION}_amd64.deb"
dpkg-query -W -f='${Status}\n' logic-analyzer | grep -q 'install ok installed'
check() { # check <mode> <path>
    local got
    got=$(stat -c '%a %U:%G' "$2") || { echo "missing: $2"; exit 1; }
    [ "$got" = "$1 root:root" ] || { echo "$2: $got, expected $1 root:root"; exit 1; }
}
check 755 /usr/bin/logic-analyzer
check 644 /usr/share/applications/logic-analyzer.desktop
for n in 16 32 48 64 128 256; do check 644 "/usr/share/icons/hicolor/${n}x${n}/apps/logic-analyzer.png"; done
check 644 /usr/share/icons/hicolor/scalable/apps/logic-analyzer.svg
check 644 /usr/lib/udev/rules.d/60-logic-analyzer-weact.rules
check 644 /usr/lib/udev/rules.d/60-logic-analyzer-logic16.rules
check 644 /usr/share/doc/logic-analyzer/copyright
check 644 /usr/share/doc/logic-analyzer/changelog.gz
udevadm verify /usr/lib/udev/rules.d/60-logic-analyzer-weact.rules
udevadm verify /usr/lib/udev/rules.d/60-logic-analyzer-logic16.rules
desktop-file-validate /usr/share/applications/logic-analyzer.desktop
mkdir -p /root/.config/logic-analyzer
echo '{}' > /root/.config/logic-analyzer/settings.json
echo "installed $VERSION"
EOF
}

# The session file type (specs/025-open-files-association/contracts/file-association.md).
step_file_type() {
    in_machine <<'EOF'
FILE_TYPE=application/x-logic-analyzer-session
[ -f /usr/share/mime/packages/logic-analyzer.xml ] || { echo "the MIME type is not installed"; exit 1; }
grep -q ":$FILE_TYPE:\*\.lasession" /usr/share/mime/globs2 || { echo "globs2 does not map *.lasession"; exit 1; }
grep -q "^$FILE_TYPE=.*logic-analyzer.desktop" /usr/share/applications/mimeinfo.cache \
    || { echo "mimeinfo.cache does not list logic-analyzer.desktop for $FILE_TYPE"; exit 1; }
[ -f /usr/share/icons/hicolor/48x48/mimetypes/application-x-logic-analyzer-session.png ] \
    || { echo "the 48x48 icon of the file type is missing"; exit 1; }
echo "*.lasession is $FILE_TYPE, opened by logic-analyzer.desktop"
EOF
}

step_file_type_gone() {
    in_machine <<'EOF'
FILE_TYPE=application/x-logic-analyzer-session
[ ! -e /usr/share/mime/packages/logic-analyzer.xml ] || { echo "the MIME type is still installed"; exit 1; }
if grep -q ":$FILE_TYPE:" /usr/share/mime/globs2 2>/dev/null; then echo "globs2 still maps *.lasession"; exit 1; fi
if grep -q "logic-analyzer.desktop" /usr/share/applications/mimeinfo.cache 2>/dev/null; then
    echo "mimeinfo.cache still lists logic-analyzer.desktop"; exit 1
fi
[ ! -e /usr/share/icons/hicolor/48x48/mimetypes/application-x-logic-analyzer-session.png ] \
    || { echo "the icon of the file type is still there"; exit 1; }
echo "the file type is gone"
EOF
}

step_reinstall() {
    [ "$REINSTALL" = 1 ] || { echo "skipped"; return 0; }
    in_machine <<'EOF'
apt-get install -y -qq --reinstall "$PKG/logic-analyzer_${VERSION}_amd64.deb"
apt-get install -y -qq "$PKG/logic-analyzer_${CHECK_VERSION}_amd64.deb"
[ "$(dpkg -l logic-analyzer | grep -c '^ii')" = 1 ] || { echo "not exactly one entry"; exit 1; }
[ "$(dpkg-query -W -f='${Version}' logic-analyzer)" = "$CHECK_VERSION" ] || { echo "wrong version"; exit 1; }
[ -f /root/.config/logic-analyzer/settings.json ] || { echo "the user's file was lost"; exit 1; }
echo "now $CHECK_VERSION"
EOF
}

step_start() {
    in_machine <<'EOF'
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
XVFB=$!
sleep 2
export DISPLAY=:99
logic-analyzer >/tmp/logic-analyzer.log 2>&1 &
PID=$!
found=0
for _ in $(seq 1 20); do
    sleep 1
    kill -0 "$PID" 2>/dev/null || { echo "the program exited"; cat /tmp/logic-analyzer.log; exit 1; }
    if xwininfo -root -tree 2>/dev/null | grep -q '"Logic Analyzer"'; then found=1; break; fi
done
[ "$found" = 1 ] || { echo "no window titled Logic Analyzer within 20 s"; cat /tmp/logic-analyzer.log; exit 1; }
sleep 3
kill -0 "$PID" 2>/dev/null || { echo "the program exited after its window appeared"; cat /tmp/logic-analyzer.log; exit 1; }
kill "$PID"
kill "$XVFB" 2>/dev/null || true
echo "window seen, program alive"
EOF
}

step_remove() {
    in_machine <<'EOF'
dpkg -L logic-analyzer | while read -r path; do [ -f "$path" ] && echo "$path"; done > /tmp/files
[ -s /tmp/files ] || { echo "no files listed"; exit 1; }
gone() {
    while read -r path; do [ ! -e "$path" ] || { echo "still there after $1: $path"; exit 1; }; done < /tmp/files
    [ -f /root/.config/logic-analyzer/settings.json ] || { echo "the user's file was lost by $1"; exit 1; }
}
apt-get remove -y -qq logic-analyzer >/dev/null
gone remove
apt-get purge -y -qq logic-analyzer >/dev/null
gone purge
echo "removed and purged, the user's file kept"
EOF
}

# --- Run -------------------------------------------------------------------------------------------------------
VERSION=$(cargo pkgid -p la-app 2>/dev/null | sed -e 's/.*@//' -e 's/.*#//' || true)
[ -n "$VERSION" ] || VERSION=$(sed -n '/^\[package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' "$ROOT/crates/app/Cargo.toml" | head -n 1)
CHECK_VERSION="${VERSION}+check"
PKG_DIR="$WORK_DIR/a"

run_step prerequisites 10 step_prerequisites
run_step package 12 step_package
if [ "$PACKAGE_ONLY" = 1 ] && [ -z "$FAILED_STEP" ]; then
    echo "package: $WORK_DIR/a/logic-analyzer_${VERSION}_amd64.deb"
else
    run_step reproducible 18 step_reproducible
    run_step install 14 step_install
    run_step file-type 19 step_file_type
    run_step reinstall 15 step_reinstall
    run_step start 16 step_start
    run_step remove 17 step_remove
    run_step file-type-gone 20 step_file_type_gone
fi

if [ -z "$FAILED_STEP" ]; then
    echo "PASS  ($((SECONDS - TOTAL_START)) s, profile $PROFILE, logs in $WORK_DIR/logs)"
else
    echo "FAIL (step $FAILED_STEP)  ($((SECONDS - TOTAL_START)) s)"
fi
exit "$CODE"
