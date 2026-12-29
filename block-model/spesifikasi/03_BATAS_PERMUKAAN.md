# 03 — Blok di batas permukaan (topografi dan desain)

## 1. Masalahnya

Permukaan topografi atau desain pit memotong blok secara miring. Sebagian blok di dalam, sebagian di luar. Ada empat cara menghitungnya:

| Kode | Cara | Volume blok yang terpotong | Dipakai untuk |
|---|---|---|---|
| **M1** | Blok dipecah ke **sub-blok minimum**; tiap sub-blok dinilai dari **titik pusatnya** | kelipatan sub-blok minimum | Bawaan. Dugaan aturan constraint biasa Surpac |
| M2 | Blok utuh dinilai dari pusatnya, induk tidak dipecah | 0% atau 100% | **Salah** untuk model octree. Ini kesalahan lama GC-Ex |
| M3 | Dari sub-blok minimum dipecah lagi 2ᵖ per sumbu, lalu dihitung berapa sel yang di dalam | persentase | Dugaan aturan *partial percentage* Surpac, ketelitian p |
| M4 | Volume sebenarnya | persentase eksak | Pembanding; didekati "cara GC-Ex" (kolom n × n, selang Z dihitung langsung) |

Sebab selisihnya: M1 membulatkan setiap sub-blok ke dalam atau ke luar. Pada permukaan luas, kelebihan dan kekurangan saling
menghapus; pada volume kecil atau permukaan landai yang sejajar bidang blok, tidak.

## 2. Seberapa besar (uji C, data rekaan)

Batas: di bawah topografi **dan** di atas desain pit. Sub-blok minimum 5 × 5 × 2,5 m.

| Cara | Volume (m³) | Tonase (t) | au (g/t) | Selisih volume dari M4 |
|---|---:|---:|---:|---:|
| M1 pusat sub-blok minimum | 56.312,50 | 157.216,25 | 2,8290 | −2,7% |
| M2 blok utuh | 55.562,50 | 155.123,75 | 2,8219 | −4,0% |
| M3 p = 1 | 57.062,50 | 159.110,23 | 2,8105 | −1,4% |
| M3 p = 2 | 58.354,49 | 162.645,85 | 2,8068 | +0,8% |
| M3 p = 3 | 57.626,59 | 160.669,36 | 2,8112 | −0,5% |
| **M4 sebenarnya** | **57.895,28** | **161.397,35** | **2,8094** | 0 |

Aplikasi 0.24.128: cara Surpac = M1 persis; cara GC-Ex 4 × 4 = 57.898,26 m³ dan 8 × 8 = 57.895,45 m³ (selisih dari M4 di bawah 0,01%).
Semua angka (S1 sampai S5) ada di `uji_emas/permukaan/jawaban_permukaan.json`.

## 3. Yang diketahui tentang Surpac, dan sumbernya

Halaman aslinya tidak bisa saya buka. Yang saya punya hanya cuplikan hasil pencarian dari buku latihan *Surpac Block Modelling*.
Anggap ini **petunjuk, bukan bukti**:

- Constraint biasa: blok dipecah sampai ukuran minimum, lalu pusatnya diuji. Blok yang sebagian di atas DTM tetap masuk bila pusatnya di bawah.
- *Partial percentage*: dipecah lebih halus menurut faktor ketelitian 1 sampai 5, dihitung, lalu disimpan sebagai atribut persen.
- **Tidak diketahui:** berapa pecahan per tingkat ketelitian (2ᵖ per sumbu hanyalah dugaan), dan pengaruh pilihan *volume adjustment* serta
  *keep blocks partially in the constraint*.

