# P07 — Reporting block model (jalur B)

```
Baca spesifikasi/02_HITUNGAN.md bagian 11–12 dan SELURUH spesifikasi/03_BATAS_PERMUKAAN.md.

1. inti/tin: Z minimum dan maksimum permukaan di (x, y); di luar segitiga = kosong.
2. inti/laporan: urutan saringan persis bagian 11. Blok induk dipecah ke sub-blok minimum. Sejak awal terapkan perbaikan 4a–4d di 03.
3. Pilihan cara di batas permukaan: pusat sub-blok minimum, proporsi n × n. Partial percentage disiapkan tetapi disembunyikan sampai P09.
4. Laporan per bench, kategori, domain, desain pit, dan topo-ke-topo; tabel jumlah blok terbuang per alasan; CSV.
5. Uji: laporan_js.json (termasuk blok induk) dan uji_permukaan_app.py --ketat. Uji itu memakai nama fungsi versi lama; buat penghubung kecil
   untuk aplikasi baru, angka harapannya jangan diubah.
```

**Lulus bila:** semua kasus laporan_js.json sama, dan S1–S5 lulus dengan `--ketat`.
