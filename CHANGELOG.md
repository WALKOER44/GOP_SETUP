# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versi mengikuti
`Cargo.toml` workspace dan `apps/desktop/package.json`.

## [Unreleased] — Faster Engine, Live Telemetry, Guided QC & Port/Ping Tests

### Added

- **Quick real-time telemetry engine** (`crates/gop-core/src/realtime.rs`):
  - Lightweight `get_quick_telemetry` Tauri command reading only battery sysfs + CPU/fan sensors
    (no full storage/USB/PCI inventory per tick), suitable for 1–2 second live polling.
  - Frontend `fetchQuickTelemetry` wrapper and types.
- **Test Lab live tools** (`TestLabView.svelte`):
  - Thermal & fan monitor (30/60s, 1s sampling): CPU temperature min/avg/max, usage, clock, fans,
    and honest thermal-throttling hint when clock drops under load.
  - Battery drain test (30/60/120s, 2s sampling): capacity delta, average power, estimated %/hour,
    and charger/discharge guidance without fabricating results.
  - Ping stability test (8 packets): avg/min/max latency, jitter, packet loss, raw output.
  - Guided port & connectivity checklist (USB-A/C, HDMI, card reader, audio jack, Wi-Fi,
    Bluetooth) persisted in `localStorage` (`gop.testlab.ports`).

### Changed

- **Rust core faster & lighter**:
  - Driver scan now runs a single `lspci -nn` batch and maps names by normalized BDF instead of
    spawning one `lspci` process per PCI device.
  - One-click checkup runs hardware, security, driver, and performance collectors concurrently.
  - Security audit runs its eight independent read-only checks in parallel with ordered results.
- Test Lab card copy polish and lint cleanup.
- **Seller workflow extras** (`CheckupView.svelte`): persisted batch/series label
  (`gop.checkup.batch`), one-click **Copy label toko** with grade/score/fingerprint/red flags, and
  batch included in the QC summary + exported HTML report.
- **Input readiness** (`checkup.rs`, `CheckupView.svelte`): parses `/proc/bus/input/devices`
  ABS bitmap for touchpad multitouch capability, plus honest fingerprint / face-unlock IR camera
  hints and guidance, shown in Teknisi hardware detail.

## [Unreleased] — Checkup 2.0, All-Role QC, Test Lab Fixes & Media Permissions

### Added

- **Laptop Checkup 2.0** (`checkup.rs`, `CheckupView.svelte`):
  - Battery & charging telemetry: health, wear, cycle count, charge state, power draw, voltage,
    runtime estimate while discharging, plus charge-limit aware state.
  - Thermal/fan telemetry: CPU temperature, hwmon/report fans list with RPM, extra thermal sensors.
  - RAM summary: total, detected modules, SMBIOS module permission status, EDAC/ECC exposure, honest notes.
  - Drive health (SMART) summary, Wi-Fi signal/connectivity, touchpad/fingerprint/camera/USB/audio detection.
  - Spec vs OS consistency checks (`/proc/cpuinfo` threads, `/proc/meminfo` total, SMBIOS identity coverage, EDAC errors).
  - Lock & ownership checklist: Secure Boot, TPM, manual BitLocker / BIOS password / Activation Lock / MDM reminders.
  - Short device fingerprint (16-hex SHA-256 of specs + timestamp) shown with creation time.
  - **All-Role QC modes** persisted in `localStorage`: Pembeli (Layak/Nego/Skip), Toko (grade A/B/C +
    red flags), Teknisi (all raw items, consistency, ownership, hardware detail, notes).
  - One-click **Copy ringkasan QC** text summary with fingerprint, score, battery, and red flags.
- **Test Lab upgrades**:
  - Audio tone: volume slider, Left/Right/Both channel test via StereoPanner, frequency presets (440/1000/4000 Hz).
  - Microphone: 3-second local recording + playback (MediaRecorder, blob URL, nothing uploaded).
  - Webcam: stream resolution/label info, local snapshot capture preview, clear snapshot.
  - Mouse & touchpad pad: left/right/middle click counters, scroll delta, reset.
  - Battery summary card from hardware snapshot.
- **Linux media permission fix**:
  - Tauri `on_permission_request` grants only Microphone/Camera for in-app Test Lab and denies other permissions.
  - Sets WebKitGTK `enable-media-stream`, `enable-webrtc`, and playback gesture policy in setup.
  - CSP allows `blob:`/`mediastream:` for images/media so local camera preview and recorded playback work.

## [Unreleased] — Laptop Checkup & Signed Firmware Updates (fwupd/LVFS)

### Added

