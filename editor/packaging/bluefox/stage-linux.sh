#!/bin/sh
set -eu

if [ "$#" -ne 2 ] || [ ! -x "$1" ] || [ "${1##*/}" != bluefox-reader ] || [ -z "$2" ]; then
  echo "Usage: $0 path/to/bluefox-reader staging-directory" >&2
  exit 2
fi

editor_dir=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
prefix="$2/usr"
install -Dm755 "$1" "$prefix/bin/bluefox-reader"
install -Dm644 "$editor_dir/packaging/bluefox/bluefox-reader.desktop" "$prefix/share/applications/bluefox-reader.desktop"
"$editor_dir/packaging/bluefox/install-icons.sh" "$prefix"
install -Dm644 "$editor_dir/packaging/bluefox/bluefox-reader.appdata.xml" "$prefix/share/metainfo/bluefox-reader.appdata.xml"
install -Dm644 "$editor_dir/../LICENSE" "$prefix/share/doc/bluefox-reader/LICENSE"
install -Dm644 "$editor_dir/../NOTICE" "$prefix/share/doc/bluefox-reader/NOTICE"
