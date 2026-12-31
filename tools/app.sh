#!/bin/sh
# Puts the built program into a folder that the Finder starts: target/PushForward Tethered.app.
# For tests on this Mac. The real installers come in phase 9.   tools/app.sh [PROGRAM]
set -eu
cd "$(dirname "$0")/.."
program=${1:-target/release/push-forward-tethered-app}
app="target/PushForward Tethered.app"
[ -f "$program" ] || { echo "$program is not there: cargo build --release -p push-forward-tethered-app" >&2; exit 1; }
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/push-forward-tethered-app"
cp apps/window/icons/icon.icns "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>PushForward Tethered</string>
<key>CFBundleIdentifier</key><string>io.github.federico-pepe.push-forward-tethered</string>
<key>CFBundleExecutable</key><string>push-forward-tethered-app</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$app" 2>/dev/null
echo "$app"
