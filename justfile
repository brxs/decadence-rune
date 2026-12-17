# Decadence Rune — build, test, and run recipes

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# Build host WASM bundle into web/pkg/host
build-host:
    cargo build --target wasm32-unknown-unknown --release -p decadence-host
    mkdir -p web/pkg/host
    wasm-bindgen --target web --no-typescript --out-dir web/pkg/host target/wasm32-unknown-unknown/release/decadence_host.wasm

# Build phone WASM bundle into web/pkg/phone
build-phone:
    cargo build --target wasm32-unknown-unknown --release -p decadence-phone
    mkdir -p web/pkg/phone
    wasm-bindgen --target web --no-typescript --out-dir web/pkg/phone target/wasm32-unknown-unknown/release/decadence_phone.wasm

# Build both host and phone WASM bundles
build: build-host build-phone
    @echo "==> Build complete: web/pkg/{host,phone}"

# Serve the static web/ directory (default port: 8080)
serve port="8080":
    @echo "==> Serving Decadence Rune at http://127.0.0.1:{{port}}/"
    python3 -m http.server {{port}} --bind 0.0.0.0 -d web

# Build everything and start the local server
run port="8080": build (serve port)

# Run Rust unit tests (core rules + iroh net)
test:
    cargo test -p decadence-core -p decadence-net

# Type-check all workspace crates for wasm32
check:
    cargo check --workspace --target wasm32-unknown-unknown

# Clean generated WASM packages and Cargo build artifacts
clean:
    rm -rf web/pkg
    cargo clean
