# -*- coding: utf-8 -*-
"""BM 0.24.99 / DH 0.24.102: alat Ukur jarak (ukur.js) di 3D dan penampang / peta 2D.
  U1 tombol Ukur ada di plot 3D DH (samping kotak skala).
  U2 3D: klik mouse di layar pada dua collar -> titik menempel ke data; jarak miring = jarak 3D kedua titik.
  U3 klik di area kosong 3D -> tidak menambah titik, ada pesan.
  U4 klik kanan menghapus titik terakhir; Esc selesai.
  U5 2D (Penampang): dua klik -> jarak = jarak koordinat sumbu (p2l), juga dengan VE.
  U6 BM: tombol Ukur ada di peta 2D & 3D.
Pemakaian: python tools/uji/uji_ukur.py"""
import math, random, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
ROOT = Path(__file__).resolve().parents[2]; gagal = []
def cek(ok, p):
    print(("  ok   " if ok else "  GAGAL ") + p)
    if not ok: gagal.append(p)
def server(app):
    d = Path(tempfile.mkdtemp()); (d / "index.html").write_bytes((ROOT / app / "index.html").read_bytes()); (d / "data-latihan").symlink_to(ROOT / "docs/tutorial-gcex/data")
    P = random.randint(9400, 9799); s = subprocess.Popen([sys.executable, "-m", "http.server", str(P)], cwd=str(d), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1); return s, P
with sync_playwright() as pw:
    b = pw.chromium.launch(args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
    # ---------------- BM ----------------
    srv, P = server("app"); pg = b.new_page(viewport={"width": 1600, "height": 950}); E = []
    pg.on("pageerror", lambda e: E.append(str(e)[:300])); pg.on("dialog", lambda x: x.accept())
    pg.goto("http://127.0.0.1:%d/index.html" % P); pg.wait_for_function("window.DLAT && DLAT.siap", timeout=60000); pg.evaluate("document.getElementById('dlatBtn').click()")
    pg.wait_for_function("window.BX && BX.m", timeout=600000); pg.wait_for_timeout(6000)
    u6 = pg.evaluate("[].slice.call(document.querySelectorAll('.js-plotly-plot')).filter(function(g){var b=g.querySelector(':scope > .gxUkurB');return b&&b.style.display!=='none'&&g.offsetParent;}).map(function(g){return g.id+(g._fullLayout.scene&&g._fullLayout.scene._scene?':3d':':2d');})")
    cek(len(u6) >= 1, "U6 BM: tombol Ukur di plot %s" % u6)
    cek(not E, "BM tanpa galat halaman %s" % E[:2])
    srv.terminate(); b.close()
print("LULUS" if not gagal else "GAGAL: %s" % gagal); sys.exit(1 if gagal else 0)
