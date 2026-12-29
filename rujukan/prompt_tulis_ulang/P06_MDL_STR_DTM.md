# P06 — Baca dan tulis berkas Surpac (jalur B)

```
Baca spesifikasi/04_FORMAT_BERKAS.md. Contoh penulis: uji_emas/permukaan/mdl_tulis.py.

1. inti/mdl: baca dan tulis .mdl 4.0; semua tipe atribut, deskripsi, rumus kalkulasi; L minimum 10; rekaman urut octree.
2. Berkas besar dibaca per potongan dengan filter area / RL. Filter memakai kotak blok, bukan pusatnya.
3. inti/str_dtm: .str, .dtm ASCII dan biner, DXF.
4. Uji: tulis ulang uji_c.mdl harus identik 199.876 byte; semua kasus di kode_acuan/tools/uji/uji_mdl_header.js, uji_mdl_expr.js, uji_dtm_biner.js.
Berkas berotasi ditolak dengan pesan jelas sampai P10.
```

**Lulus bila:** baca → tulis identik; berkas hasil ekspor dibuka di Surpac Anda dan jumlah bloknya benar.
