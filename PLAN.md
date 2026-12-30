# PLAN.md — Peta Jalan 5 Fase Porting Native Linux CanCut

## STATUS SAAT INI
- **ACTIVE_PHASE:** 5
- **STATUS:** SOURCE_AND_PACKAGING_READY_BUILD_UNVERIFIED
- **NEXT_ACTION:** Jalankan `installer/linux/verify-linux.sh` dan `installer/linux/build-appimage.sh` pada host Linux dengan Rust stable, development libraries, linuxdeploy, dan appimagetool.
- **CATATAN LINGKUNGAN:** Container penyuntingan tidak memiliki `rustc`/`cargo`, dan jaringan tidak dapat mengakses rustup/crates.io/GitHub. Binary `.deb` dan `.AppImage` belum dapat dikompilasi atau diuji di container ini.

---

## Fase 1: Persiapan Dependensi `Cargo.toml` & Lingkungan Linux
**Tujuan:** Menambahkan dependensi Linux yang dibutuhkan (`rfd`, `libc`) dan memvalidasi paket sistem.
- [x] **1.1** Periksa paket development Linux yang terpasang (`pkg-config`, `libxkbcommon-dev`, `libwayland-dev`, `libgtk-3-dev`, `libasound2-dev`, `ffmpeg`) menggunakan perintah cek non-interaktif.
- [x] **1.2** Update `Cargo.toml`: tambahkan `[target.'cfg(target_os = "linux")'.dependencies]` dengan `rfd = "0.18"` dan `libc = "0.2"`. Pastikan `winresource` dan `windows` tetap terisolasi hanya untuk Windows.
- [x] **1.3** Perbarui `src/main.rs` baris pertama menjadi `#![cfg_attr(windows, windows_subsystem = "windows")]`.
- **Verifikasi Anti-False-Positive Fase 1:**
  1. Jalankan `cargo metadata --format-version 1 --filter-platform x86_64-unknown-linux-gnu > /dev/null` -> wajib exit code 0 dan tidak memuat crate `windows` atau `jni`.

---

## Fase 2: Implementasi `src/sistem/linux.rs` & Kompilasi Inti
**Tujuan:** Mengimplementasikan seluruh abstraksi OS Linux sesuai kontrak di `SKILLS.md` hingga `cargo build` sukses.
- [x] **2.1** Buat `src/sistem/linux.rs` mengimplementasikan seluruh fungsi & konstanta yang tercantum pada Bagian 2 `SKILLS.md`, lalu hubungkan di `src/sistem/mod.rs`.
- [x] **2.2** Perbarui `src/llm.rs` (`cli_path`) agar mendukung pencarian binary `claude` dan `codex` tanpa ekstensi `.exe`/`.cmd` di `$PATH` Linux, serta aktifkan `rfd::MessageDialog` pada `stopped()` di `src/main.rs`.
- [ ] **2.3** Jalankan `cargo check --message-format=short` dan selesaikan seluruh error kompilasi hingga 0 error, lalu jalankan `cargo build` (mode debug).
- **Verifikasi Anti-False-Positive Fase 2:**
  1. Jalankan `ldd target/debug/cancut | grep "not found"` -> output WAJIB kosong.
  2. Jalankan `cargo clippy --message-format=short -- -W dead_code` -> pastikan tidak ada fungsi inti di `src/sistem/linux.rs` yang mati/tidak terpakai.

---

## Fase 3: Resolusi Binary Eksternal, XDG & Integrasi Desktop Linux
**Tujuan:** Memastikan `ffmpeg`, `ffprobe`, `whisper-cli`, direktori XDG, dan `wgpu` berjalan natif dan tangguh di Linux.
- [x] **3.1** Perbarui `src/media.rs` (`ffmpeg_dir`) dan `src/tools.rs` (`program`) agar selain mengecek folder sebelah executable (`home()`), juga melakukan fallback mencari di `$PATH` sistem Linux.
- [x] **3.2** Periksa `src/update.rs` dan `src/compositor.rs` (`fit_window`) agar kompatibel penuh dengan Linux (Vulkan + OpenGL fallback, serta `Device` Linux).
- [x] **3.3** Pastikan `SIGPIPE` diabaikan (`libc::signal(libc::SIGPIPE, libc::SIG_IGN)`) saat startup di `src/main.rs` pada target Unix/Linux agar pipa FFmpeg yang ditutup lebih awal tidak mematikan aplikasi.
- **Verifikasi Anti-False-Positive Fase 3:**
  1. Jalankan `cargo check --release --message-format=short` -> wajib 0 error.
  2. Jalankan `./target/debug/cancut --help` dan `./target/debug/cancut encoder` -> wajib mencetak daftar encoder (termasuk `libx264`, `libx265`) tanpa error.

