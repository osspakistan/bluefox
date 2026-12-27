#!/bin/sh
# Builds the AppImage on this computer, inside Ubuntu 22.04, so that it also
# runs on older systems than this one. Needs only Docker.
set -eu

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 output-directory version" >&2
  exit 2
fi

root=$(CDPATH='' cd -- "$(dirname -- "$0")/../../.." && pwd)
mkdir -p "$1"
out=$(CDPATH='' cd -- "$1" && pwd)

docker run --rm --cpus="${CPUS:-2}" \
  -v "$root:/src:ro" -v "$out:/out" \
  -v bluefox-cargo:/root/.cargo -v bluefox-rustup:/root/.rustup -v bluefox-target:/target \
  -e VERSION="$2" -e OWNER="$(id -u):$(id -g)" \
  ubuntu:22.04 sh -euc '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends build-essential ca-certificates curl file git \
      pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev \
      poppler-utils xclip wl-clipboard patchelf >/dev/null
    export PATH="/root/.cargo/bin:$PATH"
    command -v rustup >/dev/null || curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none >/dev/null
    cd /src/editor
    CARGO_TARGET_DIR=/target cargo build --release --locked --bin bluefox-reader
    packaging/bluefox/build-appimage.sh /target/release/bluefox-reader /out "$VERSION"
    chown -R "$OWNER" /out
  '
