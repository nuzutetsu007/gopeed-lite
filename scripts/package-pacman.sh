#!/usr/bin/env bash
# Build the local Arch package (gopeed-desktop-*.pkg.tar.zst).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# Always refresh the binaries so the pacman package matches the current source.
"$ROOT/scripts/package-desktop.sh"

for size in 32 48 64 128 256; do
    if [[ ! -f "$ROOT/packaging/arch/icons/${size}x${size}.png" ]]; then
        echo "error: missing packaging/arch/icons/${size}x${size}.png" >&2
        exit 1
    fi
done

(
    cd "$ROOT/packaging/arch"
    rm -f gopeed-desktop-*.pkg.tar.zst gopeed-desktop-*.pkg.tar.zst.sig
    makepkg -f --noconfirm
    pkgfile="$(ls -t gopeed-desktop-*.pkg.tar.zst | grep -v -- '-debug-' | head -n1)"
    cp "$pkgfile" "$ROOT/dist/"
    (cd "$ROOT/dist" && sha256sum "$pkgfile" > "$pkgfile.sha256")
    echo "==> Pacman package: $ROOT/dist/$pkgfile"
    ls -lh "$ROOT/dist/$pkgfile" "$ROOT/dist/$pkgfile.sha256"
)
