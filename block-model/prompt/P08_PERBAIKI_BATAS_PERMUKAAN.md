# P08 — Memperbaiki sub-blok di batas permukaan

```
Baca SELURUH spesifikasi/03_BATAS_PERMUKAAN.md. Perbaiki butir 4a, 4b, 4c, 4d di versi installer DAN native.

Titik kerja installer: web-src/rpsub.js (rpSubMin, rpSubN), rpRun di web-src/rpbm.js, web-src/mdlsum.js, web-src/rppit.js,
web-src/mdlbig.js, backend/gcex_backend/laporan.py dan mdl_io.py.
Titik kerja native: blockmodel-rs/bm-core/src/reporting.rs (SubMin), ringkas.rs, topopit.rs, permukaan.rs, mdl.rs.
JavaScript, Python, dan Rust wajib memberi angka yang sama.

1. Tunjukkan dulu kegagalannya: uji_permukaan_app.py --ketat GAGAL di S4 (24.000 m3, harap 24.750 m3).
2. Tambah uji permukaan yang sama untuk native (S1 sampai S5 dari uji_emas/permukaan/jawaban_permukaan.json) dan tunjukkan S4 di sana.
3. 4a: ukuran minimum dari isian pemakai, header .mdl, blok terkecil seluruh berkas, lalu blok termuat dengan peringatan. Simpan di proyek; cetak
   nilainya dan sumbernya di laporan. Sebelum percaya pada header, periksa header .mdl asli Surpac: saya hanya mengirim angka akar, L, dan
   blok terkecilnya, bukan berkasnya.
4. 4b: kunci permukaan memakai koordinat sebenarnya. Tambah kasus sub-blok 0,25 m di permukaan miring.
5. 4c: filter area memakai kotak blok. Tambah kasus induk 48 m yang pusatnya di luar area.
6. 4d: hitung per kolom, tanpa batas 65.536. Tambah kasus blok yang melewati batas itu, dan ukur waktunya pada 1 juta blok.
7. Tonase flitch dan as-mined TIDAK diubah di tugas ini (lihat 05 butir A6). Itu menunggu laporan L3 Surpac.
8. Bekukan ulang laporan_js.json dan kunci jawaban native hanya bila angkanya berubah karena perbaikan ini; jelaskan setiap perubahan.
9. Naikkan versi, build, jalankan semua uji.
```

**Lulus bila:** `--ketat` lulus di installer dan native; S1, S2, S3, S5 tidak berubah; JavaScript = Python = Rust; waktu laporan tidak lebih dari
1,5 × semula.
