# CanCut native Linux

CanCut dapat dijalankan secara native di Linux (x86_64). Backend desktop memakai eframe/wgpu, dialog file memakai `rfd`, folder data mengikuti XDG, audio memakai CPAL/ALSA, dan FFmpeg/FFprobe dijalankan sebagai proses terpisah.

## Paket sistem (Debian/Ubuntu)

```bash
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libwayland-dev libgtk-3-dev libdbus-1-dev libfontconfig1-dev libfreetype-dev libx11-dev libxrandr-dev libxi-dev libxcursor-dev libxinerama-dev libgl1-mesa-dev libvulkan-dev ffmpeg xdg-utils xdg-desktop-portal xdg-desktop-portal-gtk zenity fonts-dejavu-core fonts-noto-color-emoji
```

`xdg-desktop-portal` dan backend GTK/KDE menyediakan dialog file desktop; `zenity` menjadi fallback untuk dialog yang dibutuhkan `rfd`. Pada Sway/Hyprland, pasang juga backend portal GTK atau KDE yang sesuai. `espeak-ng` bersifat opsional untuk text-to-speech; Piper juga didukung bila model ONNX disimpan di `$XDG_DATA_HOME/cancut/models/` (atau `~/.local/share/cancut/models/`). `libsecret-tools` (untuk `secret-tool`) dan Secret Service (misalnya GNOME Keyring atau KWallet) bersifat opsional; tanpa keduanya API key disimpan pada file privat dengan mode `0600` di `~/.local/share/cancut/rahasia/` dan direktori `0700`.

## Build native

```bash
cargo build --release --locked
./target/release/cancut
./target/release/cancut --help
./target/release/cancut encoder
```

## AppImage

Build AppImage perlu `ffmpeg`, `ffprobe`, `linuxdeploy`, `appimagetool`, dan toolchain Rust.

```bash
./installer/linux/build-appimage.sh
```

Hasilnya `dist/CanCut-x86_64.AppImage`. FFmpeg dan FFprobe dimasukkan ke `AppDir/usr/bin`; `linuxdeploy` mengumpulkan dependensi ELF transitif. Skrip mengunduh `linuxdeploy` dan `appimagetool` saat belum tersedia (memerlukan internet). Whisper CLI akan ikut disertakan jika `whisper-cli` ditemukan saat build.

## Debian package

```bash
cargo install cargo-deb
./installer/linux/build-deb.sh
```

Hasilnya tersedia di `target/debian/`. Paket bergantung pada FFmpeg sistem.

## Lokasi data

- Data: `$XDG_DATA_HOME/cancut` atau `~/.local/share/cancut`
- Cache: `$XDG_CACHE_HOME/cancut` atau `~/.cache/cancut`
- Video: `XDG_VIDEOS_DIR`, `~/.config/user-dirs.dirs`, atau `~/Videos`

## Catatan GPU dan desktop

Linux mengaktifkan backend Vulkan dan OpenGL untuk wgpu. Pastikan driver Mesa/Vulkan sesuai GPU, dan tersedia layanan audio PipeWire/PulseAudio atau ALSA. AppImage tidak membundel driver GPU, server audio, glibc, XDG Desktop Portal/Zenity, maupun layanan keyring host.

## Build otomatis melalui GitHub Actions

Workflow `.github/workflows/linux-appimage.yml` membangun CanCut pada runner Ubuntu 22.04. Workflow berjalan saat perubahan source Linux masuk ke `main`/`master`, saat pull request, atau secara manual melalui tab **Actions** → **Build CanCut Linux AppImage** → **Run workflow**.

Workflow memasang dependensi sistem, memasang Rust stable, menjalankan `installer/linux/verify-linux.sh`, lalu menjalankan `installer/linux/build-appimage.sh`. Jika semua pemeriksaan dan smoke test berhasil, file `CanCut-x86_64.AppImage` dan `SHA256SUMS.txt` tersedia sebagai artifact **CanCut-Linux-x86_64-AppImage** selama 14 hari. Workflow ini terpisah dari pipeline rilis Windows/Android dan tidak memerlukan signing secrets.

Catatan: runner GitHub yang dipakai di sini membangun target **Linux x86_64**. AppImage hasil build diuji melalui CLI smoke test; pengujian interaktif GUI tetap perlu dilakukan pada desktop Linux dengan driver GPU dan layanan audio yang sesuai.
