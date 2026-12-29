# -*- coding: utf-8 -*-
"""DH 0.25: tampilan "GC-Ex native" (acuan video pemilik, 29 Des 2026).
  N1 komputer baru: palet native + Gelap, halaman impor sudah gelap sebelum proyek dibuka, Properti di kanan.
  N2 menu bilah atas: semua butir yang tampil punya sasaran; Validasi BM membuka node-nya.
  N3 tab: Penampang = bidang tegak 2D, Level plan = bidang mendatar 2D, 3D kembali ke 3D.
  N4 Lapisan "Data bor" mematikan / menyalakan data bor lewat kotak centang yang sama.
  N5 Geostatistik dibuka: Properti pindah ke kiri, ditutup: kembali ke kanan.
  N6 mode Gelap milik komputer: dimatikan lalu muat ulang tetap terang; palet lama yang sudah tersimpan tidak diganti.
  N8 Split: 3D dan penampang tegak tergambar bersamaan; kembali ke 3D membersihkan sisi kanan.
  N9 Log sesi mencatat langkah pengguna (GEOLOG) dan jawaban aplikasi (GC-EX); bisa dimatikan dari menu.
  N10 Properti: Block Model menampilkan jumlah blok yang sama dengan modelnya + histogram; tab Data berisi statistik.
  N11 tombol yang disembunyikan dari bilah alat tidak ada yang tampil ganda; judul proyek dan Berkas ada di bilah atas.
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
    pg.evaluate(TAB, 'split'); pg.wait_for_timeout(2500)
    SP = "(()=>{var a=document.getElementById('plotDiv'),b=document.getElementById('plotDiv2');return [(a.data||[]).some(t=>t.type==='scatter3d'),(b.data||[]).length,b.offsetWidth,!!VIEW2D,secGeom().m==='H'];})()"
    p1 = pg.evaluate(SP); pg.evaluate(TAB, '3d'); pg.wait_for_timeout(1500); p2 = pg.evaluate(SP)
    cek(p1[0] and p1[1] > 3 and p1[2] > 300 and p1[3:] == [False, False] and p2[0] and p2[1] == 0 and p2[2] == 0, "N8 Split %s -> 3D %s" % (p1, p2))
    pg.evaluate("PT.select('bm')"); pg.wait_for_timeout(1600)
    LG = "[].slice.call(document.querySelectorAll('#rgLog .rgL')).slice(-2).map(e=>[e.className.replace('rgL','').trim(),e.lastElementChild.textContent])"
    g = pg.evaluate(LG); MN = "(t)=>{document.querySelector('#mnBar button').click();[].filter.call(document.querySelectorAll('#mnPop button'),b=>b.textContent===t)[0].click();}"
    pg.evaluate(MN, 'Log sesi'); l0 = pg.evaluate("document.getElementById('rgLog').offsetHeight"); pg.evaluate(MN, 'Log sesi'); l1 = pg.evaluate("document.getElementById('rgLog').offsetHeight")
    cek([x[0] for x in g] == ['geolog', 'gcex'] and 'Block Model' in g[0][1] and l0 == 0 and l1 > 60, "N9 Log sesi %s, tinggi mati/nyala %s/%s" % (g, l0, l1))
    f = pg.evaluate("[document.getElementById('rgFakta').innerText.replace(/\\s+/g,' '), BX.m.n.toLocaleString('id-ID'), document.querySelectorAll('#rgFakta .rgG rect').length]")
    pg.evaluate("document.querySelector('#rgTab [data-t=data]').click()"); pg.wait_for_timeout(300)
    d = pg.evaluate("[document.getElementById('rgData').innerText, [].filter.call(document.getElementById('side').children,e=>e.offsetHeight).map(e=>e.id)]"); pg.evaluate("document.querySelector('#rgTab [data-t=prop]').click()")
    cek(f[1] in f[0] and f[2] > 5 and 'Sampel' in d[0] and d[1] == ['rgTab', 'rgData'], "N10 Properti %s; Data %s" % (f, d[1]))
    v = pg.evaluate("[[].filter.call(document.querySelectorAll('#bmTb button,#bmTb label'),e=>e.offsetWidth).map(e=>e.textContent.trim().replace(/\\s+/g,' ')), document.getElementById('rgJudul').textContent, document.querySelector('#pjBtn span').textContent, document.getElementById('mnBar').previousElementSibling.id]")
    cek(v[0][:4] == ['Top', 'Front', 'Side', 'Iso'] and len(v[0]) <= 9 and v[1] and v[2:] == ['Berkas', 'pjWrap'], "N11 bilah alat %s, judul %r" % (v[0], v[1]))
    KT = """(()=>{var o=[];document.querySelectorAll('#top button,#bmTb button,#vTab button,#lapis button,#ptree .ptl,#side label,#side button,#status span').forEach(function(e){if(!e.offsetWidth||e.disabled||!e.textContent.trim())return;
      var c=getComputedStyle(e),bg='';for(var p=e;p;p=p.parentElement){var g=getComputedStyle(p).backgroundColor,m=g.match(/[\\d.]+/g);if(m&&(m.length<4||+m[3]>=0.9)){bg=g;break;}}o.push([e.textContent.trim().slice(0,30),c.color,bg]);});return o;})()"""
    K = [(t, round(kontras(rgb(a), rgb(g)), 2)) for t, a, g in pg.evaluate(KT) if rgb(a) and rgb(g)]
    buruk = [x for x in K if x[1] < 4.5]
    cek(len(K) > 60 and not buruk, "N7 kontras %d teks, terendah %.2f %s" % (len(K), min(x[1] for x in K), buruk[:6]))
    pg.evaluate("document.getElementById('darkMode').click()"); pg.wait_for_timeout(500); muat(pg, P, TUNGGU); t1 = pg.evaluate(KEADAAN)
    ctx2 = b.new_context(viewport={"width": 1600, "height": 900}); ctx2.add_init_script("localStorage.setItem('gcex_palet_dh','malakit')"); p2 = ctx2.new_page(); p2.goto(url); p2.wait_for_function("window.DLAT && DLAT.siap", timeout=60000)
    t2 = p2.evaluate(KEADAAN)
    cek(t1 == ['native', False, False] and t2 == ['malakit', False, False], "N6 terang tersimpan %s; palet lama tetap %s" % (t1, t2))
    cek(not E, "tanpa galat halaman %s" % E[:3])
    b.close(); srv.terminate()
print("LULUS" if not gagal else "GAGAL: %s" % gagal); sys.exit(1 if gagal else 0)
