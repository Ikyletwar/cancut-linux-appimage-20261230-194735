//! Integrasi desktop Linux: XDG, dialog native, proses, rahasia, dan TTS opsional.
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const NAMA: &str = "Linux";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon dan perangkat input di pengaturan audio PipeWire atau PulseAudio.";

// ---------- Proses dan file ----------

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    FileExt::read_at(f, b, at)
}
/// Linux tidak membuat jendela konsol.
pub fn quiet(_: &mut Command) {}
/// Beri prioritas lebih rendah agar ekspor tidak mengganggu antarmuka.
pub fn background(c: &mut Command) {
    unsafe {
        c.pre_exec(|| {
            // Gagal menurunkan prioritas bukan alasan untuk gagal menjalankan program.
            let _ = unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 5) };
            Ok(())
        });
    }
}
/// Pasang PDEATHSIG sebelum proses anak dibuat. `adopt` tetap tersedia agar kontraknya sama
/// dengan backend lain; penetapan sinyal memang harus terjadi di proses anak sebelum exec.
pub fn prepare_child(c: &mut Command) {
    let parent = unsafe { libc::getpid() };
    unsafe {
        c.pre_exec(move || {
            if unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM as libc::c_ulong) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // Menutup race ketika parent keluar sebelum prctl dipasang.
            if unsafe { libc::getppid() } != parent {
                let _ = unsafe { libc::raise(libc::SIGTERM) };
            }
            Ok(())
        });
    }
}
pub fn program_file(name: &str) -> String {
    name.to_string()
}
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
/// PDEATHSIG dipasang lewat `prepare_child` sebelum `Command::spawn`.
pub fn adopt(_: &Child) {}
pub fn pipe() -> Result<(File, File)> {
    let mut fds = [-1; 2];
    // pipe2 tersedia di Linux dan O_CLOEXEC mencegah descriptor bocor ke proses anak.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error()).context("Pipa proses tidak bisa dibuat");
    }
    let read_end = unsafe { OwnedFd::from_raw_fd(fds[0]) };
    let write_end = unsafe { OwnedFd::from_raw_fd(fds[1]) };
    // Kernel boleh menolak ukuran ini karena pipe-max-size; ukuran default tetap valid.
    unsafe { libc::fcntl(write_end.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20) };
    Ok((File::from(read_end), File::from(write_end)))
}
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(p.as_ptr(), &mut s) } == 0).then(|| (s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

// ---------- Folder standar XDG ----------

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute())
}
fn xdg_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| home_dir().map(|h| h.join(fallback)))
        .unwrap_or_else(|| PathBuf::from(fallback))
}
pub fn data_dir() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share").join("cancut")
}
pub fn cache_dir() -> PathBuf {
    xdg_dir("XDG_CACHE_HOME", ".cache").join("cancut")
}
pub fn video_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("XDG_VIDEOS_DIR").map(PathBuf::from).filter(|p| p.is_absolute()) {
        return p;
    }
    if let Some(home) = home_dir() {
        let config = home.join(".config/user-dirs.dirs");
        if let Ok(contents) = fs::read_to_string(config) {
            for line in contents.lines().map(str::trim) {
                if let Some(value) = line.strip_prefix("XDG_VIDEOS_DIR=") {
                    let value = value.trim().trim_matches('"').replace("\\\"", "\"").replace("\\\\", "\\");
                    let value = value.replace("$HOME", &home.to_string_lossy());
                    let path = PathBuf::from(value);
                    if path.is_absolute() {
                        return path;
                    }
                }
            }
        }
        home.join("Videos")
    } else {
        PathBuf::from("Videos")
    }
}

// ---------- Font Linux ----------

pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    const REGULAR: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
    ];
    const BOLD: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
    ];
    let find = |paths: &[&str]| paths.iter().find_map(|p| fs::read(p).ok().map(|b| (b, 0.0)));
    [find(REGULAR), find(BOLD)]
}
pub fn load_fonts(db: &mut cosmic_text::fontdb::Database) {
    db.load_system_fonts();
}
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Arial" | "Arial Black" | "Calibri" | "Verdana" | "Tahoma" | "Bahnschrift" => "DejaVu Sans",
        "Impact" => "DejaVu Sans",
        "Georgia" | "Times New Roman" | "Cambria" => "DejaVu Serif",
        "Consolas" | "Courier New" => "DejaVu Sans Mono",
        "Segoe UI Emoji" => "Noto Color Emoji",
        n => n,
    }
}

