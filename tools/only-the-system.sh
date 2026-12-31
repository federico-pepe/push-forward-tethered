#!/bin/sh
# Stops if a program needs a library that is not a part of the system.
# tools/only-the-system.sh PROGRAM...
set -e
bad=0
for program; do
    [ -f "$program" ] || { echo "$program: not there"; exit 1; }
    case "$(uname -s)" in
        Darwin)
            needs=$(otool -L "$program" | sed 1d | awk '{print $1}')
            good='^/usr/lib/|^/System/Library/' ;;
        Linux)
            needs=$(readelf -d "$program" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
            good='^(ld-linux.*|lib(c|m|dl|pthread|rt|gcc_s|asound|udev|webkit2gtk-4\.1|javascriptcoregtk-4\.1|soup-3\.0|gtk-3|gdk-3|gdk_pixbuf-2\.0|cairo|cairo-gobject|pango-1\.0|pangocairo-1\.0|atk-1\.0|harfbuzz|gio-2\.0|gobject-2\.0|glib-2\.0|z|dbus-1|X11|xkbcommon|wayland-client))\.so' ;;
        *)
            # not in the list: vcruntime140.dll and msvcp140.dll, which a new Windows does not have
            # it is in no PATH, only the installer of Visual Studio knows where
            if ! command -v dumpbin > /dev/null; then
                where="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
                found=$("$where" -latest -products '*' -find 'VC/Tools/MSVC/**/bin/Hostx64/x64/dumpbin.exe' | tr -d '\r' | tail -1)
                PATH="$(dirname "$(cygpath -u "$found")"):$PATH"
            fi
            needs=$(dumpbin -nologo -dependents "$program" | tr -d '\r' | sed -n 's/^ *\([^ ]*\.dll\)$/\1/p' | tr '[:upper:]' '[:lower:]')
            good='^(api-ms-win-.*|kernel32|kernelbase|ntdll|user32|gdi32|advapi32|shell32|shlwapi|ole32|oleaut32|combase|comctl32|comdlg32|uxtheme|dwmapi|imm32|winmm|ws2_32|crypt32|cryptprimitives|secur32|bcrypt|bcryptprimitives|setupapi|cfgmgr32|winusb|version|propsys|rpcrt4|userenv|runtimeobject|d3d11|dxgi|dcomp|uiautomationcore|ncrypt|iphlpapi|dbghelp|usp10|msimg32|hid|powrprof|ucrtbase|gdiplus)\.dll$' ;;
    esac
    [ -n "$needs" ] || { echo "$program: cannot read what it needs"; exit 1; }
    for one in $needs; do
        echo "$one" | grep -Eq "$good" || { echo "$program needs $one"; bad=1; }
    done
done
[ $bad = 0 ] && echo "only the system: ok"
exit $bad
