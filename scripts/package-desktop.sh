#!/usr/bin/env bash
# Build the Go sidecar and Rust egui frontend, then assemble a relocatable
# Linux desktop bundle. The frontend finds `gopeed-server` next to itself.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="$(uname -m)"
NAME="gopeed-desktop-linux-${ARCH}"
DIST="$ROOT/dist"
BUNDLE="$DIST/$NAME"
TARBALL="$DIST/$NAME.tar.gz"

GO="${GO_BIN:-}"
if [[ -z "$GO" ]]; then
    if command -v go >/dev/null 2>&1; then
        GO="$(command -v go)"
    elif [[ -x "$HOME/.local/share/go-toolchain/go/bin/go" ]]; then
        GO="$HOME/.local/share/go-toolchain/go/bin/go"
    else
        echo "error: Go toolchain not found (set GO_BIN or add go to PATH)" >&2
        exit 1
    fi
fi

echo "==> Building Go sidecar ($GO)"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/ui/egui/Cargo.toml" | head -n 1)"
rm -rf "$BUNDLE"
mkdir -p "$BUNDLE"
(
    cd "$ROOT"
    CGO_ENABLED=0 "$GO" build -trimpath \
        -ldflags="-s -w -X github.com/GopeedLab/gopeed/pkg/base.Version=${VERSION}" \
        -o "$BUNDLE/gopeed-server" ./cmd/desktop
)

echo "==> Building Rust egui frontend"
(
    cd "$ROOT/ui/egui"
    cargo build --release --locked
)
cp "$ROOT/ui/egui/target/release/gopeed-desktop" "$BUNDLE/gopeed-desktop"
chmod 755 "$BUNDLE/gopeed-server" "$BUNDLE/gopeed-desktop"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$BUNDLE/gopeed-desktop" "$BUNDLE/gopeed-server" || true
fi

cp "$ROOT/LICENSE" "$BUNDLE/LICENSE"
cat > "$BUNDLE/README.txt" <<'TXT'
Gopeed desktop bundle (Linux)

Run:
  ./gopeed-desktop

The Rust frontend starts `gopeed-server` from this directory automatically.
The backend stores its data in $XDG_DATA_HOME/gopeed or ~/.local/share/gopeed.

Useful options:
  ./gopeed-desktop --hidden                 start the background service/tray only
  ./gopeed-desktop --quit                   stop the background service, tray and window
  ./gopeed-desktop --storage-dir /path      use an isolated backend data dir
  ./gopeed-desktop --server http://127.0.0.1:9999  use an existing backend
  ./gopeed-desktop https://example.com/file download a URL / magnet / .torrent

Closing the window only closes the GUI; the resident background service keeps
the tray and downloads running. Click the tray icon or run ./gopeed-desktop
again to reopen the window.

On startup the app registers a desktop entry and the gopeed:// URL scheme
pointing to the current absolute path. If you move this directory, launch the
app once more from the new location to refresh that entry.

To keep it in PATH instead, copy both binaries together:
  mkdir -p ~/.local/bin
  cp gopeed-desktop gopeed-server ~/.local/bin/

Note: keep gopeed-desktop and gopeed-server in the same directory.
TXT

tar -C "$DIST" -czf "$TARBALL" "$NAME"
echo "==> Bundle:  $BUNDLE"
echo "==> Archive: $TARBALL"
ls -lh "$BUNDLE" "$TARBALL"
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$DIST" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
fi