- **Laptop Checkup** (`CheckupView` + `gop-core::checkup`): pengecekan kesehatan laptop sekali klik
  yang sepenuhnya read-only — storage, memori, suhu CPU, kesehatan & siklus baterai, audit keamanan
  lokal, cakupan driver kernel, dan identitas firmware/BIOS. Menghasilkan skor 0–100, verdict,
  checklist temuan berbahasa awam, saran tindakan, dan tombol langsung ke halaman terkait.
- **Driver Manager** (`DriverManagerView` + `gop-core::firmware`): integrasi firmware bertanda tangan
  melalui `fwupd`/LVFS, ringan dan tanpa katalog karangan:
  - Auto-check read-only saat halaman dibuka (bisa dimatikan, tersimpan di `localStorage`) plus
    polling santai 120 detik; tidak pernah mengunduh atau memasang otomatis.
  - Daftar update firmware: nama device, vendor, versi terpasang → versi terbaru, ukuran, durasi
    estimasi, info reboot, deskripsi rilis dari metadata bertanda tangan.
  - **Refresh metadata** dengan panel konfirmasi eksplisit (kontak jaringan ke remote fwupd/LVFS,
    metadata diverifikasi tanda tangan oleh fwupd).
  - **Download & install** di dalam aplikasi dengan konfirmasi eksplisit, allowlist device ID dari
    daftar update aktif, validasi ketat ID, serta `LoadingState` bertahap (unduh → verifikasi
    tanda tangan/checksum → instal). Tanpa shell bebas; `PermissionRequired` dilaporkan jujur bila
    polkit meminta otorisasi.
  - Status jujur saat `fwupd` tidak terpasang atau metadata lokal belum ada ("no cached metadata").
- **Tauri commands**: `get_checkup`, `get_firmware_status`, `refresh_firmware_metadata`,
  `install_firmware_update` (command terakhir wajib `confirm: true`).
- **Navigasi & Dashboard**: item baru "Laptop Checkup" di grup System, routing Driver Manager ke
  halaman firmware, dan quick action "Laptop checkup" + "Firmware updates" di Dashboard.
- **Unit test**: checkup (skor/checklist inti), parser JSON `fwupdmgr` (kosong, bare array, rilis,
  field hilang), validasi device ID, dan kewajiban konfirmasi.

## [Unreleased] — Polished Loading States for Scans & Driver Actions

### Added

- **`LoadingState.svelte`** — komponen loading reusable bergaya muted neo-brutalist:
  - Blok equalizer 4 bar beranimasi + judul mono uppercase + tahap yang berputar tiap 1,4 detik
    (mis. "Walking the folder tree…" → "Measuring file sizes…").
  - Progress bar indeterminate ringan berbasis `transform` (tanpa layout thrash), garis skeleton
    shimmer opsional, footer hint + slot aksi (mis. tombol Cancel).
  - Varian `bare` (menempel di dalam card) dan `compact` (refresh inline), plus `skeleton`.
  - Aksesibel: teks status `role="status" aria-live="polite"` (sr-only), visual dekoratif
    `aria-hidden`, `aria-busy="true"`.
  - Menghormati `prefers-reduced-motion`: rotasi tahap berhenti, animasi bar/blok/shimmer mati,
    interval dibersihkan saat unmount — hemat resource ketika idle.
- **CSS primitif di `app.css`**: `@keyframes gop-loader-block`, `gop-loader-slide`, `gop-step-in`,
  `gop-skeleton-sweep` + kelas `.gop-loader*`, `.gop-skel-line`, dengan fallback reduced-motion.
- **Integrasi loading di seluruh alur scan dan aksi panjang**:
  - **Drivers**: loader "Scanning drivers" (stage sysfs → kernel module → catalog) + strip compact
    "Refreshing driver inventory" saat rescan; siap dipakai ulang untuk alur download/verifikasi/
    instal driver bertanda tangan berikutnya.
  - **Storage**: loader overview volume, loader "Analyzing disk usage" + Cancel, loader compact
    "Searching for duplicates" + Cancel, loader "Scanning cleanup candidates", loader compact
    "Deleting selected items".
  - **Hardware**: loader inventaris hardware + strip compact saat refresh.
  - **Security Center**: loader "Running local security audit" + loader compact "Hashing file"
    saat analisis file.
  - **Maintenance**: loader untuk aplikasi terpasang, network lab, diagnosa, dan rescue center.
  - **Activation**: loader "Checking activation status" saat status belum ada.
  - **Dashboard**: loader "Preparing dashboard" + loader compact saat menunggu sampel performa
    pertama (menggantikan pesan menyesatkan "not available" selagi memuat).
  - **Reports**: loader compact "Generating report" mengikuti opsi redaksi.

## [Unreleased] — Windows & Office KMS Activation

