# SKILLS.md — Spesifikasi Teknis Native Linux & Arsitektur CanCut

## 1. Arsitektur Nyata Proyek CanCut
- **Rust Edition 2024** (`Cargo.toml`), GUI memakai `eframe 0.38.1` (`wgpu`, `default_fonts`, `system_fonts`), audio memakai `cpal 0.18`, AI lokal memakai `tract-onnx 0.23` (pure Rust, tanpa ONNX Runtime C++).
- **Program Pendamping Eksternal (Bukan C++ Linking):**
  - `ffmpeg` dan `ffprobe` dipanggil sebagai proses terpisah via `src/media.rs::tool()`.
  - `whisper-cli` dipanggil sebagai proses terpisah via `src/speech.rs` menggunakan `crate::tools::program("whisper", "whisper-cli")`.
  - **Penting:** Di Linux, pastikan `media::ffmpeg_dir()` dan `tools::program()` juga melakukan fallback pencarian ke `$PATH` sistem (via `std::env::var_os("PATH")`) jika binary tidak ada di sebelah executable (`home()`), agar tetap jalan jika pengguna menginstal `.deb` yang mengandalkan paket `ffmpeg` sistem.

## 2. Kontrak Wajib `src/sistem/linux.rs`
File `src/sistem/mod.rs` mengekspor modul OS. Buat `src/sistem/linux.rs` dan ekspor di `src/sistem/mod.rs` dengan `#[cfg(target_os = "linux")]`. Modul ini WAJIB mengimplementasikan seluruh item publik berikut (samakan persis signature-nya dengan `src/sistem/windows.rs`):
- **Konstanta:**
  - `pub const NAMA: &str = "Linux";`
  - `pub const PERANGKAT: &str = "komputer";`
  - `pub const IZIN_MIK: &str = "Periksa pengaturan mikrofon (PulseAudio/PipeWire) di sistem Anda.";`
- **Proses & File:**
  - `pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize>` -> gunakan `std::os::unix::fs::FileExt::read_at(f, b, at)`.
  - `pub fn quiet(c: &mut Command)` -> no-op di Linux (tidak membuka konsol).
  - `pub fn background(c: &mut Command)` -> gunakan `CommandExt::pre_exec` dengan `libc::setpriority(libc::PRIO_PROCESS, 0, 5)` (atau `nice(5)`).
  - `pub fn program_file(name: &str) -> String` -> `name.to_string()` (tanpa `.exe`).
  - `pub fn home() -> Option<PathBuf>` -> `std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))`.
  - `pub fn adopt(child: &Child)` -> gunakan `CommandExt::pre_exec` saat spawn atau `prctl(PR_SET_PDEATHSIG, SIGTERM)` agar child process mati jika parent mati.
  - `pub fn pipe() -> Result<(File, File)>` -> gunakan `std::io::pipe()` + `libc::fcntl(w.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20)` (abaikan error jika melebihi `pipe-max-size` kernel).
  - `pub fn free_bytes(dir: &Path) -> Option<u64>` -> gunakan `libc::statvfs` (sama seperti `android.rs`).
- **Direktori Standar XDG Linux:**
  - `pub fn data_dir() -> PathBuf` -> `$XDG_DATA_HOME/cancut` (fallback `$HOME/.local/share/cancut`).
  - `pub fn cache_dir() -> PathBuf` -> `$XDG_CACHE_HOME/cancut` (fallback `$HOME/.cache/cancut`).
  - `pub fn video_dir() -> PathBuf` -> baca `$XDG_VIDEOS_DIR` atau `~/.config/user-dirs.dirs`, fallback `$HOME/Videos` (atau `$HOME`).
