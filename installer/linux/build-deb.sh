#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
command -v cargo >/dev/null 2>&1 || { echo "Rust/Cargo belum terpasang." >&2; exit 1; }
command -v cargo-deb >/dev/null 2>&1 || { echo "Pasang cargo-deb: cargo install cargo-deb" >&2; exit 1; }
cargo build --release --locked
cargo deb --no-build --no-strip
printf '\nPaket .deb ada di target/debian/\n'