### Added

- **Menu Activation (System › Activation)** — `ActivationView.svelte`, halaman baru untuk cek
  status lisensi Windows/Office dan menjalankan aktivasi lewat Microsoft Activation Scripts
  (MAS) dengan metode tetap:
  - **Online KMS**: `/K-Windows`, `/K-Office`, `/K-WindowsOffice` (180 hari, auto-renew).
  - **HWID**: `/HWID` (lisensi digital permanen Windows 10/11).
  - **Ohook**: `/Ohook` (aktivasi Office offline permanen).
  - **TSforge**: `/Z-Windows`, `/Z-Office`.
  - **MAS interactive menu**: `irm https://get.activated.win | iex`.
  - Setiap metode menampilkan perintah PowerShell lengkap + tombol **Copy**, dan kartu manual
    one-liner resmi `irm https://get.activated.win | iex`.
- **Backend `crates/gop-core/src/activation.rs`**:
  - `activation_status()` membaca lisensi lewat PowerShell read-only
    (`Get-CimInstance SoftwareLicensingProduct`, fallback `Get-WmiObject`), memetakan
    `LicenseStatus` (1 = Licensed, grace/notification/unlicensed) dan memisahkan entri
    Windows vs Office. Di non-Windows mengembalikan `Unsupported` secara jujur sambil tetap
    mengirim daftar metode + perintah untuk disalin.
  - `run_activation(method, confirm)` hanya menerima **id metode dari allowlist** (tidak ada
    string shell bebas), menolak tanpa `confirm = true`, dan di Windows menulis helper `.ps1`
    tetap lalu membuka PowerShell elevated via UAC (`Start-Process -Verb RunAs -NoExit`).
  - Tauri commands baru: `get_activation_status`, `run_activation_method` (via
    `spawn_blocking`), terdaftar di `generate_handler!`.
- **UI**: panel konfirmasi eksplisit sebelum menjalankan aktivasi (menampilkan perintah persis,
  sumber `https://get.activated.win`, syarat internet + admin), status lisensi per produk,
  tombol Refresh, polling status 20 detik, dan hasil peluncuran jendela elevated. Di Linux
  tombol Activate dinonaktifkan dengan label "Windows only" + penjelasan.
- **Navigasi**: item `activation` (tab "Activation") ditambahkan ke section **System**,
  ikon `KeyRound`, terdaftar di Command Palette.
- Unit test Rust untuk allowlist metode, format one-liner, parser JSON lisensi (array/objek),
  label LicenseStatus, validasi konfirmasi/metode, dan status `Unsupported` non-Windows.

### Fixed

- Label interval sampler diselaraskan ke 2 detik di `DashboardView.svelte`, `DynamicIsland.svelte`,
  dan komentar `livePerf.ts` (sebelumnya masih menulis 1.5 detik).

## [Unreleased] — Command Palette, Session Restore & Launcher WM Fix

### Added / Changed

- **Command Palette** (`CommandPalette.svelte`): pencarian halaman instan via `Ctrl+K` /
  `Cmd+K` atau tombol **Search** di Topbar. Navigasi `↑`/`↓`, `Enter` buka, `Esc` tutup;
  mencocokkan nama halaman, sub-tab, section, dan deskripsi. Tanpa dependency baru — daftar
  halaman di-index sekali saat load.
- **Session restore**: halaman aktif dan sub-tab terakhir per section disimpan di
  `localStorage` (`gop.nav.active`, `gop.nav.tabs`) dan dipulihkan saat app dibuka lagi,
  dengan validasi id agar nilai lama/rusak kembali aman ke Dashboard.
- **Launcher WM fix**: `StartupWMClass=gop` di `scripts/install-desktop.sh` mengikuti class
  window aktual di Hyprland, sehingga dock/taskbar mencocokkan jendela GOP dengan benar.
- **Cleanup**: hapus komponen `NavItemButton.svelte` yang sudah tidak terpakai setelah sidebar
  dipecah menjadi section + sub-tab.

## [Unreleased] — Smooth & Lightweight Runtime Pass

### Changed / Optimization

- **Sub-tab tanpa remount**: `App.svelte` sekarang memakai key per komponen view (`hardware`,
  `storage`, `drivers`, `maintenance`), bukan per item. Pindah tab CPU ↔ GPU, Cleanup ↔
  Duplicates, dsb. tidak lagi meng-unmount/mount ulang view — hasil scan dan data tetap ada,
  tanpa kedip loading dan tanpa polling ulang. Animasi `gop-page-enter` hanya jalan saat ganti
  view/section.
