#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

echo "==> Building decadence-host (wasm32-unknown-unknown --release)..."
cargo build --target wasm32-unknown-unknown --release -p decadence-host

echo "==> Running wasm-bindgen for decadence-host -> web/pkg/host"
mkdir -p web/pkg/host
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir web/pkg/host \
  target/wasm32-unknown-unknown/release/decadence_host.wasm

echo "==> Building decadence-phone (wasm32-unknown-unknown --release)..."
cargo build --target wasm32-unknown-unknown --release -p decadence-phone

echo "==> Running wasm-bindgen for decadence-phone -> web/pkg/phone"
mkdir -p web/pkg/phone
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir web/pkg/phone \
  target/wasm32-unknown-unknown/release/decadence_phone.wasm

echo "==> Build complete! Serve web/ via: python3 -m http.server -d web 8080"
