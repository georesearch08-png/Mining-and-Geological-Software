"""Rekam kunci jawaban data bor dari versi HTML (app-dh/index.html): offset, jejak, rentang, statistik kelas (semua dan slab), pemeriksaan.
Pakai dari folder GCEx: python drillhole-rs/alat/rekam_bor.py   -> drillhole-rs/data/bor_<nama>.json"""
import json, random, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from playwright.sync_api import sync_playwright
G = Path(__file__).resolve().parents[2]; D = G / 'docs/tutorial-gcex/data'
SET = {'latihan': 'SIM_{}.csv', 'kecil': 'SIM_kecil_{}.csv', 'laterit': 'SIM_LAT_{}.csv', 'rusak': None}
RUSAK = {'collar': 'SIM_rusak_collar.csv', 'survey': 'SIM_kecil_survey.csv', 'assay': 'SIM_rusak_assay.csv', 'geologi': 'SIM_kecil_geologi.csv'}
SLAB = [[0, 0, 5], [90, 135, 0], [60, 40, 25], [35.5, 310, -40]]   # dip, dip azimuth, pos (untuk dip 0: geseran dari tengah RL)
JS = r"""(S)=>{var o={offset:[offX,offY],batas:[G.x0,G.x1,G.y0,G.y1,G.z0,G.z1],unsur:elements,atribut:D0().geoCat.map(function(c){return [c.n,c.d]}),
  lubang:collars.map(function(c){var h=holeData[c[0]],p=[0,h.maxD/3,h.maxD].map(function(d){var q=getXYZ(c[0],d);return [q.x,q.y,q.z]});return [c[0],h.maxD,p,(groupedAssays[c[0]]||[]).length]}),slab:[]};
  function D0(){return SA.build()} var V=SA.validate(D0());o.periksa=V.map(function(v){return [v[0],v[1],v[2]]});
  var th=[0.5,1],ei=elements.indexOf($('elementFilter').value);o.pilih=elements[ei];
  [null].concat(S).forEach(function(s){var K=null,rg=null,ps=0;
    if(s){$('sMode').value='S';$('slX').value=CX+offX;$('slY').value=CY+offY;$('slZ').value=(G.z0+G.z1)/2;$('slDip').value=s[0];$('slAz').value=s[1];updRange(true);var g=secGeom(),e=$('pos');ps=g.m==='H'?(G.z0+G.z1)/2+s[2]:s[2];rg=[+e.min,+e.max];K=[{n:g.n,c:g.c,lo:ps-5,hi:ps+5}];}
    var C=[0,0,0].map(function(){return [0,0,0]}),nul=0;
    collars.forEach(function(c){(groupedAssays[c[0]]||[]).forEach(function(a){var p=[getXYZ(c[0],a[1]),getXYZ(c[0],a[2])],L=a[2]-a[1];if(K){var q=clipSeg(p[0],p[1],K);if(!q)return;L*=dist(q[0],q[1])/Math.max(dist(p[0],p[1]),1e-9);}
      var v=a[4][ei];if(v===null){nul++;return;}var k=0;while(k<th.length&&v>=th[k])k++;C[k][0]++;C[k][1]+=L;C[k][2]+=v*L;})});
    o.slab.push({s:s,pos:ps,rentang:rg,kelas:C,kosong:nul});});return o}"""
def rekam(n):
    T = Path(tempfile.mkdtemp()); (T / 'index.html').write_bytes((G / 'app-dh/index.html').read_bytes()); P = random.randint(9400, 9899)
    srv = subprocess.Popen([sys.executable, '-m', 'http.server', str(P), '--bind', '127.0.0.1'], cwd=T, stdout=-3, stderr=-3); time.sleep(1)
    try:
        with sync_playwright() as pw:
            b = pw.chromium.launch(args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader']); pg = b.new_page(viewport={'width': 1200, 'height': 700}); pg.on('dialog', lambda x: x.accept())
            pg.goto('http://127.0.0.1:%d/index.html' % P); pg.wait_for_timeout(3000)
            if pg.query_selector('#fpCard button.sb'): pg.click('#fpCard button.sb'); pg.wait_for_timeout(300)
            for k in ('collar', 'survey', 'assay', 'geologi'):
                f = D / (SET[n].format(k) if SET[n] else RUSAK[k]); r = 'geo' if k == 'geologi' else k
                pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(f)); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
            pg.evaluate("document.getElementById('dsName').value='uji';SA.preview();SA.go()")
            pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000); pg.wait_for_timeout(1500)
            o = pg.evaluate(JS, SLAB); b.close()
    finally: srv.terminate()
    if n == 'latihan': o['lubang'] = o['lubang'][::7]
    (G / 'drillhole-rs/data' / ('bor_%s.json' % n)).write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8'); return n, len(o['lubang']), len(o['periksa']), o['slab'][0]
if __name__ == '__main__':
    with ThreadPoolExecutor(4) as ex:
        for r in ex.map(rekam, SET): print(*r)
