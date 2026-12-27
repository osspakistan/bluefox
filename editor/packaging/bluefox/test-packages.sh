#!/bin/sh
# Installs each download on a clean system in Docker, with no pandoc or Poppler,
# opens sample documents and saves a screenshot of each.
set -eu

if [ "$#" -ne 3 ]; then
  echo "Usage: $0 packages-directory samples-directory results-directory" >&2
  exit 2
fi

packages=$(CDPATH='' cd -- "$1" && pwd)
samples=$(CDPATH='' cd -- "$2" && pwd)
mkdir -p "$3"
results=$(CDPATH='' cd -- "$3" && pwd)

cat >"$results/inside.sh" <<'INSIDE'
set -eu
kind=$1 label=$2
if command -v apt-get >/dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends xvfb xauth imagemagick mesa-vulkan-drivers libvulkan1 \
    fontconfig fonts-dejavu-core libx11-6 libx11-xcb1 libxcb1 libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 >/dev/null
elif command -v dnf >/dev/null; then
  dnf install -y -q --disablerepo='*openh264*' xorg-x11-server-Xvfb ImageMagick mesa-vulkan-drivers vulkan-loader fontconfig \
    dejavu-sans-fonts libX11 libX11-xcb libxcb libwayland-client libxkbcommon libxkbcommon-x11 >/dev/null
else
  pacman -Syu --noconfirm --quiet xorg-server-xvfb imagemagick vulkan-swrast vulkan-icd-loader \
    fontconfig ttf-dejavu libx11 libxcb wayland libxkbcommon libxkbcommon-x11 >/dev/null
fi
! command -v pandoc && ! command -v pdftoppm || { echo "FAIL the system already has the tools"; exit 1; }

case $kind in
  appimage)
    cp /packages/*.AppImage /tmp/app && chmod +x /tmp/app
    export APPIMAGE_EXTRACT_AND_RUN=1
    (cd /tmp && ./app --appimage-extract >/dev/null)
    run=/tmp/app tools=/tmp/squashfs-root/usr/bin ;;
  tar)
    tar -C /opt -xzf /packages/*.tar.gz
    run=/opt/bluefox-reader/bluefox-reader tools=/opt/bluefox-reader/usr/bin ;;
  *)
    case $kind in
      deb) apt-get install -y -qq --no-install-recommends /packages/bluefox-reader.deb >/dev/null ;;
      # Mirrors sometimes fail; the package's own needs are fetched again.
      rpm) dnf install -y -q --setopt=install_weak_deps=False --disablerepo='*openh264*' /packages/bluefox-reader.rpm >/dev/null ||
        dnf install -y -q --setopt=install_weak_deps=False --disablerepo='*openh264*' /packages/bluefox-reader.rpm >/dev/null ;;
      arch) pacman -U --noconfirm /packages/bluefox-reader.pkg.tar.zst >/dev/null ;;
    esac
    run=bluefox-reader tools=/opt/bluefox-reader/bin
    # A package must put the menu entry, its icons and its description in place.
    for file in applications/bluefox-reader.desktop metainfo/bluefox-reader.appdata.xml \
      icons/hicolor/48x48/apps/bluefox-reader.png icons/hicolor/scalable/apps/bluefox-reader.svg; do
      [ -f "/usr/share/$file" ] || { echo "FAIL $label missing /usr/share/$file"; exit 1; }
    done ;;
esac

fail=0
check() { if "$@" >/tmp/check.log 2>&1; then echo "ok   $label tool: $(basename "$1")"; else echo "FAIL $label tool: $(basename "$1"): $(head -2 /tmp/check.log)"; fail=1; fi; }
check "$tools/pandoc" /samples/sample.odt -t docx -o /tmp/out.docx
check "$tools/pdftoppm" -r 40 -png /samples/page-two.pdf /tmp/page
check "$tools/pdfinfo" /samples/page-two.pdf
check "$tools/pdftotext" /samples/page-two.pdf /tmp/page.txt
check "$tools/xclip" -version
check "$tools/wl-copy" --version

Xvfb :99 -screen 0 1280x860x24 >/dev/null 2>&1 &
export DISPLAY=:99 HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run LANG=C.UTF-8
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
sleep 2
for file in sample.docx page-two.pdf sample.md sample.odt; do
  "$run" "/samples/$file" >"/tmp/app.log" 2>&1 &
  pid=$!
  # Without a graphics card the first frame can take a while, so wait for the
  # screen to show more than a blank window before judging.
  drawn=0
  for _ in $(seq 1 30); do
    sleep 4
    import -window root /tmp/screen.png
    colours=$(identify -format %k /tmp/screen.png)
    [ "$colours" -gt 40 ] && { drawn=1; break; }
  done
  sleep 6
  if kill -0 "$pid" 2>/dev/null && [ "$drawn" = 1 ]; then
    import -window root "/results/$label-${file##*.}.png"
    echo "ok   $label opened $file"
  else
    echo "FAIL $label $file: nothing drawn. $(tail -3 /tmp/app.log)"
    fail=1
  fi
  pkill -f bluefox-reader 2>/dev/null || kill "$pid" 2>/dev/null || true
  sleep 2
done
exit $fail
INSIDE

# Set TARGETS to test only some, such as TARGETS="fedora:latest=rpm". The
# containers have no graphics card, and the software renderer of Ubuntu 22.04
# and Debian 12 draws nothing, so those two are not listed here: check them on
# a machine with one.
targets=${TARGETS:-"ubuntu:24.04=appimage ubuntu:26.04=appimage fedora:latest=appimage
  archlinux:latest=appimage ubuntu:24.04=deb fedora:latest=rpm archlinux:latest=arch ubuntu:24.04=tar"}

status=0
for target in $targets; do
  image=${target%=*} kind=${target#*=}
  label="$(echo "$image" | tr ':/' '--')-$kind"
  echo "== $label"
  # The exit status is the container's, not that of the filter that follows.
  if ! docker run --rm --name "bluefox-test-$label" --memory 4g --cpus="${CPUS:-2}" \
    -v "$packages:/packages:ro" -v "$samples:/samples:ro" -v "$results:/results" \
    "$image" sh /results/inside.sh "$kind" "$label" >"$results/$label.log" 2>&1; then
    status=1
    echo "FAIL $label (full output: $results/$label.log)"
  fi
  grep -E "^(ok|FAIL)|error" "$results/$label.log" || true
done
exit $status
