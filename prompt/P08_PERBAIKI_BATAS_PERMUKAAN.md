# P08 — Memperbaiki sub-blok di batas permukaan

```
Baca SELURUH spesifikasi/03_BATAS_PERMUKAAN.md. Perbaiki butir 4a, 4b, 4c, 4d di versi asli.

Titik kerja: web-src/rpsub.js (rpSubMin, rpSubN), rpRun di web-src-dh/gcex_dh_base.html, web-src/mdlsum.js, web-src/rppit.js,
web-src/mdlbig.js, web-src-dh/mdlbig_dh.js, backend/gcex_backend/laporan.py dan mdl_io.py. JavaScript dan Python wajib tetap sama.

1. Tunjukkan dulu kegagalannya: uji_permukaan_app.py --ketat GAGAL di S4 (24.000 m3, harap 24.750 m3).
2. 4a: ukuran minimum dari isian pemakai, header .mdl, blok terkecil seluruh berkas, lalu blok termuat dengan peringatan. Simpan di proyek; cetak
   nilainya dan sumbernya di laporan. Sebelum percaya pada header, periksa header .mdl asli Surpac: saya hanya mengirim angka akar, L, dan
   blok terkecilnya, bukan berkasnya.
3. 4b: kunci permukaan memakai koordinat sebenarnya. Tambah kasus sub-blok 0,25 m di permukaan miring.
4. 4c: filter area memakai kotak blok. Tambah kasus induk 48 m yang pusatnya di luar area.
5. 4d: hitung per kolom, tanpa batas 65.536. Tambah kasus blok yang melewati batas itu, dan ukur waktunya pada 1 juta blok.
6. Bekukan ulang laporan_js.json hanya bila angkanya berubah karena perbaikan ini; jelaskan setiap perubahan.
7. Naikkan versi, build, jalankan semua uji.
```

**Lulus bila:** `--ketat` lulus; S1, S2, S3, S5 tidak berubah; JavaScript = Python; waktu laporan tidak lebih dari 1,5 × semula.