- **Font Sistem Linux:**
  - `pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2]` -> cari font UI standar Linux (`/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf`, `DejaVuSans.ttf`, `Ubuntu-R.ttf`, dll. beserta versi Bold-nya) atau return `[None, None]` karena `eframe` sudah punya `default_fonts`.
  - `pub fn load_fonts(db: &mut cosmic_text::fontdb::Database)` -> `db.load_system_fonts();`
  - `pub fn font(name: &str) -> &str` -> petakan nama font Windows (`"Segoe UI"`, `"Arial"`, `"Consolas"`, `"Georgia"`, `"Impact"`, `"Segoe UI Emoji"`) ke padanan Linux (`"Noto Sans"`, `"DejaVu Sans"`, `"DejaVu Sans Mono"`, `"Noto Serif"`, `"Noto Color Emoji"`).
- **Dialog File, Browser & Desktop:**
  - `pub fn pick(title: &str, label: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>>` -> gunakan `rfd::FileDialog`.
  - `pub fn save_as(name: &str, label: &str, ext: &str, dir: Option<&Path>) -> Option<PathBuf>` -> gunakan `rfd::FileDialog`.
  - `pub fn publish(p: &Path) -> Result<String>` -> `Ok(p.display().to_string())`.
  - `pub fn reveal(p: &str)` -> jalankan `xdg-open` pada folder parent-nya (`Path::new(p).parent()`).
  - `pub fn browse(url: &str) -> Result<()>` -> jalankan `Command::new("xdg-open").arg(url).spawn()`.
  - `pub fn news() -> Vec<News>` -> `vec![]`
  - `pub fn microphone() -> bool` -> `true`
  - `pub fn busy(_: bool)` -> no-op.
- **Penyimpanan Rahasia (Secrets / API Key):**
  - `secret_save`, `secret_load`, `secret_delete`: Gunakan Secret Service D-Bus (`secret-tool` CLI jika tersedia di sistem) dengan fallback aman ke file terenkripsi/terbatas izin (`chmod 0600`) di `data_dir().join("rahasia")` agar tidak gagal di desktop minimalis (Sway/Hyprland/i3) tanpa GNOME Keyring/KWallet.
- **Text-to-Speech (`voices` & `speak`):**
  - `pub fn voices() -> Vec<VoiceInfo>` & `pub fn speak(...)`: Deteksi `spd-say` / `espeak-ng` / `piper` di `$PATH` jika tersedia; jika tidak ada, kembalikan `vec![]` dan error informatif dalam Bahasa Indonesia tanpa panic.
- **Pembaruan (`install` & `install_on_exit`):**
  - Kembalikan `Ok(false)` / `Ok(())` atau pesan informatif bahwa pembaruan dilakukan via `.deb` atau `AppImage` baru.

## 3. Titik Penyesuaian Kode di Luar `src/sistem/`
1. **`Cargo.toml`:** Tambahkan blok `[target.'cfg(target_os = "linux")'.dependencies]` berisi `rfd = "0.18"` dan `libc = "0.2"`.
2. **`src/llm.rs` (`cli_path`):** Saat ini hanya mencari `{name}.exe` dan `{name}.cmd` dengan `cfg!(windows)`. Perbarui agar di Linux (`cfg!(unix)`) mencari binary `claude` dan `codex` tanpa ekstensi di `$PATH`.
3. **`src/main.rs`:**
   - Pastikan `#![cfg_attr(windows, windows_subsystem = "windows")]` (jangan `#![windows_subsystem = "windows"]` polos agar kompatibel bersih).
   - Di `stopped()`, tampilkan `rfd::MessageDialog` juga pada `#[cfg(any(windows, target_os = "linux"))]`.
4. **`src/update.rs`:** Tambahkan `Device::Linux` (atau arahkan non-Android ke `Linux` / `Windows` secara aman tanpa panic).

## 4. Optimasi Performa Native Linux (Fase 4)
- Pastikan `Cargo.toml` pada `[profile.release]` memiliki:
  - `opt-level = 3`
  - `lto = "thin"`
  - `codegen-units = 1`
  - `strip = "symbols"`
  - `panic = "abort"`
- Di `src/compositor.rs` (`fit_window`), pastikan backend `wgpu` di Linux memprioritaskan `wgpu::Backends::VULKAN | wgpu::Backends::GL` agar berjalan mulus baik di GPU modern (Vulkan) maupun VM/laptop lama (OpenGL).
