#!/bin/bash
# Windows, on GitHub only: it installs and removes the app. tools/test-installer.sh SETUP.exe
# Installs, installs again over a running app with a made-up Push, and uninstalls while it runs. The
# lights must be off each time, and the settings of the user must stay.
set -eu
[ "${GITHUB_ACTIONS-}" = true ] || { echo "it would remove your own app" >&2; exit 1; }
cd "$(dirname "$0")/.."
setup=$(cygpath -w "$1")
# else Git Bash makes a path of /S
export MSYS_NO_PATHCONV=1
name=push-forward-tethered-app.exe
place="$(cygpath -u "$LOCALAPPDATA")/PushForward Tethered"
settings="$(cygpath -u "$APPDATA")/push-forward-tethered"
box=$(mktemp -d)
cargo build -q --locked -p push-forward-tethered-app --features made-up
made_up=${CARGO_TARGET_DIR:-target}/debug/$name

fail() { echo "$1" >&2; cat "$box"/lights* "$box"/out* 2>/dev/null; exit 1; }
# until COMMAND is true, 40 seconds at most
wait_for() { for _ in $(seq 400); do if "$@"; then return 0; fi; sleep 0.1; done; return 1; }
gone() { [ ! -e "$place/$name" ]; }
lit() { grep -q made-up "$box/lights" 2>/dev/null; }
# the app as it runs at a user, but with a Push that is not there
run_made_up() {
    rm -f "$box/lights"
    cp "$made_up" "$place/$name"
    LIGHTS="$(cygpath -w "$box/lights")" MADE_UP=3 "$place/$name" --folder "$(cygpath -w "$box/settings")" > "$box/out" 2>&1 &
    wait_for lit || fail "the made-up app never lit"
    sleep 2
}
dark() { [ "$(cat "$box/lights")" = "lit: " ] || fail "$1: the lights stay on"; }

mkdir -p "$settings"
echo mine > "$settings/keep-me"
"$setup" /S
[ -f "$place/$name" ] || fail "not installed"
cp "$place/$name" "$box/real.exe"
if grep -q MADE_UP "$place/$name"; then fail "the installer has a test build in it"; fi
echo "install: ok"

run_made_up
"$setup" /S
dark "install over a running app"
cmp "$place/$name" "$box/real.exe" || fail "the running app was not replaced"
echo "install over a running app: ok"

run_made_up
# it copies itself elsewhere and goes on there
"$place/uninstall.exe" /S
wait_for gone || fail "not uninstalled"
dark "uninstall"
[ "$(cat "$settings/keep-me")" = mine ] || fail "the settings are gone"
rm "$settings/keep-me"
echo "uninstall: ok, the settings stay"
