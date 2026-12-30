# GOP — PC Intelligence

Aplikasi desktop lintas platform untuk hardware explorer, storage analyzer, driver intelligence,
diagnostik, dan keamanan PC/laptop. Spesifikasi acuan:
[`GOP_PRD_v1.6_Implementation_Guide.pdf`](./GOP_PRD_v1.6_Implementation_Guide.pdf).

> **Status: BETA — aplikasi lintas platform (all OS), v0.1.0.**
> GOP dirancang untuk **Windows, macOS, dan Linux**. Build yang tersedia dan sudah diuji saat ini
> baru **Linux x86_64** (binary, `.deb`, AppImage). Adapter Windows dan macOS belum dibuat dan
> saat ini mengembalikan **Unsupported**; dukungan kedua OS tersebut direncanakan pada rilis
> berikutnya. Aplikasi masih beta: jangan jadikan satu-satunya alat untuk operasi berisiko atau
> pemulihan data.
>
> Semua fitur lokal Phase 1–14, 16, dan referensi Phase 15 sudah terpasang. Fitur yang
> membutuhkan backend online bertanda tangan (katalog driver, update, lisensi) sengaja jujur
> melaporkan **Unavailable** karena belum ada manifest/kunci yang dikonfigurasi.

## Platform & status beta

| Platform | Status beta | Catatan |
| --- | --- | --- |
| Linux x86_64 | ✅ Tersedia & teruji | Binary desktop, `.deb`, AppImage, script portable, bootstrapper referensi |
| Linux aarch64 | ⚠️ Belum diuji | Kode memakai `/proc` dan `/sys`; belum ada build/test di ARM |
| Windows | ❌ Belum tersedia | Direncanakan; saat ini status jujur `Unsupported` |
| macOS | ❌ Belum tersedia | Direncanakan; saat ini status jujur `Unsupported` |

Detail dukungan per fitur ada di [`docs/compatibility.md`](./docs/compatibility.md).

## Clone

```bash
git clone https://github.com/WALKOER44/GOP_SETUP.git
cd GOP_SETUP
```

## Stack

| Lapisan         | Teknologi                                                                 |
| --------------- | ------------------------------------------------------------------------- |
| Core            | Rust (edition 2021), Cargo workspace 5 crate                              |
| Desktop shell   | Tauri 2 — 22 command bertipe, allowlist eksplisit di `generate_handler!`   |
| UI              | Svelte 5 (runes) + TypeScript + Vite 8 + Tailwind CSS v4                  |
| Ikon            | `@lucide/svelte` (di-pin `1.96.0`)                                        |
| Package manager | Bun (`bun.lock`), lockfile Rust (`Cargo.lock`)                            |
| Database lokal  | Belum ada — belum ada data yang perlu disimpan terstruktur                 |
| Distribusi      | Binary desktop + `.deb` + AppImage + script portable/setup               |

## Struktur repository

```
.
├── apps/
│   └── desktop/                 # UI Svelte + shell Tauri 2
│       ├── src/                 # App.svelte, nav, komponen, 14 file view
│       ├── src-tauri/           # Cargo package gop-desktop, config, capabilities, ikon
│       ├── package.json
│       └── vite.config.ts
├── crates/
│   ├── gop-common/              # ComponentStatus (8 status PRD §5) + GopError
│   ├── gop-core/                # app_info, paths, storage, drivers, security, maintenance
│   ├── gop-platform/            # adapter OS Linux + performance collector
│   └── gop-hardware/            # inventory CPU/GPU/RAM/storage/network/peripheral
├── scripts/
│   ├── build-appimage.sh        # bundling AppImage (workaround duplikat lib VMware)
│   ├── gop-portable.sh          # launcher portable (GOP_DATA_DIR, Safe Eject sync)
│   └── gop-setup.py             # bootstrapper Universal Setup (manifest bertanda tangan)
├── docs/
│   ├── architecture/overview.md
│   ├── compatibility.md
│   ├── decisions/               # ADR 0001–0003
│   ├── testing/                 # bukti verifikasi
│   └── release-checklist.md
├── CHANGELOG.md
├── Cargo.toml
├── rustfmt.toml
└── GOP_PRD_v1.6_Implementation_Guide.pdf
```

## Prasyarat (Linux)

Lingkungan kerja saat ini (CachyOS, kernel 7.3, x86_64) sudah memenuhi:

- Rust stable (`~/.cargo/bin`, `rustup`), komponen `rustfmt` dan `clippy`
- Bun (`~/.bun/bin`)
- Library Tauri 2: `webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`, `librsvg-2.0`, `openssl`, `gcc`
- Opsional: `pacman`, `flatpak`, `snap`, `ufw`/`firewall-cmd`/`nft`, `lsblk`, `ping`,
  `tracepath`/`traceroute`, `getent`, `timeout`, `openssl` (tergantung fitur yang dipakai)

