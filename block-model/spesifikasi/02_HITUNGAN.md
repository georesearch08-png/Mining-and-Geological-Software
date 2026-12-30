# 02 — Spesifikasi hitungan (parameter dan rumus)

Dibaca langsung dari kode Block Model 0.24.128 dan native 0.12.0. Kolom "Surpac" menyatakan status bukti: **T** = terbukti sama,
**P** = diperiksa sebagian, **B** = belum terbukti. Tidak ada satu pun yang boleh diubah menjadi T tanpa laporan Surpac pemilik.

| Bagian | Isi | Surpac |
|---|---|---|
| 2 | Tonase flitch dan dig block | **B**, kemungkinan berbeda pada model octree |
| 3 | Dig block otomatis | tidak ada padanannya di Surpac |
| 4 | As-Mined | B |
| 5 | Solid Vein Aktual (trial) | B |
| 6 | Reporting tanpa permukaan | B (uji A dan B menunggu) |
| 7 | Reporting di batas permukaan | B (uji C menunggu), lihat 03 |
| 8 | Model berotasi | B (uji B menunggu) |

## 1. Dasar
- Koordinat lokal = koordinat asli − offset; `offX = floor(minX/1000)*1000`, sama untuk Y. Z tidak digeser.
- Kadar ≤ −90 dianggap tidak ada data (di `.mdl` / CSV biasanya −99).
- `Tonase = volume × SG`. SG bawaan **2,6**. SG kosong atau ≤ 0: memakai nilai bawaan atribut di `.mdl` (seperti Surpac); pilihan lain 0 atau pengganti.
- Logam: g/t dan ppm → gram (`t × kadar`); ppb → `t × kadar / 1000`; % → ton (`t × kadar / 100`).
- Hitungan 64 bit; atribut dan SG disimpan 32 bit di memori.

## 2. Flitch dan tonase dig block

| Parameter | Bawaan |
|---|---|
| Tinggi flitch | 1,5 m |
| Cara tonase | **Seperti Surpac** |
| Komposit flitch | semua blok yang tumpang tindih |
| Waste pengisi (hanya cara Presisi) | nyala, kadar 0, SG = SG tetap |

- **Seperti Surpac**: blok dihitung utuh bila pusat XY-nya di dalam poligon (tepat di garis = masuk). Blok induk octree **tidak** dipecah.
- **Presisi (potong)**: luas potongan poligon × tebal irisan blok di flitch.
- Komposit: tebal tiap blok = tumpang tindihnya dengan flitch. Pilihan RL tengah: hanya blok yang memotong RL tengah (`bawah ≤ z < atas`), tebal = tinggi flitch.
- Kadar ditimbang **tonase**; blok tanpa kadar tidak ikut penimbang kadar.
- **Temuan yang belum diputuskan:** poligon dan RL yang sama pada model octree memberi 74.750 m³ di flitch dan 73.250 m³ di Reporting.
  Penentunya laporan L3 Surpac untuk `uji_a_octree.mdl` (05 butir A6). Jangan diubah sebelum itu.

## 3. Dig block otomatis

| Parameter | Bawaan |
|---|---|
| Lebar minimum | 1,5 m (yang lebih sempit dilebarkan) |
| Luas minimum | 5 m² |
| Isi lubang, tutup celah, satu tubuh | nyala |
| Jarak gabung | 3 m |
| Kehalusan | 3 m |
| Kelas LG | 0,4 sampai < 1 (string 14, `#7ee04a`) |
| Kelas HG | ≥ 1 (string 17, `#ff1a1a`) |
| Garis ganda (flag) | nyala, masuk 0,5 m |
| Tujuan bawaan | R418 |

- Kisi = ukuran blok terkecil; batas 16 juta sel. Kadar per kolom XY ditimbang tebal × SG.
- Urutan: kelas per kolom → lebar minimum → tutup celah dan lubang → gabung → garis luar → dihaluskan → **dihitung ulang** dengan tonase bagian 2;
  poligon yang kadarnya jatuh di bawah batas kelas dibuang.
- Flag: komposit unsur di dalam poligon melewati COG; flag kategori kena bila ≥ 50% tonase. Sulfida: kode SF, SULFIDE, SULPHIDE, SUL; batas SxS 0,8.
- Aturan tujuan: LG tanpa sulfida → S340; LG sulfida → S370; HG → R418.
- Nama: `{DATE}{SHIFT}_{ZONE}_{MAT}_{TOP}-{BOT}_{DEST}_{NO}`.
- Satu nomor string = satu warna. Memilih warna membulatkannya ke palet Surpac dan mengisi nomornya; mengetik nomor mengambil warnanya.

## 4. As-Mined

| Parameter | Bawaan |
|---|---|
| Cara estimasi | **Koreksi dari model GC** |
| Panjang komposit | 1 m (sah bila ≥ 50% terisi) |
| Radius | 15 m |
| Sampel min / maks | 1 / 12 |
| Variogram | nugget 0,2 · sill 0,8 · range 15 m · sferis, isotropik |
| Diskretisasi | 2 × 2 (pilihan 1 sampai 4) |
| Top-cut | kosong |
| Batas kisi | 5 juta kolom |

