# Contributing

Contributions are welcome! Please read [ARCHITECTURE.md](ARCHITECTURE.md) and
[AGENTS.md](AGENTS.md) before making changes.

## Before Opening a Pull Request
1. Run unit tests:
   ```bash
   just test
   ```
2. Verify the full WASM workspace builds cleanly with zero warnings:
   ```bash
   just build
   ```
3. Verify `web/oracle-worker.js` syntax if touched:
   ```bash
   node --check web/oracle-worker.js
   ```
4. Test live in a WebGPU browser via `just serve` (both Host and Phone tabs) and confirm zero
   console or WebGPU validation errors.

## License
By contributing, you agree that your contributions will be dual-licensed under MIT and Apache-2.0,
matching [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
