#!/bin/sh
# The new rule counts at once, also for a Push that is plugged in. No udev, as in a container: fine.
set -e
if [ "$1" = configure ] && command -v udevadm > /dev/null; then
    udevadm control --reload-rules || true
    udevadm trigger --subsystem-match=usb --attr-match=idVendor=2982 || true
fi
