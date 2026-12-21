#!/usr/bin/env bash
# Build a .deb from the working tree. Output goes to ./dist/.
#   scripts/build-deb.sh
# Uses dpkg-buildpackage when available (packaging/debian is copied to debian/
# in a scratch copy of the tree); otherwise falls back to staging with
# `make install DESTDIR=...` and `dpkg-deb --build`.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
NAME=tuxmouse
WORK="$(mktemp -d "${TMPDIR:-/tmp}/tuxmouse-deb.XXXXXX")"
mkdir -p "$ROOT/dist"
echo "scratch dir: $WORK"

if command -v dpkg-buildpackage >/dev/null 2>&1; then
    SRC="$WORK/$NAME-$VERSION"
    mkdir -p "$SRC"
    ( cd "$ROOT" && tar --exclude=./target --exclude=./.git --exclude=./dist \
        --exclude='*.whl' --exclude=./vendor -cf - . ) | tar -xf - -C "$SRC"
    cp -r "$ROOT/packaging/debian" "$SRC/debian"
    ( cd "$SRC" && dpkg-buildpackage -b -us -uc )
    cp -v "$WORK"/*.deb "$ROOT/dist/"
    exit 0
fi

echo "dpkg-buildpackage not found: using dpkg-deb fallback"
command -v dpkg-deb >/dev/null || { echo "error: dpkg-deb not found" >&2; exit 1; }

ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
PKG="$WORK/pkg"
( cd "$ROOT" && make build PREFIX=/usr && \
  make install DESTDIR="$PKG" PREFIX=/usr UDEVDIR=/usr/lib/udev/rules.d )

mkdir -p "$PKG/DEBIAN"
cat > "$PKG/DEBIAN/control" <<EOF
Package: $NAME
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: TuxMouse contributors <noreply@example.invalid>
Depends: libgtk-4-1, libadwaita-1-0 (>= 1.5), libudev1, udev, hicolor-icon-theme
Homepage: https://github.com/tuxmouse/tuxmouse
Description: Configurator for the Redragon M811 RGB Pro mouse
 TuxMouse is a native Linux tool for the Redragon M811 RGB Pro wireless
 gaming mouse. It configures DPI, polling rate, RGB lighting, buttons and
 macros, and ships the tuxmousectl command-line tool and a udev rule.
EOF
install -m755 "$ROOT/packaging/debian/postinst" "$PKG/DEBIAN/postinst"
install -m755 "$ROOT/packaging/debian/postrm" "$PKG/DEBIAN/postrm"
# The fallback has no debhelper: drop the token that dh would substitute.
sed -i '/^#DEBHELPER#$/d' "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"

dpkg-deb --root-owner-group --build "$PKG" "$ROOT/dist/${NAME}_${VERSION}_${ARCH}.deb"
echo "Built $ROOT/dist/${NAME}_${VERSION}_${ARCH}.deb"
