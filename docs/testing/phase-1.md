# Verifikasi Phase 1 — Project Foundation

- Tanggal: 2026-12-30
- Mesin: CachyOS (kernel 7.3.9), x86_64, 8 core, 15 GiB RAM, sesi Wayland (`wayland-1`) + XWayland
- Toolchain: Rust 1.100.1 (stable), cargo 1.100.1, Bun 1.4.5, Tauri CLI 2.13.1
- `rsvg-convert` (librsvg) tersedia untuk konversi ikon
- Catatan: komponen `clippy` belum terpasang di toolchain; dipasang dengan
  `rustup component add clippy` (clippy 0.1.100) sebelum menjalankan gate Rust.

Semua command dijalankan dari root repository kecuali disebutkan lain, dengan
`PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"`.

## Hasil quality gate

| # | Command                                                    | Hasil  | Bukti ringkas                                                                                       |
| - | ---------------------------------------------------------- | ------ | --------------------------------------------------------------------------------------------------- |
| 1 | `cargo fmt --all -- --check`                               | PASS   | tanpa diff                                                                                          |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings`    | PASS   | `Finished dev profile` tanpa warning                                                                |
| 3 | `cargo test --workspace`                                   | PASS   | 9 passed, 0 failed: `gop-common` 7, `gop-core` 2, `gop-desktop` 0; doctest 0                              |
| 4 | `cd apps/desktop && bun run format:check`                  | PASS   | `All matched files use Prettier code style!`                                                        |
| 5 | `cd apps/desktop && bun run lint`                          | PASS   | ESLint 10 selesai tanpa error                                                                       |
| 6 | `cd apps/desktop && bun run check`                         | PASS   | `svelte-check found 0 errors and 0 warnings`                                                        |
| 7 | `cd apps/desktop && bun run build`                         | PASS   | Vite 8.4.6: 4891 modules, JS 103.22 kB (gzip 35.04), CSS 28.60 kB (gzip 5.85), HTML 0.46 kB          |
| 8 | `cd apps/desktop && bun run tauri build --no-bundle`       | PASS   | `Finished release profile ... in 13m 00s`; binary `target/release/gop-desktop` (3.5 MB)              |
| 9 | `timeout 6s ./target/release/gop-desktop` (smoke test)     | PASS   | exit code 124 (proses tetap hidup sampai timeout), tidak ada output error di stderr                   |

### Perbaikan yang dilakukan saat verifikasi

- Cargo 1.100 memperingatkan unused dependency. `gop-core` tidak jadi bergantung pada `gop-common`
  di Phase 1, dan entri `gop-common` dihapus dari `[workspace.dependencies]` sampai ada pemakaian.
- TypeScript 7.1.2 + `svelte-check` membutuhkan `@sveltejs/ts-content-mapper` yang gagal saat
  diuji, sementara `typescript-eslint@8.79` mensyaratkan TypeScript `<6.1.0`. TypeScript di-pin ke
  `~6.0.0`; konfigurasi TS7 content-mapper dibatalkan.
- `@lucide/svelte@1.97.0` yang terpasang punya layout `dist/` yang tidak sesuai `exports`
  (`dist/lucide-svelte.js` tidak ada). Di-pin ke `1.96.0` yang valid dan lolos type-check.
- `{@const}` deprecated di mode runes Svelte 5; diganti komponen `NavItemButton.svelte` dan
  `SafetyCard.svelte`.
- Tipe ikon memakai `LucideIcon` dari `@lucide/svelte` (bukan `Component<IconProps>`).

### Cek visual frontend (browser preview)

- `bun run preview -- --port 4173` (HTTP 200), lalu screenshot dengan Firefox headless
  (`MOZ_HEADLESS=1 firefox --headless --screenshot … --window-size=1440,1000`) di
  `/tmp/opencode/gop-light.png` — berhasil, exit 0.
- Terverifikasi secara visual (light theme, 1440×1000): sidebar 8 grup / daftar item lengkap,
  topbar dengan pill “Phase 1 · Foundation” dan tombol tema, hero, 4 stat tile, kartu
  “Rust core bridge” menampilkan state **Unavailable** + pesan browser preview + tombol retry
  (tidak ada data palsu), checklist fondasi 4/5, “Not in this build”, roadmap, dan kartu safety.
  Tidak ada error render atau layout rusak.
- Yang belum: state **Connected** di dalam webview Tauri, tema gelap, dan layout mobile
  off-canvas.

## Yang belum diverifikasi otomatis (perlu cek manual)

1. Tampilan aktual di window Tauri untuk tema gelap, dan transisi sidebar off-canvas pada ukuran
   sempit.
2. `get_app_info` di runtime Tauri: kartu “Rust core bridge” harus menampilkan status
   **Connected** dengan Product `GOP`, Version `0.1.0`, Phase `Phase 1 — Project Foundation`.
   Di browser preview (`bun run dev`) kartu ini harus menampilkan **Unavailable** dengan tombol
   retry, bukan data palsu (sudah terlihat di screenshot).
3. Interaksi: klik semua item sidebar (harus membuka halaman stub yang sesuai), tombol
   “Back to Dashboard”, toggle tema (dan persistensi setelah reload).
4. `bun run tauri dev` (mode pengembangan dengan HMR) belum dijalankan; yang diuji adalah build
   release.
5. Bundling installer (`bun run tauri build` tanpa `--no-bundle`) belum dijalankan.
6. Windows dan macOS belum diuji.

## Keterbatasan yang diketahui

- Hanya Linux x86_64 yang diverifikasi; target lain belum punya adapter maupun build.
- Phase 1 sengaja tidak menyertakan fitur hardware, storage, driver, SQLite, jaringan, elevasi,
  atau bundle installer.
- Semua halaman selain Dashboard adalah stub navigasi yang menyatakan fase roadmap-nya.
- Smoke test hanya membuktikan proses start tanpa error dan tetap hidup 6 detik.
- Cek visual dilakukan di Firefox headless terhadap browser preview, bukan di webview Tauri;
  state Connected, tema gelap, dan layout mobile tetap perlu dicek manual di aplikasi asli.
