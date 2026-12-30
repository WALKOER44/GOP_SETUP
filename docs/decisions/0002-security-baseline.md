# ADR 0002 — Security & privacy baseline

- Status: Accepted (Phase 1)
- Tanggal: 2026-12-30
- Acuan PRD: §3, §16, §17 Phase 1

## Konteks

GOP akan menjadi aplikasi yang pada akhirnya membaca data hardware, memindai filesystem, dan
menawarkan perbaikan/driver. Phase 1 belum melakukan satu pun dari itu, tetapi fondasi keamanan
harus sudah benar sejak shell pertama supaya fase berikutnya tidak mewarisi kebiasaan buruk.

## Keputusan

1. **Capability Tauri minimal.** `apps/desktop/src-tauri/capabilities/default.json` hanya
   memberikan `core:default` untuk window `main`. Tidak ada plugin `shell`, `fs`, `http`,
   `process`, `dialog`, atau `updater` yang dipasang di Phase 1.
2. **Satu command read-only.** `get_app_info` tidak menerima argumen, tidak melakukan I/O, dan
   hanya mengembalikan `AppInfo { name, version, phase }`. Tidak ada data host/user/hardware.
   Allowlist command berada di `tauri::generate_handler![get_app_info]`.
3. **CSP produksi ketat.** `tauri.conf.json` menetapkan:
   `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self' ipc: http://ipc.localhost`.
   - Tidak ada script eksternal, font CDN, atau koneksi jaringan keluar.
   - `style-src 'unsafe-inline'` diperlukan untuk style attribute dinamis Svelte/Tailwind;
     ini hanya mengizinkan style, bukan script.
   - `devCsp` dibiarkan `null` khusus mode `tauri dev` agar HMR Vite berfungsi; build produksi
     memakai `csp`.
4. **Tidak ada inline script di `index.html`.** Tema awal di-resolve di `src/main.ts` sebelum
   mount agar CSP `script-src 'self'` tidak perlu dilonggarkan.
5. **Tidak ada telemetri, akun, atau secret.** Tidak ada network call dari UI maupun Rust, tidak
   ada `.env`, tidak ada API key. `.gitignore` menutup `.env*`, build output, dan file generated.
6. **Jujur soal status.** Jika IPC tidak tersedia (browser preview) atau data tidak tersedia,
   UI menampilkan `Unavailable`/`Unsupported`/`PermissionRequired` — bukan data karangan.
   `ComponentStatus` di `gop-common` menjadi kosakata standar (PRD §5).
7. **Error tidak membocorkan data sensitif.** `GopError` hanya membawa `kind` + pesan; pemanggil
   di fase berikutnya wajib memastikan pesan tidak memuat token/kredensial/data pribadi.
8. **Elevasi terpisah.** Phase 1 tidak meminta root/admin. Fase mendatang yang membutuhkan
   elevasi harus memakai jalur terpisah dengan persetujuan eksplisit; tidak boleh otomatis.

## Konsekuensi & aturan lanjutan

- Setiap command Tauri baru wajib: (a) input bertipe dan tervalidasi, (b) tidak menerima path
  atau perintah shell mentah tanpa pembatasan, (c) tercatat di allowlist, (d) diuji untuk input
  tidak valid.
- Setiap plugin/permission Tauri baru wajib punya alasan tertulis dan review keamanan.
- Aktivitas jaringan hanya lewat backend yang ditunjuk di fase online (Phase 10+), dengan
  verifikasi signature/checksum sebelum paket dijalankan.
- Laporan yang diekspor wajib meredaksi hostname, username, serial, MAC, dan IP lokal secara
  default (Phase 13).
- File yang diuji/di-quarantine tidak pernah dieksekusi; tidak ada janji 100% malware-proof.
