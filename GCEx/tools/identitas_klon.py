"""Memisahkan klon dari GC-Ex Drillhole lama supaya keduanya bisa terpasang di satu komputer. Inisial HA sudah dipasang
saat repo ini disusun; yang tersisa hanya kunci publik.

    python tools/identitas_klon.py --kunci-publik=<43 huruf dari BUAT_KUNCI_BARU.html>

Yang dipisah: nama dan appId (installer), judul jendela, folder pengaturan, folder LISENSI (kunci berbeda, jadi berkasnya tidak boleh dipakai
bersama), dan daftar aplikasi terpasang. Yang TETAP: 'GC-Ex Drillhole' di dalam berkas proyek, sehingga proyek versi lama dan
baru saling terbuka. Berkas asosiasi .prj tetap milik aplikasi yang dipasang terakhir."""
import argparse, base64, re, sys
from pathlib import Path

R = Path(__file__).resolve().parents[1]
LAMA = "GC-Ex Drillhole"


def main() -> int:
    a = argparse.ArgumentParser(); a.add_argument("--inisial", default=""); a.add_argument("--kunci-publik", default="")
    o = a.parse_args(); ini, x = o.inisial.strip(), o.kunci_publik.strip()
    if not (ini or x): sys.exit("Isi --inisial, --kunci-publik=..., atau keduanya.")
    if ini and not re.fullmatch(r"[A-Za-z0-9]{1,6}", ini): sys.exit("Inisial: 1-6 huruf / angka, tanpa spasi.")
    if x and not re.fullmatch(r"[A-Za-z0-9_-]{43}", x): sys.exit("Kunci publik harus tepat 43 huruf (salin lagi dari BUAT_KUNCI_BARU.html).")
    baru, k = f"{LAMA} {ini}", ini.lower()
    der = b"" if not x else bytes.fromhex("302a300506032b6570032100") + base64.urlsafe_b64decode(x + "=")
    pem = "-----BEGIN PUBLIC KEY-----\\n" + base64.b64encode(der).decode() + "\\n-----END PUBLIC KEY-----\\n"
    # berkas -> [(teks lama, teks baru, jumlah yang diharapkan)]
    G = {
        "builder-dh.json": [("com.gcex.drillhole", f"com.gcex.drillhole.{k}", 1), ('"gcex-drillhole"', f'"gcex-drillhole-{k}"', 1),
                            (LAMA, baru, None), ("GC-Ex-Drillhole-Setup", f"GC-Ex-Drillhole-{ini}-Setup", 1)],
        "electron/main.js": [("title: '" + LAMA + "'", f"title: '{baru}'", 1), ("app.setName('" + LAMA + "')", f"app.setName('{baru}')", 1),
                             ("app.getPath('appData'), '" + LAMA + "')", f"app.getPath('appData'), '{baru}')", 1),
                             ("'GC-Ex-shared'", f"'GC-Ex-shared-{ini}'", 1),
                             ("const APP_NAME = G.title;", "const APP_NAME = G.title;\n// nama di dalam berkas proyek: tetap nama lama, supaya "
                              f"proyek versi lama dan klon saling terbuka\nconst PRJ_APP = G.theme === 'dh' ? '{LAMA}' : APP_NAME;\n// judul jendela diberi inisial supaya tidak tertukar dengan versi lama\n"
                              f"app.on('browser-window-created', (e, w) => w.on('page-title-updated', (ev, t) => {{ ev.preventDefault(); w.setTitle('[{ini}] ' + t); }}));", 1),
                             ("(j.app || APP_NAME)", "(j.app || PRJ_APP)", 1), ("own !== APP_NAME", "own !== PRJ_APP", 2)],
        "electron/license.js": [("'GC-Ex Lisensi'", f"'GC-Ex Lisensi {ini}'", 1), ("dh: '" + LAMA + "'", f"dh: '{baru}'", 1),
                                ("%APPDATA%\\GC-Ex Lisensi\\", f"%APPDATA%\\GC-Ex Lisensi {ini}\\", 1)],
        "tools/lisensi/BACA_SAYA.md": [("%APPDATA%\\GC-Ex Lisensi\\", f"%APPDATA%\\GC-Ex Lisensi {ini}\\", 1)],
        "tools/uji/uji_token_backend.py": [("'dh': '" + LAMA + "'", f"'dh': '{baru}'", 1)],
        ".github/workflows/build-dh.yml": [("GC-Ex Block Model dan " + LAMA, "\0", 1), (LAMA, baru, None), ("\0", "GC-Ex Block Model dan " + LAMA, 1),
                                           ("GC-Ex-Drillhole-Setup", f"GC-Ex-Drillhole-{ini}-Setup", None)],
    }
    hasil = {}
    for f, L in (G.items() if ini else ()):
        s = (R / f).read_bytes().decode("utf-8")
        for lama, ganti, n in L:
            c = s.count(lama)
            if c == 0 or (n is not None and c != n): sys.exit(f"BERHENTI, tidak ada yang diubah: {f}: '{lama}' ada {c}, harap {n or '>= 1'} (sudah pernah dijalankan?)")
            s = s.replace(lama, ganti)
        hasil[f] = s
    for f, pola, v in (("electron/license.js", r"const PUBKEY = '[^']*';", f"const PUBKEY = '{pem}';"),
                       ("tools/lisensi/GCEx_Pembuat_Lisensi.html", r"const EXPECT_X='[^']*';", f"const EXPECT_X='{x}';")) if x else ():
        s, n = re.subn(pola, lambda _: v, hasil.get(f) or (R / f).read_bytes().decode("utf-8"))
        if n != 1: sys.exit(f"BERHENTI, tidak ada yang diubah: pola kunci tidak ditemukan di {f}")
        hasil[f] = s
    for f, s in hasil.items(): (R / f).write_bytes(s.encode("utf-8")); print("diubah:", f)
    print("Selesai." + (f" Nama aplikasi: {baru}" if ini else "")); return 0


if __name__ == "__main__": sys.exit(main())
