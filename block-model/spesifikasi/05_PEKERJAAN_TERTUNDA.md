# 05 — Pekerjaan tertunda (serah terima, 29 Desember 2026)

Tanda: **[bukti]** menunggu hasil Surpac Anda, **[kode]** bisa dikerjakan sekarang, **[putusan]** menunggu keputusan Anda.

## A. Pekerjaan

| # | Butir | Tanda | Dikerjakan di |
|---|---|---|---|
| A1 | Aturan blok di batas permukaan belum dicocokkan dengan laporan Surpac (uji C) | bukti | P09 |
| A2 | Ukuran sub-blok minimum diambil dari blok yang termuat; S4 berbeda 750 m³ dari 24.750 m³ | **selesai** | P08 (0.24.129, native 0.13.0) |
| A3 | Nilai permukaan disimpan per 0,5 m; meleset untuk sub-blok < 0,5 m | **selesai** | P08 (0.24.129, native 0.13.0) |
| A4 | Filter area saat membaca `.mdl` menilai blok induk dari pusatnya; induk > 65.536 sub-blok dibagi kasar | **selesai** | P08 (0.24.129, native 0.13.0) |
| A5 | *Partial percentage* belum ada; pecahan per tingkat ketelitian belum diketahui | bukti | P09 |
| A6 | Tonase flitch dan dig block "cara Surpac" tidak memecah blok induk octree: 74.750 m³, Reporting 73.250 m³. **Jangan diubah** sebelum laporan L3 untuk `uji_a_octree.mdl` ada | bukti | P09 |
| A7 | Tiga perbaikan sudah ada di native tetapi belum di installer: tonase as-mined volume nol = 0 t; pulau vein tidak tertutup tidak dijumlahkan; tonase dan dig block pada model berotasi | putusan | P11 |
| A8 | Cocokkan Reporting satu bulan nyata dengan Surpac sesudah blok induk dipecah. **Dikerjakan di komputer Anda**, data tidak masuk repo | bukti | manual |
| A9 | `.mdl` berotasi terbaca sejak installer 0.24.131, native 0.14.0, terbukti hanya pada ekspor Leapfrog Geo; berkas yang disimpan Surpac (`uji_b.mdl`) belum diperiksa dan menulis `.mdl` berotasi belum ada; Bearing bawaan 0 atau 90 belum dicatat | bukti | P10 |
| A10 | Ukuran minimum dari header `.mdl` asli Surpac belum diperiksa (akar ÷ 2ᴸ terbukti pada berkas GC-Ex dan ekspor Leapfrog Geo; sejak installer 0.24.130, native 0.13.1 L = int32 ketiga sesudah deskripsi model). Buka satu `.mdl` Surpac di aplikasi, lalu kirim ukuran dan peringatan di kotak *Sub-blok minimum* panel Block Model | bukti | P08 |
| A11 | Model berotasi: as-mined ditolak; komposit warna flitch dan statistik per kelas belum ada, jadi blok tidak tergambar di PDF | kode | P10 |
| A12 | Kirim register ke Excel baru dicoba pada workbook buatan. Perlu dicoba di Excel sungguhan dengan salinan register Anda | bukti | manual |
| A13 | Exe native belum dicoba di laptop kantor dengan salinan proyek nyata | bukti | manual |
| A14 | Menyimpan proyek sangat besar menahan jendela native (2,4 detik di versi uji; versi rilis belum diukur) | kode | P11 |
| A15 | Terjemahan Sunda dan Spanyol di native belum dibaca penutur | putusan | – |
| A16 | Laporan poligon bertumpang-tindih saat proyek dibuka dari folder: belum tereproduksi. Catatan: `rujukan/KEPUTUSAN_BERLAKU.md` bagian 10 | kode | P11 |
| A17 | Demo terpandu: 1 dari 41 langkah (*Cut-off tampilan*) menunjuk kotak yang sedang tidak terlihat. `tools/uji/uji_demo.py` GAGAL di langkah itu; sudah begitu sejak 0.24.128. Hanya petunjuk demo, tidak menyentuh angka. Uji ini ±15 menit | kode | P11 |

## B. Keputusan yang menunggu Anda
Kedua versi masih memakai cara lama untuk semua butir ini. Rinciannya di `blockmodel-rs/CATATAN_MALAM.md`.