- **Koreksi dari model GC**: selisih (komposit − kadar model di titik itu) dikriging sederhana, lalu ditambahkan: `kadar = max(0, kadar_model + Σ bobot × selisih)`.
- **Estimasi penuh**: ordinary kriging dengan pengali Lagrange. Cadangan bila matriksnya gagal: ID², bobot `1/max(0,01, d²)`.
- Kisi = sub-blok terkecil yang termuat; di luar block model memakai kisi yang sama.
- Volume cara Surpac: sel utuh bila pusat XY di dalam poligon dan `dasar < z ≤ puncak`. Cara presisi: luas potongan × bagian Z.
- Lubang bor memakai desurvey tangen; dip negatif = ke bawah.
- **Lantai dan atap** (bawaan proyek baru: dari pick-up survey):
  - pita titik lantai `[dasar − 2, min(puncak − 0,05; dasar + 0,6 × tinggi)]`, atap `[max(dasar + 0,05; puncak − 0,6 × tinggi), puncak + 2]`, buffer 2 m;
  - kurang dari 3 titik = RL nominal flitch;
  - permukaan: segitiga dari titik, di luarnya IDW `1/d²` (16 titik, sel 5 m), dijepit ke pita;
  - atap ≤ lantai dilaporkan "terjepit" dan volumenya 0. Native menulis 0 t; installer 0.24.128 menulis luas × tebal flitch (05 butir A7).
- Kelas: MO 0,3–0,5 (13) · LG 0,5–1 (14) · HG ≥ 1 (17) · WS.
- Tujuan: HG → ROM; LG/MO sulfida → SPL; oksida → SPO; waste → WD.
- Nama: `{PIT}_{RL}_{BLOCK}_{DDMM}{SHIFT}_{ORE}_{DEST}`.
- Tanggal-shift yang dikunci menyimpan angkanya; hitungan ulang tidak mengubahnya.
- Model berotasi **ditolak**.

## 5. Solid Vein Aktual (trial)

| Parameter | Bawaan |
|---|---|
| Jarak sambung antar poligon | 3 m |
| Sisi segitiga maksimum | 12 m |
| Elevasi | permukaan titik, di luarnya IDW radius 6 m |
| Toleransi RL | setengah tinggi flitch (0,75 m) |
| Cara menyambung | *minimum* (pilihan: sama rata, proporsional) |
| SG | dari block model, bila tidak ada 2,6 |
| Lebar zona rekonsiliasi | 3 m |

Pulau yang jaringnya tidak tertutup: di **native** tidak masuk total, laporan, atau CSV, dan rekonsiliasi berhenti sampai poligonnya dibetulkan. Di
**installer** masih dijumlahkan, hanya ditandai (05 butir A7).

## 6. Reporting block model
Urutan saringan per sub-blok: rentang RL → poligon → filter atribut → topografi / desain → DTM tambahan → domain → kadar tidak sah (≤ −90) → SG →
proporsi 0. Urutannya wajib sama karena jumlah blok terbuang per alasan ditampilkan.

- **Blok induk dipecah** ke sub-blok minimum; tiap sub-blok dinilai dari pusatnya. Rinciannya di 03.
- Rentang RL **inklusif**. Kelompok bench Reporting `floor((z − acuan)/tinggi + 1e-9)`; *Ringkasan per RL* `ceil((z − acuan)/tinggi − 1e-9) − 1`, yaitu
  (bawah, atas]. Kedua aturan berbeda bila pusat tepat di batas bench.
- Tinggi bench = tinggi flitch bila ada, selain itu 5 m; acuan = RL atas flitch, selain itu 0.
- Cut-off: `kadar ≥ cut-off`. Bawaan 0; 0,3; 0,5; 1; 2. Atribut laporan maksimum 4. Proporsi: mati.

## 7. Permukaan
- Berkas `.dtm` / 3DFACE dipakai apa adanya. **Untuk hasil setara Surpac pakai `.dtm` yang sama dengan Surpac** lewat Data Referensi (03 bagian 8).
- Dari string: dirapatkan tiap 2 m, titik < 1 mm disatukan, Delaunay, segitiga dengan sisi > 8 × median dibuang (untuk string hanya dari tepi luar).
- Titik sebaran tanpa segitiga: IDW `1/d²`, sel 10 m, radius 1–3 sel, minimum 3 titik.
- Ukuran sub-blok minimum: isian pemakai, lalu header `.mdl`, lalu blok terkecil di berkas, lalu blok terkecil yang dimuat (03 bagian 4a).

## 8. Model berotasi
- Bearing = azimut sumbu X blok, searah jarum jam dari utara; **90 = tidak diputar**. Anggapan ini belum dibuktikan (uji B).
- `.mdl` berotasi: pusat blok diputar ke lapangan, sisi blok mengikuti sumbu model, juga bila sumbu tegaknya miring (04 bagian 1).
- Laporan dan ringkasan per RL: blok dibagi ke sub-blok minimum di sumbunya sendiri, pusat tiap sub-blok diputar ke lapangan, lalu dinilai satu per
  satu (RL, poligon, permukaan, domain, bench). Proporsi volume terhadap permukaan **ditolak** untuk model berotasi.
- Model **miring** (sumbu Z tidak tegak): flitch, dig block, dan as-mined ditolak di installer dan native, karena bloknya tidak bertumpuk tegak.
- Hanya diputar mendatar (Bearing): di installer tonase flitch, dig block otomatis, dan as-mined **ditolak**. Native: tonase dan dig block dihitung di kerangka model; as-mined ditolak.

## 9. Kunci jawaban
| Berkas | Menguji |
|---|---|
| `backend/tests/data/laporan_js.json` | Reporting JavaScript = Python, termasuk blok induk |
| `blockmodel-rs/data/` | native = HTML 0.24.127 (bagian C, D, E dari `uji_regresi_bm_native.py`) |
| `uji_emas/permukaan/` | batas topografi dan desain, dihitung tanpa kode GC-Ex |
| `uji_emas/surpac_AB`, `surpac_CD` | untuk dijalankan di Surpac |

Dua berkas pertama berasal dari kode GC-Ex sendiri. Jadi mereka membuktikan **sama dengan versi lama**, bukan sama dengan Surpac.
