# GOP — Arsitektur

Acuan: GOP PRD v1.6 §3, §16, §17. Dokumen ini mencerminkan implementasi aktual build v0.1.0.

## Lapisan

```
┌──────────────────────────────────────────────────────────────┐
│  UI (apps/desktop/src)                                       │
│  Svelte 5 + TypeScript + Tailwind v4                         │
│  - 32 item navigasi, 14 view (13 fungsional + fallback)      │
│  - Tidak ada akses filesystem/shell/network langsung          │
└───────────────────────────┬──────────────────────────────────┘
                            │ Tauri IPC (capability: core:default)
┌───────────────────────────▼──────────────────────────────────┐
│  Desktop shell (apps/desktop/src-tauri — gop-desktop)        │
│  - Tauri 2, 22 command di allowlist generate_handler!        │
│  - State: PerformanceCollector di Mutex                      │
└───────────────────────────┬──────────────────────────────────┘
                            │ Rust call
┌───────────────────────────▼──────────────────────────────────┐
│  gop-core                                                    │
│  - app_info, paths (HOME / GOP_DATA_DIR)                     │
│  - storage (scan, duplicates, cleanup)                       │
│  - drivers (PCI/USB sysfs)                                   │
│  - security (audit, file analysis, reports)                  │
│  - maintenance (apps, network, diagnose, rescue, plugins,    │
│    updates)                                                  │
│  - sysutil (run_limited tanpa shell + timeout)               │
├──────────────────────────────────────────────────────────────┤
│  gop-platform (adapter Linux)      gop-hardware (inventory)  │
├──────────────────────────────────────────────────────────────┤
│  gop-common: ComponentStatus, GopError / GopResult           │
└──────────────────────────────────────────────────────────────┘
```

Arah dependensi: `UI → desktop shell → gop-core → gop-hardware / gop-platform → OS APIs`,
dan semua crate memakai `gop-common`.

## Crate & modul

| Lokasi | Tanggung jawab |
| --- | --- |
| `crates/gop-common` | `ComponentStatus` (8 status PRD §5), `GopError`/`GopResult`, mapping error→status |
| `crates/gop-core` | `app_info`, `paths`, `storage`, `drivers`, `security`, `maintenance`, `sysutil` |
| `crates/gop-platform` | Adapter OS Linux: deteksi OS/permission + performance collector |
| `crates/gop-hardware` | Inventory CPU/GPU/RAM/storage/network/motherboard/battery/display/USB/audio/camera/Bluetooth |
| `apps/desktop/src-tauri` | Shell Tauri 2, allowlist command, capability minimal |
| `apps/desktop` | UI Svelte 5, navigasi, tema, semua view |
| `scripts/gop-portable.sh` | Launcher portable Linux: `GOP_DATA_DIR`, sync + safe-eject reminder |
| `scripts/gop-setup.py` | Bootstrapper Universal Setup referensi: deteksi OS/arch, verifikasi signature + SHA-256, approval, install atomik/uninstall |
| `scripts/build-appimage.sh` | Wrapper `tauri build --bundles appimage` + shim `find` untuk library duplikat VMware |

ADR 0001 mencatat pembentukan awal workspace. ADR 0003 mencatat konsolidasi modul
storage/drivers/security/maintenance ke `gop-core` dan mode portable.

## Runtime paths

`gop-core::paths` menentukan lokasi data:

| Mode | Data | Reports | Plugins | Cache |
| --- | --- | --- | --- | --- |
| Standar (`HOME` ada) | `~/.local/share/gop` | `~/GOP Reports` | `~/.local/share/gop/plugins` | `~/.cache/gop` |
| Portable (`GOP_DATA_DIR` diset) | `$GOP_DATA_DIR` | `$GOP_DATA_DIR/reports` | `$GOP_DATA_DIR/plugins` | `$GOP_DATA_DIR/cache` |

`get_runtime_paths` mengembalikan path yang sudah di-resolve untuk ditampilkan di Settings/Reports.

## Kontrak IPC (22 command)

| Command | Input | Efek samping |
| --- | --- | --- |
| `get_app_info` | — | Tidak ada |
| `get_runtime_paths` | — | Tidak ada |
| `get_system_info` | — | Tidak ada (baca OS) |
| `get_hardware_snapshot` | — | Tidak ada (baca OS/sysfs) |
| `get_performance_snapshot` | — | Tidak ada (sample delta) |
| `scan_storage` | `root`, `min_large_file_bytes` | Read-only traversal (cancellable) |
| `cancel_storage_scan` | — | Set flag cancel |
| `find_duplicates` | `root`, `min_size_bytes` | Read-only + hashing SHA-256 |
| `scan_cleanup` | — | Read-only, hanya `~/.cache` + Trash |
| `delete_cleanup_candidates` | `paths`, `confirm` | Hapus lokal **hanya jika `confirm=true`** |
| `scan_drivers` | — | Tidak ada (baca sysfs/lspci) |
| `run_security_audit` | — | Read-only (utilitas lokal timeout) |
| `analyze_file` | `path` | Read-only (hash file, tidak eksekusi) |
| `generate_report` | `format`, `redact` | Tulis file laporan lokal |
| `list_apps` | — | Read-only (package manager) |
| `ping_host` | `host`, `count` | Network read-only terbatas (1–10) |
| `trace_host` | `host`, `max_hops` | Network read-only terbatas (1–30) |
| `resolve_host` | `host` | DNS lookup |
| `diagnose` | — | Read-only + audit |
| `rescue_status` | — | Read-only (systemctl/journalctl/log tools) |
| `list_plugins` | — | Read-only manifest scan; semua disabled |
| `get_update_status` | — | Tidak ada; jujur `Unavailable` |

Aturan:

- Input host divalidasi (`validate_host`), menolak awalan `-`, spasi, karakter shell; argumen
  diteruskan langsung tanpa shell dan dibungkus `timeout`.
- `delete_cleanup_candidates` memvalidasi canonical path terhadap root yang diizinkan dan menolak
  `/`.
- Report redaksi default (hostname, MAC, IP, gateway, DNS).
- Tidak ada command untuk eksekusi shell bebas atau elevasi otomatis.

## Batas yang sengaja belum diisi

| Area | Status | Alasan |
| --- | --- | --- |
| Katalog driver online + instalasi (Phase 10–11) | `Unavailable` | Tidak ada katalog/manifest bertanda tangan atau kunci rilis di build ini |
| Update system + lisensi (Phase 14) | `Unavailable` | Tidak ada manifest update/kunci verifikasi; tidak ada network call |
| Plugin aktif | Disabled | Signature verification belum dikonfigurasi |
| Windows/macOS | `Unsupported` | Hanya adapter Linux yang diimplementasikan; tidak ada build target lain |
| REST backend | Belum ada | Aplikasi lokal-only; tidak ada telemetri/upload |

## Topologi UI

- `App.svelte` memegang state tema, halaman aktif, dan `AppInfoState`; navigasi berbasis state.
- Semua 32 item nav memiliki view nyata kecuali fallback tak dikenal; `PlaceholderView` hanya
  jaring pengaman.
- Tema light/dark memakai CSS custom properties di `src/app.css`; preferensi tema disimpan di
  `localStorage` (`gop.theme`) dan preferensi redaksi di `gop.report.redact`.
- Browser preview menampilkan state `Unavailable` yang jelas untuk semua data OS.