| # | Sekarang | Saran |
|---|---|---|
| B1 | Kolom metal: CSV satu flitch memakai ton total, CSV semua flitch memakai ton berkadar | ton berkadar di keduanya |
| B2 | Kadar TOTAL di halaman peta dan halaman ringkasan PDF bisa berbeda bila ada blok tanpa kadar | ton berkadar di keduanya |
| B3 | Ringkasan PDF A4 memuat 49 dig block; sisanya **dan baris TOTAL** hilang tanpa peringatan | sambung ke halaman berikutnya |
| B4 | Label dig block di PDF selalu "g/t", juga bila unsurnya % atau ppm | ikuti satuan unsurnya |
| B5 | Rekap CSV: koma di nama material menggeser kolom; string tanpa tanda flitch bisa terhitung dua kali | beri tanda kutip; hitung sekali |
| B6 | Legenda PDF menulis "≥" sebagai "-" | tulis ">=" |
| B7 | "Sumber data" di kop PDF tidak memuat nama berkas topografi / pit | tampilkan |
| B8 | Dig block otomatis berlubang dilaporkan "garis saling memotong" | kecualikan |
| B9 | Garis profil topografi dihitung dari string, bukan dari permukaan | pakai permukaan |
| B10 | Kode poligon terkunci berubah bila templat atau aturan diganti; Excel mendapat baris kedua | bekukan saat dikunci |
| B11 | Baris Excel yang dilewati tetap ikut dikunci | hanya baris yang ditulis yang dikunci |
| B12 | `.mdl` as-mined berisi teks "undefined" di luar sebaran model | tulis nilai kosong |
| B13 | Titik atap CSV `"236,2"` terbaca 236 | baca sebagai 236,2 |
| B14 | CSV titik survey dengan dua kolom senama: keduanya berisi kolom pertama | minta pilih kolom |
| B15 | DTM biner berekaman 29 bita ditolak | baca, bila Anda punya contoh berkasnya |

## C. Uji Surpac yang menunggu Anda
1. **Uji A dan B** (`uji_emas/surpac_AB/`): poligon, RL, cut-off, model octree, model berotasi. Sudah pernah dikirim 27 Desember.
2. **Uji C** (`uji_emas/surpac_CD/`): permukaan. Uji D di berkas yang sama adalah jejak lubang bor, terutama untuk Drill Hole.
3. Berkasnya **sama** dengan yang ada di repo Drill Hole. Cukup dikerjakan sekali.
4. Yang dikirim kembali: kedua lembar isian, `uji_b.mdl`, dan catatan angka Bearing bawaan.
5. Angka pembanding dibuka sesudahnya.

## D. Yang tidak disertakan dari repo lama
- Penampil 3D Qt (`qtbm/`) dan uji paritasnya.
- Uji yang membandingkan dua aplikasi atau dua versi lewat riwayat git lama. Uji yang tersisa hanya menguji Block Model.
- Aplikasi lain (Drill Hole, DB-Ex, Ore Works, Pit Studio, Pit Shell Optimization). Serah terimanya: `rujukan/SERAH_TERIMA_GCEX.md`.
- Dua uji lama memakai harapan yang sudah tidak berlaku, jadi gagal walau aplikasinya benar; harapannya sudah disesuaikan di sini:
  `uji_dig_ikut.py` (warna di luar palet Surpac dibulatkan sejak 0.24.98) dan `uji_dxf_dtm.py` (blok induk dipecah sejak 0.24.125).

## E. Keputusan pemilik (28 Desember 2026)
1. Repo ini dimulai dari kode yang ada (installer 0.24.128 dan native 0.12.0), bukan ditulis ulang dari nol.
2. **Kunci lisensi: baru.** Belum dipasang; dikerjakan lewat `prompt/P01_KUNCI_LISENSI.md`. Sampai itu selesai, aplikasi masih memakai kunci publik lama.
3. **Nama: GC-Ex Block Model HA** (installer "GC-Ex HA"). Sudah dipasang. appId, judul jendela, folder pengaturan, dan folder lisensi terpisah dari
   versi lama. Nama di dalam berkas proyek sengaja tetap, supaya proyek versi lama dan baru saling terbuka.
4. CI `build-bm.yml` belum pernah dijalankan sebelum repo ini dibuat; diturunkan dari CI repo lama.