- **Hapus animasi infinite**: indikator `animate-ping` di Topbar dan Dynamic Island diganti dot
  statis sehingga tidak ada compositing/repaint terus-menerus saat idle. Transisi stroke ring
  dipersingkat 500ms → 300ms.
- **Dynamic Island bebas churn saat tertutup**: panel detail hanya memperbarui snapshot saat
  terbuka (`panelPerf`), pil tertutup cuma memperbarui teks CPU/RAM.
- **Kadensi & cache lebih hemat**: sampler performa bersama 1.5s → 2s (masih realtime), cache
  hardware/system 2.5s → 5s dengan stale 60s, driver 8s/120s, security 15s/120s, apps 15s/120s,
  diagnose/rescue 10s/60s, plugins 15s/120s, update 30s/120s. Polling hardware di Hardware,
  Relationships, Storage, dan Test Lab diturunkan ke kadensi lambat (6s) — data hardware jarang
  berubah dan cache stale-while-revalidate tetap menampilkan data instan.

## [Unreleased] — Compact Sidebar, Page Transitions & Dynamic Island

### Added / Changed

- **Sidebar ringkas (9 menu, sebelumnya 28)**: menu dengan fungsi sama digabung jadi satu
  section dengan sub-tab di atas konten (`TabBar.svelte`): Dashboard, Hardware (CPU, GPU, RAM,
  Drives, Network, Motherboard, Peripherals, Relationships), Performance, Storage (Overview,
  Space Analyzer, Folders, Large Files, Duplicates, Cleanup), Drivers (Device Scan, Driver
  Manager, History), Maintenance (Apps, Network Lab, Fix Center, Rescue Center — Smart
  Assistant digabung ke Fix Center karena fungsinya sama-sama diagnosis), Test Lab, Security,
  System (Reports, Plugins, Updates, Settings). Tiap section mengingat sub-tab terakhir yang
  dipilih; badge angka di sidebar menunjukkan jumlah halaman.
- **Animasi pindah halaman**: konten dibungkus `{#key activeItem.id}` dengan animasi
  `gop-page-enter` (fade + geser 8px, 180ms) dan scroll otomatis kembali ke atas. Animasi
  dimatikan saat `prefers-reduced-motion`.
- **Dynamic Island** (`DynamicIsland.svelte`): pil mengambang di tengah atas jendela yang
  menampilkan **CPU % · RAM %** secara realtime; diklik untuk membuka panel detail CPU, Memory,
  Network, dan Disk (plus suhu CPU & jumlah sensor), `Esc` atau klik di luar menutupnya. Animasi
  lebar/tinggi memakai transisi CSS ringan dan menghormati reduced-motion.
- **Satu sampler performa bersama** (`src/lib/livePerf.ts`): Dashboard, Performance Monitor,
  dan Dynamic Island berbagi satu loop IPC 1.5 detik dengan pause saat window tersembunyi —
  tidak ada lagi sampling ganda ke collector stateful.

## [Unreleased] — Task Manager Ring Gauges & App Launcher Install

### Added / Changed

- **Dashboard ring gauges ala Windows Task Manager** (`src/lib/components/RingGauge.svelte`):
  empat grafik lingkaran realtime — **CPU**, **Memory**, **Storage**, dan **Battery** (otomatis
  jadi **Swap** bila tidak ada baterai). Setiap ring menampilkan persentase di tengah, border
  SVG 2px, animasi halus 0.5 dtk (nonaktif saat `prefers-reduced-motion`), label + sublabel
  (clock/temp CPU, used/total memori dan partisi), warna tekanan sage → amber ≥75% → merah ≥90%,
  dan ARIA label. Kartu ring bisa diklik untuk membuka halaman terkait (CPU, Memory, Storage,
  Peripherals).
- **Tile ringkas di bawah ring**: Disk I/O (R/W), Network (↓/↑), dan Thermals & sensors
  menggantikan grid 6 angka lama tanpa menghilangkan data.
- **Lebih ringan**: polling `get_hardware_snapshot` di Dashboard diturunkan ke kadensi lambat
  (6 dtk) karena inventaris hardware jarang berubah dan paling berat; counter performa tetap
  1.5 dtk. Build release sudah memakai LTO + `opt-level = "s"` + `strip` + `panic = "abort"`.
- **Bisa dicari di launcher sebagai "GOP"**: script baru `scripts/install-desktop.sh` memasang
  binary release ke `~/.local/bin/gop`, ikon ke `~/.local/share/icons/hicolor/.../apps/gop.png`,
  dan entry `~/.local/share/applications/gop.desktop` (keywords gop/pc/hardware/diagnostics,
  `StartupWMClass=gop-desktop`) lalu me-refresh cache desktop/ikon. Hanya menulis di direktori
  user, tanpa service/autostart.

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
