# GC-Ex Block Model HA

**Letak:** aplikasi ini tinggal di folder `block-model/` pada repo yang juga memuat aplikasi lain. Semua jalur dan perintah di dokumen folder ini
dihitung dari `block-model/` (`cd block-model` dulu). Ubah hanya folder ini dan `.github/workflows/build-bm.yml`; folder aplikasi lain jangan disentuh.
Release aplikasi ini bertanda `bm-v<versi>`; build hanya berjalan bila isi folder ini berubah.

Aplikasi Windows luring untuk grade control harian: block model, flitch, dig block, as-mined, dan laporan tonase × kadar.
Dua versi dari satu fungsi: **versi installer** (dimulai dari 0.24.128) dan **versi native portabel** satu exe tanpa instalasi (0.12.0).

**Cara melanjutkan (cukup dari HP):** buka sesi Claude Code di repo ini, lalu ketik salah satu:

| Ketik | Hasilnya | Kapan |
|---|---|---|
| `Kerjakan P08 Block Model` | Memperbaiki sub-blok di batas topografi dan desain | Pertama |
| `Kerjakan P09 Block Model` + lembar isian Surpac | Mencocokkan hitungan dengan Surpac, termasuk flitch dan as-mined | Sesudah uji Surpac |
| `Kerjakan P10 Block Model` + `uji_b.mdl` | Block model berotasi | Sesudah uji Surpac |
| `Kerjakan P01 Block Model` + kunci publik | Memasang kunci lisensi baru | Saat ada laptop |
| `Kerjakan P11 Block Model` | Sisa pekerjaan dan keputusan tertunda | Kapan saja |
| `Kerjakan P12 Block Model` | Rilis | Bila sudah siap |

**Isi:** `spesifikasi/` (fungsi, hitungan, batas permukaan, format, pekerjaan tertunda) · `uji_emas/` (kunci jawaban dan uji Surpac) ·
`rujukan/` (dokumen repo lama) · `skill/` · `blockmodel-rs/` (versi native) · selebihnya versi installer.

**Status jujur:** hasil "sama persis dengan Surpac" belum terbukti. Belum ada laporan Surpac untuk uji A sampai C.
Jangan membuka `uji_emas/ANGKA_PEMBANDING_buka_belakangan/` sebelum uji Surpac selesai.
