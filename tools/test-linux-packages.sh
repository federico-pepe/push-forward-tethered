#!/bin/bash
# Installs the .deb in fresh containers of older and newer systems and runs a built-in add-on there.
# Then the .AppImage. tools/test-linux-packages.sh [FOLDER WITH THE PACKAGES]
set -u
cd "$(dirname "$0")/.."
dist=$(cd "${1:-dist}" && pwd)
case "$(docker version -f '{{.Server.Arch}}')" in amd64) arch=x64 ;; *) arch=arm64 ;; esac
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
systems="ubuntu:22.04 ubuntu:24.04 debian:12"
for system in $systems; do
    docker run --rm -i -v "$dist:/dist:ro" -e DEBIAN_FRONTEND=noninteractive "$system" bash -s "$arch" \
        > "$out/$system" 2>&1 <<'IN' &
set -eu
one() {
    answer=$( (echo '{"id":1,"method":"init","params":{"device":"Push 3","theme":{},"supported_ops":["rect","text"]}}'
        sleep 2; echo '{"id":3,"method":"close"}') | "$@" module monitor)
    echo "$answer" | grep -q '"id":1' || { echo "no answer from $1: $answer"; exit 1; }
}
apt-get update -q > /dev/null
# as a user does it. Without the recommended ones: the package must name all that it needs
apt-get install -yq --no-install-recommends /dist/PushForward-Tethered-*-linux-$1.deb > /tmp/log 2>&1 ||
    { tail -20 /tmp/log; exit 1; }
one push-forward-tethered-app
test -f /usr/lib/udev/rules.d/70-pushforward-tethered.rules
ls /usr/share/applications/*.desktop > /dev/null
! ldd /usr/bin/push-forward-tethered-app | grep 'not found'
echo ".deb: ok, $(dpkg-query -W -f '${Version}' push-forward-tethered)"
apt-get purge -yq push-forward-tethered > /dev/null 2>&1
test ! -e /usr/lib/udev/rules.d/70-pushforward-tethered.rules
cp /dist/PushForward-Tethered-*-linux-$1.AppImage /tmp/app
chmod +x /tmp/app
export APPIMAGE_EXTRACT_AND_RUN=1
one /tmp/app
echo ".AppImage: ok"
IN
    all="${all-} $!"
done
bad=0
for one in $all; do wait "$one" || bad=1; done
for system in $systems; do sed "s/^/$system: /" "$out/$system"; done
exit $bad
