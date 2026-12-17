#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

postprocess_wasm() {
  local wasm="$1"
  if command -v wasm-opt >/dev/null 2>&1; then
    echo "==> Optimizing $wasm with wasm-opt -Oz..."
    wasm-opt -Oz \
      --enable-simd \
      --enable-bulk-memory \
      --enable-sign-ext \
      --enable-mutable-globals \
      --enable-nontrapping-float-to-int \
      "$wasm" -o "$wasm"
  else
    echo "==> Note: wasm-opt not found on PATH; skipping wasm-opt pass (install binaryen for extra size savings)"
  fi

  if command -v brotli >/dev/null 2>&1; then
    echo "==> Pre-compressing $wasm -> ${wasm}.br..."
    brotli -f -q 6 -o "${wasm}.br" "$wasm"
  else
    echo "==> Note: brotli not found on PATH; skipping .br pre-compression"
  fi

  if command -v gzip >/dev/null 2>&1; then
    echo "==> Pre-compressing $wasm -> ${wasm}.gz..."
    gzip -f -k -9 "$wasm"
  fi
}

echo "==> Building decadence-host (wasm32-unknown-unknown --release)..."
cargo build --target wasm32-unknown-unknown --release -p decadence-host

echo "==> Running wasm-bindgen for decadence-host -> web/pkg/host"
mkdir -p web/pkg/host
wasm-bindgen \
  --target web \
  --no-typescript \
  --remove-name-section \
  --out-dir web/pkg/host \
  target/wasm32-unknown-unknown/release/decadence_host.wasm
postprocess_wasm web/pkg/host/decadence_host_bg.wasm

echo "==> Building decadence-phone (wasm32-unknown-unknown --release)..."
cargo build --target wasm32-unknown-unknown --release -p decadence-phone

echo "==> Running wasm-bindgen for decadence-phone -> web/pkg/phone"
mkdir -p web/pkg/phone
wasm-bindgen \
  --target web \
  --no-typescript \
  --remove-name-section \
  --out-dir web/pkg/phone \
  target/wasm32-unknown-unknown/release/decadence_phone.wasm
postprocess_wasm web/pkg/phone/decadence_phone_bg.wasm

echo "==> Build complete! Serve web/ via: python3 web/serve.py 8080"
