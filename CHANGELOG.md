# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versi mengikuti
`Cargo.toml` workspace dan `apps/desktop/package.json`.

## [Unreleased] — Visual Keyboard & Screen Test UI

### Added / Changed

- **Keyboard test bergaya web keyboard tester** (`src/lib/components/KeyboardTest.svelte`):
  layout virtual ~87 tombol (fungsi, angka, QWERTY, modifier, panah) dengan 3 state visual —
  *untested* (netral), *tested* (tint sage setelah pernah ditekan), dan *pressed* (menyala penuh
  saat tombol fisik ditahan). Event memakai `event.code` sehingga layout non-QWERTY tetap
  terdeteksi benar; status + kode tombol terakhir tampil, hitungan `tested / total`, legenda,
  dan tombol Reset. `Tab` dan panah dicegah default agar fokus tidak kabur saat pengujian.
- **Screen test UI** (`TestLabView.svelte`): 9 pola layar — White, Black, Gray 50%, Red, Green,
  Blue, Grid, Checker, Gradient — dengan thumbnail swatch, keterangan fungsi tiap pola, dan
  overlay full-screen (dialog ARIA) berisi kontrol `← Prev`, `Next →`, `Close · Esc`, indeks
  pola, serta shortcut keyboard `←/→` untuk ganti pola dan `Esc`/klik latar untuk keluar.
  Keyboard test otomatis di-pause selama overlay layar terbuka.
- Info display (connector, connected, enabled, jumlah mode) tetap tampil di bawah pilihan pola
  dan kartu USB dibuat full-width agar rapi.

## [Unreleased] — Instant Tab Switching & Background IPC

### Fixed

- **Pindah tab terasa berat**: seluruh command Tauri yang menyentuh disk/sysfs/proses
  (`get_hardware_snapshot`, `get_performance_snapshot`, `scan_storage`, `find_duplicates`,
  `scan_cleanup`, `delete_cleanup_candidates`, `scan_drivers`, `run_security_audit`,
  `analyze_file`, `generate_report`, `list_apps`, `ping_host`, `trace_host`, `resolve_host`,
  `diagnose`, `rescue_status`, `list_plugins`) sekarang async dan dijalankan via
  `tauri::async_runtime::spawn_blocking`, jadi tidak lagi memblokir main thread/webview.
  `PerformanceState` memakai `Arc<Mutex<...>>` agar sampling tetap serial antar request.
- **Cache stale-while-revalidate + dedupe in-flight** di `src/lib/api.ts`: data read-only
  (hardware, system, drivers, audit, apps, plugins, updates, settings) langsung ditampilkan dari
  snapshot terakhir saat pindah tab lalu diperbarui di background; request yang sama tidak
  ditumpuk saat view di-mount ulang.

## [Unreleased] — Muted Neo-Brutalist UI & Hardware Test Lab Shortcut

### Changed

- **Redesign UI neo-brutalist tenang (muted)**: palet kertas `#eeece5` + ink `#26241f` dengan
  aksen hijau sage `#355844` di light mode, charcoal hangat `#161512` + sage terang `#9cbfa6` di
  dark mode. Sudut tegas 2px, border 2px, hard shadow `2-3px` tanpa warna cetar/neon, font
  **Fira Sans** + monospace **JetBrainsMono** untuk label/data. Kartu, tombol (efek tekan),
  input, tabel, KV grid, badge, sidebar, topbar, scrollbar, dan hero Dashboard di-restyle
  seragam.
- **Hardware Test Lab lebih mudah ditemukan**: label navigasi menjadi **Hardware Test Lab**,
  heading/intro menyebut keyboard, layar, dan suara, plus tombol pintas
  "Test keyboard, display & audio" di Quick actions Dashboard. Isi tes tetap: keyboard capture,
  display patterns, audio tone, microphone meter, webcam preview, USB/Bluetooth.
- Tombol hapus cleanup memakai `.gop-btn-danger` dengan kontras aman di light dan dark mode.

## [Unreleased] — Realtime Auto-Refresh

### Added

- **Realtime auto-refresh di semua view**: helper `startPolling` (`src/lib/poll.ts`) melakukan
  polling self-scheduling tanpa tumpang tindih, pause saat window hidden, dan refresh langsung
  saat window kembali aktif. Kadensi: performance 1.5 dtk; hardware/dashboard/relationship/
  storage overview/network interfaces/test lab 3 dtk; drivers/fix center/rescue/plugins 6 dtk;
  security audit/app manager/updates/settings 10 dtk; cleanup candidates 15 dtk saat sudah scan.
- **Badge "Realtime"** di Topbar dengan indikator pulse yang menjelaskan data halaman diperbarui
  otomatis.
- Refresh manual tetap tersedia di tiap view; spinner hanya muncul untuk aksi manual/awal.

## [Unreleased] — Storage Space Treemap & Accessibility

### Added

- **Storage Space Treemap**: visualisasi treemap SVG proporsional di Storage → Space Analyzer.
  Layout binary squarified (`src/lib/treemap.ts`) mengisi seluruh area tanpa overlap dan
  mengabaikan nilai non-positif; komponen `Treemap.svelte` menampilkan label adaptif, tooltip
  path + ukuran, dan legend aksesibel (maks 12 folder terbesar per level).
