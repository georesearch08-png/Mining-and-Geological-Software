#!/usr/bin/env python3
"""Tulis legal/LISENSI_PIHAK_KETIGA.txt dari paket Rust yang ikut di exe dan HTML. Jalankan ulang bila Cargo.lock berubah."""
import json, pathlib, re, subprocess

AKAR = pathlib.Path(__file__).resolve().parent.parent
ikut = set()
for t in ("x86_64-pc-windows-msvc", "wasm32-unknown-unknown"):
    p = subprocess.run(["cargo", "tree", "--locked", "-p", "nw-app", "-e", "normal", "--prefix", "none", "--target", t],
                       cwd=AKAR, check=True, capture_output=True, text=True).stdout
    ikut |= {tuple(b.split()[:2]) for b in p.splitlines() if b.strip()}
meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"], cwd=AKAR, check=True, capture_output=True, text=True).stdout)
teks, daftar = {}, []
for p in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
    if p["source"] is None or (p["name"], "v" + p["version"]) not in ikut:
        continue
    n = f"{p['name']} {p['version']}"
    daftar.append(f"{n}: {p['license'] or 'lihat teks'}")
    for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and re.match(r"(licen[cs]e|copying|notice)", f.name, re.I):
            teks.setdefault(f.read_text(encoding="utf-8", errors="replace").strip(), []).append(n)
garis = "=" * 78
isi = ["Nugget Wolf: LISENSI PIHAK KETIGA / THIRD-PARTY LICENSES", garis, "", *daftar, ""]
for t, n in teks.items():
    isi += [garis, "Berlaku untuk: " + ", ".join(n), garis, t, ""]
(AKAR / "legal/LISENSI_PIHAK_KETIGA.txt").write_text("\n".join(isi), encoding="utf-8", newline="\n")
print(len(daftar), "paket,", len(teks), "teks")
