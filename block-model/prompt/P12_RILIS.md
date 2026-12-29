# P12 — Rilis

```
Siapkan rilis. Periksa dan laporkan sebelum push:
1. git fetch; tidak ada build yang berjalan; versi di package.json (dan Cargo.toml bila native berubah) lebih tinggi dari Release terakhir bertanda bm-v.
2. app/index.html = hasil build; semua uji lulus; uji_permukaan_app.py --ketat lulus.
3. Tidak ada kunci privat, data nyata, nama perusahaan, atau koordinat nyata di repo dan di installer.
4. Catatan rilis menyebut setiap perubahan ANGKA: sebelum, sesudah, dan sebabnya.
Tunggu persetujuan saya, lalu push ke main dan pantau sampai Release terbit. Beri saya daftar periksa uji pasang di Windows.
```

**Lulus bila:** installer dan exe native dari Release terbuka di laptop Anda, lisensi aktif, data latihan terbuka, dan satu laporan sama dengan
sebelum rilis.
