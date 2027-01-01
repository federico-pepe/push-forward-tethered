#!/bin/sh
# Builds the app and packs it for this system: tools/package.sh [OUT]
# macOS: .dmg. Windows (in Git Bash): installer. Linux: .deb and .AppImage, in the container of
# tools/linux.sh, so that they start on older systems too:
#   UBUNTU=22.04 OUT=dist SHELL_CMD='tools/package.sh /out' tools/linux.sh
set -eu
cd "$(dirname "$0")/.."
out=${1:-dist}
mkdir -p "$out"
out=$(cd "$out" && pwd)
target=${CARGO_TARGET_DIR:-$PWD/target}
name=push-forward-tethered-app
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) system=macos-arm64 tool=aarch64-apple-darwin.zip kinds=app,dmg ;;
    Linux-x86_64) system=linux-x64 tool=x86_64-unknown-linux-gnu.tgz kinds=deb,appimage ;;
    Linux-aarch64) system=linux-arm64 tool=aarch64-unknown-linux-gnu.tgz kinds=deb,appimage ;;
    MINGW*-x86_64 | MSYS*-x86_64) system=windows-x64 tool=x86_64-pc-windows-msvc.zip kinds=nsis name=$name.exe ;;
    *) echo "no packages for $(uname -s) on $(uname -m)" >&2; exit 1 ;;
esac

hash() {
    if command -v sha256sum > /dev/null; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d' ' -f1
}

# Tauri's own tool, a ready program with a fixed content
tool=cargo-tauri-$tool
box=$target/tauri-cli
mkdir -p "$box"
[ -f "$box/$tool" ] || curl -fsSL --retry 3 -o "$box/$tool" \
    "https://github.com/tauri-apps/tauri/releases/download/tauri-cli-v2.13.1/$tool"
want=$(sed -n "s/  $tool\$//p" tools/tauri-cli.sha256)
[ -n "$want" ] && [ "$(hash "$box/$tool")" = "$want" ] || {
    echo "$box/$tool is not the one of tools/tauri-cli.sha256. Look at it, then delete it" >&2
    exit 1
}
rm -f "$box"/cargo-tauri "$box"/cargo-tauri.exe
case $tool in
    *.tgz) tar -xzf "$box/$tool" -C "$box" ;;
    # Git Bash has no unzip, and its own tar reads no zip. The one of Windows does
    *msvc.zip) "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$box/$tool")" -C "$(cygpath -w "$box")" ;;
    *) unzip -q -o "$box/$tool" -d "$box" ;;
esac

cargo build --release --locked -p push-forward-tethered-app
program=$target/release/$name
sh tools/only-the-system.sh "$program"
# the feature made-up: a Push that is not there
if grep -q MADE_UP "$program"; then echo "$program is a test build" >&2; exit 1; fi

# an old package must not be taken for the new one
rm -rf "$target/release/bundle"
(cd apps/window && "$box/cargo-tauri" bundle --ci --bundles "$kinds")

# one file of the bundle gets our name: put PATTERN END
put() {
    # shellcheck disable=SC2086
    set -- "$2" "$target"/release/bundle/$1
    [ $# = 2 ] && [ -f "$2" ] || { echo "not one package for $1" >&2; exit 1; }
    cp "$2" "$out/PushForward-Tethered-$version-$system$1"
    echo "$out/PushForward-Tethered-$version-$system$1"
}
case $system in
    macos-*)
        codesign --verify --deep --strict "$target/release/bundle/macos/PushForward Tethered.app"
        put 'dmg/*.dmg' .dmg ;;
    windows-*)
        put 'nsis/*-setup.exe' -setup.exe ;;
    linux-*)
        # for Debian, 0.1.0-beta is newer than 0.1.0. 0.1.0~beta is older
        deb=$(echo "$target"/release/bundle/deb/*.deb)
        dpkg-deb -R "$deb" "$box/deb"
        sed -i '/^Version: /s/-/~/' "$box/deb/DEBIAN/control"
        dpkg-deb --root-owner-group -Zxz -b "$box/deb" "$deb" > /dev/null
        rm -rf "$box/deb"
        put 'deb/*.deb' .deb
        put 'appimage/*.AppImage' .AppImage ;;
esac
