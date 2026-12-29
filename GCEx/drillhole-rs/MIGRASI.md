# GC-Ex Drill Hole native (Rust)

Port bertahap dari versi HTML (`web-src-dh/`, `app-dh/index.html`). Tampilannya mengikuti versi HTML 0.25; aturannya ada di
`../rujukan/KEPUTUSAN_BERLAKU.md`, bagian "Tampilan Drill Hole sejak 0.25". Versi HTML tetap yang dirilis sampai semua tahap selesai.

- `dh-core`: hitungan, tanpa jendela. `dh-app`: jendela (egui + wgpu), exe `GCEx-DrillHole`.
- Cara kerja tiap tahap: rekam jawaban HTML (`alat/`, Playwright) ke `data/`, buat uji paritas di `dh-core/tests/`, baru port dan buat jendelanya.

## Perintah (dari folder ini)

```
cargo test                                             # semua uji, termasuk uji jendela tanpa layar
cargo build -p dh-app --release                        # exe
cargo run -p dh-app --features potret -- --potret DIR  # gambar tiap tampilan, data latihan (Linux: xvfb-run + lavapipe)
python alat/rekam_bor.py                               # rekam ulang jawaban HTML (dari folder GCEx/)
```

## Tahap

| Tahap | Isi | Status |
|---|---|---|
| 1 | Dua jalan masuk, import CSV/TXT, validasi, 3D, Level plan, Penampang, Split, Log lubang, statistik | selesai |
| 2 | Simpan dan buka proyek, import Excel, topografi, wireframe, block model acuan, gerbang lisensi | belum |
| 3 | Domain Estimasi dan Ore Geometry | belum |
| 4 | Geostatistik, Model Estimation, Studio Estimasi | belum |
| 5 | Reporting, layout dan ekspor, demo, bahasa Inggris, tema lain, rilis Windows | belum |

Exe tahap 1 belum punya gerbang lisensi, jadi tidak ikut Release; CI hanya menyimpannya sebagai artifact.

## Disalin dari Block Model native

`block-model/blockmodel-rs/bm-app/src`: `kamera.rs` (utuh), `render3d.rs` (garis dan segitiga saja, satu set buffer per area gambar).
Sengaja disalin, bukan dirujuk: tiap software di repo ini berdiri sendiri.

## Beda yang disengaja dari HTML

- Pemisah kolom CSV diambil dari baris pertama yang punya pemisah, jadi baris judul di atas tabel tidak merusak pembacaan.
- Penampang baku memakai dip direction 180° (barat di kiri, dilihat ke utara); HTML memulai dengan bidang mendatar.
- Ujung penampang diberi nama arah (B, T, U, S), sehingga kompas tidak ditampilkan di Penampang.
- Angka ditulis dengan titik ribuan dan koma desimal.
- Pemeriksaan "Litologi kosong" belum dibuat.
