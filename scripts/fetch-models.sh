#!/usr/bin/env bash
set -euo pipefail

DEST="${1:-crates/tft-core/models}"
mkdir -p "$DEST"

fetch_and_verify() {
  local name="$1"
  local url="$2"
  local sha="$3"
  local target="$DEST/$name"
  if [[ -f "$target" ]] && echo "$sha  $target" | sha256sum -c --status; then
    echo "OK (cached): $name"
    return 0
  fi
  echo "Downloading $name ..."
  curl -fL --retry 3 "$url" -o "$target.tmp"
  echo "$sha  $target.tmp" | sha256sum -c -
  mv "$target.tmp" "$target"
}

fetch_and_verify \
  "pp-ocrv5_mobile_det.onnx" \
  "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/pp-ocrv5_mobile_det.onnx" \
  "1eb7b4f7ab657ebd1c66d5f79bca7497f29768a2e3c15e52daecbba1a8e4a039"

fetch_and_verify \
  "latin_pp-ocrv5_mobile_rec.onnx" \
  "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/latin_pp-ocrv5_mobile_rec.onnx" \
  "e3a6bfeea1c8a01d6fccfd480a0bd363fd907f8c65931e228bb2736f5c3e142f"

fetch_and_verify \
  "ppocrv5_latin_dict.txt" \
  "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/ppocrv5_latin_dict.txt" \
  "ccbcc45730b3fbbd9050c5bc74db6a99067141ef1035e3d14889a84a6b9b1aff"
