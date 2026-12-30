# Mulai di sini — Ore Works (folder `ore-works/`)

Folder ini berisi semua yang dibutuhkan untuk melanjutkan Ore Works di repo gabungan Mining-and-Geological-Software
(bersama GC-Ex dan aplikasi lain), tanpa monorepo GC-Ex lama. Semua jalur di bawah relatif terhadap `ore-works/`,
kecuali workflow CI yang ada di akar repo: `.github/workflows/ore-works.yml`. Memori dan riwayat percakapan sesi lama tidak ikut: yang tersisa hanya isi repo ini.

## 1. Yang dibutuhkan
| Kebutuhan | Keterangan |
|---|---|
| Repo `Mining-and-Geological-Software` | repo gabungan; Ore Works di folder `ore-works/` |
| Akun Claude (Pro / Max / Team) dengan Claude Code | claude.ai/code atau aplikasi desktop |
| GitHub tersambung ke Claude | Claude Code meminta pemasangan GitHub App pada repo itu saat pertama dipakai |
| Preferensi akun Claude | isi ulang: "Jawab dalam Bahasa Indonesia", skill yang biasa dipakai. Preferensi tidak ikut pindah akun |
| Kunci privat lisensi `GCEx_KUNCI_PRIVAT_LISENSI.json` | hanya untuk menerbitkan lisensi installer HTML/Electron. Simpan offline; **jangan** diunggah ke repo / Claude |
| Project `.owproj` nyata | tetap di komputer pemilik, untuk uji akhir manual. Tidak masuk repo |
| Komputer Windows 10/11 64-bit | uji akhir exe native & installer (CI hanya membangun, tidak mencoba di layar sungguhan) |

## 2. Isi repo
| Folder | Isi |
|---|---|
| `oreworks-rs/` | Ore Works native (Rust). `src/` kode, `tests/` uji integrasi + fikstur sintetis, `vendor/egui` egui bertambal, `aset/` font, kamus bahasa, demo, `alat/` skrip (uji GUI headless, rekam video demo, kemas zip) |
| `app-ow/index.html` | Ore Works HTML lengkap (three.js) — acuan perilaku untuk port ke Rust |
| `web-src-ow/` | skrip pembantu HTML (cap versi, sisip demo / GeoTIFF / manifold) |
| `electron/`, `builder-ow.json`, `package.json`, `build/` | pembungkus desktop Electron untuk HTML + ikon |
| `docs/tutorial-ow/` | tutorial PDF, Tentang Ore Works, Tentang / About Studio Analisis, skrip pembangun PDF, data latihan fiktif |
| `legal/`, `legal-ow/` | syarat penggunaan, penafian merek, lisensi pihak ketiga |
| `tools/uji/` | uji regresi HTML (`uji_regresi_ow.py`) dan native (`uji_regresi_ow_native.py`) |
| `tools/lisensi/` | alat penerbit lisensi offline (tanpa kunci privat) |
| `../.github/workflows/ore-works.yml` | CI di akar repo: uji → bangun → Release `ore-works-v<versi>` |

Catatan: `oreworks-rs/SERAH_TERIMA.md` ditulis saat Ore Works masih di monorepo GC-Ex. Rujukan di sana ke
`build-windows.yml`, `tools/rilis/kemas_rilis.py`, dan `docs/PANDUAN_INSTALL.md` kini diganti oleh
`.github/workflows/ore-works.yml` (akar repo) dan `ore-works/README.md`.

## 3. Keadaan saat dipisahkan
- Native **0.28.6**: semua modul Ore Works HTML 0.40.2 sudah dimigrasikan (`oreworks-rs/MIGRASI.md`), 177 uji Rust
  lulus, zip portabel tanpa VC++ Redistributable.
- HTML/Electron **0.40.7**.
- Pekerjaan berikutnya (lihat juga `oreworks-rs/SERAH_TERIMA.md`):
  1. uji exe native di Windows sungguhan (buka `.owproj` nyata, demo, simpan, ekspor);
  2. terjemahan ES / SU belum lengkap (EN sudah);
  3. dokumen "Tentang" untuk Studio Pemodelan dan Studio Pemetaan (pola: `docs/tutorial-ow/src/tentang_analisis/`);
  4. installer native (NSIS per-pengguna) bila diminta;
  5. ikuti setiap perubahan `app-ow/index.html` ke Rust.

## 4. Perintah penting (jalankan dari folder `ore-works/`)
```bash
cd oreworks-rs && nice cargo test --release            # semua uji Rust
cd oreworks-rs && nice cargo build --release           # oreworks + ow-render (Linux)
python tools/uji/uji_regresi_ow_native.py --cepat      # pemeriksaan cepat native
python tools/uji/uji_regresi_ow.py                     # uji HTML (pip install playwright; python -m playwright install chromium)
bash oreworks-rs/alat/jalan_gui.sh                     # GUI headless (Xvfb) untuk uji / tangkapan layar
bash oreworks-rs/alat/rekam_video.sh vid-ana out.mp4   # rekam video demo (ffmpeg)
python docs/tutorial-ow/src/tentang_analisis/bangun_tentang_analisis.py   # PDF Tentang Studio Analisis (reportlab)
```
Paket Linux yang dipakai di kontainer: `build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
libgl1-mesa-dev xvfb ffmpeg fonts-dejavu` + Rust stable + Python 3 (`reportlab`, `playwright`).
