# Agents Guide

This repository is a pure-Rust **Rune + Relic + Iroh 1.7** WebAssembly workspace.

## Toolchain
* Rust toolchain is pinned in `rust-toolchain.toml` (`1.99.1`, target `wasm32-unknown-unknown`).
* `.cargo/config.toml` sets `--cfg getrandom_backend="wasm_js"` and `-C target-feature=+simd128`
  for `wasm32-unknown-unknown`.
* `wasm-bindgen-cli` must match the `wasm-bindgen` version in `Cargo.lock` (`0.2.130`).

## Common Commands
```bash
just test          # unit tests for decadence-core and decadence-net
just check         # wasm32-unknown-unknown workspace check
just build         # build both host and phone WASM bundles into web/pkg/{host,phone}
just build-host    # rebuild host WASM only
just build-phone   # rebuild phone WASM only
just serve         # serve web/ on http://127.0.0.1:8080/
```

## Repo Boundaries & Conventions
* **Pure Rust UI**: All Host and Phone UI lives in Rune (`crates/decadence-host/src/hud.rs`,
  `crates/decadence-phone/src/ui.rs`). Keep `web/index.html` strictly as a minimal WebGPU check +
  WASM loader; `web/oracle-worker.js` is the only JS worker (for ONNX/Transformers.js WebGPU).
* **Relic WebGPU workaround**: Keep `set_render_bundles(false)` and `set_depth_prepass(false)` on
  Relic viewports in `on_frame` to prevent Chrome WebGPU `StencilReadOnly` validation errors.
* **Custom WGSL shaders**: Relic binds the texture sampler as `tex_sampler` (not `samp0`).
* **Deployment**: `.github/workflows/pages.yml` builds both WASM bundles in CI (with Cargo +
  `wasm-bindgen-cli` caching) and deploys `web/` to GitHub Pages. `web/pkg/` is gitignored; run
  `just build` locally when testing with `just serve`.
