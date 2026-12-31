#!/bin/sh
# Builds the Go and Rust examples for this computer, into the folder that their manifests name.
set -eu
cd "$(dirname "$0")"

case "$(uname -s)" in
Darwin) os=darwin end= ;;
Linux) os=linux end= ;;
MINGW* | MSYS*) os=windows end=.exe ;;
*) echo "unknown system" >&2 && exit 1 ;;
esac
case "$(uname -m)" in
arm64 | aarch64) arch=arm64 ;;
x86_64) arch=amd64 ;;
*) echo "unknown processor" >&2 && exit 1 ;;
esac

(cd example-go && go build -trimpath -ldflags "-s -w" -o "bin/$os-$arch/example-go$end" .)
cargo build --release --locked -p example-rust
mkdir -p "example-rust/bin/$os-$arch"
cp "../target/release/example-rust$end" "example-rust/bin/$os-$arch/"
echo "built for $os-$arch"
