#!/usr/bin/env bash
# Both installers and the portable zip from target/release/mediabot.exe: bash packaging/windows/build.sh <output folder>
# Needs NSIS 3 and the WiX 3.14 tools; MAKENSIS and WIX may point to them.
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd -W)
cd "$(dirname "$0")/../.."
root=$(pwd -W) here=packaging/windows
version=$(sed -n 's/^version = "\(.*\)"/\1/p' desktop/Cargo.toml | head -1)
first() { for f in "$@"; do [ -x "$f" ] && { echo "$f"; return; }; done; echo "not found: $1" >&2; exit 1; }
nsis=$(first "${MAKENSIS:-makensis}" "/c/Program Files (x86)/NSIS/makensis.exe" "$LOCALAPPDATA"/tauri/NSIS*/makensis.exe)
wix=$(dirname "$(first "$(cygpath -u "${WIX:-/none}")/bin/candle.exe" "$LOCALAPPDATA"/tauri/WixTools*/candle.exe)")
"$nsis" -V2 -INPUTCHARSET UTF8 "-DVERSION=$version" "-DROOT=${root//\//\\}" "-DOUT=$out/MediaBot-Setup.exe" $here/mediabot.nsi
tmp=target/msi
mkdir -p $tmp
python - LICENSE $tmp/license.rtf <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
text = text.replace("\\", "\\\\").replace("{", "\\{").replace("}", "\\}").replace("\n", "\\par\n")
text = "".join(c if ord(c) < 128 else f"\\u{ord(c)}?" for c in text)
open(sys.argv[2], "w", encoding="ascii").write("{\\rtf1\\ansi{\\fonttbl{\\f0 Consolas;}}\\f0\\fs16 " + text + "}")
PY
"$wix/candle.exe" -nologo -arch x64 "-dVersion=$version" "-dRoot=$root" "-dLicense=$tmp/license.rtf" -out $tmp/mediabot.wixobj $here/mediabot.wxs
"$wix/light.exe" -nologo -spdb -ext WixUIExtension -cultures:en-us -out "$out/MediaBot-Setup.msi" $tmp/mediabot.wixobj
python $here/portable.py "$out/MediaBot-Portable.zip"
