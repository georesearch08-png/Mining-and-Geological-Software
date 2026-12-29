# -*- coding: utf-8 -*-
"""DH 0.25: tampilan "GC-Ex native" (acuan video pemilik, 29 Des 2026).
  N1 komputer baru: palet native + Gelap, halaman impor sudah gelap sebelum proyek dibuka, Properti di kanan.
  N2 menu bilah atas: semua butir yang tampil punya sasaran; Validasi BM membuka node-nya.
  N3 tab: Penampang = bidang tegak 2D, Level plan = bidang mendatar 2D, 3D kembali ke 3D.
  N4 Lapisan "Data bor" mematikan / menyalakan data bor lewat kotak centang yang sama.
  N5 Geostatistik dibuka: Properti pindah ke kiri, ditutup: kembali ke kanan.
  N6 mode Gelap milik komputer: dimatikan lalu muat ulang tetap terang; palet lama yang sudah tersimpan tidak diganti.
  N7 teks utama terbaca (kontras >= 4,5:1) dan tidak ada galat halaman.
Pakai: python tools/uji/uji_native_dh.py"""
import sys
sys.argv = ['x', 'app-dh']
from pathlib import Path
exec(open(Path(__file__).resolve().parent / 'uji_palet.py', encoding='utf-8').read().split('with sync_playwright() as pw:')[0])
KEADAAN = "[document.body.dataset.palet, document.body.classList.contains('dark'), document.getElementById('darkMode').checked]"
TAB = "(k)=>document.querySelector('#vTab [data-v=\"'+k+'\"]').click()"
BIDANG = "[!!VIEW2D, secGeom().m==='H', document.querySelector('#vTab [aria-selected=true]').dataset.v]"
RUMAH = "document.getElementById('side').parentNode.id"
with sync_playwright() as pw:
    b = pw.chromium.launch(args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
    srv, P = server(ROOT / 'app-dh' / 'index.html'); url = "http://127.0.0.1:%d/index.html" % P
    ctx = b.new_context(viewport={"width": 1600, "height": 900}); pg = ctx.new_page(); E = []
    pg.on("pageerror", lambda e: E.append(str(e)[:200])); pg.on("dialog", lambda x: x.accept())
    pg.goto(url); pg.wait_for_function("window.DLAT && DLAT.siap", timeout=60000)
    awal = pg.evaluate(KEADAAN); lat = rgb(pg.evaluate("getComputedStyle(document.getElementById('imp')).backgroundColor"))
    muat(pg, P, TUNGGU)
    cek(awal == ['native', True, True] and max(lat) < 60 and pg.evaluate(RUMAH) == 'propR', "N1 bawaan %s, latar impor %s, Properti di %s" % (awal, lat, pg.evaluate(RUMAH)))
    n = 0
    for i in range(pg.evaluate("document.querySelectorAll('#mnBar button').length")):
        pg.evaluate("(i)=>document.querySelectorAll('#mnBar button')[i].click()", i); n += pg.evaluate("document.querySelectorAll('#mnPop button').length"); pg.keyboard.press('Escape')
    pg.evaluate("document.querySelectorAll('#mnBar button')[3].click()"); pg.click("#mnPop button:has-text('Validasi BM')"); pg.wait_for_timeout(400)
    cek(n >= 18 and pg.evaluate("PT.sel") == 'val' and not pg.evaluate("!!document.getElementById('mnPop')"), "N2 menu: %d butir; Validasi BM -> node %s" % (n, pg.evaluate("PT.sel")))
    H = []
    for k in ['pen', 'lev', 'pen', '3d']:
        pg.evaluate(TAB, k); pg.wait_for_timeout(1500); H.append(pg.evaluate(BIDANG))
    cek(H[0] == [True, False, 'pen'] and H[1] == [True, True, 'lev'] and H[2] == H[0] and H[3][0] is False and H[3][2] == '3d', "N3 tab [2D, mendatar, tab]: %s" % H)
    L = "document.querySelectorAll('#lapis button')[2]"; S = "[document.getElementById('showDH').checked, %s.getAttribute('aria-pressed')]" % L
    s0 = pg.evaluate(S); pg.evaluate(L + ".click()"); pg.wait_for_timeout(1200); s1 = pg.evaluate(S); pg.evaluate(L + ".click()"); pg.wait_for_timeout(1200); s2 = pg.evaluate(S)
    cek(s0 == [True, 'true'] and s1 == [False, 'false'] and s2 == s0, "N4 Lapisan Data bor: %s -> %s -> %s" % (s0, s1, s2))
    pg.evaluate("gsToggle()"); pg.wait_for_timeout(800); r1 = pg.evaluate(RUMAH); pg.evaluate("gsToggle()"); pg.wait_for_timeout(800); r2 = pg.evaluate(RUMAH)
    cek(r1 == 'ptCol' and r2 == 'propR', "N5 Geostatistik buka -> %s, tutup -> %s" % (r1, r2))
    KT = """(()=>{var o=[];document.querySelectorAll('#top button,#bmTb button,#vTab button,#lapis button,#ptree .ptl,#side label,#side button,#status span').forEach(function(e){if(!e.offsetWidth||e.disabled||!e.textContent.trim())return;
      var c=getComputedStyle(e),bg='';for(var p=e;p;p=p.parentElement){var g=getComputedStyle(p).backgroundColor,m=g.match(/[\\d.]+/g);if(m&&(m.length<4||+m[3]>=0.9)){bg=g;break;}}o.push([e.textContent.trim().slice(0,30),c.color,bg]);});return o;})()"""
    K = [(t, round(kontras(rgb(a), rgb(g)), 2)) for t, a, g in pg.evaluate(KT) if rgb(a) and rgb(g)]
    buruk = [x for x in K if x[1] < 4.5]
    cek(len(K) > 60 and not buruk, "N7 kontras %d teks, terendah %.2f %s" % (len(K), min(x[1] for x in K), buruk[:6]))
    pg.click("#darkMode"); pg.wait_for_timeout(500); muat(pg, P, TUNGGU); t1 = pg.evaluate(KEADAAN)
    ctx2 = b.new_context(viewport={"width": 1600, "height": 900}); ctx2.add_init_script("localStorage.setItem('gcex_palet_dh','malakit')"); p2 = ctx2.new_page(); p2.goto(url); p2.wait_for_function("window.DLAT && DLAT.siap", timeout=60000)
    t2 = p2.evaluate(KEADAAN)
    cek(t1 == ['native', False, False] and t2 == ['malakit', False, False], "N6 terang tersimpan %s; palet lama tetap %s" % (t1, t2))
    cek(not E, "tanpa galat halaman %s" % E[:3])
    b.close(); srv.terminate()
print("LULUS" if not gagal else "GAGAL: %s" % gagal); sys.exit(1 if gagal else 0)
