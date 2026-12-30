#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
ARCH="${APPIMAGE_ARCH:-x86_64}"
APP_NAME="CanCut"
APPDIR="$ROOT/AppDir"
DIST="$ROOT/dist"
BINARY="$ROOT/target/release/cancut"

fail() { printf 'build-appimage: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "Perintah '$1' belum terpasang."; }

case "$ARCH" in
  x86_64|aarch64) ;;
  *) fail "Arsitektur belum didukung oleh skrip ini: $ARCH" ;;
esac
HOST_ARCH="$(uname -m)"
[[ "$ARCH" == "$HOST_ARCH" ]] || fail "Build harus dijalankan pada host $ARCH (arsitektur host saat ini: $HOST_ARCH). Cross-build belum didukung."

if [[ ! -x "$BINARY" ]]; then
  need cargo
  cargo build --release --locked
fi
[[ -x "$BINARY" ]] || fail "Binary release tidak ditemukan: $BINARY"

find_tool() {
  local name="$1" explicit="$2"
  if [[ -n "$explicit" && -x "$explicit" ]]; then printf '%s\n' "$explicit"; return; fi
  command -v "$name" 2>/dev/null || return 1
}
FFMPEG="$(find_tool ffmpeg "${FFMPEG_BIN:-}" || true)"
FFPROBE="$(find_tool ffprobe "${FFPROBE_BIN:-}" || true)"
[[ -n "$FFMPEG" ]] || fail "FFmpeg tidak ditemukan. Pasang ffmpeg atau set FFMPEG_BIN."
[[ -n "$FFPROBE" ]] || fail "FFprobe tidak ditemukan. Pasang ffmpeg atau set FFPROBE_BIN."

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$DIST"
install -m 0755 "$BINARY" "$APPDIR/usr/bin/cancut"
install -m 0755 "$FFMPEG" "$APPDIR/usr/bin/ffmpeg"
install -m 0755 "$FFPROBE" "$APPDIR/usr/bin/ffprobe"

# Whisper bersifat opsional. CanCut akan memakai PATH sistem bila tidak dibundel.
WHISPER_PACKAGED=""
if WHISPER="$(find_tool whisper-cli "${WHISPER_BIN:-}" || true)" && [[ -n "$WHISPER" ]]; then
  install -m 0755 "$WHISPER" "$APPDIR/usr/bin/whisper-cli"
  WHISPER_PACKAGED="$APPDIR/usr/bin/whisper-cli"
fi

install -m 0644 assets/logo.png "$APPDIR/cancut.png"
install -m 0644 assets/logo.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/cancut.png"
install -m 0644 assets/linux/cancut.desktop "$APPDIR/usr/share/applications/cancut.desktop"
ln -sfn cancut.png "$APPDIR/.DirIcon"
# Desktop entry di dalam AppImage harus menjalankan AppRun, bukan mencari cancut di PATH host.
sed -i 's/^Exec=cancut /Exec=AppRun /' "$APPDIR/usr/share/applications/cancut.desktop"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="${0%/*}"
[ "$HERE" = "$0" ] && HERE="."
HERE="$(CDPATH= cd -- "$HERE" && pwd -P)"
export PATH="$HERE/usr/bin:$PATH"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="$HERE/usr/share${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
exec "$HERE/usr/bin/cancut" "$@"
APPRUN
chmod 0755 "$APPDIR/AppRun"

# linuxdeploy mengumpulkan dependensi ELF transitif ke AppDir/usr/lib.
LINUXDEPLOY="${LINUXDEPLOY:-$(command -v linuxdeploy 2>/dev/null || true)}"
if [[ -z "$LINUXDEPLOY" ]]; then
  CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/cancut-tools"
  mkdir -p "$CACHE"
  case "$ARCH" in
    x86_64) LINUXDEPLOY="$CACHE/linuxdeploy-x86_64.AppImage" ;;
    aarch64) LINUXDEPLOY="$CACHE/linuxdeploy-aarch64.AppImage" ;;
  esac
  if [[ ! -x "$LINUXDEPLOY" ]]; then
    need curl
    curl -fL --retry 3 "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$ARCH.AppImage" -o "$LINUXDEPLOY" \
      || fail "Gagal mengunduh linuxdeploy. Pasang manual lalu set LINUXDEPLOY."
    chmod 0755 "$LINUXDEPLOY"
  fi
fi
LINUXDEPLOY_ARGS=(
  --appdir "$APPDIR"
  --executable "$APPDIR/usr/bin/cancut"
  --executable "$APPDIR/usr/bin/ffmpeg"
  --executable "$APPDIR/usr/bin/ffprobe"
  --desktop-file "$APPDIR/usr/share/applications/cancut.desktop"
  --icon-file "$APPDIR/cancut.png"
)
if [[ -n "$WHISPER_PACKAGED" ]]; then
  LINUXDEPLOY_ARGS+=(--executable "$WHISPER_PACKAGED")
fi
APPIMAGE_EXTRACT_AND_RUN=1 "$LINUXDEPLOY" "${LINUXDEPLOY_ARGS[@]}"

APPIMAGETOOL="$(command -v appimagetool 2>/dev/null || true)"
if [[ -z "$APPIMAGETOOL" ]]; then
  case "$ARCH" in
    x86_64) TOOL_ASSET="appimagetool-x86_64.AppImage" ;;
    aarch64) TOOL_ASSET="appimagetool-aarch64.AppImage" ;;
  esac
  CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/cancut-tools"
  mkdir -p "$CACHE"
  APPIMAGETOOL="$CACHE/$TOOL_ASSET"
  if [[ ! -x "$APPIMAGETOOL" ]]; then
    need curl
    URL="https://github.com/AppImage/appimagetool/releases/download/continuous/$TOOL_ASSET"
    curl -fL --retry 3 "$URL" -o "$APPIMAGETOOL" || fail "Gagal mengunduh appimagetool dari $URL"
    chmod 0755 "$APPIMAGETOOL"
  fi
fi

OUT="$DIST/${APP_NAME}-${ARCH}.AppImage"
rm -f "$OUT"
ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" "$APPDIR" "$OUT"
chmod 0755 "$OUT"
PATH='' "$OUT" --help >/dev/null || fail "AppImage gagal menjalankan CLI --help."
PATH='' "$OUT" encoder >/dev/null || fail "AppImage tidak dapat menjalankan FFmpeg/encoder dari paketnya."
printf '\nAppImage selesai dan smoke test lulus: %s\n' "$OUT"
