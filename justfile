# Decadence Rune — build, test, and run recipes

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# Post-process a generated .wasm binary (optional wasm-opt + brotli/gzip pre-compression)
_postprocess-wasm wasm:
    @if command -v wasm-opt >/dev/null 2>&1; then \
        echo "==> Optimizing {{wasm}} with wasm-opt -Oz..."; \
        wasm-opt -Oz --enable-simd --enable-bulk-memory --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int "{{wasm}}" -o "{{wasm}}"; \
    else \
        echo "==> Note: wasm-opt not found on PATH; skipping wasm-opt pass (install binaryen for extra size savings)"; \
    fi
    @if command -v brotli >/dev/null 2>&1; then \
        echo "==> Pre-compressing {{wasm}} -> {{wasm}}.br..."; \
        brotli -f -q 6 -o "{{wasm}}.br" "{{wasm}}"; \
    else \
        echo "==> Note: brotli not found on PATH; skipping .br pre-compression"; \
    fi
    @if command -v gzip >/dev/null 2>&1; then \
        echo "==> Pre-compressing {{wasm}} -> {{wasm}}.gz..."; \
        gzip -f -k -9 "{{wasm}}"; \
    fi

# Build host WASM bundle into web/pkg/host
build-host:
    cargo build --target wasm32-unknown-unknown --release -p decadence-host
    mkdir -p web/pkg/host
    wasm-bindgen --target web --no-typescript --remove-name-section --out-dir web/pkg/host target/wasm32-unknown-unknown/release/decadence_host.wasm
    just _postprocess-wasm web/pkg/host/decadence_host_bg.wasm

# Build phone WASM bundle into web/pkg/phone
build-phone:
    cargo build --target wasm32-unknown-unknown --release -p decadence-phone
    mkdir -p web/pkg/phone
    wasm-bindgen --target web --no-typescript --remove-name-section --out-dir web/pkg/phone target/wasm32-unknown-unknown/release/decadence_phone.wasm
    just _postprocess-wasm web/pkg/phone/decadence_phone_bg.wasm

# Build both host and phone WASM bundles
build: build-host build-phone
    @echo "==> Build complete: web/pkg/{host,phone}"

# Serve the static web/ directory with pre-compressed br/gzip support (default port: 8080)
serve port="8080":
    @echo "==> Serving Decadence Rune at http://127.0.0.1:{{port}}/"
    python3 web/serve.py {{port}}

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
