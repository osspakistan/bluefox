#!/bin/sh
# Installs the icon in every standard size under <prefix>/share/icons.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
hicolor="$1/share/icons/hicolor"
for size in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$here/icons/$size.png" "$hicolor/${size}x$size/apps/bluefox-reader.png"
done
install -Dm644 "$here/icons/bluefox-reader.svg" "$hicolor/scalable/apps/bluefox-reader.svg"
