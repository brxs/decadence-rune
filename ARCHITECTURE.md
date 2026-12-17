# Architecture

`decadence-rune` is a 4-crate Cargo workspace compiled to `wasm32-unknown-unknown` and served as a
zero-backend static site from `web/`.

```text
web/index.html  (19-line WebGPU check + #join= router)
   ├── default ──────────► web/pkg/host  (crates/decadence-host)
   │                          ├── Relic 3D scene (Atlantean Cross, Numogram, avatars, WGSL cards)
   │                          ├── Rune HUD (telemetry, pure-Rust QR, Field Manual, Oracle modals)
   │                          ├── decadence-core (authoritative GameEngine)
   │                          ├── decadence-net (HostNet — Iroh 1.7 QUIC-over-relay)
   │                          └── web/oracle-worker.js (lazy Kokoro-82M + Gemma 3 270M worker)
   └── #join=<ticket> ───► web/pkg/phone (crates/decadence-phone)
                              ├── Relic 3D scene (avatar preview, swipeable 3D card deck, gyro)
                              ├── Rune HUD (onboarding, CH_SYNC telemetry, conduit selector)
                              ├── decadence-core (shared protocol types & lore)
                              └── decadence-net (ClientNet — Iroh 1.7 QUIC-over-relay)
```

## Workspace Crates

### `crates/decadence-core`
Pure-Rust, WASM-friendly game rules, lore tables, and serializable protocol (zero GPU or network
dependencies):
* `deck.rs` & `rng.rs` — Deterministic SplitMix64 + Fisher-Yates RNG; canonical 36-card
  `Decadence` pack (`1–9` × 4) and 40-card `Subdecadence` pack (adds 4 Queens = `0`).
* `lore.rs` — The 5 Stations of the **Atlantean Cross** (`Nunnil Ixor` through `Metaka Metaka`)
  and the 5 **CCRU Numogram Syzygies** (`Uttunul`, `Murrumur`, `Oddubb`, `Djynxx`, `Katak`).
* `pandemonium.rs` — Complete 45-demon **Pandemonium Matrix** (`Mesh-00: Lurgo` through
  `Mesh-44: Ummnu`) with net-spans, classifications, and AOE-Angelogy readouts.
* `game.rs` — Authoritative `GameEngine` state machine (`Lobby` → `AwaitingChannel` →
  `AwaitingStationChoice` → `AwaitingPassConduit` → `RoundComplete` / `AeonConcluded`), enforcing
  `+38` max / `-44` min canonical bounds and solo/multiplayer turn handoffs.
* `protocol.rs` — `ClientMsg`, `HostMsg`, `GameSnapshot`, `GameEvent`, `AvatarId`, and live
  `ChannelingState`.

### `crates/decadence-net`
Browser WASM **Iroh 1.7** networking layer (`ALPN = b"decadence-rune/1"`):
* `quic_crypto.rs` — Pure-Rust RFC 9001 QUIC packet & header protection (`AES-128-GCM`,
  `AES-256-GCM`, `ChaCha20-Poly1305`) layered on `rustls-rustcrypto`, avoiding `ring` C-ABI linker
  issues on `wasm32-unknown-unknown`.
* `ticket.rs` — Compact ~100-character URL-safe base64 ticket encoding `EndpointId` + home
  `RelayUrl` so QR codes stay crisp and scannable from across a room.
* `framing.rs` & `lib.rs` — Non-blocking `HostNet` and `ClientNet` APIs (`poll_incoming()` /
  `send()` / `broadcast()`) designed for `requestAnimationFrame` render loops. Reliable
  length-prefixed JSON bi-streams carry game state; unreliable QUIC datagrams carry ~25 Hz
  `ChannelProgress` drag telemetry (with automatic bi-stream fallback).

### `crates/decadence-host`
Pure Rust **Rune + Relic** Host Console (`#[wasm_bindgen(start)]`):
* `scene.rs`, `avatars.rs`, `card_tex.rs` — Cached static geometries (table slab, polar radar,
  open-center Atlantean Cross with 4 outlined T-bars), procedural RGBA8 card textures rendered via
  custom OLED WGSL shaders, 6 low-poly cybernetic divination avatars, live channeling beams +
  spectral holographic cards, 3-strand oscilloscope pair-arcs, and infrared-crimson Subdecadence
  CCRU Numogram projection.
* `hud.rs` & `qr.rs` — 100% Rune HUD with pure-Rust `qrcode` → `rune::Pixels` (`ImageFilter::Nearest`),
  3D-projected Station/Zone/Player nameplates, collapsible QR dock (`Q`), scrollable Field Manual
  (`?`), Voice Oracle progress panel (`V`), and outcome modals with persistent Oracle verdicts.
* `oracle.rs` — Lazy Web Worker bridge (`web/oracle-worker.js`) with gapless scheduled Web Audio
  playback (`AudioContext` + archival hall-echo filter chain) and zero OS speech synthesis fallback.

### `crates/decadence-phone`
Pure Rust **Rune + Relic** Phone Controller (`#[wasm_bindgen(start)]`):
* `scene.rs`, `avatars.rs`, `card_tex.rs` — Rotating 3D onboarding avatar preview, thick 3D card
  stack with exact corner-clearance math (`tilt_drop`), smooth `awaken_anim` ignition scan-wave &
  expanding phosphor halo when a new card enters summoning mode, custom WGSL holographic card
  shader with gyroscope-driven foil sheen, and rising swipe code-rain trails.
* `ui.rs` & `lib.rs` — Unified touch/mouse `.on_drag` swipe-up gesture (`>= 0.72` commits with
  safe haptics), `DeviceOrientationEvent` gyroscope integration (with iOS permission gesture),
  `sessionStorage` reconnect persistence, Station picker, Pass-the-Conduit selector, and mobile
  Field Manual.

## WebGPU Notes
* Both Host and Phone disable Relic's opaque render bundles and depth prepass
  (`set_render_bundles(false)` + `set_depth_prepass(false)`) in `RelicConfig::on_frame` to avoid
  a WebGPU `StencilReadOnly` pass compatibility mismatch in Relic `625eccc`.
* Root `Cargo.toml` carries the five `[patch.crates-io]` overrides required by `anomalyco/rune`
  (`6f892d4`).
