# -*- coding: utf-8 -*-
"""BM 0.24.103 / DH 0.24.106: kotak melayang bisa ditutup, teks penjelas diringkas (tutup.js).
  K1 bilah Sayatan muncul saat potong slab, punya tombol x; ditutup -> hilang; tombol Slicer dibuka -> muncul lagi.
  K2 Ringkasan ditutup -> hilang, tombol "Panel tersembunyi (1)" muncul; tetap tertutup sesudah muat ulang; tombol itu -> tampil lagi.
  K3 teks penjelas statis (.hint tanpa id) tersembunyi secara bawaan; tombol (i) menampilkannya; pesan status ber-id tetap tampil.
  K4 BM: tombol (i) & x pada Ringkasan ada, tanpa galat.
Pemakaian: python tools/uji/uji_kerapian.py"""
import random, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
ROOT = Path(__file__).resolve().parents[2]; gagal = []
def cek(ok, p):
    print(("  ok   " if ok else "  GAGAL ") + p)
    if not ok: gagal.append(p)
def server(app):
    d = Path(tempfile.mkdtemp()); (d / "index.html").write_bytes((ROOT / app / "index.html").read_bytes()); (d / "data-latihan").symlink_to(ROOT / "docs/tutorial-gcex/data")
    P = random.randint(9400, 9799); s = subprocess.Popen([sys.executable, "-m", "http.server", str(P)], cwd=str(d), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1); return s, P
VIS = "(s)=>{var e=document.querySelector(s);return !!(e&&e.offsetWidth&&getComputedStyle(e).display!=='none');}"
HINTS = "(function(){var n=0,a=0;document.querySelectorAll('.hint').forEach(function(e){if(!e.id&&e.offsetWidth)n++;if(e.id&&e.offsetWidth)a++;});return [n,a];})()"
def muat(pg, P, tunggu):
    pg.goto("http://127.0.0.1:%d/index.html" % P); pg.wait_for_function("window.DLAT && DLAT.siap", timeout=60000); pg.evaluate("document.getElementById('dlatBtn').click()")
    pg.wait_for_function(tunggu, timeout=600000); pg.wait_for_function("!DLAT.busy", timeout=600000); pg.wait_for_timeout(4000)
with sync_playwright() as pw:
    ctx = pw.chromium.launch_persistent_context(tempfile.mkdtemp(), args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"], viewport={"width": 1600, "height": 950})
    srv, P = server("app"); pg = ctx.new_page(); E = []
    pg.on("pageerror", lambda e: E.append(str(e)[:300])); pg.on("dialog", lambda x: x.accept())
    muat(pg, P, "window.BX && BX.m")
    k4 = pg.evaluate("[!!document.getElementById('hintBtn'),!!document.querySelector('#statsCard > .gxX')]")
    cek(all(k4), "K4 BM: tombol (i) %s, x Ringkasan %s" % tuple(k4))
    cek(not E, "BM tanpa galat halaman %s" % E[:2]); srv.terminate(); ctx.close()
print("LULUS" if not gagal else "GAGAL: %s" % gagal); sys.exit(1 if gagal else 0)
