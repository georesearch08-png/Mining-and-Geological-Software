# -*- coding: utf-8 -*-
"""Mengadu Reporting BM aplikasi (GC-Ex Drill Hole asli ATAU hasil kloning) dengan jawaban_permukaan.json, lewat berkas asli .mdl + .str/.dtm.
Pakai: python uji_permukaan_app.py <path app-dh/index.html>      Perlu: pip install playwright && playwright install chromium"""
import json, random, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
D = Path(__file__).resolve().parent; J = json.loads((D / 'jawaban_permukaan.json').read_text()); S1, S2, S3, S4, S5 = J
T = Path(tempfile.mkdtemp()); (T / 'index.html').write_bytes(Path(sys.argv[1]).read_bytes())
(T / 'collar.csv').write_text('Hole_ID,Easting,Northing,RL,Total_depth\n' + ''.join('UJI-%d,%d,%d,130,20\n' % (i, 2000 + 40 * i, 7080) for i in range(1, 4)))
(T / 'survey.csv').write_text('Hole_ID,Depth,Dip,Azimuth\n' + ''.join('UJI-%d,0,-90,0\n' % i for i in range(1, 4)))
(T / 'assay.csv').write_text('Hole_ID,From,To,Sample_ID,Au\n' + ''.join('UJI-%d,%d,%d,s%d_%d,1.0\n' % (i, k, k + 1, i, k) for i in range(1, 4) for k in range(20)))
P = random.randint(9400, 9899); srv = subprocess.Popen([sys.executable, '-m', 'http.server', str(P), '--bind', '127.0.0.1'], cwd=T, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = 'http://127.0.0.1:%d/index.html' % P
for _ in range(50):
    try: urllib.request.urlopen(URL, timeout=1); break
    except Exception: time.sleep(.2)
IMPOR = "async (a)=>{bxDlg();await bxDlgFile(new File([new Uint8Array(a[0])],a[1]));document.querySelectorAll('.dm_at').forEach(function(e){e.checked=true;});await bxDlgGo();return BX.m.n;}"
SP = "async (a)=>{await spAdd(a[0],{files:a[1].map(function(q){return new File([new Uint8Array(q[1])],q[0]);})});var v=spAct(a[0]);return v&&v.tin?v.tin.t.length/3:0;}"
LAP = """(a)=>{var o=rpO();Object.assign(o,{gr:'au',atts:['au'],cuts:String(a.cut||0),grp:a.bench?'bench':'none',bh:5,z0:'',z1:'',poly:'',polyOut:false,fA:'',dom:'all',surf:a.surf,sx:[],frac:'',
  sfrac:!!a.sf,sfN:a.sf||4,show:false,sgMode:'a',sgAttr:'sg'});rpRun();var G=RP.res.rows[0].G,r={blok:0,volume:0,ton:0,m:0,bench:{}};
  Object.keys(G).forEach(function(k){var g=G[k];r.blok+=g.n;r.volume+=g.v;r.ton+=g.t;r.m+=g.s.au.tw;r.bench[k]=[g.v,g.t];});r.au=r.m/r.ton;return r;}"""
gagal = []
def cek(nama, h, r, wajib=True, tol=1e-9):
    ok = all(abs(h[k] - r[k]) <= tol * max(1, abs(h[k])) for k in ('volume', 'ton', 'au')) and (tol > 1e-6 or h['blok'] == r['blok'])
    print('  %-6s %-62s harap %11.3f m3 %12.3f t %.4f | aplikasi %11.3f m3 %12.3f t %.4f' % ('ok' if ok else 'GAGAL' if wajib else 'BEDA', nama, h['volume'], h['ton'], h['au'], r['volume'], r['ton'], r['au']))
    if wajib and not ok: gagal.append(nama)
with sync_playwright() as pw:
    b = pw.chromium.launch(args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader']); pg = b.new_page(viewport={'width': 1400, 'height': 850}); err = []
    pg.on('pageerror', lambda e: err.append(str(e)[:200])); pg.on('dialog', lambda x: x.accept()); pg.goto(URL); pg.wait_for_timeout(2500)
    if pg.query_selector('#fpCard button.sb'): pg.click('#fpCard button.sb'); pg.wait_for_timeout(300)
    for k in ('collar', 'survey', 'assay'):
        pg.locator("input[onchange*=\"slotFile('%s'\"]" % k).first.set_input_files(str(T / (k + '.csv'))); pg.wait_for_timeout(600)
    pg.evaluate("document.getElementById('dsName').value='Uji_permukaan';try{SA.preview()}catch(e){};SA.go()")
    pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=120000); pg.wait_for_timeout(1500)
    B = lambda n: [list((D / n).read_bytes()), n]
    for role, n in (('topo', 'uji_c_topo'), ('pit', 'uji_c_pit')):
        nt = pg.evaluate(SP, [role, [[n + e, list((D / (n + e)).read_bytes())] for e in ('.str', '.dtm')]]); print('  DTM %s: %d segitiga' % (n, nt))
    for f in ('uji_c.mdl', 'uji_c_barat.mdl'):
        n = pg.evaluate(IMPOR, B(f)); print('  %s: %d blok' % (f, n)); L = lambda **a: pg.evaluate(LAP, a); M1 = 'M1 pusat sub-blok minimum (aturan Surpac)'; M4 = 'M4 volume sebenarnya (eksak)'
        if f == 'uji_c.mdl':
            cek(S1, J[S1][M1], L(surf='topo')); r = L(surf='pit', bench=1); cek(S2, J[S2][M1], r); cek(S3, J[S3][M1], L(surf='pit', cut=1))
            ok = len(J[S5]) == len(r['bench']) and all(max(abs(v[0] - r['bench'][k][0]), abs(v[1] - r['bench'][k][1])) < 1e-6 for k, v in ((str(int(q[3:].split('-')[0]) // 5), v) for q, v in J[S5].items()))
            print('  %-6s %s' % ('ok' if ok else 'GAGAL', S5)); gagal += [] if ok else [S5]
            for n in (4, 8): cek('S2 cara GC-Ex %dx%d kolom vs volume sebenarnya (toleransi 1%%)' % (n, n), J[S2][M4], L(surf='pit', sf=n), tol=.01)
        else: cek(S4, J[S4][M1], L(surf='pit'), wajib='--ketat' in sys.argv)      # lihat 03_BATAS_PERMUKAAN.md: diketahui BEDA di versi asli 0.24.134; WAJIB lulus di hasil kloning (--ketat)
    b.close()
srv.terminate()
if err: gagal.append('galat halaman: %s' % err[:2])
print('LULUS' if not gagal else 'GAGAL: %s' % gagal); sys.exit(bool(gagal))
