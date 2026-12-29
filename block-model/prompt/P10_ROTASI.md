# P10 — Block model berotasi

Perlu `uji_b.mdl` yang disimpan Surpac dan catatan Bearing bawaan.

```
Bandingkan header uji_b.mdl (berotasi) dengan uji_a.mdl (tidak berotasi). Temukan tempat sudut dan titik asal disimpan, dan buktikan dengan
memutar centroid lalu mencocokkannya dengan B_centroid.csv (toleransi 1 mm).
Setelah terbukti: baca rotasi bearing di installer dan native, pakai di tampilan, flitch, dan Reporting, lalu tulis kembali saat ekspor .mdl. Dip dan
plunge tetap ditolak dengan pesan jelas. Sub-blok diuji pada sumbu blok yang sudah diputar.
Tetapkan arti "tidak diputar" sesuai Bearing bawaan yang saya catat (web-src/bmrot.js sekarang menganggap 90 = tidak diputar).
As-Mined untuk model berotasi: usulkan caranya dulu, jangan langsung dikerjakan.
```

**Lulus bila:** uji B (L1-L4) sama dengan Surpac, dan ekspor berotasi terbuka benar di Surpac.
