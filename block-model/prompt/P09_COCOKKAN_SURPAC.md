# P09 — Mencocokkan dengan hasil Surpac

Jalankan sesudah Anda mengisi lembar uji A sampai C. Berkas ujinya sama dengan repo Drill Hole, jadi cukup dikerjakan sekali di Surpac lalu
hasilnya dikirim ke kedua repo. Uji D (jejak lubang bor) terutama untuk Drill Hole; di sini hanya menyangkut data bor As-Mined.

```
Saya lampirkan hasil Surpac: PETUNJUK_DAN_ISIAN_AB.xlsx, PETUNJUK_DAN_ISIAN_CD.xlsx, uji_b.mdl.
Angka pembanding ada di uji_emas/ANGKA_PEMBANDING_buka_belakangan/

1. Buat satu tabel: laporan, angka Surpac, angka aplikasi, selisih, dan cara (M1-M4) yang paling dekat. Bedakan selisih pembulatan cetak dari selisih aturan.
2. Simpulkan aturan Surpac dari angkanya, satu per satu:
   a. S1-S3 dan S5: pusat sub-blok minimum?          b. S4 dan uji A octree: apakah blok induk dipecah?
   c. S2-p1/p2/p3: berapa pecahan per ketelitian?    d. L2-L4: aturan poligon dan batas RL (inklusif atau tidak)?
   e. L3 pada uji_a_octree.mdl: 73.250 m3 (induk dipecah) atau 74.750 m3 (induk utuh)? Ini menentukan tonase flitch "cara Surpac".
3. Bila aturan Surpac berbeda dari aplikasi, usulkan perubahannya dan TUNGGU persetujuan saya. Jangan menyesuaikan angka pembanding.
4. Setelah saya setuju: ubah installer (JavaScript + Python) dan native (Rust) sekaligus, jadikan angka Surpac sebagai kasus uji tetap, aktifkan
   partial percentage bila polanya jelas, dan ubah status di spesifikasi/02_HITUNGAN.md dari B menjadi T hanya untuk bagian yang terbukti.
5. Bila e = 73.250: pecah blok induk juga di tonase flitch, dig block, ringkasan, dan as-mined. Sebutkan laporan lama mana yang angkanya berubah.
```

**Lulus bila:** setiap baris S dan L sama dengan Surpac sampai digit yang dicetak, atau selisihnya terjelaskan dan Anda setujui.
