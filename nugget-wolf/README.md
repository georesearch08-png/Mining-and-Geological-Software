# Nugget Wolf

Memeriksa apakah block model hasil kriging terlalu halus, lalu membandingkan grade-tonasenya dengan yang semestinya pada ukuran SMU.
Tempat uji modul geostatistik sebelum digabung ke GC-Ex Drillhole.

Dua bentuk, satu mesin hitung: exe Windows portabel (`NuggetWolf.exe`) dan satu berkas HTML yang dibuka di browser. Keduanya tanpa
instalasi, tanpa internet, dan data tidak dikirim ke mana pun.

## Cara pakai
1. **Buka data**: komposit (CSV), block model hasil kriging (CSV), dan wireframe domain (.dtm + .str, .dxf, .obj, .msh). Boleh sekaligus.
2. **Domain & flag**: domain dari wireframe atau dari kolom CSV. Isi density dan top-cut yang sama dengan saat kriging.
3. **Variogram model**: nugget, sill, range, dan arah untuk setiap domain. Pakai variogram kadar asli, bukan normal scores.
4. **Hitung**, lalu lihat tab Kalibrasi dan Grade-tonase. Laporan bisa disimpan sebagai CSV.

## Yang dihitung
- Target varians: f = (sill − γ̄(V,V)) / sill, dengan V = SMU.
- Nisbah varians = Var(kriging) / Var(nearest neighbour), per domain dan per pass. Sesuai bila dalam toleransi (bawaan 10 %) dari f.
- Teori SMU: discrete Gaussian model pada komposit yang di-decluster dengan volume nearest neighbour.

## Batas versi ini
- Block model harus tidak terotasi. Titik tengah blok menentukan domainnya.
- Information effect belum dihitung; simulasi (P10/P50/P90) belum ada.
- Belum dibandingkan dengan Isatis, Surpac, atau perangkat lunak lain.
- Hasil adalah bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi JORC / KCMI tetap wewenang Competent Person.
