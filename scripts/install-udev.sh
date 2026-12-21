#!/usr/bin/env bash
# Install the TuxMouse udev rule (grants the logged-in user access to the
# Redragon M811 hidraw nodes via uaccess) and reload udev. Idempotent.
set -euo pipefail

SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/data/udev/70-tuxmouse.rules"
DEST_DIR="${UDEVDIR:-/etc/udev/rules.d}"
DEST="$DEST_DIR/70-tuxmouse.rules"

[ -f "$SRC" ] || { echo "error: rule file not found: $SRC" >&2; exit 1; }

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
    command -v sudo >/dev/null || { echo "error: need root or sudo" >&2; exit 1; }
    SUDO="sudo"
fi

if [ -f "$DEST" ] && cmp -s "$SRC" "$DEST"; then
    echo "Rule already installed and up to date: $DEST"
else
    echo "Installing $SRC -> $DEST"
    $SUDO install -Dm644 "$SRC" "$DEST"
fi

echo "Reloading udev rules"
$SUDO udevadm control --reload
echo "Triggering hidraw devices"
$SUDO udevadm trigger --subsystem-match=hidraw --action=change
echo "Done. If access is still denied, unplug and replug the mouse/dongle."
