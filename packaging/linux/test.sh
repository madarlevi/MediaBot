#!/usr/bin/env bash
# Installs the package that suits this distribution, starts the program and removes it again.
# As root in a throw-away container: bash packaging/linux/test.sh <folder with packages> <folder for pictures>
set -euo pipefail
cd "$(dirname "$0")/../.."
dist=$(cd "$1" && pwd) shots=$2
mkdir -p "$shots"
. /etc/os-release
quiet() { "$@" >/tmp/log 2>&1 || { tail -40 /tmp/log; exit 1; }; }
case "$ID" in
  debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    quiet apt-get update
    quiet apt-get install -y --no-install-recommends xvfb xdotool imagemagick fonts-dejavu-core "$dist"/*.deb
    remove="apt-get purge -y mediabot" ;;
  fedora)
    quiet dnf install -y --setopt=install_weak_deps=False xorg-x11-server-Xvfb xdotool ImageMagick dejavu-sans-fonts "$dist"/*.rpm
    remove="dnf remove -y mediabot" ;;
  opensuse*)
    # its mirrors are sometimes out of reach for a moment
    for i in 1 2 3; do zypper --non-interactive --gpg-auto-import-keys refresh >/dev/null 2>&1 && break; sleep 15; done
    quiet zypper --non-interactive --no-gpg-checks install --no-recommends --allow-unsigned-rpm xorg-x11-server-Xvfb xdotool ImageMagick dejavu-fonts "$dist"/*.rpm
    remove="zypper --non-interactive remove mediabot" ;;
  arch)
    quiet pacman -Syu --noconfirm xorg-server-xvfb xdotool imagemagick ttf-dejavu
    quiet pacman -U --noconfirm "$dist"/*.pkg.tar.zst
    remove="pacman -R --noconfirm mediabot" ;;
  *) echo "unknown distribution $ID"; exit 1 ;;
esac
# only the libraries the package asked for may be needed
if ldd /usr/bin/mediabot | grep "not found"; then exit 1; fi
# the file dialog loads this one at run time, so ldd does not list it
compgen -G "/usr/lib*/libdbus-1.so.3" || compgen -G "/usr/lib/*/libdbus-1.so.3" || { echo "no libdbus"; exit 1; }
bash packaging/linux/smoke.sh /usr/bin/mediabot "$shots/$ID.png"
if [ "$ID" = ubuntu ]; then
  # the two that need no installation, on the same system
  cp "$dist"/*.AppImage /tmp/MediaBot.AppImage && chmod +x /tmp/MediaBot.AppImage
  APPIMAGE_EXTRACT_AND_RUN=1 SCREEN=93 bash packaging/linux/smoke.sh /tmp/MediaBot.AppImage "$shots/appimage.png"
  tar xzf "$dist"/*.tar.gz -C /tmp
  SCREEN=94 bash packaging/linux/smoke.sh /tmp/mediabot/mediabot "$shots/targz.png"
fi
quiet $remove
[ ! -e /usr/bin/mediabot ]
echo "ok: $PRETTY_NAME: installed, started, removed"
