# GOP — Compatibility Matrix

Build: v0.1.0 (2026-12-30). Status di bawah menyatakan dukungan **aktual** di kode dan verifikasi
yang benar-benar dijalankan, bukan target PRD.

## Sistem operasi & arsitektur

| OS | Arsitektur | Status | Catatan |
| --- | --- | --- | --- |
| Linux | x86_64 | ✅ Didukung & diuji | Satu-satunya target build/verifikasi (CachyOS, kernel 7.3.9) |
| Linux | aarch64 | ⚠️ Belum diuji | Adapter Linux memakai `/proc` dan `/sys`; tidak ada build/test di mesin ARM |
| Windows | x86_64/aarch64 | ❌ `Unsupported` | Adapter OS belum ada; UI/command mengembalikan status unsupported |
| macOS | x86_64/aarch64 | ❌ `Unsupported` | Adapter OS belum ada; tidak ada build target |

## Fitur per platform

| Fitur | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Deteksi OS/kernel/arsitektur/permission | ✅ | `Unsupported` | `Unsupported` |
| Inventory CPU/GPU/RAM/storage/network/motherboard/peripheral | ✅ (semua dari `/proc`, `/sys`, utilitas lokal) | `Unsupported` | `Unsupported` |
| Performance monitor live | ✅ | `Unsupported` | `Unsupported` |
| Storage analyzer + duplicate SHA-256 | ✅ | ⚠️ Path/scan kode generik tetapi tidak diuji | ⚠️ Tidak diuji |
| Cleanup wizard (`~/.cache`, Trash) | ✅ | `Unsupported` (path Trash berbeda) | `Unsupported` |
| Test Lab (keyboard/display/audio/mic/webcam) | ✅ | ⚠️ Web API berbasis browser; tidak diuji | ⚠️ Tidak diuji |
| Driver scan | ✅ PCI/USB via `/sys` + `lspci` | `Unsupported` | `Unsupported` |
| Katalog driver online & instalasi | `Unavailable` (belum dikonfigurasi) | `Unavailable` | `Unavailable` |
| App Manager | ✅ pacman/flatpak/snap | `Unavailable` | `Unavailable` |
| Network Lab (ping/trace/resolve) | ✅ | `Unsupported` | `Unsupported` |
| Fix Center / Assistant / Rescue | ✅ | `Unsupported` | `Unsupported` |
| Security audit (firewall, update, service, LUKS, SSH, MAC, Secure Boot, clamav) | ✅ (sebagian butuh tool/izin) | `Unsupported` | `Unsupported` |
| Reports HTML/JSON + redaksi | ✅ | ✅ (path memakai `HOME`) | ✅ |
| Plugin manifest | ⚠️ Dibaca, semua disabled | ⚠️ Sama | ⚠️ Sama |
| Update check | `Unavailable` | `Unavailable` | `Unavailable` |
| Aktivasi Windows/Office (MAS: Online KMS/HWID/Ohook/TSforge) | `Unsupported` (perintah tetap bisa disalin) | ⚠️ Implemented, belum diuji di build Windows (butuh PowerShell 5+, internet, UAC) | `Unsupported` |
| Portable launcher | ✅ script referensi Linux | `Unsupported` | `Unsupported` |
| Universal Setup bootstrapper | ✅ script referensi Linux | `Unsupported` | `Unsupported` |
| Bundling installer | ✅ `.deb` (1.82 MiB) + AppImage (109.40 MiB, via `scripts/build-appimage.sh`) teruji | ❌ | ❌ |

## Prasyarat tool/izin Linux

| Fitur | Tool/izin | Jika tidak tersedia |
| --- | --- | --- |
| Driver scan | `/sys/bus/pci`, `/sys/bus/usb`, opsional `lspci` | Nama device fallback ke ID; `Unavailable` jika sysfs kosong |
| Security audit | `ufw`/`firewall-cmd`/`nft`, `pacman`, `systemctl`, `lsblk`, `mokutil`, `clamscan` | Check terkait `Unavailable`/`Permission Required` |
| Network Lab | `ping`, `tracepath`/`traceroute`, `getent`, `timeout` | `Unavailable` dengan pesan jelas |
| App Manager | `pacman`, `flatpak`, `snap` | Sumber ditandai tidak tersedia |
| Rescue Center | `systemctl`, `journalctl`, `timeshift`/`snapper`/`btrfs`/`pacman` | Daftar tool menandai tidak terpasang |
| SMART/SMBIOS/beberapa sensor | Izin root/ketersediaan kernel | `Permission Required`/`Unavailable` — tidak dikarang |
| Report generation | `HOME` atau `GOP_DATA_DIR` | Error `Unavailable` |
| Universal Setup | `python3`, `openssl`, akses tulis ke `~/.local/opt/gop` | Exit dengan kode error sesuai (2/3/4/5/6) |

## Verifikasi

Lihat [`docs/testing/phase-2-17.md`](./testing/phase-2-17.md). Hanya Linux x86_64 yang diuji.
