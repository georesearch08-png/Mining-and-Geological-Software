# GC-Ex Drill Hole native (Rust)

Port bertahap dari versi HTML (`web-src-dh/`, `app-dh/index.html`). Tampilannya mengikuti versi HTML 0.25; aturannya ada di
`../rujukan/KEPUTUSAN_BERLAKU.md`, bagian "Tampilan Drill Hole sejak 0.25". Versi HTML tetap yang dirilis sampai semua tahap selesai.

- `dh-core`: hitungan, tanpa jendela. `dh-app`: jendela (egui + wgpu), exe `GCEx-DrillHole`.
- Cara kerja tiap tahap: rekam jawaban HTML (`alat/`, Playwright) ke `data/`, buat uji paritas di `dh-core/tests/`, baru port dan buat jendelanya.

## Perintah (dari folder ini)

```
cargo test                                             # semua uji, termasuk uji jendela tanpa layar
cargo build -p dh-app --release                        # exe
cargo run -p dh-app --features potret -- --potret DIR  # gambar tiap tampilan, data latihan (Linux: xvfb-run + lavapipe)
python alat/rekam_bor.py                               # rekam ulang jawaban HTML: data bor
python alat/rekam_proyek.py                            # rekam ulang jawaban HTML: proyek, topografi, wireframe, block model
python alat/rekam_domain.py                            # rekam ulang jawaban HTML: domain, solid, Ore Geometry
python alat/rekam_estimasi.py                          # rekam ulang jawaban HTML: variogram, estimasi, validasi, skenario
cargo run -p dh-core --example buat_prj -- F.prj       # proyek buatan native, lalu dibuka di versi HTML dengan:
python alat/rekam_proyek.py buka F.prj [HASIL.prj]     # jalur kedua: simpan ulang dari HTML, untuk dibuka lagi di native
```

## Tahap

| Tahap | Isi | Status |
|---|---|---|
| 1 | Dua jalan masuk, import CSV/TXT, validasi, 3D, Level plan, Penampang, Split, Log lubang, statistik | selesai |
| 2 | Simpan dan buka proyek, import Excel, topografi, wireframe, block model acuan | selesai |
| 3 | Domain Estimasi (flag, string HW/FW, solid vein) dan Ore Geometry (intercept, GT, long section, ore shoot, grade shell) | selesai |
| 4 | Geostatistik (variogram, panduan, uji estimasi, KNA), kerangka blok, Model Estimation, Studio Estimasi (validasi, skenario) | selesai |
| 5 | Reporting (constraint, klasifikasi, pit dan progres), layout PDF/PNG, ekspor `.mdl`, demo, bahasa Inggris, tema, gerbang lisensi | selesai; rilis Windows menunggu kunci lisensi pemilik |

Gerbang lisensi sudah ada dan memakai kunci publik di `../electron/license.js`. Exe belum ikut Release: pemilik membuat pasangan kunci baru dulu
(`../tools/lisensi/BUAT_KUNCI_BARU.html`, di laptopnya sendiri) dan mengirim kunci publiknya saja. Sampai itu, CI hanya menyimpannya sebagai artifact.

Teks antarmuka ditulis dalam bahasa Indonesia; terjemahan Inggrisnya di `dh-app/src/kamus.tsv`. Teks baru yang belum ada di sana ketahuan lewat
`DH_INGGRIS=1 cargo test -p dh-app`, yang menjalankan semua uji jendela dalam bahasa Inggris.

## Disalin dari Block Model native

`block-model/blockmodel-rs/bm-app/src`: `kamera.rs` (utuh), `render3d.rs` (garis dan segitiga saja, satu set buffer per area gambar).
`block-model/blockmodel-rs/bm-core/src`: `berkas`, `js`, `json`, `mesh`, `prj`, `proyek`, `tin`, `waktu`, `bmcsv`, `model`, `mdl` (hampir utuh,
asalnya tertulis di kepala berkas), dan sebagian dari `spasial`, `permukaan`, `rujukan`.
Sengaja disalin, bukan dirujuk: tiap software di repo ini berdiri sendiri.

## Beda yang disengaja dari HTML

- Pemisah kolom CSV diambil dari baris pertama yang punya pemisah, jadi baris judul di atas tabel tidak merusak pembacaan.
- Penampang baku memakai dip direction 180° (barat di kiri, dilihat ke utara); HTML memulai dengan bidang mendatar.
- Ujung penampang diberi nama arah (B, T, U, S), sehingga kompas tidak ditampilkan di Penampang.
- Angka ditulis dengan titik ribuan dan koma desimal.
- Pemeriksaan "Litologi kosong" belum dibuat.
- Excel lama (`.xls`) dan Access ditolak dengan petunjuk simpan ulang. Pemetaan kolom otomatis dari nama kolom; belum bisa diubah pengguna.
- Data proyek disimpan sebagai JSON utuh: pekerjaan HTML yang belum dikenal native (domain, estimasi, …) tidak hilang saat disimpan ulang.
- Proyek tanpa data bor belum bisa dibuka. Orthofoto tersimpan tetapi belum digambar.
- Permukaan yang letaknya lebih dari 2 km dari lubang bor ditolak; HTML bertanya dulu.
- Dengan Slicer, topografi dan wireframe tampil sebagai garis potong.
- Block model lebih dari 1 juta blok: berkas aslinya disertakan di `.prj` (HTML bisa membacanya), tetapi native belum memuatnya kembali saat
  proyek dibuka. Kerangka blok sebesar itu disusun ulang otomatis di native; HTML memintanya dibuat lagi. Saringan RL dan atribut saat import `.mdl` belum ada.
