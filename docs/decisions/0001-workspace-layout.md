# ADR 0001 — Workspace layout & toolchain Phase 1

- Status: Accepted (Phase 1)
- Tanggal: 2026-12-30
- Acuan PRD: §3, §17 Phase 1, Lampiran A

## Konteks

PRD v1.6 Lampiran A menyarankan struktur `apps/desktop` (Tauri + Svelte), `crates/gop-*`,
`backend/api`, `docs/`. Phase 1 hanya boleh membuat fondasi: workspace, Rust core minimal, Tauri 2 +
Svelte/TypeScript, konfigurasi build, lint/format, dan halaman shell sederhana — tanpa fitur
hardware.

Lingkungan kerja tidak memiliki `node`/`npm`, hanya Bun `1.4.5`, Rust `1.100.1`, dan Tauri CLI
tersedia sebagai modul Node global maupun paket dev lokal.

## Keputusan

1. **Monorepo di root** dengan Cargo workspace berisi:
   - `crates/gop-common` — status & error bersama (dipakai sebagai fondasi tipe).
   - `crates/gop-core` — orkestrasi, saat ini hanya `AppInfo`.
   - `apps/desktop/src-tauri` — package `gop-desktop` (lib + bin) yang menjadi anggota workspace.
2. **Crate fase berikutnya belum dibuat.** `gop-platform`, `gop-hardware`, `gop-storage`,
   `gop-drivers`, `gop-security`, dan `backend/api` baru dibuat ketika fasenya dimulai, agar tidak
   ada crate kosong tanpa test. Batas tanggung jawabnya sudah dicatat di
   `docs/architecture/overview.md`.
3. **Frontend di `apps/desktop`** memakai Svelte 5 (runes) + TypeScript + Vite + Tailwind CSS v4
   (`@tailwindcss/vite`), tanpa router eksternal (navigasi state) dan tanpa plugin Tauri tambahan.
4. **Bun sebagai package manager** frontend (`bun.lock` disimpan); script `tauri` memakai
   `@tauri-apps/cli` lokal.
5. **Versi yang di-pin karena masalah nyata:**
   - `typescript@~6.0.0`: `typescript-eslint@8.79` mensyaratkan TypeScript `<6.1.0`; TypeScript 7
     dengan `svelte-check` membutuhkan `@sveltejs/ts-content-mapper` yang gagal saat diuji.
   - `@lucide/svelte@1.96.0`: versi `1.97.0` yang terbit punya layout `dist/` tidak cocok dengan
     field `exports` (file yang dirujuk tidak ada). Versi `1.96.0` berfungsi dan lolos type-check.
6. **Profile release** memakai `lto = true`, `opt-level = "s"`, `codegen-units = 1`,
   `panic = "abort"`, `strip = true` mengikuti rekomendasi umum Tauri untuk ukuran binary.
7. **Ikon** dibuat dari `apps/desktop/src-tauri/icons/source.svg`, dikonversi ke PNG 1024 lalu
   diproses `tauri icon`. Folder `android/` dan `ios/` hasil generator dihapus karena Phase 1
   hanya menargetkan desktop.

## Alternatif yang ditolak

- **Membuat semua crate PRD sekarang** — banyak crate kosong tanpa test; melanggar semangat
  “jangan diam-diam mengambil pekerjaan fase berikutnya”.
- **Menunggu `node` terpasang lalu memakai npm** — tidak perlu; Bun tersedia dan menghasilkan
  lockfile yang dapat direproduksi.
- **Pin TypeScript 7 + content mapper** — gagal saat verifikasi; menurunkan ke TS 6 stabil untuk
  ekosistem ESLint/Svelte saat ini.
- **Router (SvelteKit/kit-router) di Phase 1** — menambah dependensi tanpa kebutuhan; state
  sederhana cukup untuk shell.

## Konsekuensi

- `cargo test --workspace` ikut mengompilasi `gop-desktop`; build release Tauri pertama memakan
  waktu (13 menit di mesin verifikasi) karena kompilasi WebKit/Tauri + LTO.
- `gop-core` belum memakai `gop-common`; dependency tidak ditambahkan sampai ada pemakaian nyata.
- Bun wajib ada di `PATH` saat `tauri dev`/`tauri build` karena `beforeDevCommand`/
  `beforeBuildCommand` memanggil `bun run …`.
- Windows dan macOS belum diuji; seluruh verifikasi dilakukan di Linux x86_64.

## Update — Phase 6–17 (2026-12-30)

Keputusan awal poin 2 ("crate fase berikutnya belum dibuat") sudah dilampaui:

- `gop-platform` dan `gop-hardware` sekarang ada dan teruji (adapter Linux + inventory hardware).
- `gop-storage`, `gop-drivers`, dan `gop-security` **tidak** dibuat sebagai crate terpisah. Fitur
  tersebut diimplementasikan sebagai modul di `gop-core` (`storage`, `drivers`, `security`,
  `maintenance`, `paths`, `sysutil`); direktori crate kosongnya sudah dihapus. Alasan: berbagi
  helper/timeout, status, dan data hardware yang sama tanpa boilerplate tambahan — detail di
  [ADR 0003](./0003-local-modules-and-distribution.md).
- `backend/api` tetap belum dibuat; aplikasi lokal-only dan fitur online berstatus jujur
  `Unavailable`.
- Launcher portable dan bootstrapper Universal Setup berupa script referensi Linux di `scripts/`,
  bukan crate/binary terkompilasi.
- Workspace final berisi 5 crate: `gop-common`, `gop-core`, `gop-platform`, `gop-hardware`,
  `gop-desktop`.
