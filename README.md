# decadence-rune

A multiplayer cyber-occult card divination game grounded in the CCRU's **Decadence** and
**Subdecadence** rules, played across a shared desktop console and connected phones. A desktop
browser renders the illuminated **Atlantean Cross** (or, in Subdecadence, the infrared-crimson
**Numogram**) while phones scan a QR code to join directly over **Iroh 1.7** QUIC-over-relay—with
no backend server. Each player chooses a low-poly cybernetic divination avatar, tilts and swipes
up a 3D card deck on their phone to channel omens onto the table in real time, and passes the
conduit to the next Adept.

It is built in **100% pure Rust** for both Host and Phone using the
[Relic](https://github.com/protocol-works/relic) 3D engine (`wgpu` + `glam`) with a full
[Rune](https://github.com/anomalyco/rune) HUD over the 3D viewport, plus an optional local
in-browser **Voice Oracle** powered by **Kokoro-82M** and **Gemma 3 270M** running on WebGPU.

<p align="center">
  <img src="demo/decadence-poster.jpg" alt="The Host Console: a Matrix phosphor-green Atlantean Cross with open central intersection, five monolithic Station pylons, polar radar grid, and Rune HUD" width="100%">
</p>

<p align="center">
  <a href="https://brxs.github.io/decadence-rune/"><img src="https://img.shields.io/badge/play-brxs.github.io%2Fdecadence--rune-00ff66?style=flat&labelColor=030805" alt="Play Live"></a>
  <img src="https://img.shields.io/badge/rust-1.99.1-orange" alt="Rust 1.99.1">
  <img src="https://img.shields.io/badge/engine-Relic%20%2B%20Rune-00b84b" alt="Relic + Rune">
  <img src="https://img.shields.io/badge/net-Iroh%201.7%20WASM-blueviolet" alt="Iroh 1.7 WASM">
  <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License">
</p>

<table>
  <tr>
    <td><img src="demo/gallery/host-channeling.jpg" alt="Live channeling telepresence: a phone mid-swipe lights up the player's 3D avatar and streams a holographic card onto Station 1" width="100%"></td>
    <td><img src="demo/gallery/host-set2-arcs.jpg" alt="Set-2 active play: upright matte-black OLED cards on the Atlantean Cross bridged by a crackling oscilloscope pair-arc" width="100%"></td>
  </tr>
  <tr>
    <td><img src="demo/gallery/host-demon-invocation.jpg" alt="Pandemonium Matrix Demon Invocation modal displaying Mesh number, Net-Span, class, Station breakdown, and Oracle Verdict" width="100%"></td>
    <td><img src="demo/gallery/host-subdecadence-numogram.jpg" alt="Subdecadence mode: infrared-crimson CCRU Numogram projection with Zone 0–9 badges and nine-sum syzygy currents" width="100%"></td>
  </tr>
  <tr>
    <td align="center"><img src="demo/gallery/phone-onboarding.jpg" alt="Phone Controller onboarding: live rotating 3D Hanged Node divination avatar and Rune handle input" width="46%"></td>
    <td align="center"><img src="demo/gallery/phone-mid-swipe.jpg" alt="Phone Controller mid-swipe: holographic WGSL card lifting off the 3D stack with rising code-rain trails and CH_SYNC telemetry" width="46%"></td>
  </tr>
</table>

## Play in the browser

**[Play live at brxs.github.io/decadence-rune](https://brxs.github.io/decadence-rune/)**

Requires a browser with **WebGPU** (current Chrome, Edge, or Safari; on mobile, Chrome on Android
or Safari on iOS 26+).

1. Open the URL on a **desktop or TV** to boot the **Host Console**. It binds an Iroh 1.7 relay
   endpoint and displays a scannable QR code (`#join=<ticket>`).
2. Scan the QR code with one or more **phones** (or click **`OPEN PHONE SIM`** to test in a local
   tab). Pick a handle and one of 6 cybernetic divination avatars, then tap **`JACK IN // CONNECT`**.
3. Choose **DECADENCE `[10]`** or **SUBDECADENCE `[9]`** on the Host and click **`INITIATE AEON`**.
4. Swipe up on your phone to channel cards onto the table—your avatar lights up and streams a
   holographic card across the console in real time as you drag.

### Host Controls

| Input | Action |
| --- | --- |
| Drag on 3D canvas | Orbit the console camera |
| Scroll / pinch | Zoom camera in and out |
| `Q` (or `[HIDE]` button) | Collapse / restore the top-right QR uplink dock |
| `?` (or `[RULES // ?]`) | Toggle the AOE Field Manual modal |
| `V` (or `SUMMON THE ORACLE`) | Summon / banish the local WebGPU Voice Oracle |
| `Esc` | Close active modal |

### Phone Controls

| Gesture / Control | Action |
| --- | --- |
| Swipe up on the 3D deck | Channel a card (`CH_SYNC` streams live to the Host; release past `0.72` to summon) |
| Tilt phone (Gyroscope) | Pitch/roll the 3D card and shift its holographic foil sheen *(requires HTTPS / localhost)* |
| Hold deck off-turn | Pulse your avatar on the Host table to volunteer for the next conduit |
| Tap `?` in top bar | Open the mobile Field Manual & scoring cheat sheet |

## Rules at a Glance

* **Decadence (Canonical Rite — 36 cards, `1–9` × 4 suits):**
  * **Set-1 (Cards 1–5):** Adepts channel 5 cards face-up onto the 5 Stations of the **Atlantean Cross** (`Nunnil Ixor`, `Domu Loguhn`, `Hummpa Taddum`, `Sattar Trixus`, `Metaka Metaka`).
  * **Set-2 (Cards 6–10):** Channel 5 more cards one by one. Each Set-2 card pairs with an open Set-1 Station summing to **10**. Pairs score **+difference** (`9:1 = +8` down to `5:5 = +0`); unpaired Set-1 cards score **-raw value** (`-1` to `-9`); unmatched Set-2 cards give **0 penalty**.
  * **The Aeon:** Positive round scores accumulate into the **AOE Angelic Index** and continue the Aeon. The first **0 or negative** score invokes a demon from the 45-entry **Pandemonium Matrix** (`Mesh-00 Lurgo` = termination without loss; `-1` to `-44` = `Mesh-01` through `Mesh-44`) and seals the Aeon.
* **Subdecadence (The Blasphemy — 40 cards):** Adds 4 **Queens (`0`)** and shifts target pairs from **10 → 9**, morphing the table into the infrared-crimson **CCRU Numogram** and firing the 5 nine-sum Syzygy currents (`9:0` Uttunul/Plex, `8:1` Murrumur/Surge, `7:2` Oddubb/Hold, `6:3` Djynxx/Warp, `5:4` Katak/Sink).

## Local Voice Oracle

Click **`SUMMON THE ORACLE [V]`** on the Host to lazily spin up an in-browser Web Worker
([web/oracle-worker.js](web/oracle-worker.js))—nothing is downloaded until you summon it:

* **TTS:** `Kokoro-82M` (`onnx-community/Kokoro-82M-v1.0-ONNX` via `kokoro-js`, pre-warmed on WebGPU/WASM) with `bm_george` (Decadence) and `af_nicole` (Subdecadence), routed through a subtle Web Audio archival hall-echo chain.
* **LLM:** `Gemma 3 270M IT` (`onnx-community/gemma-3-270m-it-ONNX`, `q4f16` WebGPU) with clause-level `TextStreamer` → gapless Web Audio chunk playback, grounded in CCRU lore.

## Local Development

Requires Rust `1.99.1` (pinned in [rust-toolchain.toml](rust-toolchain.toml)) with the
`wasm32-unknown-unknown` target, `wasm-bindgen-cli` (`0.2.130`), Python 3, and [`just`](https://github.com/casey/just):

```bash
just run           # build host + phone WASM bundles and serve web/ on :8080
just serve         # serve prebuilt web/ immediately at http://127.0.0.1:8080/
just build         # rebuild web/pkg/{host,phone} only
just test          # run decadence-core + decadence-net unit tests
just check         # type-check entire workspace for wasm32-unknown-unknown
```

`.github/workflows/pages.yml` publishes `web/` directly to GitHub Pages on every push to `main`.

## How it is built

The workspace splits cleanly into four crates: `decadence-core` (canonical rules, Atlantean Cross,
Numogram Syzygies, 45-demon Pandemonium Matrix, wire protocol), `decadence-net` (Iroh 1.7 browser
WASM QUIC-over-relay with pure-Rust RFC 9001 packet crypto), `decadence-host`, and
`decadence-phone` (both pure Rust Rune + Relic WASM apps). [ARCHITECTURE.md](ARCHITECTURE.md)
explains each crate and data flow in detail.

[Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) ·
[Agents](AGENTS.md) · [Security](SECURITY.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
