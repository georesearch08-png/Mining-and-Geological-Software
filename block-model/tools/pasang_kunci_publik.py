"""Memasang kunci publik lisensi yang baru di tiga tempat sekaligus: aplikasi HTML (Electron), aplikasi native (Rust), dan pembuat lisensi.

    python tools/pasang_kunci_publik.py --kunci-publik=<43 huruf dari tools/lisensi/BUAT_KUNCI_BARU.html>

Pakai tanda '=' seperti contoh: kunci bisa diawali '-'. Kunci PRIVAT tidak pernah diminta. Bila salah satu tempat tidak cocok, tidak ada
berkas yang diubah."""
import argparse, base64, re, sys
from pathlib import Path

R = Path(__file__).resolve().parents[1]


def main() -> int:
    a = argparse.ArgumentParser(); a.add_argument("--kunci-publik", required=True); x = a.parse_args().kunci_publik.strip()
    if not re.fullmatch(r"[A-Za-z0-9_-]{43}", x): sys.exit("Kunci publik harus tepat 43 huruf (salin lagi dari BUAT_KUNCI_BARU.html).")
    spki = base64.b64encode(bytes.fromhex("302a300506032b6570032100") + base64.urlsafe_b64decode(x + "=")).decode()
    hasil = {}
    for f, pola, v in (("electron/license.js", r"const PUBKEY = '[^']*';", f"const PUBKEY = '-----BEGIN PUBLIC KEY-----\\n{spki}\\n-----END PUBLIC KEY-----\\n';"),
                       ("blockmodel-rs/bm-core/src/lisensi.rs", r'pub const PUBKEY_SPKI: &str = "[^"]*";', f'pub const PUBKEY_SPKI: &str = "{spki}";'),
                       ("tools/lisensi/GCEx_Pembuat_Lisensi.html", r"const EXPECT_X='[^']*';", f"const EXPECT_X='{x}';")):
        s, n = re.subn(pola, lambda _: v, (R / f).read_bytes().decode("utf-8"))
        if n != 1: sys.exit(f"BERHENTI, tidak ada yang diubah: pola kunci tidak ditemukan di {f}")
        hasil[f] = s
    for f, s in hasil.items(): (R / f).write_bytes(s.encode("utf-8")); print("diubah:", f)
    print("Selesai. Naikkan versi di package.json dan blockmodel-rs/bm-app/Cargo.toml, lalu bangun ulang."); return 0


if __name__ == "__main__": sys.exit(main())
