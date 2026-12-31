#!/bin/bash
# Ends the real app in each way, with a made-up Push, and looks if its lights are off after it.
# Opens windows for some seconds. Needs a screen, and no other copy of the app.
set -u
cd "$(dirname "$0")/.."
cargo build -q -p push-forward-tethered-app --features made-up --target-dir target/made-up || exit 1
program=$PWD/target/made-up/debug/push-forward-tethered-app
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
bad=0
# WAY of the app itself, or a signal
try() {
  local way=$1 signal=${2:-}
  export LIGHTS=$dir/$way MADE_UP=${3:-3}
  local app
  WAY=$way "$program" --folder "$dir/settings-$way" >"$dir/out" 2>&1 &
  app=$!
  for _ in $(seq 60); do grep -q made-up "$LIGHTS" 2>/dev/null && break; sleep 0.1; done
  if ! grep -q made-up "$LIGHTS" 2>/dev/null; then echo "$way: it never lit"; cat "$dir/out"; bad=1; fi
  if [ "$way" = second ]; then
    "$program" --folder "$dir/other" & local other=$!
    sleep 2
    kill -0 $other 2>/dev/null && { echo "second: two run"; kill $other; bad=1; }
    grep -q made-up "$LIGHTS" || { echo "second: the first one lost its lights"; bad=1; }
  fi
  [ -n "$signal" ] && kill -"$signal" $app
  for _ in $(seq 100); do kill -0 $app 2>/dev/null || break; sleep 0.1; done
  if kill -0 $app 2>/dev/null; then echo "$way: it still runs"; kill -9 $app; bad=1; fi
  wait $app 2>/dev/null
  if [ "$(cat "$LIGHTS")" = "lit: " ]; then echo "$way: ok"; else echo "$way: $(cat "$LIGHTS")"; bad=1; fi
}
try close
try panic
try term TERM
try int INT
try hup HUP
try second TERM
exit $bad
