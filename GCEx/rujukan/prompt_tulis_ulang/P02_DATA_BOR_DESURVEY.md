# P02 — Data bor dan jejak lubang (jalur B)

```
Baca spesifikasi/02_HITUNGAN.md bagian 1–2 dan 04 bagian 3.

1. Impor collar, survey, assay, geologi (CSV, Excel). Pengenalan kolom otomatis, bisa dipetakan ulang, pilihan diingat.
2. Pemeriksaan: lubang tanpa collar, interval tumpang tindih atau terbalik, kedalaman melebihi lubang, dip bertanda positif, koordinat X/Y tertukar.
   Tampilkan daftar masalah; jangan memperbaiki diam-diam.
3. inti/desurvey: cara tangen dan minimum curvature. Bawaan tangen sampai uji D di Surpac selesai.
4. Tampilkan jejak lubang dan kadar di 3D. Simpan dan buka proyek.
Tulis uji dulu dari uji_emas/desurvey/jawaban_desurvey.json untuk kedua cara, dan dari uji 1–4 di kode_acuan/tools/uji/uji_regresi_dh.py.
```

**Lulus bila:** `uji_desurvey_app.py` lulus untuk `tangen` (setelan bawaan) dan untuk `minimum` setelah pilihan itu diaktifkan; proyek yang dibuka ulang identik.
