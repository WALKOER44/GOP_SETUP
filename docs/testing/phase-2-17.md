# Verifikasi Phase 2–17 — Build v0.1.0

- Tanggal: 2026-12-30
- Mesin: CachyOS (kernel 7.3.9), x86_64, sesi Wayland (`wayland-1`) + XWayland
- Toolchain: Rust 1.100.1, cargo 1.100.1, Bun 1.4.5, Tauri CLI 2.13.1
- Catatan: semua command dijalankan dengan `PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"`
  dari root repository kecuali disebutkan lain.

## 1. Backend Rust

| Gate | Command | Hasil |
| --- | --- | --- |
| Format | `cargo fmt --all -- --check` | PASS (tanpa diff) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS (`Finished dev profile`) |
| Test | `cargo test --workspace` | PASS: **48 passed** — `gop-common` 7, `gop-core` 21, `gop-platform` 10, `gop-hardware` 10, `gop-desktop` 0, doctest 0 |

Test `gop-core` mencakup: `app_info`, `paths` (mode standar/portable/empty env), `storage`
(scan, cancel, duplicate SHA-256, cleanup confined + confirm), `drivers` (mapping class +
catalog jujur), `security` (audit check, analisis file + hash, escape/stamp, format report),
`maintenance` (validasi host, argumen ping/trace, update status, diagnose, human bytes).

## 2. Frontend

| Gate | Command | Hasil |
| --- | --- | --- |
| Format | `cd apps/desktop && bun run format:check` | PASS (`All matched files use Prettier code style!`) |
| Lint | `bun run lint` | PASS (ESLint tanpa error) |
| Type-check | `bun run check` | PASS (`svelte-check found 0 errors and 0 warnings`) |
| Build | `bun run build` | PASS (Vite 8 production build, `dist/index.html` + assets) |

Cakupan UI: 32 item navigasi, 14 file view (13 fungsional + fallback), semua id nav terhubung ke
view nyata; tidak ada data palsu di browser preview (semua status `Unavailable` dengan pesan).

## 3. Scripts Phase 15–16

### `scripts/gop-portable.sh`

```
bash -n scripts/gop-portable.sh                  -> syntax OK
bash scripts/gop-portable.sh --bin /bin/true \
  --data-dir /tmp/gop-portable-test              -> exit 0
```

Output: deteksi Linux x86_64, membuat data dir, menjalankan binary, `sync`, pengingat safe-eject.
Tidak ada penulisan service/autostart.

### `scripts/gop-setup.py`

| Kasus | Hasil |
| --- | --- |
| Tanpa argumen | exit 2 — pesan jujur “not configured”, tidak ada unduhan |
| Manifest + signature + pubkey valid (kunci RSA sementara, artefak palsu, `--yes`) | exit 0 — signature verified, checksum verified, binary terpasang & dapat dieksekusi |
| `--uninstall` | exit 0 — binary + receipt terhapus, direktori bersih |
| Artefak diubah setelah manifest ditandatangani | exit 4 — checksum mismatch, install dibatalkan |
| Signature salah | exit 6 — verifikasi manifest gagal |
| `python3 -m py_compile scripts/gop-setup.py` | PASS |

## 4. Build & smoke test

- `cd apps/desktop && bun run tauri build --no-bundle`: **PASS** (`tauri_build_exit=0`)
  - `Finished release profile [optimized] target(s) in 7m 28s`
  - `Built application at: /home/jayy/Documents/GOP_SETUP/target/release/gop-desktop`
  - Binary: `target/release/gop-desktop`, ukuran **4.0 MB**
- Smoke test: `timeout 6s ./target/release/gop-desktop`
  - **PASS** — exit code `124` (proses tetap hidup sampai timeout), stdout kosong, stderr kosong
  - Diulang pada binary hasil build bundle (20:46) — hasil sama: exit `124`, stdout/stderr kosong.
- Bundling `.deb`: `cd apps/desktop && bun run tauri build --bundles deb`
  - **PASS** — `Finished release profile ... in 5m 50s`, `Bundling GOP_0.1.0_amd64.deb`
  - Artefak: `target/release/bundle/deb/GOP_0.1.0_amd64.deb` (**1.82 MiB**)
  - Inspeksi `ar`/`tar`: paket `gop` versi `0.1.0`, arch `amd64`, Depends
    `libwebkit2gtk-4.1-0, libgtk-3-0`, berisi `/usr/bin/gop-desktop` + ikon hicolor
  - Binary diekstrak dari `.deb` dijalankan dengan `timeout 5s` → exit `124` (start sukses)
  - Belum diuji: `dpkg -i`/install sistem (butuh root).
