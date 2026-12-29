# P01 — Memasang kunci lisensi baru

Dikerjakan sekali, sebelum aplikasi dibagikan ke orang lain. Pemilik membuat kuncinya di laptop dengan `tools/lisensi/BUAT_KUNCI_BARU.html`
(Edge atau Chrome), menyimpan berkas kunci privat di flashdisk, lalu mengirim **kunci publik** (43 huruf) ke sesi Claude.
Bila kunci baru sudah dibuat untuk repo Drill Hole, pakai kunci publik yang sama; satu kunci cukup untuk kedua aplikasi.

Tugas Claude:
1. Jangan membuat kunci sendiri. Jangan meminta atau menerima kunci privat.
2. Jalankan `python tools/pasang_kunci_publik.py --kunci-publik=<kunci publik>` (mengubah versi installer, native, dan halaman pembuat lisensi).
3. Pastikan ketiga berkas memuat kunci yang sama (`cargo test -p bm-core --test lisensi_paritas` memeriksanya). Kasus uji lisensi lain memakai
   kunci uji tersendiri, jadi tidak terpengaruh penggantian ini.
4. Naikkan versi di `package.json` dan `blockmodel-rs/bm-app/Cargo.toml`, jalankan `python web-src/build.py`, `tools/uji/uji_regresi_bm.py`,
   `tools/uji/uji_token_backend.py --app bm`, dan `tools/uji/uji_regresi_bm_native.py --cepat`.
5. Buat pull request, lalu tunggu persetujuan pemilik.

**Lulus bila:** installer dan exe native baru menerima lisensi dari kunci baru di laptop pemilik.
