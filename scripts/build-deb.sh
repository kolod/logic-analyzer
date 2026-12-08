#!/usr/bin/env bash
# Builds the Debian package of the Logic Analyzer (specs/023-debian-package/contracts/check-script.md).
#
#   scripts/build-deb.sh [--release] [--no-build] [--package-version <v>] [--output <dir>] [--no-container]
#
# Builds the program (profile `quick`, or `release` with --release), makes the staging tree, makes the package
# with dpkg-deb and lints it, all on Debian 13: on this machine when it is one, in a `debian:trixie` container
# otherwise (unless --no-container). Prints the path of the package on its last line.
# Exit codes: 0 done, 10 prerequisites, 11 build, 12 package, 13 lint.
set -euo pipefail

# What the windowing and graphics libraries open at run time (dlopen), which the linker cannot see.
# Kept in one place; the final list is the one confirmed by a clean start (research R3).
RUNTIME_DEPENDS="libegl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libdbus-1-3, libwayland-client0, libwayland-egl1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, mesa-vulkan-drivers | vulkan-icd"

usage() {
    sed -n '2,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

PROFILE=quick
BUILD=1
PACKAGE_VERSION=
OUTPUT=
CONTAINER=1
while [ $# -gt 0 ]; do
    case "$1" in
        --release) PROFILE=release ;;
        --no-build) BUILD=0 ;;
        --package-version) PACKAGE_VERSION="${2:?--package-version needs a value}"; shift ;;
        --output) OUTPUT="${2:?--output needs a folder}"; shift ;;
        --no-container) CONTAINER=0 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 1 ;;
    esac
    shift
done

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
[ -n "$OUTPUT" ] || OUTPUT="$ROOT/target/package"
START=$SECONDS

die() { # die <code> <message>
    echo "[FAIL] $2" >&2
    exit "$1"
}

is_debian13() {
    [ -r /etc/os-release ] || return 1
    # shellcheck disable=SC1091
    (. /etc/os-release && [ "${ID:-}" = debian ] && [ "${VERSION_ID:-}" = 13 ])
}

# --- Not Debian 13: run again inside a container ---------------------------------------------------------------
if ! is_debian13; then
    [ "$CONTAINER" = 1 ] || die 10 "this machine is not Debian 13 and --no-container was given"
    ENGINE=
    for candidate in docker podman; do
        if command -v "$candidate" >/dev/null 2>&1; then ENGINE=$candidate; break; fi
    done
    [ -n "$ENGINE" ] || die 10 "this machine is not Debian 13 and neither docker nor podman is installed (Docker Desktop, or: sudo apt install docker.io)"
    "$ENGINE" info >/dev/null 2>&1 || die 10 "$ENGINE is installed but not running"

    export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'
    HOST_ROOT=$(cd "$ROOT" && { pwd -W 2>/dev/null || pwd; })
    mkdir -p "$OUTPUT"
    HOST_OUT=$(cd "$OUTPUT" && { pwd -W 2>/dev/null || pwd; })
    CHANNEL=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$ROOT/rust-toolchain.toml" | head -n 1)
    IMAGE=la-package-builder:${CHANNEL:-stable}
    if ! "$ENGINE" image inspect "$IMAGE" >/dev/null 2>&1; then
        echo "[..] building the builder image $IMAGE (once)"
        "$ENGINE" build -q -t "$IMAGE" - >/dev/null <<EOF || die 10 "could not build the builder image"
FROM debian:trixie
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \\
    build-essential curl ca-certificates git dpkg-dev lintian binutils && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:\$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain ${CHANNEL:-stable} >/dev/null 2>&1
RUN git config --system --add safe.directory '*'
EOF
    fi
    ARGS=()
    [ "$PROFILE" = release ] && ARGS+=(--release)
    [ "$BUILD" = 0 ] && ARGS+=(--no-build)
    [ -n "$PACKAGE_VERSION" ] && ARGS+=(--package-version "$PACKAGE_VERSION")
    exec "$ENGINE" run --rm \
        -v "$HOST_ROOT:/src" -v "$HOST_OUT:/out" -w /src \
        -v la-package-cargo:/cache/cargo -v la-package-target:/cache/target \
        -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target \
\
        "$IMAGE" bash scripts/build-deb.sh --no-container --output /out "${ARGS[@]}"
fi

# --- On Debian 13 ----------------------------------------------------------------------------------------------
for tool in cargo dpkg-deb dpkg-shlibdeps lintian strip gzip; do
    command -v "$tool" >/dev/null 2>&1 || die 10 "$tool is not installed (sudo apt install build-essential dpkg-dev lintian binutils; Rust from https://rustup.rs)"
done
cd "$ROOT"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/la-package/target}"

VERSION=$(cargo pkgid -p la-app | sed -e 's/.*@//' -e 's/.*#//')
[ -n "$VERSION" ] || die 11 "could not read the version of la-app"
[ -n "$PACKAGE_VERSION" ] || PACKAGE_VERSION=$VERSION

if SOURCE_DATE_EPOCH=$(git log -1 --format=%ct 2>/dev/null) && [ -n "$SOURCE_DATE_EPOCH" ]; then :; else
    SOURCE_DATE_EPOCH=$(stat -c %Y Cargo.lock)
fi
export SOURCE_DATE_EPOCH
COMMIT=$(git rev-parse --short=12 HEAD 2>/dev/null || echo unknown)

BIN="$CARGO_TARGET_DIR/$PROFILE/logic-analyzer"
if [ "$BUILD" = 1 ]; then
    echo "[..] build (profile $PROFILE, version $PACKAGE_VERSION)"
    RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" \
        cargo build -p la-app --profile "$PROFILE" --locked >&2 || die 11 "the build failed"