Di Arch/CachyOS: `sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 base-devel`.
Di Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev librsvg2-dev`.

```bash
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"
```

## Menjalankan

```bash
cd apps/desktop
bun install                 # sekali saja
bun run tauri dev           # buka window GOP (butuh sesi grafis)
```

Hanya frontend (browser preview, tanpa IPC Rust):

```bash
bun run dev                 # http://localhost:1420
```

Di browser preview, semua data OS tampil sebagai **Unavailable** dengan pesan jelas — tidak ada
data palsu.

## Build

```bash
cd apps/desktop
bun run tauri build --no-bundle
# binary: ../../target/release/gop-desktop
```

Bundling `.deb` (Linux) sudah diuji:

```bash
cd apps/desktop
bun run tauri build --bundles deb
# paket: ../../target/release/bundle/deb/GOP_0.1.0_amd64.deb
```

Bundling AppImage (Linux) sudah diuji lewat helper:

```bash
scripts/build-appimage.sh
# artefak: target/release/bundle/appimage/GOP_0.1.0_amd64.AppImage (109.40 MiB)
```

Helper membungkus `bun run tauri build --bundles appimage` dan menyembunyikan library duplikat
di bawah `/usr/lib/vmware*` dari `find` milik `linuxdeploy-plugin-gtk.sh` (host dengan VMware
Workstation/Player membuat plugin gagal pada `libcroco-0.6.so.3`).

### Pasang ke launcher (cari "GOP" di aplikasi)

```bash
scripts/install-desktop.sh
# binary:        ~/.local/bin/gop
# desktop entry: ~/.local/share/applications/gop.desktop
# ikon:          ~/.local/share/icons/hicolor/{32,128,256,512}x.../apps/gop.png
```

Setelah terpasang, aplikasi bisa dicari dengan kata kunci **GOP** di launcher (rofi/fuzzel/
Activities/KDE) atau dijalankan lewat `gop`. Script hanya menulis ke direktori user
(`~/.local`), tidak membuat service/autostart, dan memvalidasi entry dengan
`desktop-file-validate`. Build ulang binary release lalu jalankan ulang script ini setiap ada
update agar launcher memakai versi terbaru.

### Mode portable

```bash
scripts/gop-portable.sh --bin target/release/gop-desktop --data-dir /media/usb/gop-data
```

Launcher mendeteksi OS/arsitektur, mengekspor `GOP_DATA_DIR`, menjalankan binary, lalu memanggil
`sync` dan mengingatkan bahwa drive aman dicabut. GOP tidak membuat service, scheduled task,
autostart entry, atau launch agent; tidak meng-unmount media otomatis; dan tidak melewati
kebijakan `noexec`/izin OS. Semua laporan, plugin, dan cache berada di direktori data portable.

### Universal Setup (referensi)

```bash
scripts/gop-setup.py --manifest https://…/manifest.json \
  --signature https://…/manifest.json.sig --pubkey /path/to/gop-release-pub.pem
