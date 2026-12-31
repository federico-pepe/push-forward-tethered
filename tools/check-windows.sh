#!/bin/sh
# Clippy for Windows, on a Mac. Once: rustup target add x86_64-pc-windows-msvc
set -e
cd "$(dirname "$0")/.."
command -v llvm-rc > /dev/null || PATH="$PWD/tools/rc:$PATH"
exec cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc "$@" -- -D warnings
