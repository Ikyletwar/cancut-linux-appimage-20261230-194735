#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
fail() { echo "verify-linux: $*" >&2; exit 1; }

command -v cargo >/dev/null 2>&1 || fail "cargo tidak tersedia. Pasang Rust stable terlebih dahulu."
command -v rustc >/dev/null 2>&1 || fail "rustc tidak tersedia."

META_FILE="$(mktemp)"
trap 'rm -f "$META_FILE"' EXIT

cargo metadata --locked --format-version 1 --filter-platform x86_64-unknown-linux-gnu > "$META_FILE"

python3 - "$META_FILE" <<'PY'
import json, sys

with open(sys.argv[1], encoding="utf-8") as f:
    metadata = json.load(f)

packages = {package["id"]: package["name"] for package in metadata.get("packages", [])}
resolved = metadata.get("resolve") or {}

for node in resolved.get("nodes", []):
    name = packages.get(node.get("id"), "")
    if name in {"windows", "jni", "winresource"}:
        raise SystemExit(f"Dependensi Windows/Android ditemukan: {name}")
PY
cargo check --locked --message-format=short
cargo build --locked
if ldd target/debug/cancut | grep -Fq 'not found'; then fail "Ada shared library yang tidak ditemukan pada binary debug."; fi
./target/debug/cancut --help >/dev/null
./target/debug/cancut encoder

cargo check --release --locked --message-format=short
cargo build --release --locked
cargo test --lib --locked --message-format=short
if cargo clippy --version >/dev/null 2>&1; then
  cargo clippy --locked --message-format=short -- -W dead_code
fi
file target/release/cancut
ls -lh target/release/cancut
if ldd target/release/cancut | grep -Fq 'not found'; then fail "Ada shared library yang tidak ditemukan pada binary release."; fi

if [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]]; then
  set +e
  /usr/bin/timeout 5s ./target/release/cancut >/tmp/cancut-linux-smoke.log 2>&1
  SMOKE_STATUS=$?
  set -e
  if [[ "$SMOKE_STATUS" -ne 124 && "$SMOKE_STATUS" -ne 0 ]]; then
    cat /tmp/cancut-linux-smoke.log >&2
    fail "Runtime smoke test CanCut gagal dengan status $SMOKE_STATUS."
  fi
else
  echo "INFO: Runtime GUI dilewati karena DISPLAY/WAYLAND_DISPLAY tidak tersedia."
fi

DEB="$(find target/debian -maxdepth 1 -name '*.deb' -print -quit 2>/dev/null || true)"
if [[ -n "$DEB" ]]; then
  command -v dpkg-deb >/dev/null 2>&1 || fail "dpkg-deb tidak tersedia untuk memeriksa paket."
  CONTENTS="$(dpkg-deb -c "$DEB")"
  grep -Fq './usr/bin/cancut' <<<"$CONTENTS" || fail "Paket .deb tidak berisi /usr/bin/cancut."
  grep -Fq './usr/share/applications/cancut.desktop' <<<"$CONTENTS" || fail "Paket .deb tidak berisi desktop entry."
  grep -Fq './usr/share/icons/hicolor/256x256/apps/cancut.png' <<<"$CONTENTS" || fail "Paket .deb tidak berisi ikon PNG."
fi

if [[ -x dist/CanCut-x86_64.AppImage ]]; then
  APP="$(realpath dist/CanCut-x86_64.AppImage)"
  PATH='' "$APP" --help >/dev/null
  PATH='' "$APP" encoder
else
  echo "INFO: AppImage belum dibuat; jalankan installer/linux/build-appimage.sh untuk menguji packaging."
fi
