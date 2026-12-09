#!/usr/bin/env bash
# Fetches Microsoft's official MIT-licensed CPU-only ONNX Runtime for Windows x64
# with SHA-256 verification so Windows builds avoid bundling proprietary DirectML.dll.
set -euo pipefail

ORT_VERSION="1.32.0"
ORT_ARCHIVE="onnxruntime-win-x64-${ORT_VERSION}.zip"
ORT_URL="https://github.com/microsoft/onnxruntime/releases/download/v${ORT_VERSION}/${ORT_ARCHIVE}"
ORT_SHA256="aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127"

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CACHE_DIR="${ORT_WIN_CACHE_DIR:-$ROOT_DIR/.ort-win-cache}"
EXTRACT_DIR="$CACHE_DIR/onnxruntime-win-x64-${ORT_VERSION}"
MARKER="$EXTRACT_DIR/.sha256"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

verify_layout() {
  for rel in \
    "lib/onnxruntime.lib" \
    "lib/onnxruntime.dll" \
    "lib/onnxruntime_providers_shared.dll" \
    "LICENSE" \
    "ThirdPartyNotices.txt"; do
    if [ ! -f "$EXTRACT_DIR/$rel" ]; then
      echo "Missing expected file in ONNX Runtime package: $EXTRACT_DIR/$rel" >&2
      return 1
    fi
  done
  if [ -f "$EXTRACT_DIR/lib/DirectML.dll" ]; then
    echo "Unexpected proprietary DirectML.dll found in $EXTRACT_DIR/lib" >&2
    return 1
  fi
}

mkdir -p "$CACHE_DIR"

if [ -f "$MARKER" ] && [ "$(cat "$MARKER")" = "$ORT_SHA256" ] && verify_layout >/dev/null 2>&1; then
  echo "OK (cached): $EXTRACT_DIR ($ORT_SHA256)"
  exit 0
fi

rm -rf "$EXTRACT_DIR"
TMP_ZIP="$CACHE_DIR/${ORT_ARCHIVE}.tmp.$$"
trap 'rm -f "$TMP_ZIP"' EXIT

curl -fL --retry 3 -o "$TMP_ZIP" "$ORT_URL"

ACTUAL="$(sha256_file "$TMP_ZIP")"
if [ "$ACTUAL" != "$ORT_SHA256" ]; then
  echo "SHA-256 mismatch for ${ORT_ARCHIVE}: got ${ACTUAL}, expected ${ORT_SHA256}" >&2
  exit 1
fi

if command -v unzip >/dev/null 2>&1; then
  unzip -qo "$TMP_ZIP" -d "$CACHE_DIR"
elif command -v 7z >/dev/null 2>&1; then
  7z x -y "-o$CACHE_DIR" "$TMP_ZIP" >/dev/null
else
  echo "Neither unzip nor 7z is available to extract ${ORT_ARCHIVE}" >&2
  exit 1
fi

verify_layout
printf '%s\n' "$ORT_SHA256" > "$MARKER"
echo "OK (verified): $EXTRACT_DIR ($ACTUAL)"
