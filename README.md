# Decadence Rune

A multiplayer cyber-occult card divination game based on the CCRU's **Decadence** & **Subdecadence** rules, built in **100% pure Rust (Rune + Relic 3D + Iroh 1.7 WASM)** with an optional local in-browser **Voice Oracle** (Kokoro-82M + Gemma 3 270M).

**Play live:** https://brxs.github.io/decadence-rune/

## How It Works
1. Open the site on a **desktop/TV browser** (WebGPU required) to launch the **Host Console**.
2. Scan the QR code from **phones** (or click `OPEN PHONE SIM`) to join over **Iroh 1.7** QUIC-over-relay—zero backend server required.
3. Pick an Adept handle and one of 6 low-poly cybernetic divination avatars.
4. Swipe up on your phone to channel cards onto the 5 Stations of the **Atlantean Cross** (`Decadence`, 36 cards, pairs sum to `10`) or the crimson **CCRU Numogram** (`Subdecadence`, 40 cards with Queens = `0`, pairs sum to `9`).
5. Click **`SUMMON THE ORACLE [V]`** on the Host to enable local in-browser neural voice narration.

## Local Development
```bash
just run       # build host + phone WASM bundles and serve web/ on :8080
just serve     # serve prebuilt web/ immediately
just test      # run decadence-core + decadence-net unit tests
```