```

Bootstrapper menolak berjalan tanpa manifest dan kunci publik — build ini tidak membawa kunci
rilis. Saat dikonfigurasi, ia mendeteksi OS/distro/arsitektur, memverifikasi tanda tangan manifest
OpenSSL SHA-256, meminta konfirmasi eksplisit, mengunduh, memverifikasi SHA-256 artefak, lalu
memasang secara atomik ke `~/.local/opt/gop` (tanpa sudo). `--uninstall` menghapus hanya binary dan
receipt instalasi.

## Fitur

| Area | Status | Catatan |
| --- | --- | --- |
| Deteksi OS & permission | ✅ | Linux; non-Linux `Unsupported` |
| Hardware inventory | ✅ | CPU/GPU/RAM/storage/network/motherboard/peripheral |
| Dashboard & Explorer | ✅ | CPU, GPU, RAM, Storage, Network, Motherboard, Peripherals |
| Performance Monitor | ✅ | Poll 2 detik; CPU/RAM/disk/network/sensor |
| Relationship View | ✅ | Hanya relasi dari data OS yang tersedia |
| Storage Analyzer | ✅ | Read-only, cancel, folder tree, large files |
| Duplicate Finder | ✅ | Prefilter ukuran + konfirmasi SHA-256, tanpa hapus otomatis |
| Cleanup Wizard | ✅ | Hanya `~/.cache` dan Trash; review + konfirmasi wajib |
| Test Lab | ✅ | Keyboard, display pattern, audio tone, mic, webcam, USB/Bluetooth |
| Driver Scan / Manager / History | ⚠️ | Inventory PCI/USB + driver sysfs; katalog online & instalasi belum ada |
| App Manager | ✅ | pacman/flatpak/snap read-only + perintah uninstall manual |
| Network Lab | ✅ | Interface + ping/trace/resolve tervalidasi, timeout, tanpa shell |
| Fix Center / Smart Assistant | ✅ | Diagnosa berbasis bukti + confidence, tanpa perubahan otomatis |
| Rescue Center | ✅ | Boot mode, failed units, error log, ketersediaan tool resmi |
| Security Center | ✅ | 8 audit check read-only + hash/owner/paket file |
| Reports | ✅ | HTML/JSON ke folder reports, redaksi default |
| Plugin Manager | ⚠️ | Manifest lokal; semua plugin disabled tanpa verifikasi signature |
| Updates | ⚠️ | Jujur `Unavailable`; tidak ada cek/unduh online |
| Settings | ✅ | Tema, privasi, lokasi runtime, mode portable |
| Universal Setup / Portable | ✅/⚠️ | Script referensi Linux; `.deb` + AppImage terbangun dan diuji |

## Keamanan & privasi

- UI tidak bisa menjalankan shell bebas; capability Tauri hanya `core:default`, command
  ber-allowlist dengan input tervalidasi.
- Semua operasi sistem read-only kecuali definisi cleanup yang memerlukan `confirm = true` dan
  dibatasi ke `~/.cache` + `~/.local/share/Trash/files`.
- Tidak ada telemetri, akun, secret, atau koneksi jaringan dari aplikasi.
- Laporan default meredaksi hostname, MAC, IP, gateway, dan DNS.
- Paket/setup diverifikasi signature + checksum sebelum dipasang; tidak ada sudo otomatis.
- Detail: [ADR 0001](./docs/decisions/0001-workspace-layout.md),
  [ADR 0002](./docs/decisions/0002-security-baseline.md),
  [ADR 0003](./docs/decisions/0003-local-modules-and-distribution.md).

## Quality gates

| Pemeriksaan         | Command                                                                  |
| ------------------- | ------------------------------------------------------------------------ |
| Format Rust         | `cargo fmt --all -- --check`                                             |
| Lint Rust           | `cargo clippy --workspace --all-targets -- -D warnings`                  |
| Test Rust           | `cargo test --workspace`                                                 |
| Format frontend     | `cd apps/desktop && bun run format:check`                                |
| Lint frontend       | `cd apps/desktop && bun run lint`                                        |
| Type-check Svelte   | `cd apps/desktop && bun run check`                                       |
| Build frontend      | `cd apps/desktop && bun run build`                                       |
| Build Tauri         | `cd apps/desktop && bun run tauri build --no-bundle`                     |
| Build AppImage      | `scripts/build-appimage.sh`                                              |

Hasil nyata verifikasi ada di [`docs/testing/phase-2-17.md`](./docs/testing/phase-2-17.md) dan
[`docs/testing/phase-1.md`](./docs/testing/phase-1.md).

## Batasan yang diketahui

- Hanya Linux x86_64 yang diuji. Windows/macOS belum punya adapter.
- Katalog driver online, instalasi driver, update bertanda tangan, lisensi, dan backend REST
  (Phase 10, 11, 14) belum diimplementasikan — status jujur `Unavailable`.
- SMART/SMBIOS dan sensor tertentu memerlukan izin/ketersediaan kernel; ditampilkan sesuai data
  yang benar-benar tersedia.
- SQLite belum diperlukan karena belum ada riwayat/pengaturan yang disimpan di luar
  `localStorage` dan file laporan.
- Smoke test membuktikan proses start; verifikasi visual native sudah dilakukan. Belum ada
  benchmark resource formal atau accessibility audit.
- Artefak `.deb` dan AppImage belum ditandatangani; `dpkg -i` belum dijalankan.

## Dokumen

- [Arsitektur](./docs/architecture/overview.md)
- [Kompatibilitas](./docs/compatibility.md)
- [ADR 0001 — Workspace layout](./docs/decisions/0001-workspace-layout.md)
- [ADR 0002 — Security baseline](./docs/decisions/0002-security-baseline.md)
- [ADR 0003 — Local modules & distribution](./docs/decisions/0003-local-modules-and-distribution.md)
- [Release checklist](./docs/release-checklist.md)
- [Verifikasi Phase 1](./docs/testing/phase-1.md)
- [Verifikasi Phase 2–17](./docs/testing/phase-2-17.md)
- [Changelog](./CHANGELOG.md)
- [PRD v1.6](./GOP_PRD_v1.6_Implementation_Guide.pdf)