// ---------- Dialog file dan desktop ----------

pub fn pick(title: &str, label: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>> {
    let d = rfd::FileDialog::new().set_title(title).add_filter(label, ext).add_filter("Semua file", &["*"]);
    Some(if many { d.pick_files() } else { d.pick_file().map(|p| vec![p]) }?)
}
pub fn save_as(name: &str, label: &str, ext: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(name);
    if let Some(p) = dir {
        d = d.set_directory(p);
    }
    d.save_file()
}
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
pub fn reveal(p: &str) {
    let path = Path::new(p);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let target = if path.is_dir() { path } else { parent };
    let _ = Command::new("xdg-open").arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
pub fn browse(url: &str) -> Result<()> {
    Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .context("Browser tidak bisa dibuka; pastikan xdg-utils terpasang")?;
    Ok(())
}
pub fn news() -> Vec<News> { vec![] }
pub fn microphone() -> bool { true }
pub fn busy(_: bool) {}
pub fn light_bars(_: bool) {}
pub fn fullscreen(_: bool, _: bool) {}
pub fn leave() {}
pub fn share(p: &str, _: &str) { reveal(p); }

// ---------- Rahasia: Secret Service, dengan fallback file privat ----------

fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| {
        p.is_file() && fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    })
}
fn secret_file(name: &str) -> PathBuf {
    let digest = Sha256::digest(name.as_bytes());
    let key: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    data_dir().join("rahasia").join(key)
}
fn save_secret_file(name: &str, secret: &str) -> Result<()> {
    let path = secret_file(name);
    let dir = path.parent().expect("folder rahasia");
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let mut f = OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&path)
        .context("API key tidak bisa disimpan ke file lokal privat")?;
    f.write_all(secret.trim().as_bytes())?;
    f.sync_all()?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}
pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    if let Some(tool) = find_program("secret-tool") {
        let mut child = Command::new(tool)
            .args(["store", "--label=CanCut API key", "application", "cancut", "name", name])
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(secret.trim().as_bytes())?;
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    save_secret_file(name, secret)
}
pub fn secret_load(name: &str) -> Option<String> {
    if let Some(tool) = find_program("secret-tool") {
        if let Ok(out) = Command::new(tool).args(["lookup", "application", "cancut", "name", name]).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() { return Some(s); }
            }
        }
    }
    fs::read_to_string(secret_file(name)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    if let Some(tool) = find_program("secret-tool") {
        let _ = Command::new(tool).args(["clear", "application", "cancut", "name", name]).status();
    }
    let path = secret_file(name);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).context("API key lokal tidak bisa dihapus"),
    }
}

// ---------- Text-to-speech opsional ----------

