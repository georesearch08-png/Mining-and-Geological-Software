# P03 — Komposit, statistik, variogram, fitting (jalur B)

```
Baca spesifikasi/02_HITUNGAN.md bagian 3–5.

1. Tulis inti/komposit dengan DUA cara yang berbeda (analisis dan estimasi). Jangan disatukan.
2. Tulis inti/stat, inti/variogram, inti/fitting sesuai tabel parameter.
3. Uji paritas: masukan dan harapan di kode_acuan/backend/tests/data/geostat_js.json (1.658 komposit, 36 arah, omni, downhole, model).
   Bila tidak sama, cari baris rumus penyebabnya di kode_acuan; jangan melonggarkan toleransi.
4. Layar Geostatistik: statistik, histogram, probability plot, variogram arah, kipas, fitting manual dan otomatis.
```

**Lulus bila:** semua γ, jumlah pasangan, dan parameter model sama dengan geostat_js.json (toleransi relatif 1e-9), dan uji komposit buatan tangan lulus.
