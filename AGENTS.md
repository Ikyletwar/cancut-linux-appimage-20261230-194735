# AGENTS.md — Protokol Eksekusi 5 Fase (Git-Safe, Lean & Native Linux)

## 1. Alur Kerja Wajib Setiap Sesi (State Machine)
Setiap kali dipanggil di sesi baru, ikuti urutan mutlak ini tanpa melompati satu langkah pun:

### Langkah A: Baca Konteks & Amankan Git (Pre-Phase Save)
1. Baca `PLAN.md` (cek `ACTIVE_PHASE`) dan rujuk spesifikasi fungsi & standar performa di `SKILLS.md`.
2. Pastikan berada di branch porting: jika masih di `main`, jalankan `git checkout -b port/native-linux`.
3. Simpan *snapshot* awal sebelum menyentuh kode:
   `git add -A && git commit --allow-empty -m "chore(checkpoint): pre-fase-${ACTIVE_PHASE}"`

### Langkah B: Eksekusi 1 Fase Aktif
1. Kerjakan **hanya** tugas-tugas di dalam fase yang berstatus `ACTIVE`. **DILARANG** melompat ke fase berikutnya.
2. **Circuit Breaker (Maksimal 3x Percobaan):** Jika error yang sama/mirip gagal diperbaiki **3 kali berturut-turut**, **BERHENTI SEGERA**. Jalankan `git status -s`, laporkan akar masalahnya dalam maksimal 6 baris, dan beri tahu user perintah rollback (`git reset --hard HEAD`). Jangan ubah `ACTIVE_PHASE`.

### Langkah C: Verifikasi Mendalam (Anti False-Positive)
Kompilasi sukses (`exit code 0`) **BELUM TENTU AMAN**. Sebelum mengklaim fase lulus, wajib jalankan seluruh poin **Verifikasi Anti-False-Positive** di fase aktif tersebut:
- Pastikan tidak ada fungsi publik yang hilang di `src/sistem/linux.rs`, tidak ada `#[cfg(windows)]` yang membuat fitur mati di Linux, tidak ada *missing `.so` library*, dan tidak ada *panic* saat dijalankan.
- Jika *smoke test* gagal, anggap fase **BELUM LULUS** dan perbaiki (maksimal 3x percobaan).

### Langkah D: Update Checkpoint & Post-Phase Git Save
Hanya jika Langkah C **100% terverifikasi aman**:
1. Ubah checkbox tugas di `PLAN.md` dari `[ ]` menjadi `[x]`.
2. Tulis bukti output verifikasi nyata di bagian `## LOG PROGRESS & BUKTI VERIFIKASI` pada `PLAN.md`.
3. Ubah `ACTIVE_PHASE` di `PLAN.md` ke nomor fase berikutnya (atau `COMPLETED` jika Fase 5 selesai).
4. Simpan progres akhir fase ke Git:
   `git add -A && git commit -m "feat(linux): selesaikan fase-${ACTIVE_PHASE}"`
5. **BERHENTI** dan minta user membuka *New Session* untuk fase berikutnya.

---

## 2. Protokol Hemat Token & Disiplin Kode
- **Cek Cepat:** Selalu gunakan `cargo check --message-format=short` selama iterasi kode. Gunakan `cargo build` hanya saat diminta di kriteria lulus fase.
- **Jangan Membaca Ulang File Utuh:** Peta arsitektur dan daftar fungsi sudah tercantum lengkap di `SKILLS.md`. Baca hanya baris spesifik yang akan diedit.
- **Output Chat Ringkas:** Jangan cetak ulang isi file panjang ke chat. Langsung edit file di disk, lalu laporkan hasil maksimal 10 baris.
- **Zero Regression:** Jaga agar `#[cfg(windows)]` dan `#[cfg(target_os = "android")]` tetap utuh.
