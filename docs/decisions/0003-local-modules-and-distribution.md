# ADR 0003 — Modul lokal konsolidasi & distribusi referensi

- Status: Accepted (Phase 6–17)
- Tanggal: 2026-12-30
- Acuan PRD: §3, §4, §16, §17 Phase 6–17
- Melanjutkan: ADR 0001 (workspace), ADR 0002 (security baseline)

## Konteks

PRD menyarankan crate terpisah untuk storage, drivers, security, dan `backend/api`. Saat
implementasi Phase 6–14, fitur-fitur tersebut berbagi helper yang sama (`sysutil`, `paths`,
`ComponentStatus`, data hardware) dan belum cukup besar untuk memisahkan crate sendiri tanpa
menambah boilerplate. Phase 15–16 meminta bootstrapper dan launcher portable per platform, tetapi
build ini hanya menargetkan Linux.

## Keputusan

1. **Modul di `gop-core`.** `storage`, `drivers`, `security`, `maintenance`, dan `paths` menjadi
   modul di `crates/gop-core/src/`. Direktori crate kosong `crates/gop-storage`,
   `crates/gop-drivers`, `crates/gop-security` dihapus. Workspace berisi 5 crate:
   `gop-common`, `gop-core`, `gop-platform`, `gop-hardware`, `gop-desktop`.
2. **Mode portable lewat `GOP_DATA_DIR`.** `gop-core::paths` mengganti lokasi data, reports,
   plugins, dan cache ke bawah `GOP_DATA_DIR` bila variabel itu diset. Tidak ada penulisan lain di
   luar lokasi tersebut; tidak ada service/autostart.
3. **Launcher portable berupa script referensi Linux** (`scripts/gop-portable.sh`), bukan binary
   terkompilasi. Script mengekspor `GOP_DATA_DIR`, menjalankan binary, memanggil `sync`, dan
   mengingatkan pengguna untuk eject. Tidak meng-unmount otomatis dan tidak melewati `noexec`.
4. **Universal Setup berupa bootstrapper referensi Linux** (`scripts/gop-setup.py`) dengan
   verifikasi OpenSSL SHA-256 atas manifest bertanda tangan, konfirmasi eksplisit, verifikasi
   checksum artefak, install atomik tanpa sudo, dan `--uninstall`. Build tidak membawa kunci atau
   manifest rilis; tanpa argumen ia menolak dan keluar dengan error yang jelas.
5. **Fitur online tetap deferred dengan status jujur.** Katalog driver, instalasi driver,
   update, lisensi, dan backend REST tidak diimplementasikan. Command terkait mengembalikan
   `Unavailable` dan UI menjelaskan alasannya; tidak ada fabricated recommendation atau network
   call.
6. **Tidak ada database SQLite** karena belum ada data yang memerlukan penyimpanan terstruktur;
   preferensi UI tetap di `localStorage` dan laporan berupa file lokal.

## Alternatif yang ditolak

- **Memaksa crate terpisah untuk storage/drivers/security** — menambah boilerplate dan dependency
  cycle potensial tanpa manfaat nyata pada ukuran saat ini.
- **Menjalankan `sudo`/installer sistem dari bootstrapper** — melanggar least privilege dan
  baseline ADR 0002; instalasi user-level di `~/.local/opt/gop` sudah cukup.
- **Mengimplementasikan backend online palsu / katalog contoh** — melanggar aturan “jangan
  mengarang data”; lebih jujur `Unavailable` sampai manifest bertanda tangan tersedia.
- **Membuat binary installer Windows/macOS sekarang** — tidak dapat diuji di lingkungan Linux dan
  adapter OS-nya belum ada.

## Konsekuensi

- Semua fitur lokal dapat diuji dalam satu crate `gop-core` (21 unit test).
- Mode portable dan setup dapat dijalankan tanpa dependensi build tambahan selain `bash`,
  `python3`, dan `openssl`.
- Dukungan Windows/macOS serta backend online memerlukan pekerjaan lanjutan dan ADR baru saat
  mulai diimplementasikan.
