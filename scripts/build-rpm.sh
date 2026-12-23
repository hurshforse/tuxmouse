#!/usr/bin/env bash
# Build a binary RPM from the working tree.
#   scripts/build-rpm.sh [--vendor]
# --vendor bundles `cargo vendor` crates in the tarball (offline-buildable).
# Output: RPMs are copied to ./dist/. The rpmbuild _topdir is a scratch dir.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENDOR=0
NODEPS=()
for a in "$@"; do
    case "$a" in
        --vendor) VENDOR=1 ;;
        --nodeps) NODEPS=(--nodeps) ;;  # e.g. Rust installed via rustup, not as RPMs
    esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
NAME=tuxmouse
TOP="$(mktemp -d "${TMPDIR:-/tmp}/tuxmouse-rpm.XXXXXX")"
mkdir -p "$TOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,stage}
echo "rpmbuild topdir: $TOP"

# Source tarball from the working tree (no .git, no target/, no vendor RE files:
# those are not redistributable).
STAGE="$TOP/stage/$NAME-$VERSION"
mkdir -p "$STAGE"
( cd "$ROOT" && tar --exclude=./target --exclude=./.git --exclude=./dist \
    --exclude='*.whl' --exclude=./vendor --exclude='./docs/re/vendor-*' -cf - . ) | tar -xf - -C "$STAGE"

if [ "$VENDOR" = 1 ]; then
    echo "Vendoring crates (cargo vendor)"
    ( cd "$STAGE" && cargo vendor --locked vendor >/dev/null )
fi

tar -C "$TOP/stage" -czf "$TOP/SOURCES/$NAME-$VERSION.tar.gz" "$NAME-$VERSION"
cp "$ROOT/packaging/rpm/$NAME.spec" "$TOP/SPECS/"

rpmbuild -bb "${NODEPS[@]}" --define "_topdir $TOP" "$TOP/SPECS/$NAME.spec"

mkdir -p "$ROOT/dist"
find "$TOP/RPMS" -name '*.rpm' -exec cp -v {} "$ROOT/dist/" \;
echo "Scratch dir kept at $TOP (delete it when done)."
