#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT_DIR/src-tauri/resources/ocr"
mkdir -p "$OUT_DIR"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

fetch_and_verify() {
  local filename="$1"
  local url="$2"
  local expected="$3"
  local dest="$OUT_DIR/$filename"

  if [ -f "$dest" ]; then
    local actual
    actual="$(sha256_file "$dest")"
    if [ "$actual" = "$expected" ]; then
      echo "OK (cached): $filename ($actual)"
      return 0
    fi
    echo "Hash mismatch on existing $filename (got $actual, expected $expected); re-downloading..." >&2
  fi

  local tmp="${dest}.tmp.$$"
  trap 'rm -f "$tmp"' RETURN
  curl -fL --retry 3 -o "$tmp" "$url"

  local actual
  actual="$(sha256_file "$tmp")"
  if [ "$actual" != "$expected" ]; then
    echo "SHA-256 mismatch for $filename: got $actual, expected $expected" >&2
    exit 1
  fi

  mv -f "$tmp" "$dest"
  trap - RETURN
  echo "OK (downloaded): $filename ($actual)"
}

fetch_and_verify \
  "det.onnx" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv4/det/ch_PP-OCRv4_det_mobile.onnx" \
  "d2a7720d45a54257208b1e13e36a8479894cb74155a5efe29462512d42f49da9"

fetch_and_verify \
  "rec_korean.onnx" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv4/rec/korean_PP-OCRv4_rec_mobile.onnx" \
  "ab151ba9065eccd98f884cf4d927db091be86137276392072edd4f9d43ad7426"

fetch_and_verify \
  "dict_korean.txt" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/paddle/PP-OCRv4/rec/korean_PP-OCRv4_rec_mobile/korean_dict.txt" \
  "aa1fdc8ae8f7cd40a0ec4edb472eb0421e11427e6ccfee9915440742c18b0a20"

ls -lh "$OUT_DIR"
