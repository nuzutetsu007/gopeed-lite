# Gopeed Lite contributors guide

Thanks for your interest in Gopeed Lite. This is an AI-modified fork of Gopeed; see README.md for provenance and the reliability disclaimer.

## Local development

The Go backend exposes the same REST API used by the desktop client, and the
Rust/egui desktop frontend starts it as a local sidecar process.

```bash
# build the sidecar and run the desktop app
cd ui/egui
cargo run
```

The sidecar binary (`gopeed-server`, built from `cmd/desktop`) is built
automatically by `ui/egui/build.rs` when a Go toolchain is available, or can be
provided with `GOPEED_SERVER_BIN`. To use an already-running backend:

```bash
gopeed-server --storage-dir ./storage
cd ui/egui && cargo run -- --server http://127.0.0.1:<port>
```

Run the backend tests with `go test ./pkg/... ./internal/... ./cmd/...` and the
desktop tests with `cargo test --bin gopeed-desktop` from `ui/egui`.

## Translations

UI translations live in `ui/egui/assets/l10n/<locale>.json`. Use `en.json` as
the source template and keep the same keys in other locales. Russian, Chinese,
Japanese, and the other catalogs are loaded at runtime by `ui/egui/src/i18n.rs`.
