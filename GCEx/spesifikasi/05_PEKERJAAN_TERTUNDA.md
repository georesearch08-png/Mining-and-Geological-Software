# 05 — Pekerjaan tertunda (serah terima, 28 Desember 2026)

Tanda: **[bukti]** menunggu hasil Surpac Anda, **[kode]** bisa dikerjakan sekarang, **[putusan]** menunggu keputusan Anda.

## A. Drill Hole

| # | Butir | Tanda | Dikerjakan di |
|---|---|---|---|
| A1 | Aturan blok di batas permukaan belum dicocokkan dengan laporan Surpac (uji C) | bukti | P09 |
| A2 | Ukuran sub-blok minimum diambil dari blok yang termuat; S4 berbeda 750 m³ dari 24.750 m³ | **selesai** | P08 (HTML 0.25.2) |
| A3 | Nilai permukaan disimpan per 0,5 m; meleset untuk sub-blok < 0,5 m | **selesai** | P08 (HTML 0.25.2) |
| A4 | Filter area saat membaca `.mdl` menilai blok induk dari pusatnya | **selesai** | P08 (HTML 0.25.2) |
| A5 | *Partial percentage* belum ada; pecahan per tingkat ketelitian belum diketahui | bukti | P09 |
| A6 | Jejak lubang memakai cara tangen; Surpac kemungkinan memakai cara lain (uji D) | bukti | P09 |
| A7 | Cocokkan Reporting satu bulan nyata dengan Surpac sesudah blok induk dipecah. **Dikerjakan di komputer Anda**, data tidak masuk repo | bukti | manual |
| A8 | `.mdl` berotasi terbaca sejak 0.25.6, terbukti hanya pada ekspor Leapfrog Geo; berkas yang disimpan Surpac (`uji_b.mdl`) belum diperiksa. Estimasi ke dalam model berotasi ada sejak 0.25.8; menulis `.mdl` berotasi belum ada | bukti | P10 |
| A9 | Bearing bawaan Surpac (0 atau 90) belum dicatat; aplikasi menganggap 90 = tidak diputar | bukti | P10 |
| A10 | Ukuran minimum dari header `.mdl` asli Surpac belum diperiksa (akar ÷ 2ᴸ terbukti pada berkas GC-Ex dan ekspor Leapfrog Geo; sejak 0.25.5 L = int32 ketiga sesudah deskripsi model). Buka satu `.mdl` Surpac di aplikasi, lalu kirim ukuran dan peringatan di kotak *Sub-blok minimum* panel Block Model | bukti | P08 |
| A11 | Hasil kriging per blok belum pernah dibandingkan bobot demi bobot dengan Surpac | bukti | P09 |
| A12 | Laporan poligon bertumpang-tindih saat proyek dibuka dari folder: belum tereproduksi. Catatan: `rujukan/KEPUTUSAN_BERLAKU.md` bagian 10 | kode | P11 |
| A13 | Rekonsiliasi kadar GC lama dan hasil estimasi baru per periode belum ada | putusan | P11 |
| A14 | Uji `uji_dh_port.py` di repo lama memakai harapan lama (blok utuh), jadi selalu GAGAL walau aplikasi benar. **Sudah dibetulkan di ``**; repo lama belum | putusan | – |
| A15 | Sembilan uji banding versi (A/B) tidak disertakan karena memerlukan riwayat git lama; ada di repo lama `tools/uji/` | info | – |
| A16 | `Handoff_GCEx_MDL_Writer.md` disebut di kode tetapi tidak ada di repo. Isinya digantikan 04 bagian 1 dan `mdl_tulis.py` | selesai | – |
| A17 | Drill Hole belum punya catatan serah terima sendiri; berkas ini menggantikannya | selesai | – |

## B. Uji Surpac yang menunggu Anda
1. **Uji A dan B** (`uji_emas/surpac_AB/`): poligon, RL, cut-off, model octree, model berotasi. Sudah pernah dikirim 27 Desember.
2. **Uji C dan D** (`uji_emas/surpac_CD/`): permukaan dan jejak lubang. Baru.
3. Yang dikirim kembali: kedua lembar isian, `uji_b.mdl`, dan catatan angka Bearing bawaan.
4. Angka pembanding dibuka sesudahnya.

## C. Aplikasi GC-Ex lain (di luar klon Drill Hole; tetap di repo lama)

| Aplikasi | Yang tertunda | Rincian |
|---|---|---|
| Block Model native | Tonase flitch "cara Surpac" tidak memecah blok induk: 74.750 m³, Reporting 73.250 m³. Jangan diubah sebelum laporan L3 untuk `uji_a_octree.mdl` ada | `rujukan/SERAH_TERIMA_GCEX.md` bagian 6 |
| Block Model native | Uji di laptop kantor; sisa butir "Perlu keputusan Anda" | `rujukan/CATATAN_MALAM.md` |
| Pit Studio | `pxFrac` belum memecah blok induk; backlog resmi 7 butir | `rujukan/SERAH_TERIMA_PIT_STUDIO.md` |
| Pit Studio native | Gerbang syarat dan lisensi; uji di Windows asli | `rujukan/SERAH_TERIMA_PIT_STUDIO_NATIVE.md` |
| Ore Works native | Pekerjaan berikutnya | `rujukan/SERAH_TERIMA_ORE_WORKS_NATIVE.md` |
| DB-Ex | Pola jendela simpan belum diterapkan | `rujukan/KEPUTUSAN_BERLAKU.md` bagian 10 |

Berkas serah terima itu disalin apa adanya; sebagian jalurnya merujuk repo lama.

## D. Keputusan pemilik (28 Desember 2026)
1. Repo ini dimulai dari kode Drillhole 0.24.134, bukan ditulis ulang dari nol.
2. **Kunci lisensi: baru.** Belum dipasang; dikerjakan lewat `prompt/P01_KUNCI_LISENSI.md`. Sampai itu selesai, aplikasi masih memakai kunci publik lama.
3. **Nama: GC-Ex Drillhole HA.** Sudah dipasang. appId, judul jendela, folder pengaturan, dan folder lisensi terpisah dari versi lama.
   Nama di dalam berkas proyek sengaja tetap `GC-Ex Drillhole`, supaya proyek versi lama dan baru saling terbuka.
4. `prompt/` hanya memuat pekerjaan yang masih perlu. Prompt untuk menulis ulang per modul ada di `rujukan/prompt_tulis_ulang/`.
5. CI `build-dh.yml` belum pernah dijalankan sebelum repo ini dibuat; diturunkan dari CI repo lama.