fn espeak() -> Option<PathBuf> {
    find_program("espeak-ng").or_else(|| find_program("espeak"))
}
fn piper() -> Option<PathBuf> {
    find_program("piper")
}
fn piper_voices() -> Vec<VoiceInfo> {
    let dir = data_dir().join("models");
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    entries.flatten().filter_map(|entry| {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("onnx") { return None; }
        let name = path.file_stem()?.to_string_lossy().to_string();
        let meta = PathBuf::from(format!("{}.json", path.display()));
        let language = fs::read(meta).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|j| j.pointer("/language/code").and_then(|v| v.as_str()).map(str::to_string))
            .unwrap_or_else(|| "und".into());
        Some(VoiceInfo { id: path.to_string_lossy().into_owned(), name, language })
    }).collect()
}
pub fn voices() -> Vec<VoiceInfo> {
    let mut found = vec![];
    if let Some(exe) = espeak() {
        if let Ok(out) = Command::new(exe).arg("--voices").output() {
            found.extend(String::from_utf8_lossy(&out.stdout).lines().skip(1).filter_map(|line| {
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() < 5 { return None; }
                Some(VoiceInfo { id: fields[4].to_string(), name: fields.get(3).copied().unwrap_or(fields[4]).to_string(), language: fields[1].to_string() })
            }));
        }
    }
    if piper().is_some() {
        found.extend(piper_voices());
    }
    found
}
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    if Path::new(voice).extension().and_then(|x| x.to_str()) == Some("onnx") {
        let exe = piper().context("Piper belum terpasang. Pasang piper dan model suara ONNX di folder models CanCut.")?;
        let model = PathBuf::from(voice);
        let out_arg = out.to_string_lossy().into_owned();
        let length = (1.0 / rate.clamp(0.5, 3.0)).to_string();
        let mut command = Command::new(exe);
        command.args(["--model", voice, "--output_file", out_arg.as_str(), "--length_scale", length.as_str()])
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        prepare_child(&mut command);
        let mut child = command.spawn()
            .context("Piper tidak bisa dijalankan")?;
        child.stdin.take().context("Masukan Piper tidak tersedia")?.write_all(text.as_bytes())?;
        let result = child.wait_with_output()?;
        if !result.status.success() {
            bail!("Piper gagal membuat suara: {}", String::from_utf8_lossy(&result.stderr).trim());
        }
        if fs::metadata(&model).is_err() || fs::metadata(out).map_or(0, |m| m.len()) < 1000 {
            bail!("Piper tidak menghasilkan WAV yang valid atau model suara tidak ditemukan.");
        }
        return Ok(());
    }
    let exe = espeak().context("Pembaca suara belum tersedia. Pasang espeak-ng atau piper beserta model suara, lalu buka ulang CanCut.")?;
    let speed = (175.0 * rate.clamp(0.5, 3.0)).round() as u32;
    let output_path = out.to_string_lossy().into_owned();
    let speed = speed.to_string();
    let mut command = Command::new(exe);
    command.args(["-w", output_path.as_str(), "-v", voice, "-s", speed.as_str(), "--stdin"])
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    prepare_child(&mut command);
    let mut child = command.spawn().context("espeak-ng tidak bisa dijalankan")?;
    child.stdin.take().context("Masukan espeak-ng tidak tersedia")?.write_all(text.as_bytes())?;
    let result = child.wait_with_output()?;
    if !result.status.success() {
        bail!("Suara tidak bisa dibuat: {}", String::from_utf8_lossy(&result.stderr).trim());
    }
    if fs::metadata(out).map_or(0, |m| m.len()) < 1000 {
        bail!("Suara tidak menghasilkan WAV yang valid. Periksa paket espeak-ng dan pilihan suara.");
    }
    Ok(())
}

// ---------- Pembaruan Linux ----------

fn current_appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}
fn schedule_appimage_replace(source: &Path, destination: &Path) -> Result<()> {
    let source = source.canonicalize().unwrap_or_else(|_| source.to_path_buf());
    let destination = destination.canonicalize().unwrap_or_else(|_| destination.to_path_buf());
    let parent = std::process::id().to_string();
    let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 1; done; cp -- "$2" "$3.new" && chmod 755 "$3.new" && mv -f -- "$3.new" "$3""#;
    Command::new("sh").args(["-c", script, "cancut-updater", &parent])
        .arg(source).arg(destination).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().context("Penjadwal pembaruan AppImage tidak bisa dijalankan")?;
    Ok(())
}
pub fn install(p: &Path) -> Result<bool> {
    if p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("AppImage")) {
        let mut perms = fs::metadata(p)?.permissions();
        perms.set_mode(perms.mode() | 0o111);
        fs::set_permissions(p, perms)?;
        if current_appimage().is_some() {
            install_on_exit(p)?;
            return Ok(true);
        }
        browse(&p.to_string_lossy())?;
        return Ok(false);
    }
    if p.extension().and_then(|x| x.to_str()) == Some("deb") {
        browse(&p.to_string_lossy())?;
        return Ok(false);
    }
    bail!("Format pembaruan Linux tidak dikenal. Gunakan .AppImage atau .deb.")
}
pub fn install_on_exit(p: &Path) -> Result<()> {
    if let Some(destination) = current_appimage() {
        schedule_appimage_replace(p, &destination)?;
    }
    Ok(())
}
