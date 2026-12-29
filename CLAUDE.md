# Aturan repo (untuk setiap sesi Claude)

Repo ini berisi banyak software, masing-masing di foldernya sendiri. Jawab dalam **Bahasa Indonesia**, singkat.

- Sebelum mengerjakan GC-Ex (termasuk perintah "Kerjakan P08" dan sejenisnya), baca `GCEx/CLAUDE.md`. Semua jalur dan perintah di
  dalamnya dihitung dari folder `GCEx/`; hanya workflow yang tetap di `.github/workflows/` di akar repo.

- **Ore Works** — folder `ore-works/`: mulai dari `ore-works/MULAI_DI_SINI.md`, aturan di `ore-works/CLAUDE.md`, CI `.github/workflows/ore-works.yml` (Release `ore-works-v<versi>`).

- **Nugget Wolf** — folder `nugget-wolf/`: aturan di `nugget-wolf/CLAUDE.md`, CI `.github/workflows/nugget-wolf.yml` (Release `nugget-wolf-v<versi>`).

## GC-Ex Block Model HA: folder `block-model/`

- Tugas yang menyebut "Block Model" (mis. "Kerjakan P08 Block Model"): baca `block-model/CLAUDE.md`, lalu berkas berawalan nomor itu di `block-model/prompt/`.
- Aturan di `block-model/CLAUDE.md` berlaku untuk folder itu saja. Jangan mengubah folder aplikasi lain dalam tugas yang sama.
- Bila pemilik hanya menyebut "P08" tanpa nama aplikasi, tanyakan aplikasi mana.
