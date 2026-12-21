#!/usr/bin/env bash
# Build an AppImage of TuxMouse using linuxdeploy + linuxdeploy-plugin-gtk.
#   packaging/appimage/build-appimage.sh
# Output: ./dist/TuxMouse-<version>-<arch>.AppImage
#
# Required tools (put them in PATH or in $LINUXDEPLOY_DIR):
#   linuxdeploy-x86_64.AppImage        https://github.com/linuxdeploy/linuxdeploy/releases
#   linuxdeploy-plugin-gtk.sh          https://github.com/linuxdeploy/linuxdeploy-plugin-gtk
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/packaging/appimage"
APPID=io.github.tuxmouse.TuxMouse
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
ARCH="${ARCH:-$(uname -m)}"
TOOLDIR="${LINUXDEPLOY_DIR:-$HERE/tools}"
export PATH="$TOOLDIR:$PATH"

LINUXDEPLOY="$(command -v linuxdeploy linuxdeploy-"$ARCH".AppImage 2>/dev/null | head -1 || true)"
if [ -z "$LINUXDEPLOY" ] || ! command -v linuxdeploy-plugin-gtk.sh >/dev/null 2>&1; then
    cat >&2 <<EOF
error: linuxdeploy and/or linuxdeploy-plugin-gtk.sh not found.

Fetch them into $TOOLDIR (or set LINUXDEPLOY_DIR):

  mkdir -p "$TOOLDIR" && cd "$TOOLDIR"
  curl -LO https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$ARCH.AppImage
  curl -LO https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh
  chmod +x linuxdeploy-$ARCH.AppImage linuxdeploy-plugin-gtk.sh

then re-run this script. (On systems without FUSE use APPIMAGE_EXTRACT_AND_RUN=1.)
EOF
    exit 1
fi

APPDIR="$(mktemp -d "${TMPDIR:-/tmp}/tuxmouse-appdir.XXXXXX")/AppDir"
mkdir -p "$APPDIR"

( cd "$ROOT" && make build PREFIX=/usr && \
  make install DESTDIR="$APPDIR" PREFIX=/usr UDEVDIR=/usr/share/tuxmouse/udev )

# The udev rule cannot be installed from inside an AppImage; ship it for the user.
install -Dm644 "$ROOT/data/udev/70-tuxmouse.rules" "$APPDIR/usr/share/tuxmouse/70-tuxmouse.rules"
rm -f "$APPDIR/usr/share/tuxmouse/udev/70-tuxmouse.rules"
rmdir "$APPDIR/usr/share/tuxmouse/udev" 2>/dev/null || true

# AppRun wrapper: checks hidraw access, prints the udev hint, then runs the app.
install -Dm755 "$HERE/AppRun" "$APPDIR/AppRun"

mkdir -p "$ROOT/dist"
cd "$ROOT/dist"
export DEPLOY_GTK_VERSION=4
export LINUXDEPLOY_OUTPUT_VERSION="$VERSION"
export VERSION
export APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"
"$LINUXDEPLOY" --appdir "$APPDIR" \
    --plugin gtk \
    --desktop-file "$APPDIR/usr/share/applications/$APPID.desktop" \
    --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APPID.png" \
    --custom-apprun "$HERE/AppRun" \
    --output appimage

echo "Built AppImage(s) in $ROOT/dist"
