"""Mengadu jejak lubang aplikasi dengan jawaban_desurvey.json. Pakai: python uji_desurvey_app.py <app-dh/index.html> [tangen|minimum]"""
import json, random, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
import buat
D = Path(__file__).resolve().parent; J = json.loads((D / 'jawaban_desurvey.json').read_text()); K = sys.argv[2] if len(sys.argv) > 2 else 'tangen'
T = Path(tempfile.mkdtemp()); (T / 'index.html').write_bytes(Path(sys.argv[1]).read_bytes())
(T / 'collar.csv').write_text('Hole_ID,Easting,Northing,RL,Total_depth\n' + ''.join('%s,%s,%s,%s,%s\n' % ((h,) + c) for h, c in buat.COL.items()))
(T / 'survey.csv').write_text((D / 'D_survey.csv').read_text())
(T / 'assay.csv').write_text('Hole_ID,From,To,Sample_ID,Au\n' + ''.join('%s,%d,%d,%s_%d,1.0\n' % (h, k, k + 1, h, k) for h, c in buat.COL.items() for k in range(int(c[3]))))
P = random.randint(9400, 9899); srv = subprocess.Popen([sys.executable, '-m', 'http.server', str(P), '--bind', '127.0.0.1'], cwd=T, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); URL = 'http://127.0.0.1:%d/index.html' % P
for _ in range(50):
    try: urllib.request.urlopen(URL, timeout=1); break
    except Exception: time.sleep(.2)
gagal = 0
with sync_playwright() as pw:
    b = pw.chromium.launch(args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader']); pg = b.new_page(viewport={'width': 1400, 'height': 850}); pg.on('dialog', lambda x: x.accept()); pg.goto(URL); pg.wait_for_timeout(2000)
    if pg.query_selector('#fpCard button.sb'): pg.click('#fpCard button.sb'); pg.wait_for_timeout(300)
    for k in ('collar', 'survey', 'assay'):
        pg.locator("input[onchange*=\"slotFile('%s'\"]" % k).first.set_input_files(str(T / (k + '.csv'))); pg.wait_for_timeout(600)
    pg.evaluate("document.getElementById('dsName').value='Uji_desurvey';try{SA.preview()}catch(e){};SA.go()")
    pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=120000); pg.wait_for_timeout(1500)
    for h, v in J.items():
        t = buat.COL[h][3]; harap = next(x for n, x in v.items() if K in n)
        r = pg.evaluate("(a)=>{var p=holeData[a[0]].path,q=p[0];p.forEach(function(s){if(s.d<=a[1])q=s;});var L=a[1]-q.d;return [q.x+q.v[0]*L+offX,q.y+q.v[1]*L+offY,q.z+q.v[2]*L];}", [h, t])
        ok = max(abs(p - q) for p, q in zip(r, harap)) < 2e-3; gagal += not ok; print('  %s %s ujung lubang: aplikasi %s, harap (%s) %s' % ('ok   ' if ok else 'GAGAL', h, [round(q, 3) for q in r], K, harap))
    b.close()
srv.terminate(); print('GAGAL' if gagal else 'LULUS'); sys.exit(gagal > 0)
