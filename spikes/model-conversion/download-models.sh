#!/usr/bin/env bash
# Task 7A 模型下载脚本：全部走 hf-mirror 镜像，幂等（已存在则跳过）。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
MODELS="$ROOT/../models"
mkdir -p "$MODELS/manga-ocr" "$MODELS/korean-rec" "$MODELS/lama"

dl() { # dl <url> <dest>
  local url="$1" dest="$2"
  if [ -s "$dest" ]; then
    echo "[skip] $dest"
    return 0
  fi
  echo "[down] $url -> $dest"
  curl -fL --retry 3 --connect-timeout 20 -o "$dest" "$url" \
    && echo "[ ok ] $dest ($(du -h "$dest" | cut -f1))" \
    || { echo "[FAIL] $url"; rm -f "$dest"; return 1; }
}

FAILED=0

# 1) manga-ocr ONNX（mayocream/manga-ocr-onnx，kha-white/manga-ocr-base 的官方导出）
for f in encoder_model.onnx decoder_model.onnx vocab.txt config.json generation_config.json preprocessor_config.json tokenizer_config.json special_tokens_map.json; do
  dl "https://hf-mirror.com/mayocream/manga-ocr-onnx/resolve/main/$f" "$MODELS/manga-ocr/$f" || FAILED=1
done

# 2) 韩语 PP-OCRv5 rec（monkt/paddleocr-onnx）
for f in rec.onnx dict.txt config.json; do
  dl "https://hf-mirror.com/monkt/paddleocr-onnx/resolve/main/languages/korean/$f" "$MODELS/korean-rec/$f" || FAILED=1
done

# 3) LAMA 消字（Carve/LaMa-ONNX，fp32）
dl "https://hf-mirror.com/Carve/LaMa-ONNX/resolve/main/lama_fp32.onnx" "$MODELS/lama/lama_fp32.onnx" || FAILED=1

echo "== 下载结束，FAILED=$FAILED =="
exit $FAILED
