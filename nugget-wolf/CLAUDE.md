# Aturan Nugget Wolf (untuk setiap sesi Claude)

Jalur dihitung dari `nugget-wolf/`. Ubah hanya folder ini dan `.github/workflows/nugget-wolf.yml`. Baca `README.md` dulu.
Pemilik seorang geolog, bukan programmer: jawab dalam Bahasa Indonesia, singkat.

- `nw-core/`: semua hitungan, tanpa tampilan. `nw-app/`: tampilan egui untuk exe dan HTML. `web/`: pembungkus HTML.
- Fungsi matematika di `nw-core` memakai `libm`, bukan `f64::ln` dan sejenisnya, supaya angka exe dan HTML identik.
- `nw-core/tests/acuan_ringkasan.csv` dan `acuan_simulasi.csv` mengunci angka. Bila aturan hitung sengaja berubah, sebutkan di PR dan tulis ulang dengan
  `NW_TULIS_ACUAN=1 cargo test --release -p nw-core`. Jangan melemahkan uji.
- `contoh/` seluruhnya rekaan (`cargo run --release -p nw-core --example buat_contoh`). Data proyek nyata, nama perusahaan, Hole ID,
  dan koordinat nyata tidak pernah masuk repo. Dokumen Isatis.neo rahasia: jangan disalin.
- Bila `Cargo.lock` berubah: `python3 legal/buat_lisensi.py`.

## Bangun dan uji
```
cargo test --release
cargo build --locked --release -p nw-app         # exe
python3 web/bangun.py                            # HTML; perlu target wasm32-unknown-unknown dan wasm-bindgen-cli 0.2.131
node web/uji.js dist/Nugget-Wolf-<versi>.html    # angka HTML = acuan; perlu playwright
```
Versi ada di `nw-app/Cargo.toml`. Push ke main menerbitkan Release `nugget-wolf-v<versi>`.
