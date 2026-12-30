# 04 — Format berkas

Diturunkan dari pembaca/penulis GC-Ex dan uji baca-tulis. Bukan dokumentasi resmi Surpac.

## 1. Block model Surpac `.mdl` (Version 4.0)
Biner, **big-endian**, octree. Contoh penulis yang ringkas: `uji_emas/permukaan/mdl_tulis.py`
(hasilnya sama byte demi byte dengan penulis GC-Ex pada 8.320 blok).

| Urutan | Isi |
|---|---|
| 1 | `### Block Model ###\nVersion 4.0\n`, lalu satu byte 0 |
| 2 | nama berkas + 0, lalu deskripsi model + 0 (boleh kosong) |
| 3 | tiga int32: 1, tingkat blok induk, L (L = tingkat sub-blok minimum); penulis GC-Ex mengisi keduanya L |
| 4 | sembilan float64: sudut minimum X, Y, Z; ukuran akar X, Y, Z; panjang model X, Y, Z |
| 5 | int32 rotasi (0), int32 jumlah atribut |
| 6 | per atribut: nama + 0, int32 kalkulasi (0/1), int32 desimal, lalu tipe dan nilai bawaan |
| 7 | int32 0 |
| 8 | rekaman blok: 2 × uint32 kunci + nilai atribut, **urut menurut octree** |
| 9 | penutup `FF FF FF E0 FF FF FF FF` |

- **L wajib ≥ 10** (maksimum 19). Kurang dari itu Surpac hanya membaca satu blok. Bila model kecil, ukuran akar diperbesar.
- Ukuran sel tingkat `l` = akar ÷ 2ˡ. Ukuran minimum = akar ÷ 2ᴸ pada berkas buatan GC-Ex dan pada ekspor Leapfrog Geo (diperiksa terhadap CSV-nya, 30 Des 2026); pada berkas yang disimpan Surpac sendiri **belum diperiksa**.
- Kunci: digit tingkat = `x·4 + y·2 + z`. Tingkat 1–3 di bit 5 ke atas, 4–9 di bit 14 ke atas, ≥ 10 di kata kedua. Lima bit terendah kata pertama = tingkat blok.
- Tipe: 1 integer (int32), 2 real (float64), 3 karakter. Karakter disimpan sebagai kode; kode negatif + teks + 0 saat teks itu pertama kali muncul.
- Atribut kalkulasi menyimpan rumus (mis. `IIF(...)`), tidak punya nilai per blok; dihitung saat dibaca. Teks boleh berpetik tunggal atau ganda.
- Atribut bisa punya deskripsi (teks + 0). Lebar nilai bawaan bervariasi, jadi pembaca harus mencoba beberapa lebar lalu memeriksa
  bahwa atribut berikutnya terbaca sah (`web-src/mdlattr.js`).
- **Berkas berotasi** (Block Model HTML 0.24.131, native 0.14.0; Drill Hole HTML 0.25.6) dikenali dari baris `Rotated` sesudah `Version 4.0`.
  Susunannya dipelajari dari dua ekspor Leapfrog Geo dan cocok dengan CSV-nya pada 1.242.423 blok; berkas berotasi yang disimpan **Surpac sendiri**
  (`uji_b.mdl`) belum pernah diperiksa. Bedanya dari tabel di atas:
  - urutan 3 menjadi lima int32: 2, tingkat blok induk, tingkat minimum sumbu X, Y, Z. Angka pertama selain 2 ditolak dengan pesan jelas;
  - sesudah urutan 4 ada enam belas float64: matriks 4 × 4 per baris. Lapangan = sudut asal + matriks × koordinat lokal (kolom = arah sumbu X, Y, Z model);
  - kunci 64 bit = kata kedua × 2³² + kata pertama; empat bit terendah = tingkat, lalu mulai bit 4 per tingkat: bit Z, Y, X. Sumbu yang sudah mencapai
    tingkat minimumnya tidak punya bit. Ukuran per sumbu = akar ÷ 2^min(tingkat, minimum sumbu itu);
  - penutup `FF FF FF F0 FF FF FF FF`; angka kosong −1e30 (dibaca sebagai kosong, juga pada berkas biasa).
  - Menulis berkas berotasi belum didukung dan ditolak. Kunci jawaban: `uji_emas/rotasi/`, dibuat `tools/uji/mdl_rotasi.py` tanpa kode GC-Ex.
- Atribut asli dan yang tidak dikenal harus bertahan saat ekspor kembali.

## 2. `.str` dan `.dtm` Surpac
- `.str`: baris judul, baris sumbu, lalu `nomor, Y, X, Z, D1, D2, …`; baris `0, 0, 0, 0,` menutup segmen; `END`. **Y (Northing) lebih dulu.**
- `.dtm` ASCII: `OBJECT, 1,` / `TRISOLATION, 1, neighbours=yes,validated=true,closed=no` / `id, a, b, c, n1, n2, n3,` / `END`. Nomor titik mengacu urutan di
  `.str` pasangannya. Akhir baris CRLF.
- `.dtm` biner juga ada; pembacanya `SA.readMeshes` di `web-src/gcex_base.html` (uji `tools/uji/uji_dtm_biner.js`).
- Warna nomor string dari `.ssi`; bila tidak ada, palet bawaan Surpac.

## 3. Data bor dan channel (As-Mined)
collar (lubang, X, Y, Z, kedalaman), survey (lubang, kedalaman, dip, azimut), assay (lubang, dari, sampai, unsur…); atau titik channel X, Y, Z + kadar.
Kolom dikenali dari nama, bisa dipetakan ulang, dan pilihannya diingat. Cara memasukkan: Ganti, Upsert, atau Append.

## 4. CSV block model
Pusat blok + atribut. Bila kolom ukuran tidak ada, ukuran dihitung dari **semua** baris, bukan cuplikan (bug volume 4 kali; diperbaiki di 0.24.126).
Sudut rotasi (Bearing) diisi saat impor CSV; pada `.mdl` rotasinya dibaca dari berkas (bagian 1).

## 5. Keluaran dig block dan as-mined
- `.str` teks dan biner: nomor string = nomor kelas; deskripsi D1, D2, … memuat nama, tonase, kadar.
- DXF: layer = nomor string, warna AutoCAD terdekat; kepala lengkap (TABLES, LAYER, EXTMIN/EXTMAX) supaya terbuka benar di Surpac.
- `.ssi`: gaya warna string, dan skema warna rentang kadar (`0;0.4;1;3;999~range`).
- Register As-Mined: `.xlsx` ditulis langsung, tanpa Excel. Belum dicoba di Excel sungguhan (05 butir A12).

## 6. Proyek
- `.dh3d` dan `.prj` = JSON berisi pengaturan flitch, dig block, string, poligon as-mined, register, tampilan, dan **rujukan** ke berkas sumber.
- Nama aplikasi di dalam berkas tetap `GC-Ex Block Model`, supaya proyek versi lama, HA, dan native saling terbuka.
- Folder proyek berisi `gcex_project.json`, berkas kunci (mencegah dua komputer menyimpan bersamaan), dan `gcex_proyek.db` (SQLite: tabel dig block,
  as-mined, dan riwayatnya).
- Syarat: simpan → buka di komputer lain memberi dig block, tonase, dan laporan identik.
