# Aturan Ore Works (folder `ore-works/` di repo gabungan Mining-and-Geological-Software)

Repo ini memuat beberapa aplikasi (Ore Works, GC-Ex, ...). Aturan di berkas ini berlaku untuk folder `ore-works/`;
semua jalur di bawah relatif terhadap `ore-works/`. Jangan mengubah folder aplikasi lain dari pekerjaan Ore Works.

Sesi baru: baca berurutan `MULAI_DI_SINI.md` → berkas ini → `oreworks-rs/SERAH_TERIMA.md` → `oreworks-rs/MIGRASI.md`
→ `oreworks-rs/README.md`. Jawab dalam Bahasa Indonesia.

## Isi repo
- **Ore Works native** (`oreworks-rs/`, Rust + egui 0.38 + wgpu). Arah pengembangan utama. Versi = `oreworks-rs/Cargo.toml`.
  egui di-*vendor* di `oreworks-rs/vendor/egui` dengan tambalan Ore Works (`vendor/egui/PATCH-OREWORKS.md`); jangan
  ganti ke egui crates.io tanpa memindahkan tambalannya.
- **Ore Works HTML/Electron** (`app-ow/index.html`, satu berkas three.js) = **acuan perilaku**. Port JS → Rust dengan
  semantik sama. Versi = `builder-ow.json` `extraMetadata.version`; cap di HTML disamakan dengan
  `python web-src-ow/cap_versi_ow.py`. `electron/` = jendela, syarat penggunaan, gerbang lisensi (kunci publik saja).
- Dokumen & data latihan fiktif: `docs/tutorial-ow/` (tutorial PDF, Tentang Ore Works, Tentang Studio Analisis + skrip
  pembangunnya, `data/`). Syarat & lisensi: `legal/`, `legal-ow/`. Alat penerbit lisensi (tanpa kunci privat): `tools/lisensi/`.

## Data & keamanan
- Data contoh **selalu fiktif**: tanpa nama perusahaan, Hole ID, atau koordinat proyek nyata. Project nyata pemilik
  (`.owproj`) tidak pernah masuk repo.
- **Kunci privat lisensi TIDAK PERNAH masuk repo / Release** (`.gitignore` menolak `*KUNCI_PRIVAT*`).

## Uji (wajib)
- Native: `python tools/uji/uji_regresi_ow_native.py` (versi, runtime C statis, berkas paket, setiap `cargo test`;
  `--cepat` melewati cargo test). HTML: `python tools/uji/uji_regresi_ow.py` (Playwright/Chromium, data sintetis).
- **Setiap perbaikan bug** menambah uji yang GAGAL di kode lama dan LULUS di kode baru (laporkan keduanya).
  **Setiap fitur baru** menambah uji. Jangan melemahkan / melewati uji yang gagal: perbaiki aplikasinya.
- Bangun / uji lokal native: `cd oreworks-rs && nice cargo test --release` dan `nice cargo build --release`.

## Versi, push, Release
- Push ke `main` hanya atas permintaan pemilik. Sebelum push: `git fetch`, `git pull --rebase`, `gh run list --limit 5`.
  Sesi lain (mis. GC-Ex) ikut push ke repo yang sama: bila build CI sesi lain masih berjalan, jangan push tanpa konfirmasi pemilik. `[lompat]` di pesan commit membatalkan
  build lama (hanya untuk build milik sesi sendiri). Jangan memakai `[skip ci]`.
- Naikkan versi hanya untuk aplikasi yang isinya berubah (native: `Cargo.toml` + `Cargo.lock` + baris 1
  `oreworks-rs/README.md`; HTML: `builder-ow.json` + cap HTML). Perubahan dokumen / CI saja tidak menaikkan versi.
- CI `.github/workflows/ore-works.yml` (di akar repo, hanya jalan bila `ore-works/` berubah): uji → bangun → Release `ore-works-v<versi native>` berisi
  `Ore-Works-Native-Portabel-<v>.zip` + `Ore-Works-Setup-<v>.exe`. Commit yang mengubah `.github/workflows/*` bisa
  ditolak GITHUB_TOKEN saat membuat tag Release BARU (HTTP 403): susulkan satu commit dokumen sesudahnya.
- Tidak ada berkas biner hasil build (exe, zip, mp4) di repo; PDF dokumen boleh di-commit.
- Aplikasi offline: tanpa auto-update / pemeriksaan pembaruan online.
