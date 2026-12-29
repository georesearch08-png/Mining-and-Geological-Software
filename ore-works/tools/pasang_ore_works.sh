#!/usr/bin/env bash
# Memasang Ore Works ke folder ore-works/ di repo gabungan (Mining-and-Geological-Software).
# Sumber: monorepo GC-Ex publik github.com/habilabdillah19-gcex/gcex-desktop (di-clone dangkal).
# Pakai: bash pasang_ore_works.sh <akar repo tujuan> [checkout gcex-desktop yang sudah ada]
# Tidak meng-commit: periksa hasilnya, lalu commit & push sendiri.
set -euo pipefail
KIT="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$1" && pwd)"; SRC="${2:-}"
git -C "$REPO" rev-parse --git-dir >/dev/null || { echo "bukan repo git: $REPO" >&2; exit 1; }
for x in ore-works oreworks-rs app-ow; do
  [ -e "$REPO/$x" ] && { echo "BERHENTI: $REPO/$x sudah ada (Ore Works sudah terpasang / ikut migrasi lain?). Tidak ada yang diubah." >&2; exit 2; }
done
[ -e "$REPO/.github/workflows/ore-works.yml" ] && { echo "BERHENTI: .github/workflows/ore-works.yml sudah ada." >&2; exit 2; }
if [ -z "$SRC" ]; then
  SRC="$(mktemp -d)/gcex-desktop"
  git clone -q --depth 1 https://github.com/habilabdillah19-gcex/gcex-desktop.git "$SRC"
fi
PATHS="oreworks-rs app-ow web-src-ow docs/tutorial-ow electron legal legal-ow tools/lisensi
       tools/uji/uji_regresi_ow.py builder-ow.json build/ow-icon.ico build/ow-icon.png"
D="$REPO/ore-works"; mkdir -p "$D"
git -C "$SRC" archive HEAD $PATHS | tar -x -C "$D"          # hanya berkas yang dilacak git
cp -a "$KIT/ore-works/." "$D/"
cp "$KIT/pasang_ore_works.sh" "$D/tools/"
mkdir -p "$REPO/.github/workflows"; cp "$KIT/workflow/ore-works.yml" "$REPO/.github/workflows/"
SUMBER=$(git -C "$SRC" rev-parse --short HEAD)
# penunjuk di akar repo (ditambahkan, tidak menimpa isi aplikasi lain)
BARIS='- **Ore Works** — folder `ore-works/`: mulai dari `ore-works/MULAI_DI_SINI.md`, aturan di `ore-works/CLAUDE.md`, CI `.github/workflows/ore-works.yml` (Release `ore-works-v<versi>`).'
for f in README.md CLAUDE.md; do
  P="$REPO/$f"
  if [ ! -f "$P" ]; then
    if [ "$f" = README.md ]; then printf '# Mining and Geological Software\n\nRepo gabungan beberapa aplikasi tambang & geologi. Setiap aplikasi di foldernya sendiri.\n\n## Aplikasi\n' > "$P"
    else printf '# Aturan repo gabungan Mining-and-Geological-Software\n\nSetiap aplikasi di foldernya sendiri dengan aturan sendiri. Baca aturan aplikasi yang sedang dikerjakan; jangan mengubah folder aplikasi lain.\n\n## Aplikasi\n' > "$P"; fi
  fi
  grep -qF 'ore-works/MULAI_DI_SINI.md' "$P" || printf '\n%s\n' "$BARIS" >> "$P"
done
echo "Selesai: $(find "$D" -type f | wc -l) berkas di ore-works/ (sumber gcex-desktop@$SUMBER) + .github/workflows/ore-works.yml"
echo "Versi native: $(grep -m1 '^version' "$D/oreworks-rs/Cargo.toml")"
