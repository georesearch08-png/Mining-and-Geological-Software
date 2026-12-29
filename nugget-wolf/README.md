# Nugget Wolf

Menjalankan kriging (atau memeriksa block model yang sudah ada), menilai apakah hasilnya terlalu halus, membandingkan grade-tonasenya
dengan yang semestinya pada ukuran SMU, dan memberi rentang P10 / P50 / P90 lewat simulasi bersyarat.
Tempat uji modul geostatistik sebelum digabung ke GC-Ex Drillhole.

Dua bentuk, satu mesin hitung: exe Windows portabel (`NuggetWolf.exe`) dan satu berkas HTML yang dibuka di browser. Keduanya tanpa
instalasi, tanpa internet, dan data tidak dikirim ke mana pun.

## Cara pakai
1. **Buka data**: komposit (CSV), wireframe domain (.dtm + .str, .dxf, .obj, .msh), dan bila ada block model hasil kriging (CSV).
2. **Domain & flag**: domain dari wireframe atau dari kolom CSV. Isi density dan top-cut yang sama dengan saat kriging.
3. **Variogram model**: nugget, sill, range, dan arah untuk setiap domain. Pakai variogram kadar asli, bukan normal scores.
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
- Teori SMU: discrete Gaussian model pada komposit yang di-decluster dengan volume nearest neighbour.

## Batas versi ini
- Block model harus tidak terotasi. Titik tengah blok menentukan domainnya.
- Information effect belum dihitung.
- Rentang simulasi agak terlalu sempit: pada 40 endapan buatan, nilai sebenarnya masuk P10–P90 71 %, bukan 80 %. Variogram dan volume
  wireframe dianggap pasti.
- Belum dibandingkan dengan Isatis, Surpac, atau perangkat lunak lain.
- Hasil adalah bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi JORC / KCMI tetap wewenang Competent Person.
