# 01 — Fungsi aplikasi

GC-Ex Block Model: aplikasi Windows luring untuk grade control dan perencanaan tambang harian, dari block model sampai register as-mined.
Penjelasan langkah demi langkah ada di `rujukan/teks/GCEx_Tutorial_Block_Model.txt` dan `rujukan/GCEx_Petunjuk_Teknis.pdf`.

## 1. Bangunan aplikasi

| Lapisan | Isi | Kode |
|---|---|---|
| **Versi installer** (0.24.128) | Electron 44.10, installer NSIS, gerbang syarat dan lisensi, jendela simpan, token | `electron/`, `package.json` |
| Antarmuka + hitungan | satu halaman HTML hasil build; Plotly dan Manifold tertanam | `web-src/` → `app/index.html` |
| Backend lokal | Python 3.12 + FastAPI di `127.0.0.1`, port acak, bertoken; `.mdl` besar, laporan, basis data proyek | `backend/` |
| **Versi native** (0.12.0) | satu exe portabel tanpa instalasi, tanpa browser, tanpa Python | `blockmodel-rs/bm-core` (hitungan), `bm-app` (layar) |
| Data latihan | berkas rekaan | `docs/tutorial-gcex/data/` |

Kedua versi memuat fungsi yang sama: 785 butir di `blockmodel-rs/INVENTARIS.md` sudah selesai; 61 butir sengaja di luar cakupan.
Beda yang disengaja: `blockmodel-rs/MIGRASI.md`. Versi installer tetap harus jalan tanpa backend; backend hanya mempercepat berkas besar.

## 2. Alur kerja dan modul

| # | Fungsi | Installer (`web-src/`) | Native (`blockmodel-rs/`) |
|---|---|---|---|
| 1 | Impor block model `.mdl` / CSV; pilih atribut; saring area dan RL; model jutaan blok | `mdlbig`, `mdlattr`, inti | `mdl.rs`, `bmcsv.rs`, `ui_blok.rs` |
| 2 | Block model berotasi (Bearing, dari CSV) | `bmrot` | `model.rs` |
| 3 | Project Tree, panel, bilah alat, pop-up, cari | `ptree`, `ptree_bm`, `shell_bm`, `popout`, `rata_panel` | `pohon.rs`, `rapi.rs` |
| 4 | Tampilan 3D, sayatan, penampang 2D, skala, ukur jarak | `sec_bm`, `bm2dimg`, `skala`, `ukur`, `glskip` | `render3d.rs`, `sayatan.rs`, `ukur.rs` |
| 5 | Topografi, desain pit, ortofoto, data referensi, wireframe | `ortho2d_bm`, `tinz`, `tinhr`, `geotiff` | `spasial.rs`, `rujukan.rs`, `orto.rs`, `tin.rs` |
| 6 | Topo × Pit, batas permukaan blok | `topopit_bm` | `topopit.rs`, `permukaan.rs` |
| 7 | Flitch aktif, komposit, tonase, SG, multi-unsur | inti, `sgfix`, `multiel` | `flitch.rs`, `tonase.rs`, `elemen.rs` |
| 8 | Dig block otomatis dan digitasi; flag dan garis ganda; pemeriksaan | `digman`, `flrev_bm`, `inner_z`, `gcops_bm` | `digblock.rs`, `poligon.rs`, `ui_dig.rs` |
| 9 | Warna = nomor string; `.ssi` Surpac | `strwarna_bm` | `warna.rs`, `ekspor.rs` |
| 10 | Layout PDF, ringkasan harian | `layx_bm`, inti | `lembar.rs`, `ui_lembar.rs` |
| 11 | As-Mined: sampel channel / bor, lantai dan atap pick-up, digitasi, estimasi | `am2`, `amups`, `amfloor`, `amroof`, `amnyata`, `am_aman`, `amedit` | `bm-core/src/asmined/` |
| 12 | Register, kunci tanggal-shift, laporan produksi, kirim ke Excel, 3D hasil kerja | `amkunci`, `am3d` | `asmined/`, `xlsx.rs`, `ui_tambang.rs` |
| 13 | Laporan mingguan dan bulanan | `period_bm` | `lapor.rs` |
| 14 | Reporting tonase × kadar; banding metode; per desain pit; topo ke topo; ringkasan per RL | `rpbm`, `rpsub`, `rpsfrac`, `rpmetode`, `rppit`, `mdlsum` | `reporting.rs`, `ringkas.rs`, `ui_lapor.rs` |
| 15 | Solid Vein Aktual (trial), union, rekonsiliasi dengan wireframe | `svein_bm`, `svbool_bm`, `svrek_bm`, `manifold` | `bm-core/src/vein/`, `ui_vein.rs` |
| 16 | Proyek, folder proyek, `.prj`, sambungkan berkas, basis data proyek | `fp2`, `prj`, `sambung`, `projdb` | `proyek.rs`, `folder.rs`, `prj.rs`, `projdb.rs` |
| 17 | Mode Dig Block / As-Mined, demo terpandu, panduan, bahasa | `mode_kerja`, `demox`, `guide`, `bahasa` | `demo.rs`, `bahasa.rs` |
| 18 | Baca string dari penampil 3D Qt | `digqt` | – |

Alasan setiap keputusan ada di komentar kepala modulnya. **Penampil 3D Qt (`qtbm`) tidak disertakan**; tetap di repo lama.

## 3. Batas yang harus dipertahankan
- Tanpa internet. Tanpa pembaruan otomatis.
- Setiap ekspor bertanya lokasi simpan.
- Kirim ke Excel selalu membuat salinan cadangan di `_backup_gcex` lebih dulu.
- Angka laporan menyebut constraint, cara hitung, dan waktu.
- Poligon dan laporan yang sudah dikunci tidak berubah tanpa membuka kuncinya.
