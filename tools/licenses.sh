#!/bin/sh
# Makes apps/window/licenses.txt, which is compiled into the app: tools/licenses.sh [--check]
# After each change of Cargo.lock. --check changes nothing and stops if the file is old.
set -eu
cd "$(dirname "$0")/.."
file=apps/window/licenses.txt
case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) system=aarch64-apple-darwin ;;
    Linux-x86_64) system=x86_64-unknown-linux-musl ;;
    Linux-aarch64) system=aarch64-unknown-linux-musl ;;
    *) echo "not on $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
tool=cargo-about-0.9.3-$system
box=${CARGO_TARGET_DIR:-$PWD/target}/cargo-about
mkdir -p "$box"
[ -f "$box/$tool.tar.gz" ] || curl -fsSL --retry 3 -o "$box/$tool.tar.gz" \
    "https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/$tool.tar.gz"
want=$(sed -n "s/  $tool.tar.gz\$//p" tools/cargo-about.sha256)
got=$(if command -v sha256sum > /dev/null; then sha256sum; else shasum -a 256; fi < "$box/$tool.tar.gz" | cut -d' ' -f1)
[ -n "$want" ] && [ "$got" = "$want" ] || {
    echo "$box/$tool.tar.gz is not the one of tools/cargo-about.sha256. Look at it, then delete it" >&2
    exit 1
}
tar -xzf "$box/$tool.tar.gz" -C "$box"

# it reads each crate from the folder of cargo. --offline: the answer of a server cannot change the file
cargo fetch --locked
"$box/$tool/cargo-about" generate --locked --offline --fail -m apps/window/Cargo.toml -c about.toml \
    -o "$box/new.txt" about.hbs
tr -d '\r' < "$box/new.txt" | sed 's/[[:space:]]*$//' > "$box/licenses.txt"
if [ "${1-}" = --check ]; then
    cmp "$box/licenses.txt" "$file" || { echo "$file is old: run tools/licenses.sh" >&2; exit 1; }
else
    cp "$box/licenses.txt" "$file"
fi
echo "$file: ok"
