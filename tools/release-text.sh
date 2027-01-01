#!/bin/sh
# The text of a release: which file, what the system will say, and what is new. tools/release-text.sh VERSION
set -eu
cd "$(dirname "$0")/.."
version=$1
# the part of this version, without its title
new=$(awk -v want="## [$version]" 'index($0, "## ") == 1 { on = index($0, want) == 1; next } on' CHANGELOG.md)
[ -n "$(echo "$new" | tr -d '[:space:]')" ] || { echo "CHANGELOG.md has no part for $version" >&2; exit 1; }
name=PushForward-Tethered-$version
cat <<TEXT
For an Ableton Push 2, or a Push 3 in controller mode. This project is not approved, endorsed or supported by Ableton.

Help: [Discord](https://discord.gg/8y6aYxy9nU).

| Your computer | Your file | What the system says |
|---|---|---|
| Mac with Apple Silicon, macOS 11 or newer | \`$name-macos-arm64.dmg\` | macOS blocks the app at the first start. See below |
| Windows 10 or 11 | \`$name-windows-x64-setup.exe\` | If SmartScreen warns: **More info**, then **Run anyway** |
| Linux: Debian 12, Ubuntu 22.04, Mint 21 or newer | \`$name-linux-x64.deb\` | Nothing |
| Linux: other systems from 2022 or newer | \`$name-linux-x64.AppImage\` | The app shows what to do for the screen |
| Linux on ARM | the same two with \`linux-arm64\` | |

**macOS.** The app has no signature from Apple, so macOS cannot verify it. You allow it once for each version:

1. Open the \`.dmg\` and move the app to **Applications**.
2. Open the app. macOS says that it did not open it. Click **Done**, not **Move to Trash**.
3. Open **System Settings > Privacy & Security**. Near the end of the page, click **Open Anyway**.
4. macOS asks again. Click **Open Anyway**, then use Touch ID or your password.

All steps for each system: [install.md](https://github.com/federico-pepe/push-forward-tethered/blob/v$version/docs/install.md). To compare your file, use \`SHA256SUMS\`.

## What is new

$(echo "$new" | sed '/./,$!d')
TEXT
