# Aturan repo GC-Ex Block Model (untuk setiap sesi Claude)

**Letak:** aplikasi ini tinggal di folder `block-model/` pada repo yang juga memuat aplikasi lain. Semua jalur dan perintah di dokumen folder ini
dihitung dari `block-model/` (`cd block-model` dulu). Ubah hanya folder ini dan `.github/workflows/build-bm.yml`; folder aplikasi lain jangan disentuh.
Release aplikasi ini bertanda `bm-v<versi>`; build hanya berjalan bila isi folder ini berubah.

Pemilik seorang geolog, bukan programmer. Jawab dalam **Bahasa Indonesia**, singkat, jelaskan sebab dan akibatnya.
Aktifkan skill `karpathy-guidelines` dan `effective-and-efficient` di awal sesi.

**Baca dulu:** `spesifikasi/05_PEKERJAAN_TERTUNDA.md`, lalu spesifikasi yang menyangkut tugas. Perbarui berkas itu bila sebuah butir
selesai atau ditinggalkan.

## Dua versi, satu aturan hitung
- **Installer**: `web-src/` → `app/index.html` (JavaScript) + `backend/` (Python) + `electron/`.
- **Native**: `blockmodel-rs/` (Rust, satu exe portabel).
- Perubahan aturan hitung dikerjakan di **ketiganya** (JavaScript, Python, Rust) dalam satu pull request, atau tidak sama sekali.
- `blockmodel-rs/acuan_html/` adalah salinan beku versi HTML 0.24.127 untuk kunci jawaban native. Jangan disunting. Bila aturan hitung
  sengaja berubah, catat bedanya di `blockmodel-rs/MIGRASI.md` dan perbarui kunci jawabannya di commit yang sama, dengan alasannya.

## Angka
- Acuan kebenaran hitungan block model adalah **laporan Surpac**, bukan kode lama dan bukan dugaan. Bila belum ada laporan Surpac,
  tulis "belum terbukti", jangan "sama dengan Surpac".
- Semua rumus dan nilai bawaan ada di `spesifikasi/02_HITUNGAN.md`. Mengubah salah satunya memerlukan persetujuan pemilik, dan
  dokumennya ikut diubah di commit yang sama.
- Setiap laporan menyebut cara hitung yang dipakai (pusat sub-blok, partial percentage, proporsi, atau presisi).

## Uji
- Setiap perbaikan bug menambah kasus yang **GAGAL di versi lama dan LULUS di versi baru**; laporkan keduanya.
- Setiap fitur baru menambah kasus. Jangan melemahkan atau melewati kasus yang gagal.
- Data uji selalu sintetis. Data proyek nyata, nama perusahaan, Hole ID, dan koordinat nyata tidak pernah masuk repo.
- Sebelum menyatakan selesai, jalankan:
  - `python web-src/build.py` (hasil `app/index.html` ikut di-commit)
  - `python tools/uji/uji_regresi_bm.py`
  - `python backend/ci_test.py`
  - `python uji_emas/permukaan/uji_permukaan_app.py app/index.html` (tambahkan `--ketat` setelah P08 selesai)
  - uji di `tools/uji/` yang menyangkut bagian yang diubah
  - bila `blockmodel-rs/` berubah: `python tools/uji/uji_regresi_bm_native.py`
- Uji lambat dijalankan paralel, port acak.
- Pemilik sering bekerja dari HP. Bila pemilik menyebut "kerjakan P08 Block Model", buka berkas berawalan itu di `prompt/` dan kerjakan isinya.

## Versi, push, rilis
- Versi installer di `package.json`; versi native di `blockmodel-rs/bm-app/Cargo.toml`. Naikkan **sebelum** build, dan hanya yang isinya
  berubah.
- Kerja di cabang sendiri lalu pull request. Push ke `main` hanya atas permintaan pemilik, sesudah `git fetch` dan memastikan tidak ada
  build yang berjalan. Jangan memakai `[skip ci]`.
- Commit yang mengubah `.github/workflows/*` tidak bisa menjadi titik tag Release baru (GitHub menolak, HTTP 403). Susulkan commit lain.
- Aplikasi luring: tanpa pembaruan otomatis dan tanpa panggilan ke internet.

## Keamanan
- Kunci **privat** lisensi tidak pernah masuk repo, Release, atau obrolan. Repo hanya memuat kunci publik (`electron/license.js`,
  `blockmodel-rs/bm-core/src/lisensi.rs`, `tools/lisensi/GCEx_Pembuat_Lisensi.html`); ketiganya diganti bersama lewat `tools/pasang_kunci_publik.py`.
- Backend hanya menerima permintaan dengan header `X-GCEX-Token`; panggilan dari proses utama Electron wajib lewat `backendFetch`.

## Antarmuka
- Satu node Project Tree = satu fungsi. Setiap ekspor memunculkan jendela simpan.
- Keputusan antarmuka lengkap: `rujukan/KEPUTUSAN_BERLAKU.md`.
