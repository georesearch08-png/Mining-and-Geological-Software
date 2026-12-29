# GC-Ex Drillhole HA

Aplikasi Windows luring untuk pemodelan geologi dan estimasi sumber daya dari data bor. Dimulai dari GC-Ex Drillhole 0.24.134.

**Cara melanjutkan (cukup dari HP):** buka sesi Claude Code di repo ini, lalu ketik salah satu:

| Ketik | Hasilnya | Kapan |
|---|---|---|
| `Kerjakan P08` | Memperbaiki sub-blok di batas topografi dan desain | Pertama |
| `Kerjakan P09` + lembar isian Surpac | Mencocokkan hitungan dengan Surpac | Sesudah uji Surpac |
| `Kerjakan P10` + `uji_b.mdl` | Block model berotasi | Sesudah uji Surpac |
| `Kerjakan P01` + kunci publik | Memasang kunci lisensi baru | Saat ada laptop |
| `Kerjakan P11` | Sisa pekerjaan tertunda | Kapan saja |
| `Kerjakan P12` | Rilis | Bila sudah siap |

**Isi:** `spesifikasi/` (fungsi, hitungan, batas permukaan, format, pekerjaan tertunda) · `uji_emas/` (kunci jawaban dan uji Surpac) ·
`rujukan/` (dokumen repo lama) · `skill/` · selebihnya kode aplikasi.

**Status jujur:** hasil "sama persis dengan Surpac" belum terbukti. Belum ada laporan Surpac untuk uji A sampai D.
Jangan membuka `uji_emas/ANGKA_PEMBANDING_buka_belakangan/` sebelum uji Surpac selesai.