Sumber: [Block Modelling](https://www.scribd.com/document/672258436/Block-Modelling),
[Surpac Block Modelling](https://www.scribd.com/document/374289162/Surpac-Block-Modelling),
[partial percentages (GEOVIA)](https://3dswym.3dexperience.3ds.com/post/geovia-user-community/minesched-tip-improving-accuracy-with-partial-percentages_l6AwdEyFRTe3ZvbEbFbz6A).

**Penentunya uji C di Surpac Anda** (`uji_emas/surpac_CD/`). Bila laporan S1 sampai S5 = M1 dan S2-p1/p2/p3 = M3, dugaan di atas benar.
Bila tidak, aturan di aplikasi harus mengikuti angka Surpac, bukan sebaliknya.

## 4. Kelemahan versi asli yang wajib diperbaiki

**Status: 4a sampai 4d diperbaiki di installer 0.24.129 dan native 0.13.0 (P08).** Tiap butir punya kasus uji di
`uji_emas/permukaan/jawaban_p08.json` (dihitung `buat_p08.py` tanpa kode GC-Ex) yang gagal di 0.24.128 / 0.12.0 dan lulus sesudahnya.
Yang masih terbuka: header `.mdl` asli Surpac belum diperiksa (05 butir A10).

### 4a. Ukuran minimum diambil dari blok yang kebetulan termuat — **terbukti salah (S4)**
`rpSubMin` mencari blok terkecil di antara blok yang **dimuat**. Bila yang termuat hanya blok induk (model terfilter area / RL, atau daerah
seragam), ukuran induk dianggap ukuran minimum, sehingga induk tidak dipecah dan M1 berubah menjadi M2.
Uji S4: aplikasi 24.000 m³, seharusnya 24.750 m³ (−3%).

Aturan baru, menurut urutan:
1. nilai yang diisi pemakai (kotak "Sub-blok minimum" di panel Block Model), bila ada;
2. ukuran minimum dari header `.mdl`: ukuran akar ÷ 2ᴸ (lihat 04 bagian 1);
3. blok terkecil di **seluruh berkas**, dicatat saat membaca, sebelum filter;
4. blok terkecil yang termuat, disertai peringatan di hasil laporan.

Butir 2 berlaku pada berkas buatan GC-Ex. Pada `.mdl` asli Surpac belum diperiksa: bila butir 2 lebih kecil dari butir 3, tampilkan keduanya
dan minta pemakai memilih, jangan diam-diam memakai salah satu.
Yang dikerjakan: header dipakai lebih dulu (S4 menuntutnya), kedua ukuran ditampilkan di panel Block Model dan di hasil laporan, dengan tombol
*Pakai blok terkecil di berkas*.
Nilai yang dipakai disimpan di proyek dan dicetak di laporan.

### 4b. Nilai permukaan disimpan per 0,5 m
Dua titik dengan kunci `Math.round(x*2)` dan `Math.round(y*2)` yang sama memakai Z titik pertama. Tidak berpengaruh bila jarak antarpusat
sub-blok ≥ 0,5 m. Pada sub-blok di bawah 0,5 m, ketinggiannya bisa meleset. Perbaikan: kunci = koordinat pusat yang sebenarnya.

### 4c. Filter area saat membaca `.mdl` memakai pusat blok induk
Induk 48 m yang pusatnya sedikit di luar area hilang utuh, padahal sebagian sub-bloknya di dalam. Perbaikan: pertahankan induk bila **kotaknya**
menyentuh area; pemotongan tepat dilakukan di laporan.
Blok induk = blok yang lebih besar dari ukuran minimum menurut header; blok berukuran minimum tetap dinilai dari pusatnya. Akibatnya jumlah blok
yang dimuat dengan filter area sedikit bertambah di tepi area.

### 4d. Blok sangat besar
Bila satu blok akan menjadi lebih dari 65.536 sub-blok, jumlah pecahannya dibagi dua per sumbu. Hasilnya bukan lagi M1. Perbaikan: hitung per kolom
(nilai permukaan per kolom XY, lalu jumlah pusat Z yang lolos dihitung langsung) sehingga batas itu tidak diperlukan.

## 5. Aturan tepi yang harus ditiru

- Topografi: sub-blok dibuang bila `z > z_topo`; tepat di permukaan = masuk.
- Desain pit: sub-blok dibuang bila `z < z_pit`; tepat di permukaan = masuk.
- DTM tambahan "di atas": dibuang bila `z <= z_dtm`. "Di bawah": dibuang bila `z >= z_dtm`.
- Di luar jangkauan segitiga DTM = **tidak dilaporkan**, dihitung di alasan "di luar DTM".
- Permukaan bertingkat (dinding tegak): topografi memakai Z tertinggi, desain pit memakai Z terendah di titik itu.
- Volume bagian = jumlah sub-blok lolos ÷ jumlah sub-blok × volume blok. SG dan kadar memakai nilai blok induknya.
- Jumlah blok dihitung sekali per blok, di kelompok sub-blok pertama yang lolos.

## 6. Pilihan di layar (sesudah diperbaiki)

Reporting BM › *Blok di batas permukaan*:
1. **Pusat sub-blok minimum** (bawaan, untuk dicocokkan dengan Surpac);
2. **Partial percentage**, ketelitian 1–5 (baru; aktif setelah aturan pecahannya terbukti dari uji C);
3. **Proporsi GC-Ex**, kolom 2 × 2 sampai 8 × 8.

Judul laporan dan CSV selalu memuat pilihan itu, ukuran sub-blok minimum, dan sumber ukurannya.
Atribut proporsi di dalam model (mis. `sb_frac` dari Drill Hole, terhadap **solid** domain) adalah hal lain dan tidak boleh dicampur dengan pilihan ini.

## 7. Cara mengecek

    python uji_emas/permukaan/uji_permukaan_app.py app/index.html --ketat

Tanpa `--ketat` S4 hanya diberi tanda BEDA. Dengan `--ketat` S4 wajib lulus. Versi 0.24.128 **gagal** dengan `--ketat`; sejak 0.24.129 lulus
(ikut dijalankan `tools/uji/uji_regresi_bm.py`). Untuk native: `cargo test -p bm-core --test batas_permukaan` di `blockmodel-rs/`.
Untuk membuat ulang kunci jawaban: `python uji_emas/permukaan/buat.py` (perlu numpy dan scipy, ±10 detik).

## 8. Khusus Block Model

- **DTM persis hanya lewat Data Referensi.** Menu Data Spasial (Topografi, Desain pit) menerima `.str`, `.dxf`, dan `.csv`; string dirangkai ulang
  menjadi segitiga, jadi permukaannya bisa berbeda dari DTM Surpac. Untuk hasil setara Surpac: impor `.dtm` di **Data Referensi**, lalu pasang
  di Reporting › *Batas DTM tambahan* (di bawah topografi, di atas desain). Uji S1 sampai S5 memakai jalan ini.
- **Tiga salinan rumus:** `web-src/rpsub.js`, `backend/gcex_backend/laporan.py`, `blockmodel-rs/bm-core/src/subblok.rs` (dipakai `reporting.rs` dan
  `ringkas.rs`). Ketiganya diadu dengan jawaban yang sama (`jawaban_p08.json`); ubah ketiganya bersama-sama.
- **Flitch dan as-mined tidak memakai aturan sub-blok ini.** Cara Surpac di sana menilai blok yang tersimpan apa adanya: utuh bila pusatnya di
  dalam. Pada model octree hasilnya bisa berbeda dari Reporting: 74.750 m³ dan 73.250 m³ untuk poligon dan RL yang sama (05 butir A6).
