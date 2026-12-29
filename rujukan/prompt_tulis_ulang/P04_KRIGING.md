# P04 — Kriging dan Model Estimation (jalur B)

```
Baca spesifikasi/02_HITUNGAN.md bagian 6–9.

1. inti/kriging: kovarians, diskretisasi, pencarian elipsoid dengan batas per lubang, sistem OK, KV/SoR/KE. Perhatikan nugget dan 1e-9 di sisi kanan.
2. Uji paritas dengan kode_acuan/backend/tests/data/krige_js.json (1.000 blok), plus invarian di test_krige.py: medan tetap, nilai di titik data,
   jumlah bobot 1, batas sampel.
3. Model Estimation per domain: pass, top-cut, soft / hard, prioritas domain, batas pengaruh, estimasi inkremental. Hitung di Web Worker, bisa dibatalkan.
4. Parameter dari log Surpac dan orientasi ZXY LRL. Uji: vektor sumbu saling tegak lurus, dan tiga orientasi hitungan tangan.
5. Klasifikasi dan waste.
```

**Lulus bila:** kadar, KV, SoR, KE, pass, dan jumlah sampel semua blok sama; hasil inkremental = hitung penuh.