fi
[ -f "$BIN" ] || die 11 "there is no program at $BIN (run without --no-build)"

# --- Staging tree ------------------------------------------------------------------------------------------------
STAGE="$CARGO_TARGET_DIR/package-stage/$PACKAGE_VERSION"
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$OUTPUT"

need() { [ -f "$1" ] || die 12 "missing file: $1"; }
put() { # put <mode> <source> <destination under the stage>
    need "$2"
    install -D -m "$1" "$2" "$STAGE/$3"
}

strip --strip-unneeded --remove-section=.comment --remove-section=.note -o "$STAGE/usr/bin/logic-analyzer.tmp" "$BIN" 2>/dev/null \
    || { mkdir -p "$STAGE/usr/bin" && strip --strip-unneeded --remove-section=.comment --remove-section=.note -o "$STAGE/usr/bin/logic-analyzer.tmp" "$BIN"; }
install -D -m 0755 "$STAGE/usr/bin/logic-analyzer.tmp" "$STAGE/usr/bin/logic-analyzer"
rm -f "$STAGE/usr/bin/logic-analyzer.tmp"

put 0644 packaging/linux/logic-analyzer.desktop usr/share/applications/logic-analyzer.desktop
for size in 16 32 48 64 128 256; do
    put 0644 "crates/app/assets/icon/app-$size.png" "usr/share/icons/hicolor/${size}x${size}/apps/logic-analyzer.png"
done
put 0644 crates/app/assets/icon/app.svg usr/share/icons/hicolor/scalable/apps/logic-analyzer.svg
# The session file type and its icon (spec 025); the triggers of shared-mime-info and hicolor-icon-theme update their
# caches on install and removal.
put 0644 packaging/linux/logic-analyzer-session.xml usr/share/mime/packages/logic-analyzer.xml
for size in 16 32 48 64 128 256; do
    put 0644 "crates/app/assets/icon/session-$size.png" "usr/share/icons/hicolor/${size}x${size}/mimetypes/application-x-logic-analyzer-session.png"
done
put 0644 crates/app/assets/icon/session.svg usr/share/icons/hicolor/scalable/mimetypes/application-x-logic-analyzer-session.svg
put 0644 packaging/linux/60-logic-analyzer-weact.rules usr/lib/udev/rules.d/60-logic-analyzer-weact.rules
put 0644 packaging/linux/60-logic-analyzer-logic16.rules usr/lib/udev/rules.d/60-logic-analyzer-logic16.rules

DOC=usr/share/doc/logic-analyzer
put 0644 packaging/debian/copyright "$DOC/copyright"
for doc in README.md docs/third-party-notices.md; do
    need "$doc"
    install -D -m 0644 "$doc" "$STAGE/$DOC/$(basename "$doc")"
    gzip -9n "$STAGE/$DOC/$(basename "$doc")"
done
{
    echo "logic-analyzer ($PACKAGE_VERSION) unstable; urgency=medium"
    echo
    echo "  * Package built from commit $COMMIT."
    echo
    echo " -- Logic Analyzer project <logic-analyzer@users.noreply.github.com>  $(LC_ALL=C date -u -d "@$SOURCE_DATE_EPOCH" '+%a, %d %b %Y %H:%M:%S +0000')"
} | gzip -9n > "$STAGE/$DOC/changelog.gz"
chmod 0644 "$STAGE/$DOC/changelog.gz"

put 0644 packaging/debian/lintian-overrides usr/share/lintian/overrides/logic-analyzer
put 0755 packaging/debian/postinst DEBIAN/postinst
put 0755 packaging/debian/postrm DEBIAN/postrm

# --- Dependencies ------------------------------------------------------------------------------------------------
SHLIBS_DIR=$(mktemp -d)
trap 'rm -rf "$SHLIBS_DIR"' EXIT
mkdir -p "$SHLIBS_DIR/debian"
printf 'Source: logic-analyzer\n\nPackage: logic-analyzer\nArchitecture: any\n' > "$SHLIBS_DIR/debian/control"
SHLIBS=$(cd "$SHLIBS_DIR" && dpkg-shlibdeps -O -e"$STAGE/usr/bin/logic-analyzer" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
DEPENDS="${SHLIBS:+$SHLIBS, }$RUNTIME_DEPENDS"

INSTALLED_SIZE=$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)
CONTROL=$(<packaging/debian/control.in)
CONTROL=${CONTROL//@VERSION@/$PACKAGE_VERSION}
CONTROL=${CONTROL//@DEPENDS@/$DEPENDS}
CONTROL=${CONTROL//@INSTALLED_SIZE@/$INSTALLED_SIZE}
printf '%s\n' "$CONTROL" > "$STAGE/DEBIAN/control"
chmod 0644 "$STAGE/DEBIAN/control"

# Same timestamp on everything, so that the same sources give the same file (research R11).
find "$STAGE" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
( cd "$STAGE" && find . -path ./DEBIAN -prune -o -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum | sed 's| \./| |' > DEBIAN/md5sums )
chmod 0644 "$STAGE/DEBIAN/md5sums"
touch -d "@$SOURCE_DATE_EPOCH" "$STAGE/DEBIAN/md5sums"

DEB="$OUTPUT/logic-analyzer_${PACKAGE_VERSION}_amd64.deb"
dpkg-deb --root-owner-group -Zxz --build "$STAGE" "$DEB" >&2 || die 12 "dpkg-deb failed"

# --- Lint --------------------------------------------------------------------------------------------------------
if ! lintian --fail-on error,warning --tag-display-limit 0 "$DEB" >&2; then
    die 13 "lintian found problems in $DEB"
fi

echo "[ok]   package  $((SECONDS - START)) s  (profile $PROFILE)" >&2
echo "$DEB"
