#!/bin/sh
# A cargo command on Linux, in Docker, with a copy of this folder. Same processor as this computer.
# tools/linux.sh clippy --workspace --all-targets -- -D warnings
# It keeps its build in Docker volumes. To remove them: docker volume rm pft-target-24.04 pft-cargo pft-git
# UBUNTU=22.04: another version. OUT=FOLDER: the command can write there, as /out
set -e
cd "$(dirname "$0")/.."
ubuntu=${UBUNTU:-24.04}
if [ -n "$OUT" ]; then mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd); fi
docker build -q -t "pft-linux:$ubuntu" --build-arg "UBUNTU=$ubuntu" - > /dev/null <<'IMAGE'
ARG UBUNTU
FROM ubuntu:$UBUNTU
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl git pkg-config python3 xvfb xauth \
    libasound2-dev libwebkit2gtk-4.1-dev librsvg2-dev file xdg-utils desktop-file-utils
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal -c clippy -c rustfmt --default-toolchain 1.92.0
ENV PATH=/root/.cargo/bin:$PATH CARGO_TARGET_DIR=/target
WORKDIR /src
IMAGE
# macOS adds files of its own to a tar, and rustfmt would read them
COPYFILE_DISABLE=1 tar -c --exclude ./target --exclude ./.git --exclude node_modules . |
    docker run --rm -i -v "pft-target-$ubuntu:/target" -v pft-cargo:/root/.cargo/registry -v pft-git:/root/.cargo/git \
        -e "WITHOUT=${WITHOUT-node,go}" ${OUT:+-v "$OUT:/out"} \
        ${SHELL_CMD:+-e "SHELL_CMD=$SHELL_CMD"} "pft-linux:$ubuntu" \
        sh -c 'tar -x && if [ -n "$SHELL_CMD" ]; then sh -ec "$SHELL_CMD"; else exec cargo "$@"; fi' cargo "$@"
