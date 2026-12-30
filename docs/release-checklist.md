# GOP v0.1.0 — Release Checklist (Phase 17)

Diisi jujur berdasarkan verifikasi yang benar-benar dijalankan pada 2026-12-30 (Linux x86_64,
CachyOS, kernel 7.3.9). Item yang belum memungkinkan tetap tidak dicentang.

## Kode & kualitas

- [x] `cargo fmt --all -- --check` PASS
- [x] `cargo clippy --workspace --all-targets -- -D warnings` PASS
- [x] `cargo test --workspace` PASS (48 test: common 7, core 21, platform 10, hardware 10)
- [x] `bun run format:check` PASS
- [x] `bun run lint` PASS (ESLint 0 error)
- [x] `bun run check` PASS (svelte-check 0 error, 0 warning)
- [x] `bun run build` PASS (Vite production build)
- [x] `bun run tauri build --no-bundle` PASS (lihat testing evidence)
- [x] `bun run tauri build --bundles deb` PASS — `GOP_0.1.0_amd64.deb` (1.82 MiB), binary di dalamnya diuji start
- [x] `scripts/build-appimage.sh` PASS — `GOP_0.1.0_amd64.AppImage` (109.40 MiB), smoke test direct & extract-and-run
- [x] Smoke test binary release: proses start dan tetap hidup, tanpa error stderr
- [x] Cek visual browser preview via Firefox headless screenshot
- [x] Cek visual window Tauri native via `grim` — data OS/hardware/perf live + IPC terbukti

## Keamanan & privasi

- [x] Capability Tauri minimal (`core:default`); tidak ada plugin fs/shell/http/process/dialog
- [x] Semua command ada di allowlist eksplisit `tauri::generate_handler!` (22 command)
- [x] Input host/trace tervalidasi; argumen tanpa shell; timeout diterapkan
- [x] Cleanup butuh `confirm=true`, validasi canonical path, tolak `/`
- [x] Report default redaksi identifier sensitif
- [x] Tidak ada secret/API key/private signing key di repo
- [x] `.gitignore` menutup `.env*`, build output, target
- [ ] Security review eksternal independen — belum dilakukan (hanya self-review internal)
- [ ] Package signing rilis (minisign/GPG untuk artefak, AppImage & manifest) — belum ada kunci rilis

## Dokumentasi

- [x] README (status, stack, build, fitur, batasan)
- [x] `docs/architecture/overview.md`
- [x] ADR 0001–0003
- [x] `docs/compatibility.md`
- [x] `CHANGELOG.md`
- [x] `docs/testing/phase-1.md`, `docs/testing/phase-2-17.md`
- [x] Release checklist (dokumen ini)

## Distribusi

- [x] Binary release `target/release/gop-desktop` (no-bundle)
- [x] Portable launcher Linux + uji lokal
- [x] Universal Setup bootstrapper Linux + uji lokal (signature, checksum, install, uninstall)
- [x] Bundling installer `.deb` — terbangun & isinya diuji (install `dpkg -i` tidak dijalankan)
- [x] Bundling AppImage via `scripts/build-appimage.sh` — terbangun & smoke test PASS (belum ditandatangani)
- [ ] Build Windows/macOS — adapter OS belum ada
- [ ] Manifest rilis bertanda tangan + hosting/CDN — belum ada

## QA lintas platform

- [x] Linux x86_64: build, test, smoke test, visual browser preview, visual native window
- [ ] Linux aarch64: belum diuji
- [ ] Windows x86_64/aarch64: belum ada adapter/build
- [ ] macOS x86_64/aarch64: belum ada adapter/build
- [ ] Accessibility audit formal (keyboard nav, screen reader, contrast) — belum dilakukan
- [ ] Performance benchmark formal (Mem/CPU usage) — belum diukur selain poll 2 detik

## Keputusan rilis

Build ini layak disebut **v0.1.0 local-first Linux reference build**, bukan rilis produksi
lintas platform. Fitur online (driver catalog/install, update, license) secara sengaja
`Unavailable` sampai backend dan manifest bertanda tangan tersedia.
