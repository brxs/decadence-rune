# Security Policy

## Reporting a Vulnerability
If you discover a security issue in `decadence-rune` (for example in Iroh ticket parsing, QUIC
framing, or browser worker sandboxing), please report it privately via GitHub Security Advisories
on `brxs/decadence-rune` rather than opening a public issue.

## Scope Notes
* All peer-to-peer game traffic uses end-to-end encrypted Iroh 1.7 QUIC connections over Number 0
  relays.
* The optional Voice Oracle downloads ONNX weights from Hugging Face (`onnx-community`) and runs
  100% client-side inside a browser Web Worker—no prompts or audio leave your device.
