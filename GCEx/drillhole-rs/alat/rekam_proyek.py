"""Rekam kunci jawaban proyek dari versi HTML (app-dh/index.html): isi data hasil import (`SA.build`) dan satu berkas .prj berisi
topografi, desain pit, dan wireframe.  Pakai dari folder GCEx:
  python drillhole-rs/alat/rekam_proyek.py                 -> drillhole-rs/data/mini_*.csv, mini_data.json, mini_topo.dxf, mini_wf.obj, mini_bm.csv, mini_html.prj
  python drillhole-rs/alat/rekam_proyek.py buka berkas.prj -> buka .prj buatan native di versi HTML, lalu cetak isinya; jalur kedua = simpan ulang dari HTML"""
import csv, json, math, random, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from rekam_bor import D, G
H = G / 'drillhole-rs/data'
def masukan():
    """Berkas masukan rekaan: 12 bor pertama data latihan kecil (bor ke-3 tanpa collar, dua sampel tanpa nomor), permukaan 3DFACE
    bergelombang, dan satu kotak miring."""
    for n in ('collar', 'survey', 'assay', 'geologi'):
        r = list(csv.reader((D / ('SIM_kecil_%s.csv' % n)).open()))
        if n == 'collar': ada = [x[0] for x in r[1:13]]; c = [[float(v) for v in x[1:4]] for x in r[1:13]]
        r = r[:1] + [x for x in r[1:] if x[0] in ada and not (n == 'collar' and x[0] == ada[2])]
        if n == 'assay': i = next(i for i, h in enumerate(r[0]) if 'SAMPLE' in h.upper()); r[2][i] = r[5][i] = ''
        with (H / ('mini_%s.csv' % n)).open('w', newline='') as f: csv.writer(f, lineterminator='\n').writerows(r)
    r = list(csv.reader((D / 'SIM_BM_GC_kadar.csv').open())); x0, y0 = sum(p[0] for p in c) / 12, sum(p[1] for p in c) / 12
    r[1:] = sorted(r[1:], key=lambda b: abs(float(b[0]) - x0) + abs(float(b[1]) - y0)); isi = [b for b in r[1:] if 0 <= float(b[6]) < 0.5][:500] + [b for b in r[1:] if float(b[6]) >= 0.5][:100]
    r = r[:1] + sorted(isi, key=lambda b: tuple(map(float, b[:3])))
    with (H / 'mini_bm.csv').open('w', newline='') as f: csv.writer(f, lineterminator='\n').writerows(r)
    o = [0, 0]; k = [f(p[i] for p in c) for i in range(3) for f in (min, max)]
    x = [k[0] + o[0] - 40 + i * (k[1] - k[0] + 80) / 12 for i in range(13)]; y = [k[2] + o[1] - 40 + i * (k[3] - k[2] + 80) / 12 for i in range(13)]
    z = lambda i, j: k[5] + 6 * math.sin(i / 2.3) * math.cos(j / 3.1) + 2; t = '0\nSECTION\n2\nENTITIES\n'
    for i in range(12):
        for j in range(12):
            q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            for s in ([0, 1, 2, 2], [0, 2, 3, 3]):
                t += '0\n3DFACE\n8\nTOPO\n' + ''.join('%d\n%.3f\n%d\n%.3f\n%d\n%.3f\n' % (10 + n, x[q[m][0]], 20 + n, y[q[m][1]], 30 + n, z(*q[m])) for n, m in enumerate(s))
    (H / 'mini_topo.dxf').write_text(t + '0\nENDSEC\n0\nEOF\n')
    cx, cy, cz = (k[0] + k[1]) / 2 + o[0], (k[2] + k[3]) / 2 + o[1], (k[4] + k[5]) / 2
    v = [(cx + a * 60 + c * 25, cy + e * 12, cz + c * 25) for c in (-1, 1) for a, e in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    f = [(1, 3, 2), (1, 4, 3), (5, 6, 7), (5, 7, 8), (1, 2, 6), (1, 6, 5), (2, 3, 7), (2, 7, 6), (3, 4, 8), (3, 8, 7), (4, 1, 5), (4, 5, 8)]
    (H / 'mini_wf.obj').write_text('# wireframe rekaan\n' + ''.join('v %.3f %.3f %.3f\n' % p for p in v) + ''.join('f %d %d %d\n' % p for p in f))
class Halaman:
    def __init__(s, ubah=lambda t: t): s.ubah = ubah
    def __enter__(s):
        T = Path(tempfile.mkdtemp()); (T / 'index.html').write_text(s.ubah((G / 'app-dh/index.html').read_text(encoding='utf-8')), encoding='utf-8'); P = random.randint(9400, 9899)
        s.srv = subprocess.Popen([sys.executable, '-m', 'http.server', str(P), '--bind', '127.0.0.1'], cwd=T, stdout=-3, stderr=-3); time.sleep(1)
        s.pw = sync_playwright().start(); b = s.pw.chromium.launch(args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader'])
        s.pg = pg = b.new_page(viewport={'width': 1200, 'height': 700}); pg.on('dialog', lambda x: x.accept())
        pg.goto('http://127.0.0.1:%d/index.html' % P); pg.wait_for_timeout(3000)
        if pg.query_selector('#fpCard button.sb'): pg.click('#fpCard button.sb'); pg.wait_for_timeout(300)
        return pg
    def __exit__(s, *a): s.pw.stop(); s.srv.terminate()
def rekam():
    with Halaman() as pg:
        for k in ('collar', 'survey', 'assay', 'geologi'):
            f = H / ('mini_%s.csv' % k); r = 'geo' if k == 'geologi' else k
            pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(f)); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
        pg.evaluate("document.getElementById('dsName').value='uji'")
        o = pg.evaluate('SA.build()'); (H / 'mini_data.json').write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
        pg.evaluate('SA.preview();SA.go()'); pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000); pg.wait_for_timeout(1500)
        baca = lambda f: {'n': f.name, 't': f.read_text()}
        pg.evaluate("async(b)=>{var F=b.map(function(x){return new File([x.t],x.n)});await spAdd('topo',{files:[F[0]]});await mdImport({files:[F[1]]},'geo');var R=await SA.readBMcsv(F[2]);BX.m=SA.buildBM(R,SA.bmAuto(R,'mini_bm'));BX.ui=bxDefUI(BX.m);BX.ver++;SA.bxDirty=true;SA.dirty()}", [baca(H / 'mini_topo.dxf'), baca(H / 'mini_wf.obj'), baca(H / 'mini_bm.csv')])
        pg.wait_for_timeout(1000)
        with pg.expect_download(timeout=60000) as d: pg.evaluate('window.showSaveFilePicker=undefined;SA.prjSave()')
        d.value.save_as(H / 'mini_html.prj')
