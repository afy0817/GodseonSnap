#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT_DIR/src-tauri/resources/ocr"
mkdir -p "$OUT_DIR"

curl -fL --retry 3 -o "$OUT_DIR/det.onnx" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv4/det/ch_PP-OCRv4_det_mobile.onnx"

curl -fL --retry 3 -o "$OUT_DIR/rec_korean.onnx" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv4/rec/korean_PP-OCRv4_rec_mobile.onnx"

curl -fL --retry 3 -o "$OUT_DIR/dict_korean.txt" \
  "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/paddle/PP-OCRv4/rec/korean_PP-OCRv4_rec_mobile/korean_dict.txt"

ls -lh "$OUT_DIR"
