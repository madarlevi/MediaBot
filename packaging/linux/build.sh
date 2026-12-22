#!/usr/bin/env bash
# AppImage, tar.gz, deb, rpm and Arch package from target/release/mediabot: bash packaging/linux/build.sh <output folder>
# The program needs at least the glibc of the system it was built on, so release builds use an old one.
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' desktop/Cargo.toml | head -1)
export VERSION
tools=target/packaging
mkdir -p $tools
get() { # url sha256
  local f=$tools/${1##*/}
  [ -f "$f" ] || curl -fsSL --retry 3 -o "$f" "$1"
  echo "$2  $f" | sha256sum -c --quiet
}
get https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz 494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
get https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
get https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
tar xzf $tools/nfpm_*.tar.gz -C $tools nfpm
for p in deb rpm archlinux; do $tools/nfpm package -f packaging/linux/nfpm.yaml -p $p -t "$out/"; done

tree=$tools/tree
rm -rf $tree $tools/AppDir
install -D target/release/mediabot $tree/mediabot/mediabot
install -m644 LICENSE README.md packaging/linux/mediabot.desktop $tree/mediabot/
install -m644 assets/icon.png $tree/mediabot/mediabot.png
tar czf "$out/mediabot-$VERSION-linux-x86_64.tar.gz" --owner=0 --group=0 -C $tree mediabot

app=$tools/AppDir
install -D target/release/mediabot $app/usr/bin/mediabot
install -Dm644 packaging/linux/mediabot.desktop $app/usr/share/applications/mediabot.desktop
install -Dm644 assets/icon.png $app/usr/share/icons/hicolor/512x512/apps/mediabot.png
cp packaging/linux/mediabot.desktop assets/icon.png $app/ && mv $app/icon.png $app/mediabot.png
ln -s usr/bin/mediabot $app/AppRun
chmod +x $tools/appimagetool-x86_64.AppImage
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 $tools/appimagetool-x86_64.AppImage --no-appstream --runtime-file $tools/runtime-x86_64 $app "$out/MediaBot-$VERSION-x86_64.AppImage"
ls -l "$out"