def buka(f, simpan=None):
    with Halaman() as pg:
        pg.locator('input[type=file][accept^=".prj"]').first.set_input_files(f)
        pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=120000); pg.wait_for_timeout(2500)
        o = pg.evaluate("()=>({nama:SA.pname,collar:collars.length,assay:SA.D.assays.length,geo:SA.D.geoRows.length,topo:topoData.length,versi:SA.D.spv.topo.map(function(v){return v.name}),aktif:spAct('topo')&&spAct('topo').name,model:MD.models.map(function(m){return [m.name,m.nv,m.nt,m.jenis,m.col,m.vis]}),bm:BX.m&&[BX.m.name,BX.m.n,BX.m.sizes,Object.keys(BX.m.num),Object.keys(BX.m.cat)],jalur:JLR.mode,acuan:JLR.acuan,domain:GM.doms.map(function(d){return [d.name,!!d.est]}),estimasi:ME.store&&ME.store.runs.map(function(r){return [r.dom,r.nEst,r.v&&r.v.mean]})})")
        pg.screenshot(path=str(Path(tempfile.gettempdir()) / 'buka_native.png')); print(json.dumps(o, ensure_ascii=False))
        if simpan:
            with pg.expect_download(timeout=60000) as d: pg.evaluate('window.showSaveFilePicker=undefined;SA.prjSave()')
            d.value.save_as(simpan)
        return o
if __name__ == '__main__':
    if sys.argv[1:2] == ['buka']: buka(*sys.argv[2:4])
    else: masukan(); rekam()