- **Aksesibilitas keyboard**: skip link "Skip to main content" (`#gop-main`), tombol `Escape`
  menutup navigasi mobile, `aria-expanded`/`aria-controls` pada tombol menu, `id="gop-sidebar"`
  pada sidebar, dan `tabindex="-1"` pada `<main>`.

## [0.1.0] — 2026-12-30

Build desktop fungsional pertama (Linux x86_64). Mencakup fitur lokal Phase 1–14, referensi
Phase 15–16, dan dokumentasi/QA Phase 17.

### Added

- **Fondasi**: workspace Cargo 5 crate (`gop-common`, `gop-core`, `gop-platform`, `gop-hardware`,
  `gop-desktop`), shell Tauri 2, UI Svelte 5 + TypeScript + Tailwind v4, 32 item navigasi,
  14 view, tema light/dark, CSP ketat, capability `core:default`.
- **OS & hardware**: deteksi OS/kernel/arsitektur/hostname/permission; inventory CPU, GPU, RAM,
  storage, network, motherboard, battery, display, USB, audio, kamera, Bluetooth; status jujur
  `Unavailable`/`Permission Required`/`Unsupported`.
- **Dashboard & Explorer**: Dashboard live, CPU/GPU/RAM/Storage/Network/Motherboard/Peripherals,
  Relationship View, Performance Monitor (poll 2 detik, grafik + per-core + sensor).
- **Storage**: Storage Overview, Space Analyzer, Folder Explorer, Large File Finder, scan
  cancellable read-only; Duplicate Finder (prefilter ukuran + SHA-256); Cleanup Wizard dengan
  review dan konfirmasi wajib, dibatasi ke `~/.cache` dan `~/.local/share/Trash/files`.
- **Test Lab**: keyboard, display pattern, audio tone, microphone, webcam, inventaris USB/Bluetooth.
- **Drivers**: scan PCI/USB dari sysfs + `lspci`, driver terikat, versi modul, status. Katalog
  online jujur `Unavailable`.
- **Maintenance**: App Manager read-only (pacman/flatpak/snap), Network Lab (ping/trace/resolve
  tervalidasi tanpa shell), Fix Center/Smart Assistant (diagnosa berbasis bukti + confidence),
  Rescue Center (boot mode, failed units, error log, tool resmi).
- **Security & Reports**: 8 audit check read-only, analisis file SHA-256/permission/owner/paket,
  laporan HTML/JSON ke folder reports dengan redaksi default (hostname, MAC, IP, gateway, DNS).
- **Plugins & Updates**: daftar manifest plugin lokal (semua disabled tanpa verifikasi signature);
  update status jujur `Unavailable` tanpa network call.
- **Settings**: tema, preferensi redaksi, lokasi runtime, mode portable, info build.
- **Runtime paths & portable**: `gop-core::paths`, env `GOP_DATA_DIR`, command
  `get_runtime_paths`; `scripts/gop-portable.sh` (deteksi OS/arch, data di USB, sync + pengingat
  safe-eject, tanpa service/autostart).
- **Universal Setup**: `scripts/gop-setup.py` dengan verifikasi signature OpenSSL SHA-256,
  konfirmasi eksplisit, verifikasi checksum, install atomik tanpa sudo, dan `--uninstall`.
- **Packaging**: bundling `.deb` (`bun run tauri build --bundles deb`) menghasilkan
  `GOP_0.1.0_amd64.deb` (1.82 MiB); isi paket diverifikasi dan binary di dalamnya diuji start.
  Bundling AppImage lewat `scripts/build-appimage.sh` menghasilkan `GOP_0.1.0_amd64.AppImage`
  (109.40 MiB) dan lolos smoke test direct + extract-and-run.
- **Dokumentasi**: README, arsitektur, ADR 0001–0003, compatibility matrix, testing evidence,
  release checklist, changelog.

### Security

- Tidak ada arbitrary shell dari UI; semua eksekusi utilitas memakai argumen tetap, tanpa shell,
  dengan `timeout`; host tervalidasi menolak awalan `-` dan karakter berbahaya.
- Cleanup memerlukan `confirm=true`, memvalidasi canonical path, menolak `/`.
- Tidak ada telemetri, akun, secret, atau koneksi jaringan dari aplikasi.
- Bootstrapper menolak URL non-HTTPS (kecuali loopback untuk uji lokal) dan tidak membawa kunci
  rilis.

### Known limitations

- Hanya Linux x86_64 yang diuji; Windows/macOS `Unsupported`.
- Katalog driver online, instalasi driver, update bertanda tangan, lisensi, dan backend REST belum
  diimplementasikan (Phase 10–11, 14).
- Plugin tidak dapat diaktifkan tanpa signature verification.
- Artefak `.deb` dan AppImage belum ditandatangani; distribusi mencakup binary `--no-bundle`,
  `.deb`, AppImage (via `scripts/build-appimage.sh`), script portable, dan bootstrapper referensi.
- Instalasi sistem via `dpkg -i` belum dijalankan (butuh root).
- SQLite belum digunakan; belum ada riwayat instalasi driver/update.
