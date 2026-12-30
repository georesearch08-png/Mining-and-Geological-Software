# Aturan repo GC-Ex Drill Hole (untuk setiap sesi Claude)

Pemilik seorang geolog, bukan programmer. Jawab dalam **Bahasa Indonesia**, singkat, jelaskan sebab dan akibatnya.
Aktifkan skill `karpathy-guidelines` dan `effective-and-efficient` di awal sesi.

**Baca dulu:** `spesifikasi/05_PEKERJAAN_TERTUNDA.md`, lalu spesifikasi yang menyangkut tugas. Perbarui berkas itu bila sebuah butir
selesai atau ditinggalkan.

## Angka
- Acuan kebenaran hitungan block model adalah **laporan Surpac**, bukan kode lama dan bukan dugaan. Bila belum ada laporan Surpac,
  tulis "belum terbukti", jangan "sama dengan Surpac".
- Semua rumus dan nilai bawaan ada di `spesifikasi/02_HITUNGAN.md`. Mengubah salah satunya memerlukan persetujuan pemilik, dan
  dokumennya ikut diubah di commit yang sama.
- Setiap laporan menyebut cara hitung yang dipakai (pusat sub-blok, partial percentage, atau proporsi).

## Uji
- Setiap perbaikan bug menambah kasus yang **GAGAL di versi lama dan LULUS di versi baru**; laporkan keduanya.
- Setiap fitur baru menambah kasus. Jangan melemahkan atau melewati kasus yang gagal.
- Data uji selalu sintetis. Data proyek nyata, nama perusahaan, Hole ID, dan koordinat nyata tidak pernah masuk repo.
- Sebelum menyatakan selesai, jalankan:
  - `python web-src-dh/build_dh.py` (hasil `app-dh/index.html` ikut di-commit)
  - `python tools/uji/uji_regresi_dh.py`
  - `python backend/ci_test.py`
  - `python uji_emas/permukaan/uji_permukaan_app.py app-dh/index.html --ketat`
  - `python uji_emas/desurvey/uji_desurvey_app.py app-dh/index.html`
- Uji lambat dijalankan paralel, port acak.
- Pemilik sering bekerja dari HP. Bila pemilik menyebut "kerjakan P08", buka berkas berawalan itu di `prompt/` dan kerjakan isinya.

## Versi, push, rilis
- Versi ada di `builder-dh.json` › `extraMetadata.version`. Naikkan **sebelum** build, dan hanya bila isi installer berubah
  (`app-dh/`, `electron/`, `backend/`, `legal*`, data latihan yang dikemas).
- Kerja di cabang sendiri lalu pull request. Push ke `main` hanya atas permintaan pemilik, sesudah `git fetch` dan memastikan tidak ada
  build yang berjalan. Jangan memakai `[skip ci]`.
- Commit yang mengubah `.github/workflows/*` tidak bisa menjadi titik tag Release baru (GitHub menolak, HTTP 403). Susulkan commit lain.
- Release terkunci begitu terbit (immutable, sejak 30 Des 2026): berkasnya tidak bisa ditambah atau diganti. Rilis yang gagal berarti nomor versi baru.
- Aplikasi luring: tanpa pembaruan otomatis dan tanpa panggilan ke internet.

## Keamanan
- Kunci **privat** lisensi tidak pernah masuk repo, Release, atau obrolan. Repo hanya memuat kunci publik di `electron/license.js`.
- Backend hanya menerima permintaan dengan header `X-GCEX-Token`; panggilan dari proses utama Electron wajib lewat `backendFetch`.

## Antarmuka
- Satu node Project Tree = satu fungsi. Setiap ekspor memunculkan jendela simpan.
- Keputusan antarmuka lengkap: `rujukan/KEPUTUSAN_BERLAKU.md`.
