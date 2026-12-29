# P01B — Jalur B: kerangka kosong

```
Baca spesifikasi/01_FUNGSI.md. Bangun kerangka aplikasi baru; kode_acuan/ hanya rujukan, jangan dipindahkan ke akar.

1. Struktur: inti/ (fungsi hitung murni), tampilan/, backend/, electron/, tools/uji/, dan skrip build yang menghasilkan satu berkas app-dh/index.html
   tanpa sumber dari internet.
2. Salin dari kode_acuan/: electron/, builder-dh.json, build/, legal/, legal-gcex/, backend/ (pembungkus, bukan rumus). Ini kode pembungkus yang sudah
   teruji di Windows; menulis ulang tidak memberi manfaat.
3. Halaman: Project Tree di kiri, tampilan 3D di tengah, panel Properti. Semua node ada, isinya "belum dikerjakan".
4. Uji: tools/uji/jalankan_semua.py yang menjalankan semua uji paralel dan mencetak LULUS / GAGAL per kasus.
5. Tabel kemajuan spesifikasi/KEMAJUAN.md: satu baris per fungsi di 01 bagian 2, dengan status dan uji yang menjaganya.
Terapkan keputusan di 05 bagian D dengan tools/identitas_klon.py.
```

**Lulus bila:** aplikasi terbuka tanpa galat di Electron, gerbang lisensi berfungsi, permintaan backend tanpa token ditolak (401), dan build dua kali menghasilkan berkas yang sama.
