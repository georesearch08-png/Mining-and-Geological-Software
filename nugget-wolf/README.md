# Nugget Wolf

Menjalankan kriging (atau memeriksa block model yang sudah ada), menilai apakah hasilnya terlalu halus, membandingkan grade-tonasenya
dengan yang semestinya pada ukuran SMU, dan memberi rentang P10 / P50 / P90 lewat simulasi bersyarat.
Tempat uji modul geostatistik sebelum digabung ke GC-Ex Drillhole.

Dua bentuk, satu mesin hitung: exe Windows portabel (`NuggetWolf.exe`) dan satu berkas HTML yang dibuka di browser. Keduanya tanpa
instalasi, tanpa internet, dan data tidak dikirim ke mana pun.

## Cara pakai
1. **Buka data**: komposit (CSV), wireframe domain (.dtm + .str, .dxf, .obj, .msh), dan bila ada block model hasil kriging (CSV).
   Belum punya komposit? Buka CSV **collar, survey, assay** (dan geologi bila litologi di tabel terpisah); jenis tabel dikenali dari
   judul kolomnya. Di simpul **Data bor** isi panjang komposit dan sumber domain (kolom litologi atau wireframe), lalu *Buat komposit*.
   Dengan domain dari kolom litologi, beberapa kode bisa digabung menjadi satu domain (mis. SAP dan RSAP menjadi Saprolit).
   Nama unsur dan satuan (g/t atau %) mengikuti judul kolom kadar dan bisa dibetulkan di simpul Komposit.
2. **Domain & flag**: domain dari wireframe atau dari kolom CSV. Isi density dan top-cut yang sama dengan saat kriging.
   Tab **Top-cut**: histogram, log-probability plot, dan akibat sebuah nilai potong (komposit terpotong, CV, logam hilang).
3. **Variogram model**: nugget, sill, range, dan arah untuk setiap domain. Pakai variogram kadar asli, bukan normal scores.
   Tab **Variogram**: variogram eksperimental segala arah, sepanjang lubang, atau searah sumbu model, dengan kurva model di atasnya.
   *Pas otomatis* di tab itu mengisi nugget, sill dan range dari variogram eksperimental (kuadrat terkecil berbobot).
   *Arah dari wireframe* di panel Variogram model mengisi dip direction, dip dan pitch dari bidang terbaik lewat wireframe domain itu.
   Alur yang dianjurkan: wireframe domain dibuat di Ore Works dari data bor yang sama (solid vein atau solid lapisan, ekspor STR + DTM),
   lalu wireframe dan tabel bor dibuka bersama di sini; komposit dibuat di dalam wireframe.
   Di panel Kriging, tombol *Tipe deposit* mengisi nilai awal pencarian semua domain: **Vein** (pass 0,5 / 1 / 3 × range, 4 komposit per
   lubang, tinggi blok sama dengan lebarnya) atau **Laterit** (pass 1 / 2 / 3 × range, 2 komposit per lubang, blok setinggi komposit). Lebar blok bawaan
   keduanya seperdelapan spasi bor, dibulatkan ke 0,5 m; ukuran blok tetap ditentukan pengguna.
4. **Kriging** bila belum punya block model: *Setel otomatis* membuat blok dari wireframe, menjalankan ordinary kriging multi-pass, dan
   memilih maksimum komposit tiap pass. Bila sudah punya block model, tekan **Hitung**.
5. Lihat tab Kalibrasi dan Grade-tonase.
6. **Simulasi** untuk rentang P10 / P50 / P90. Semua laporan bisa disimpan sebagai CSV.

## Yang dihitung
- Target varians: f = (sill − γ̄(V,V)) / sill, dengan V = SMU.
- Nisbah varians = Var(kriging) / Var(nearest neighbour), per domain dan per pass. Sesuai bila dalam toleransi (bawaan 10 %) dari f.
- Kriging: ordinary kriging blok (4 × 4 × 4 titik), hard boundary, radius searah variogram dalam kelipatan range, batas komposit per lubang.
- Setel otomatis: maksimum komposit yang membuat nisbah varians paling dekat ke f. Baik untuk tonase dan kadar global; kesalahan per blok
  justru naik, jadi jangan dipakai untuk grade control.
- Simulasi: turning bands pada normal score, dikondisikan ke komposit. P10 = nilai rendah (10 % realisasi di bawahnya).
- Data bor: desurvey minimum curvature; komposit panjang tetap dipotong dari atas tiap rangkaian sampel berdomain sama, kadar berbobot
  panjang, sisa pendek di ujung digabung ke komposit sebelumnya. Nilai <x dan negatif kecil = ½ batas deteksi; −1 ke bawah = tanpa assay.
- Variogram eksperimental: semivariogram klasik per kelas lag; top-cut domain dipakai. Metal kadar persen dilaporkan dalam ton.
- Block model bisa disimpan sebagai `.mdl` Surpac 4.0 (menu Laporan). Penulisnya disalin dari GC-Ex Drill Hole: octree paling sedikit
  10 tingkat, rekaman urut octree, atribut kosong = -99; sebuah uji mengunci keluarannya sama byte demi byte dengan engine Drill Hole.
- Teori SMU: discrete Gaussian model pada komposit yang di-decluster dengan volume nearest neighbour.

## Batas versi ini
- Block model harus tidak terotasi. Titik tengah blok menentukan domainnya.
- Information effect belum dihitung.
- Pas otomatis variogram memakai satu struktur dan tidak mengubah arah sumbu; sill total dikunci ke varians komposit. Hasilnya titik awal,
  bukan pengganti pemeriksaan kurva di tiap arah. Model dua struktur tetap diisi dengan tangan.
- Ekspor `.mdl` menolak blok yang tidak sejajar kisi octree (ukuran harus ukuran terkecil x 2^n, sama di ketiga sumbu); pakai CSV untuk itu.
  Berkasnya belum dibuka di Surpac asli.
- Rentang simulasi agak terlalu sempit: pada 40 endapan buatan, nilai sebenarnya masuk P10–P90 71 %, bukan 80 %. Variogram dan volume
  wireframe dianggap pasti.
- Belum dibandingkan dengan Isatis, Surpac, atau perangkat lunak lain.
- Hasil adalah bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi JORC / KCMI tetap wewenang Competent Person.