- Blok dan bor memakai batas kelas dan warna yang sama; pengaturan tampilan block model HTML (`bxui`) dihapus bila block model diganti di native.
- Solid vein tidak memakai data struktur (menu Struktur), singkapan dan lineasi peta, maupun koreksi sesar.
- Solid cabang tidak dilebur dengan induknya: keduanya digambar utuh, volume gabungannya dihitung dari contoh kisi seperti di HTML.
- Selubung mineralisasi (halo) dari HTML tetap tersimpan, tetapi belum dihitung. Digit dan edit string di gambar belum ada; string ditarik otomatis,
  bisa disembunyikan atau dihapus. Flag manual diisi lewat kedalaman dari dan ke, belum dengan klik di penampang.
- Import flag CSV: nama domain berspasi dicocokkan juga dalam bentuk rapinya. HTML membuat domain baru untuk tiap barisnya.
- Urungkan (Ctrl+Z) mencakup semua perubahan domain, juga parameter solid.
- Ore Geometry: transformasi log, alpha 3, dan jumlah tetangga memakai nilai bawaan HTML; pilihan itu tidak ditampilkan. Pratinjau kasar grade shell
  dan Studio Ore Geometry 15 halaman belum ada. Hasil hitungan tidak tersimpan (sama dengan HTML); parameter dan sumbu shoot tersimpan.
- STR dan DTM Surpac dibaca sebagai Y, X, Z, sama dengan bawaan HTML. Sampai tahap 2 native keliru membacanya sebagai X, Y, Z.
- Estimasi: selubung halo dan waste, sub-blok, lapisan laterit, sesar, saringan kampanye dan DOM, serta parameter dari log Surpac belum ada.
  Pitch dinamis dari lineasi belum dihitung. Unsur tambahan memakai satu top-cut untuk semua domain.
- Model berotasi: estimasi, uji skenario, dan kerangka blok diuji lawan `../uji_emas/rotasi/jawaban_estimasi.json` di `dh-core/tests/estimasi_paritas.rs`.
- Kerangka blok dibatasi kotak dan topografi saja, belum oleh desain pit atau poligon.
- Validasi dan status domain dihitung saat Model Estimation atau Studio dibuka, bukan saat proyek dibuka.
- Validasi silang skenario dengan batas soft tidak mengeluarkan komposit yang letaknya persis sama, jadi hasilnya cenderung terlalu baik. Sama dengan HTML.
- Reporting: atribut `ppm` dan `%` ditebak dari isinya (HTML menganggap Zn dan Cu selalu %), dan SG tidak ikut sebagai kadar. "[DTM]" hanya ditulis
  untuk permukaan yang memang DTM. Aturan batas permukaan mengikuti `../spesifikasi/03_BATAS_PERMUKAAN.md` bagian 4. Semua kasus
  `jawaban_p08.json` dan S1 sampai S5 diuji di `dh-core/tests/lapor_paritas.rs`. Import `.mdl` di native memuat seluruh berkas tanpa saringan E, N,
  RL, atau pit, jadi blok induk di tepi area (4c) tidak bisa hilang; bila saringan itu dibuat, blok induk harus dinilai dari kotaknya. Rumus ukuran
  minimum dari header (akar / 2^L) belum terbukti pada `.mdl` asli Surpac.
- Cut-off `0,5` yang diketik menjadi setengah; HTML membacanya sebagai 0 dan 5. Cut-off dari proyek HTML tetap dibaca seperti di HTML. Pemisahnya titik koma, spasi, atau koma berspasi.
- Laporan pit dan progres: di HTML 0.25.2 halaman itu selalu gagal; diperbaiki di 0.25.3.
- Klasifikasi: ambangnya tersimpan bersama block model (`clsO`, sama dengan HTML); kelasnya disusun ulang saat proyek dibuka. Grafiknya dua
  bidang (tonase bertumpuk, kadar) tanpa sumbu ganda.
- Ekspor `.mdl`: atribut asli ditulis dengan desimal terpendek yang tepat. Blok yang tidak sejajar kisi octree ditolak dengan petunjuk memakai CSV.
- Layout: skala dibulatkan ke 1 : N yang sebenarnya; 3D dan penampang ikut bisa dicetak. String domain belum digambar di 3D dan peta.
- Dua bahasa saja, Indonesia dan Inggris. Isi berkas ekspor tetap memakai bahasa yang sama dengan HTML.
- Demo berjalan langsung di aplikasi; tidak ada video demo. Ekspor database ke CSV belum ada.
