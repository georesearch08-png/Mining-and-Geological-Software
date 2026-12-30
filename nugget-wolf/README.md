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
   Nama unsur dan satuan (g/t atau %) mengikuti judul kolom kadar dan bisa dibetulkan di simpul Komposit.
2. **Domain & flag**: domain dari wireframe atau dari kolom CSV. Isi density dan top-cut yang sama dengan saat kriging.
   Tab **Top-cut**: histogram, log-probability plot, dan akibat sebuah nilai potong (komposit terpotong, CV, logam hilang).
3. **Variogram model**: nugget, sill, range, dan arah untuk setiap domain. Pakai variogram kadar asli, bukan normal scores.
   Tab **Variogram**: variogram eksperimental segala arah, sepanjang lubang, atau searah sumbu model, dengan kurva model di atasnya.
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
- Teori SMU: discrete Gaussian model pada komposit yang di-decluster dengan volume nearest neighbour.

## Batas versi ini
- Block model harus tidak terotasi. Titik tengah blok menentukan domainnya.
- Information effect belum dihitung.
- Model variogram dipas dengan tangan (belum ada pas otomatis). Kode litologi belum bisa digabung menjadi satu domain di aplikasi.
- Rentang simulasi agak terlalu sempit: pada 40 endapan buatan, nilai sebenarnya masuk P10–P90 71 %, bukan 80 %. Variogram dan volume
  wireframe dianggap pasti.
- Belum dibandingkan dengan Isatis, Surpac, atau perangkat lunak lain.
- Hasil adalah bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi JORC / KCMI tetap wewenang Competent Person.
