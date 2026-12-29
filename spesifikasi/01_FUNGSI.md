# 01 — Fungsi aplikasi

GC-Ex Drill Hole: aplikasi Windows luring untuk pemodelan geologi dan estimasi sumber daya dari data bor, sampai laporan tonase × kadar.
Penjelasan langkah demi langkah ada di `rujukan/teks/GCEx_Tutorial_Modelling_Estimasi.txt` dan `rujukan/GCEx_Petunjuk_Teknis.pdf`.

## 1. Bangunan aplikasi

| Lapisan | Isi | Kode acuan |
|---|---|---|
| Pembungkus | Electron 44.10, installer NSIS, gerbang syarat dan lisensi, jendela simpan, token | `electron/`, `builder-dh.json` |
| Antarmuka + hitungan | satu halaman HTML hasil build; Plotly dan Manifold tertanam | `web-src-dh/`, `web-src/` → `app-dh/index.html` |
| Backend lokal | Python 3.12 + FastAPI di `127.0.0.1`, port acak, bertoken; `.mdl` besar, Excel, Access, basis data proyek | `backend/` |
| Data latihan | 11 berkas rekaan | `docs/tutorial-gcex/data/` |

Bawaan aplikasi harus jalan di laptop kantor sederhana (HP 14s): halaman tetap bekerja tanpa backend; backend hanya mempercepat berkas besar.

## 2. Alur kerja dan modul

| # | Fungsi | Modul utama |
|---|---|---|
| 1 | Halaman pembuka; jalur **Mulai dari nol** atau **Lanjutkan dari Surpac / Leapfrog** | `jalur_dh`, `jalur_imp_dh` |
| 2 | Impor CSV / Excel / Access; pemetaan kolom diingat; validasi dan edit tabel; upsert data baru | `vgrid_dh`, inti |
| 3 | Database per kampanye: prioritas, aktif, warna; set kerja dan referensi | `kp_dh`, `ar_patch` |
| 4 | Filter AND/OR per interval; sembunyikan bor | `fq_dh`, `holedata_dh` |
| 5 | Project Tree, panel Properti, bilah alat, kompas 3D, cari | `ptree`, `ptree_dh`, `shell_bm`, `ui4_dh` |
| 6 | Tampilan 3D, sayatan, penampang 2D, sayatan garis bebas, peta dan layout | inti, `slabbar_dh`, `surfgrid_dh`, `popout` |
| 7 | Data spasial: topografi, desain pit, ortofoto; berkas jumbo dibaca bertahap | `bigline`, `hires`, `tinz`, `tinhr`, `topopit_bm` |
| 8 | Data referensi: string, titik struktur, wireframe OBJ/DXF/MSH/DTM | `gm3_patch`, `wfx_dh` |
| 9 | Vein: domain, flag interval, string HW/FW, solid RBF, cabang, pinch-out | inti, `gm2_patch` |
| 10 | Sistem vein: satu domain per kode, prioritas, gabungan solid | `vsys_dh`, `vunion_dh`, `manifold` |
| 11 | Selubung (halo) per vein | `env_dh` |
| 12 | Sesar 3D: pre / syn / post, offset, pemulihan posisi | `flt_dh` |
| 13 | Endapan berlapis dan laterit: permukaan, ketebalan, estimasi unfold, WMT/DMT | `sl_dh`, `waste_lat_dh` |
| 14 | Ore Geometry Studio: tebal, GT, kipas variogram, long section, target bor, peta level, PDF | `og_dh`, `ogs_dh`, `ogs2_dh`, `ogs3_dh` |
| 15 | Geostatistik: statistik, declus, variogram, fitting, KNA, uji estimasi, profil | inti, `prof_dh`, `wsgs_dh`, `dom20_dh` |
| 16 | Kerangka blok AOI; versi block model | `aoi_dh` |
| 17 | Pecah blok di batas solid; proporsi `sb_frac` | `subblk_dh`, `sbpy_dh` |
| 18 | Model Estimation: OK per domain, inkremental, skenario, soft / hard, top-cut | inti, `sumber_dh`, `nyata_dh`, `plset_dh` |
| 19 | Parameter dari log Surpac + uji kecocokan dengan block model acuan | `slog_dh` |
| 20 | Autorun Estimasi dari Nol | `arun_dh`, `ar3_dh` |
| 21 | Estimasi waste | `waste_dh` |
| 22 | Klasifikasi Measured / Indicated / Inferred, kurva grade-tonase | `cls_dh`, `mecls_patch` |
| 23 | Reporting BM; per desain pit; progres topo-ke-topo; banding metode tonase; ringkasan per RL | inti, `rppit`, `rpmetode`, `rpsub`, `rpsfrac`, `mdlsum` |
| 24 | Baca/tulis `.mdl`, termasuk berkas jutaan blok | `mdlbig`, `mdlbig_dh`, `mdlattr`, `backend/gcex_backend/mdl_io.py` |
| 25 | Ekspor `.mdl`, `.str`, `.dtm`, DXF, OBJ, CSV, PNG, PDF; selalu lewat jendela simpan | inti |
| 26 | Proyek: simpan, folder proyek, sambungkan berkas yang pindah | `prj`, `sambung`, `deskflush_dh` |
| 27 | Demo terpandu, data latihan, bahasa, palet warna | `demodata`, `demox`, `demohalus`, `bahasa`, `palet` |

Satu baris penjelasan per modul: kepala berkas `web-src-dh/build_dh.py`. Alasan setiap keputusan ada di komentar kepala modulnya.

## 3. Bila modul ditulis ulang: pembagian yang disarankan
Pisahkan hitungan dari tampilan, supaya bisa diuji tanpa browser:

    inti/     desurvey, komposit, stat, variogram, fitting, kriging, tin, subblok, laporan, mdl, str_dtm   (fungsi murni)
    tampilan/ satu berkas per node Project Tree
    backend/  salin dari kode_acuan, lalu ganti bertahap
    electron/ salin dari kode_acuan

`inti/` tidak boleh menyentuh layar, `window`, atau berkas. Masukannya angka dan larik, keluarannya angka dan larik. Satu rumus hanya ada di satu tempat.

## 4. Batas yang harus dipertahankan
- Tanpa internet. Tanpa pembaruan otomatis.
- Setiap ekspor bertanya lokasi simpan.
- Angka laporan menyebut constraint, cara hitung, sub-blok minimum, dan waktu.
- Klasifikasi adalah usulan; penetapan tetap oleh Competent Person.
