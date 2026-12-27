#!/bin/sh
# Builds the release files from a built reader: a .deb, a .tar.gz and checksums.
set -eu

if [ "$#" -ne 3 ] || [ ! -x "$1" ]; then
  echo "Usage: $0 path/to/bluefox-reader output-directory version" >&2
  exit 2
fi

binary=$1
version=$3
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
mkdir -p "$2"
out=$(CDPATH='' cd -- "$2" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

arch=$(dpkg --print-architecture)
"$here/stage-linux.sh" "$binary" "$work/root"

tar -C "$work/root" --owner=0 --group=0 -czf "$out/bluefox-reader-$version-linux-$arch.tar.gz" usr

mkdir -p "$work/root/DEBIAN"
cat >"$work/root/DEBIAN/control" <<CONTROL
Package: bluefox-reader
Version: $version
Architecture: $arch
Maintainer: OSS Pakistan <https://github.com/osspakistan>
Section: text
Priority: optional
Homepage: https://github.com/osspakistan/bluefox
Depends: libc6, libgcc-s1, libvulkan1, libwayland-client0, libxcb1, libxkbcommon0, libxkbcommon-x11-0, poppler-utils, pandoc
Recommends: mesa-vulkan-drivers, wl-clipboard, xclip, xdg-desktop-portal-gtk | zenity
Description: Calm, local document reader
 Reads and presents Word, PDF and text documents without changing them.
CONTROL
dpkg-deb --root-owner-group --build "$work/root" "$out/bluefox-reader_${version}_$arch.deb" >/dev/null

(cd "$out" && sha256sum ./*.deb ./*.tar.gz >SHA256SUMS.txt)
ls -l "$out"
