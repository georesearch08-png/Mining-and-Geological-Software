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
  N12 tidak ada garis tebal di satu sisi kiri kotak: tidak di aturan gaya, tidak di kotak yang tampil.
  N13 yang menutupi gambar bisa dikecilkan dan dibuka lagi: legenda 3D dan 2D, kompas, skala, Log sesi (tinggi <= 32 px).
  N14 Demo mengikuti jalan masuk: Lanjutkan tanpa langkah pembuatan solid, Mulai dari nol tanpa langkah wireframe impor.
  N15 Studio Estimasi terbuka di jalur Mulai dari nol; tahap Domain membuka Geomodeller.
  N16 logo dua baris GC-Ex / DRILL HOLE ULTIMATE seperti semula, tanpa ikon segitiga.
  N17 skala dan kompas tanpa latar dan border, bisa digeser tanpa memutar gambar, tidak keluar area, klik dua kali kembali.
  N7 teks utama terbaca (kontras >= 4,5:1) dan tidak ada galat halaman.
Pakai: python tools/uji/uji_native_dh.py"""
import json, sys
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
    cek([x[0] for x in g] == ['geolog', 'gcex'] and 'Block Model' in g[0][1] and l0 == 0 and 20 <= l1 <= 32, "N9 Log sesi %s, tinggi mati/nyala %s/%s" % (g, l0, l1))
    f = pg.evaluate("[document.getElementById('rgFakta').innerText.replace(/\\s+/g,' '), BX.m.n.toLocaleString('id-ID'), document.querySelectorAll('#rgFakta .rgG rect').length]")
    pg.evaluate("document.querySelector('#rgTab [data-t=data]').click()"); pg.wait_for_timeout(300)
    d = pg.evaluate("[document.getElementById('rgData').innerText, [].filter.call(document.getElementById('side').children,e=>e.offsetHeight).map(e=>e.id)]"); pg.evaluate("document.querySelector('#rgTab [data-t=prop]').click()")
    cek(f[1] in f[0] and f[2] > 5 and 'Sampel' in d[0] and d[1] == ['rgTab', 'rgData'], "N10 Properti %s; Data %s" % (f, d[1]))
    v = pg.evaluate("[[].filter.call(document.querySelectorAll('#bmTb button,#bmTb label'),e=>e.offsetWidth).map(e=>e.textContent.trim().replace(/\\s+/g,' ')), document.getElementById('rgJudul').textContent, document.querySelector('#pjBtn span').textContent, document.getElementById('mnBar').previousElementSibling.id]")
    cek(v[0][:4] == ['Top', 'Front', 'Side', 'Iso'] and len(v[0]) <= 9 and v[1] and v[2:] == ['Berkas', 'pjWrap'], "N11 bilah alat %s, judul %r" % (v[0], v[1]))
    GB = """(()=>{var o=[],p=v=>parseFloat(v)||0;[].forEach.call(document.styleSheets,function(s){var R;try{R=s.cssRules;}catch(e){return;}[].forEach.call(R,function(r){if(!r.style||/plotly|data-title/.test(r.selectorText||''))return;var l=p(r.style.borderLeftWidth),k=p(r.style.borderRightWidth);if(l>=2&&l>k)o.push(r.selectorText);});});
      [].forEach.call(document.querySelectorAll('body *'),function(e){if(!e.offsetWidth)return;var c=getComputedStyle(e);if(p(c.borderLeftWidth)>=2&&p(c.borderLeftWidth)>p(c.borderRightWidth))o.push((e.id||e.className)+'');});return o;})()"""
    pg.evaluate("gsToggle()"); pg.wait_for_timeout(1200); g1 = pg.evaluate(GB); pg.evaluate("gsToggle()"); pg.wait_for_timeout(500)
    cek(g1 == [], "N12 tanpa garis tebal kiri %s" % g1[:6])
    TG = "(s)=>{var e=document.querySelector(s);return e&&e.offsetWidth?e.offsetHeight:0;}"; J = []
    t0 = pg.evaluate(TG, '#tpLeg'); pg.click('#tpLeg button'); pg.wait_for_timeout(200); t1 = pg.evaluate(TG, '#tpLeg'); pg.click('#tpLeg button'); pg.wait_for_timeout(200); J.append([t0, t1, pg.evaluate(TG, '#tpLeg')])
    for q, k in [('#cpBox', 'komp'), ('#plotDiv>.gxSkala', 'skala')]:
        t0 = pg.evaluate(TG, q); pg.click(q + '>.gxX'); pg.wait_for_timeout(300); t1 = pg.evaluate(TG, q); pg.click('#gxDok [data-k=%s]' % k); pg.wait_for_timeout(300); J.append([t0, t1, pg.evaluate(TG, q)])
    pg.click('#rgLog .rgMin'); pg.wait_for_timeout(300); l0 = pg.evaluate(TG, '#rgLog'); pg.click('#rgLogB'); pg.wait_for_timeout(300); J.append([28, l0, pg.evaluate(TG, '#rgLog')])
    LG2 = '#plotDiv .infolayer .legend'; BX2 = "(s)=>{var e=document.querySelector(s);return e?Math.round(e.getBoundingClientRect().height):0;}"
    pg.evaluate(TAB, 'pen'); pg.wait_for_timeout(2500); t0 = pg.evaluate(BX2, LG2); pg.click('#rgLeg2'); pg.wait_for_timeout(2000); t1 = pg.evaluate(BX2, LG2); pg.click('#rgLeg2'); pg.wait_for_timeout(2000); J.append([t0, t1, pg.evaluate(BX2, LG2)]); pg.evaluate(TAB, '3d'); pg.wait_for_timeout(1500)
    cek(all(a > 0 and b < a * 0.6 and c == a for a, b, c in J), "N13 [tinggi, dikecilkan, dibuka lagi] legenda 3D, kompas, skala, Log sesi, legenda 2D: %s" % J)
    DM_ = "(m)=>{var a=JLR.mode;JLR.mode=m;try{return dmSteps().map(x=>x.t);}finally{JLR.mode=a;}}"; dl = pg.evaluate(DM_, 'lanjut'); dn = pg.evaluate(DM_, 'nol'); SOL = 'Model vein HW / FW \u2192 solid (RBF)'; WF_ = 'Jadikan wireframe sebagai domain'
    cek(SOL in dn and SOL not in dl and WF_ in dl and WF_ not in dn and all('Kecilkan yang menghalangi' in x for x in (dl, dn)), "N14 Demo: Lanjutkan %d langkah, Mulai dari nol %d langkah" % (len(dl), len(dn)))
    pg.evaluate("window.__m=JLR.mode;JLR.mode='nol';JLR.terapkan();PT.render(true)"); pg.wait_for_timeout(1200); pg.click('#stBtn'); pg.wait_for_timeout(1200); pg.click('#stNav [data-st=dom]'); pg.wait_for_timeout(1200)
    z = pg.evaluate("[document.body.classList.contains('studio'),PT.sel,document.querySelector('#stNav .on')&&document.querySelector('#stNav .on').dataset.st,document.getElementById('stBaru')&&document.getElementById('stBaru').textContent,document.getElementById('side').offsetWidth]")
    pg.evaluate("window.__a=PT.u.ask;PT.u.ask=()=>'Uji_Nol';document.getElementById('stBaru').click();PT.u.ask=window.__a"); pg.wait_for_timeout(900); z3 = pg.evaluate("[].map.call(document.querySelectorAll('#stBar .stChip'),e=>e.textContent)")
    pg.screenshot(path='/tmp/uji_native_studio_nol.png'); pg.click('#stExit'); pg.wait_for_timeout(800); z2 = pg.evaluate("document.body.classList.contains('studio')"); pg.evaluate("JLR.mode=window.__m;JLR.terapkan();PT.select('bm');PT.render(true)"); pg.wait_for_timeout(1200)
    cek(z[0] and str(z[1]).startswith('gm') and z[2] == 'dom' and z[3] and z[4] > 300 and not z2 and any('Uji_Nol' in q for q in z3), "N15 Studio di Mulai dari nol %s; domain baru %s" % (z, z3))
    z = pg.evaluate("(()=>{var w=document.querySelector('#top .gcxw'),a=w.querySelector('.gcx').getBoundingClientRect(),b=w.querySelector('.gcxm').getBoundingClientRect(),t=document.getElementById('top').getBoundingClientRect();return [getComputedStyle(w,'::before').content,b.top>=a.bottom-1,b.bottom<=t.bottom&&a.top>=t.top,w.textContent]})()")
    cek(z[0] in ('none', 'normal') and z[1] and z[2] and z[3].upper() == 'GC-EXDRILL HOLE ULTIMATE', "N16 logo %s" % z)
    POS = "(s)=>{var r=document.querySelector(s).getBoundingClientRect(),p=document.getElementById('plotDiv').getBoundingClientRect();return [Math.round(r.left),Math.round(r.top),r.left>=p.left-1&&r.top>=p.top-1&&r.right<=p.right+1&&r.bottom<=p.bottom+1,r.width,r.height]}"
    KAM = "JSON.stringify((e=>({x:+e.x.toFixed(3),y:+e.y.toFixed(3),z:+e.z.toFixed(3)}))(document.getElementById('plotDiv')._fullLayout.scene._scene.getCamera().eye))"; G = []
    def geser(q, dx, dy):
        r = pg.evaluate(POS, q); x = r[0] + r[3] / 2; y = r[1] + r[4] / 2
        pg.mouse.move(x, y); pg.mouse.down(); pg.mouse.move(x + dx / 2, y + dy / 2); pg.mouse.move(x + dx, y + dy); pg.mouse.up(); pg.wait_for_timeout(500)
    pg.evaluate(TAB, '3d'); pg.wait_for_timeout(1500); pg.evaluate("setCam(1.5,-1.5,1)"); pg.wait_for_timeout(1000); PL = pg.evaluate("[].map.call(document.querySelectorAll('#cpBox,#cpBox .cpo,#plotDiv>.gxSkala'),e=>{var c=getComputedStyle(e);return e.tagName=='circle'?c.fill+c.stroke:c.backgroundColor+c.borderTopWidth+c.boxShadow})")
    for q in ('#cpBox', '#plotDiv>.gxSkala'):
        k0 = pg.evaluate(KAM); a = pg.evaluate(POS, q); s = -1 if q == '#cpBox' else 1; geser(q, s * 200, -150); c = pg.evaluate(POS, q); pg.evaluate("SKL.upd(document.getElementById('plotDiv'))"); c2 = pg.evaluate(POS, q)
        if q == '#cpBox': pg.screenshot(path='/tmp/uji_geser_1.png')
        geser(q, -3000, -3000); d = pg.evaluate(POS, q); k1 = pg.evaluate(KAM); pg.mouse.dblclick(d[0] + d[3] / 2, d[1] + d[4] / 2); pg.wait_for_timeout(500); e = pg.evaluate(POS, q)
        G.append([abs(c[0] - a[0] - s * 200) <= 1 and abs(c[1] - a[1] + 150) <= 1, c2[:2] == c[:2], d[2], e[:2] == a[:2], k0 == k1 == pg.evaluate(KAM)])
    pg.click('#cpBox svg'); pg.wait_for_timeout(900); ut = json.loads(pg.evaluate(KAM))
    cek(PL == ['rgba(0, 0, 0, 0)0pxnone', 'rgba(0, 0, 0, 0)0pxnone', 'rgba(0, 0, 0, 0)none'] and all(all(x) for x in G) and abs(ut['x']) < 0.02 and ut['y'] < -1 and ut['z'] > 0, "N17 [bergeser, tetap saat digambar ulang, di dalam area, kembali, gambar diam] kompas, skala: %s; gaya %s; klik -> Utara %s" % (G, PL, ut))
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