---

## Fase 4: Optimasi Performa & Ringan Native (`Release Tuning`)
**Tujuan:** Menghasilkan binary release Linux yang sangat ringan, cepat, *stripped*, dan lolos uji jalankan.
- [x] **4.1** Perbarui blok `[profile.release]` di `Cargo.toml` menjadi: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`.
- [ ] **4.2** Jalankan `cargo build --release` dan periksa ukuran serta status stripping biner `target/release/cancut`.
- [ ] **4.3** Jalankan tes unit/pustaka inti yang tidak butuh GUI: `cargo test --lib --message-format=short`.
- **Verifikasi Anti-False-Positive Fase 4:**
  1. Jalankan `file target/release/cancut` dan `ls -lh target/release/cancut` -> pastikan berstatus `ELF 64-bit LSB pie executable ... stripped`.
  2. Jalankan *runtime smoke test*: `timeout 5s ./target/release/cancut` -> wajib tidak terjadi *immediate panic*, *segfault*, atau error inisialisasi GPU/audio di stderr sebelum timeout 5 detik berakhir.

---

## Fase 5: Packaging `.deb` & `AppImage` Mandiri
**Tujuan:** Mengemas binary release menjadi installer `.deb` dan `AppImage` portabel siap distribusi.
- [x] **5.1a** Buat `assets/linux/cancut.desktop` dan metadata `[package.metadata.deb]` di `Cargo.toml` (binary, ikon, desktop entry, dan dependensi FFmpeg).
- [ ] **5.1b** Build paket aktual dengan `cargo deb --no-build` dan periksa isi `.deb` menggunakan `dpkg-deb -c`.
- [x] **5.2a** Buat skrip `installer/linux/build-appimage.sh` untuk menyusun `AppDir/usr/bin/` berisi binary CanCut, `ffmpeg`, dan `ffprobe`, serta bundel dependensi dengan `linuxdeploy`.
- [ ] **5.2b** Jalankan skrip pada host Linux dan uji `dist/CanCut-x86_64.AppImage` dengan `PATH` kosong.
- **Verifikasi Anti-False-Positive Fase 5:**
  1. Jalankan `dpkg-deb -c target/debian/*.deb` -> pastikan berisi `/usr/bin/cancut`, `/usr/share/applications/cancut.desktop`, dan ikon PNG.
  2. Uji AppImage dengan PATH kosong: `PATH="" timeout 5s ./dist/CanCut-x86_64.AppImage --help` dan `PATH="" ./dist/CanCut-x86_64.AppImage encoder` -> wajib sukses mendeteksi `ffmpeg` yang dibundel di dalam AppImage tanpa error.

---

## LOG PROGRESS & BUKTI VERIFIKASI
- **Fase 1:** Source dependency Linux, `rfd`/`libc`, `build.rs` Windows-only, dan `cfg_attr` telah disesuaikan. Pemeriksaan paket sistem telah dilakukan: `ffmpeg` dan `xdg-utils` tersedia; `libxkbcommon-dev`, `libwayland-dev`, `libasound2-dev`, `libgtk-3-dev`, `libvulkan-dev`, dan beberapa paket development lainnya belum tersedia. Pemeriksaan `cargo metadata` belum dapat dijalankan karena Cargo tidak tersedia.
- **Fase 2:** Backend `src/sistem/linux.rs` dibuat; dialog file, XDG, secret-tool/file 0600, TTS espeak-ng/Piper, proses, pipe, disk space, dan pembaruan AppImage telah diimplementasikan. `cargo check`/`cargo build` belum dapat dijalankan.
- **Fase 3:** Pencarian FFmpeg/FFprobe dan CLI AI di `$PATH`, SIGPIPE, serta Vulkan + OpenGL telah ditambahkan. Runtime smoke test/encoder belum dapat dijalankan.
- **Fase 4:** Profil release sudah diatur (LTO thin, satu codegen unit, strip symbols, panic abort). Binary release dan unit test belum dapat dibuat/dijalankan.
- **Fase 5:** Metadata `cargo-deb`, desktop entry, skrip AppImage (linuxdeploy + appimagetool), skrip .deb, README Linux, dan verifikasi otomatis telah dibuat. Paket `.deb`/`.AppImage` belum dihasilkan karena toolchain/build tools tidak tersedia di container.

**Pemeriksaan statis yang dapat dilakukan di container:** syntax Bash, parse TOML, format Desktop Entry, dan kelengkapan berkas packaging. Bukti hasil dicatat pada `installer/linux/verify-linux.sh`; skrip tersebut perlu dijalankan di mesin Linux dengan toolchain lengkap.
