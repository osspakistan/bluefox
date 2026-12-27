#!/bin/sh
# Builds one self-contained AppImage: the reader and the programs it runs
# (pandoc, the Poppler tools and the clipboard tools) with their libraries.
# Run on the oldest Ubuntu to be supported, with poppler-utils, xclip,
# wl-clipboard, patchelf, curl and file installed.
set -eu

if [ "$#" -ne 3 ] || [ ! -x "$1" ]; then
  echo "Usage: $0 path/to/bluefox-reader output-directory version" >&2
  exit 2
fi

binary=$1
version=$3
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
editor=$(CDPATH='' cd -- "$here/../.." && pwd)
mkdir -p "$2"
out=$(CDPATH='' cd -- "$2" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

PANDOC_VERSION=3.15
PANDOC_SHA256=b1b952cf00581713d9141f571b1855bc40fc766061ea97e51bba6f48efa0ddac

app=$work/AppDir
mkdir -p "$app/usr/bin" "$app/usr/lib" "$app/usr/share/licenses"

install -m755 "$binary" "$app/usr/bin/bluefox-reader"
strip "$app/usr/bin/bluefox-reader"

# Pandoc's own release is one static program with its data built in.
curl -fsSL -o "$work/pandoc.tar.gz" \
  "https://github.com/jgm/pandoc/releases/download/$PANDOC_VERSION/pandoc-$PANDOC_VERSION-linux-amd64.tar.gz"
echo "$PANDOC_SHA256  $work/pandoc.tar.gz" | sha256sum -c - >/dev/null
tar -C "$work" -xzf "$work/pandoc.tar.gz"
install -m755 "$work/pandoc-$PANDOC_VERSION/bin/pandoc" "$app/usr/bin/pandoc"

tools="pdfinfo pdftoppm pdftotext xclip wl-copy"
for tool in $tools; do
  install -m755 "$(command -v "$tool")" "$app/usr/bin/$tool"
done

# Libraries that must come from the computer the app runs on: the C library,
# the graphics stack, and the parts that read the computer's font settings.
host='^(ld-linux|libc|libm|libdl|libpthread|librt|libresolv|libgcc_s|libstdc\+\+|libfontconfig|libfreetype|libexpat|libz|libvulkan|libwayland-[a-z]+|libX11|libX11-xcb|libxcb|libGL[A-Za-z]*|libEGL|libdrm)\.so'

# Copies what the tools, and the reader's keyboard handling, link against.
for program in "$app/usr/bin/bluefox-reader" "$app/usr/bin/pdfinfo" "$app/usr/bin/pdftoppm" \
  "$app/usr/bin/pdftotext" "$app/usr/bin/xclip" "$app/usr/bin/wl-copy"; do
  ldd "$program" | awk '$2 == "=>" && $3 ~ /^\// { print $1, $3 }'
done | sort -u | while read -r name path; do
  if ! echo "$name" | grep -Eq "$host"; then
    cp -L "$path" "$app/usr/lib/$name"
    echo "$path" >>"$work/libraries"
  fi
done

# Each program and library finds its neighbours by itself, so no environment
# variable leaks into the programs the reader starts.
for tool in bluefox-reader pdfinfo pdftoppm pdftotext xclip wl-copy; do
  patchelf --set-rpath '$ORIGIN/../lib' "$app/usr/bin/$tool"
done
for library in "$app/usr/lib/"*.so*; do
  patchelf --set-rpath '$ORIGIN' "$library"
done

# Licences of everything shipped, and where the source of each comes from.
{
  echo "Programs and libraries bundled with Bluefox Reader $version, and their source."
  echo "Pandoc $PANDOC_VERSION (GPL-2.0-or-later): https://github.com/jgm/pandoc/releases/tag/$PANDOC_VERSION"
} >"$app/usr/share/licenses/SOURCES.txt"
{
  for tool in $tools; do command -v "$tool"; done
  cat "$work/libraries"
} | while read -r path; do
  dpkg -S "$(readlink -f "$path")" 2>/dev/null || dpkg -S "$path" 2>/dev/null || true
done | cut -d: -f1 | sort -u | while read -r package; do
  cp "/usr/share/doc/$package/copyright" "$app/usr/share/licenses/$package.txt"
  dpkg-query -W -f='${source:Package} ${source:Version}: https://launchpad.net/ubuntu/+source/${source:Package}/${source:Version}\n' "$package"
done | sort -u >>"$app/usr/share/licenses/SOURCES.txt"
cp "$editor/../LICENSE" "$editor/../NOTICE" "$app/usr/share/licenses/"
cp "$work/pandoc-$PANDOC_VERSION/share/doc/pandoc/COPYRIGHT" "$app/usr/share/licenses/pandoc.txt" 2>/dev/null ||
  curl -fsSL -o "$app/usr/share/licenses/pandoc.txt" "https://raw.githubusercontent.com/jgm/pandoc/$PANDOC_VERSION/COPYRIGHT"

install -m644 "$here/bluefox-reader.desktop" "$app/bluefox-reader.desktop"
install -m644 "$editor/assets/bluefox-launcher.png" "$app/bluefox-reader.png"
ln -s bluefox-reader.png "$app/.DirIcon"
cat >"$app/AppRun" <<'RUN'
#!/bin/sh
here=$(dirname -- "$(readlink -f -- "$0")")
export PATH="$here/usr/bin:$PATH"
exec "$here/usr/bin/bluefox-reader" "$@"
RUN
chmod 755 "$app/AppRun"

curl -fsSL -o "$work/appimagetool" \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod 755 "$work/appimagetool"
name="Bluefox-Reader-x86_64.AppImage"
ARCH=x86_64 "$work/appimagetool" --appimage-extract-and-run "$app" "$out/$name"
(cd "$out" && sha256sum "$name" >SHA256SUMS.txt)
ls -l "$out"