- Bundling AppImage: `scripts/build-appimage.sh` (membungkus `bun run tauri build --bundles appimage`)
  - Root cause kegagalan awal `bun run tauri build --bundles appimage`:
    `linuxdeploy-plugin-gtk.sh` menjalankan `find /usr/lib` tanpa batas kedalaman sehingga
    menemukan library duplikat nested di
    `/usr/lib/vmware-installer/.../libgdk_pixbuf-2.0.so.0/...` dan `/usr/lib/vmware/lib/...`,
    lalu linuxdeploy gagal dengan `Could not find dependency: libcroco-0.6.so.3`.
  - Helper menaruh shim `find` sementara di depan `PATH` yang memfilter path `/usr/lib/vmware*`
    (tidak mengubah file sistem), menjalankan build, lalu menghapus direktori shim.
  - `bash -n scripts/build-appimage.sh` → PASS; `scripts/build-appimage.sh --help` → exit 0,
    direktori shim sementara bersih.
  - `scripts/build-appimage.sh` → **PASS** (`build_exit=0`), `Finished release profile ... in
    4m 59s`, `Patching ... bundle type information: appimage` tanpa warning, `Finished 1 bundle`:
    `target/release/bundle/appimage/GOP_0.1.0_amd64.AppImage` (**109.40 MiB**, 114,711,032 bytes).
  - SHA-256 AppImage: `e1b11bfd7f7033bba0239443918643630702613d9534a50d540941876c3386c0`.
  - Smoke test AppImage fresh build:
    - direct `timeout 8s ./GOP_0.1.0_amd64.AppImage` → exit `124`, stdout/stderr kosong
    - `APPIMAGE_EXTRACT_AND_RUN=1 timeout 8s ./GOP_0.1.0_amd64.AppImage` → exit `124`,
      stdout/stderr kosong

## 5. Cek visual

### Browser preview (tanpa IPC)

- `bun run preview -- --port 4173` + Firefox headless screenshot
  `/tmp/opencode/gop-v010-light.png` (1440×1200) — exit 0, 216 KB.
- Terverifikasi: sidebar dengan grup Overview/Hardware/Storage/Drivers/Maintenance/Security/Tools/
  System, topbar pill “PRD v1.6 · Local desktop”, dashboard menampilkan 4 stat tile dan kartu
  bridge dalam state **Unavailable** (tidak ada data palsu), quick actions mengarah ke fitur nyata.

### Window Tauri native (IPC nyata)

- Menjalankan `./target/release/gop-desktop` di sesi Wayland (Hyprland), lalu screenshot dengan
  `grim` (`/tmp/opencode/gop-native2.png`) — window terdeteksi sebagai `gop-desktop`
  (“GOP — PC Intelligence”, 908×1038 pada layout tiling).
- Data live yang terverifikasi di window native:
  - OS: **CachyOS**, kernel **7.3.9-1-cachyos**, `x86_64`, host `WALK0ER`, uptime 1h 50m,
    privilege: standard user, status **Ok**.
  - CPU: **Intel Core i7-10510U**, 4 cores / 8 threads; load 48%, 900 MHz / 4.90 GHz.
  - Memory: **4.40 GB / 15.4 GB** (29%); Storage: **238 GB**, 1 physical drive; Network: 3 adapter
    (`enp0s31f6`, `lo`, `wlan0`).
  - CPU temperature: **57.0 °C** (hwmon), Sensors: **16 readings**.
  - Disk I/O dan Network rate live tampil; kartu “Rust core bridge” menampilkan
    **Product GOP 0.1.0** — membuktikan `get_app_info` + command hardware/perf berjalan lewat IPC.
- Catatan: screenshot native diambil pada dark theme; navigasi klik semua halaman di window native
  belum diotomatiskan.

## 6. Yang belum diverifikasi / keterbatasan

1. Navigasi klik semua 32 halaman di window native belum diotomatiskan (dashboard native dan data
   live sudah terverifikasi lewat screenshot).
2. Paket `.deb` dan AppImage sudah terbangun dan di-smoke-test, tetapi belum ditandatangani dan
   `dpkg -i`/instalasi sistem belum dijalankan.
3. Windows dan macOS belum punya adapter/build.
4. Fitur online (katalog driver, instalasi, update, lisensi) belum ada — status jujur `Unavailable`.
5. Accessibility audit formal dan benchmark resource belum dilakukan.
