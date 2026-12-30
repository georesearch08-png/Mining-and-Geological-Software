# -*- coding: utf-8 -*-
"""Uji regresi GC-Ex Drillhole (aturan pemilik 5 Des 2026: satu skrip per aplikasi, dijalankan CI sebelum installer dibangun).

Data sintetis dibuat skrip ini sendiri di folder sementara (4 lubang bor rekaan, koordinat fiktif); tidak ada data nyata.
Kasus:
  1. Aplikasi kosong terbuka tanpa galat halaman, cap versi (GCEX_VER) = builder-dh.json.
  2. Impor collar / survey / assay sintetis lewat form asli: 4 lubang, 120 interval, nilai Au terbaca benar.
  3. Desurvey: lubang tegak berakhir 30 m tepat di bawah collar; lubang miring (dip -60, azimuth 90)
     berakhir 15 m ke timur dan 25,98 m di bawah collar.
  4. Simpan project (.dh3d) -> buka di profil browser BARU (IndexedDB kosong): collar, assay, dan jejak lubang identik.
  5. Export .mdl block model GC (kerangka AOI dari nol) -> header punya >= 10 tingkat octree, baca ulang identik
     (bug 11-12-2026: header < 10 tingkat -> Surpac hanya membaca 1 blok dari 706.954; lihat Handoff_GCEx_MDL_Writer.md).
  8. Batas permukaan P08 (ukuran sub-blok minimum, sub-blok 0,25 m, blok induk di tepi area, blok lebih dari 65.536 sub-blok).
  9. Batas permukaan S1-S5 lewat berkas .mdl + .str/.dtm (uji_emas/permukaan/uji_permukaan_app.py --ketat), proses tersendiri.
  10. Reporting > Pit & progres: progres dua topografi dan per desain pit pada permukaan datar (bug 0.25.2).
  11. Ringan di laptop: saat 3D diputar peta klik ditunda dan resolusi = layar, pulih sesudah berhenti; buka proyek <= 2 gambar 3D.
Pakai : python tools/uji/uji_regresi_dh.py [--html path/ke/index.html]   (keluar 0 bila semua LULUS, 1 bila ada GAGAL)
Tambahkan kasus setiap perbaikan bug / fitur baru Drillhole.
"""
import json, math, random, struct, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
HTML = Path(sys.argv[sys.argv.index('--html') + 1] if '--html' in sys.argv else ROOT / 'app-dh' / 'index.html').resolve()
VER = json.loads((ROOT / 'builder-dh.json').read_text(encoding='utf-8'))['extraMetadata']['version']
TMP = Path(tempfile.mkdtemp(prefix='uji_dh_'))
ARGS = ['--use-angle=swiftshader', '--enable-unsafe-swiftshader']

# ---------- data sintetis ----------
E0, N0, RL, KD = 500000.0, 9100000.0, 300.0, 30.0    # koordinat rekaan, kedalaman 30 m
LUBANG = [('UJI-%02d' % k, E0 + 20 * k, N0, RL, KD) for k in range(1, 5)]
MIRING = 'UJI-04'                                      # dip -60, azimuth 90 (timur)


def tulis_data():
    (TMP / 'collar.csv').write_text('Hole_ID,Easting,Northing,RL,Total_depth\n' +
                                    ''.join('%s,%.3f,%.3f,%.3f,%.1f\n' % h for h in LUBANG), encoding='ascii')
    (TMP / 'survey.csv').write_text('Hole_ID,Depth,Dip,Azimuth\n' +
                                    ''.join('%s,0.0,%s\n' % (h[0], '-60,90' if h[0] == MIRING else '-90,0') for h in LUBANG), encoding='ascii')
    (TMP / 'assay.csv').write_text('Hole_ID,From,To,Sample_ID,Au\n' +
                                   ''.join('%s,%.1f,%.1f,%s_%02d,%.3f\n' % (h[0], i, i + 1, h[0], i, au(k, i))
                                           for k, h in enumerate(LUBANG) for i in range(int(KD))), encoding='ascii')


def au(k, i):
    return round(0.01 * (k + 1) + 0.05 * i, 3)


def server(src):
    d = Path(tempfile.mkdtemp(prefix='uji_dh_srv_')); (d / 'index.html').write_bytes(Path(src).read_bytes())
    port = random.randint(9400, 9799)
    s = subprocess.Popen([sys.executable, '-m', 'http.server', str(port), '--bind', '127.0.0.1'], cwd=str(d),
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = 'http://127.0.0.1:%d/index.html' % port
    for _ in range(75):
        try: urllib.request.urlopen(url, timeout=1); break
        except Exception: time.sleep(0.4)
    return s, url


def konteks(pw):
    """Profil browser baru (IndexedDB kosong); pemilih berkas sistem dimatikan -> simpan jadi unduhan biasa."""
    ctx = pw.chromium.launch_persistent_context(tempfile.mkdtemp(prefix='uji_dh_prof_'), args=ARGS,
                                                viewport={'width': 1500, 'height': 900}, accept_downloads=True)
    ctx.add_init_script('window.showDirectoryPicker=undefined;window.showSaveFilePicker=undefined;')
    pg = ctx.new_page(); err = []
    pg.on('pageerror', lambda e: err.append(str(e)[:300])); pg.on('dialog', lambda x: x.accept())
    return ctx, pg, err


SIDIK = """()=>JSON.stringify({c:collars.map(function(c){return [c[0],+c[1].toFixed(3),+c[2].toFixed(3),+c[3].toFixed(3),+c[4]];}),
  a:assays.map(function(a){return [a[0],a[1],a[2],a[3],Array.from(a[4]||[])];}),
  p:Object.keys(holeData).sort().map(function(k){var h=holeData[k],pp=h.pp||[];return [k,pp.map(function(q){return [+q.x.toFixed(3),+q.y.toFixed(3),+q.z.toFixed(3)];})];})})"""

gagal = []
def cek(nama, ok, info=''):
    print(('  ok   ' if ok else '  GAGAL ') + nama + ('  ' + str(info) if info else ''))
    if not ok: gagal.append(nama)


IMPOR_MDL = r"""async (a)=>{var f=new File([new Uint8Array(a[0])],a[1]);bxDlg();await bxDlgFile(f);
  document.querySelectorAll('.dm_at').forEach(function(e){e.checked=true;});await bxDlgGo();return {n:BX.m.n};}"""

LAPOR_DH = r"""(a)=>{var o=rpO(),O=a.O;
  Object.assign(o,{gr:'au',atts:['au'],cuts:'0',grp:'bench',bh:5,z0:'',z1:a.z1==null?'':String(a.z1),poly:'',polyOut:false,fA:'',
    dom:'all',surf:'none',sx:[],frac:'',sfrac:false,show:false,sgMode:'c',sg:2.5});
  var f=null;if(a.poly){window.MAP=window.MAP||{};MAP.F=MAP.F||[];f={id:'uji_poli_induk',name:'uji poligon',pts:a.poly};MAP.F.push(f);o.poly=f.id;}
  RP.ovr=a.tz?{tz:function(x,y){return O[2]+60+0.1*(x+offX-O[0]);}}:null;
  try{rpRun();}finally{RP.ovr=null;if(f)MAP.F.splice(MAP.F.indexOf(f),1);}
  var R=RP.res,T={v:0,t:0,n:0},B={};Object.keys(R.rows[0].G).forEach(function(k){var g=R.rows[0].G[k];B[k]=g.v;T.v+=g.v;T.t+=g.t;T.n+=g.n;});
  return {vol:T.v,ton:T.t,n:T.n,nb:R.nb,bench:B};}"""


def kasus_blok_induk(pg):
    """Bug (umpan balik Mine Design Accuracy, 15 Des 2026): Reporting BM menguji PUSAT blok induk octree 48 x 48 x 24 m,
    sehingga blok induk yang terpotong RL / permukaan / poligon dihitung utuh atau hilang utuh. Harus dipecah ke sub-blok
    minimum (6 x 6 x 3 m) seperti Surpac; bench ditentukan pusat sub-blok. Harapan dihitung ulang per sub-blok di Python."""
    sys.path.insert(0, str(ROOT / 'tools' / 'uji'))
    import mdl_induk as MI
    O = (E0 - 40.0, N0 - 96.0, 200.0)
    f = TMP / 'bm_induk_uji.mdl'
    B = MI.tulis(f, O)
    M = pg.evaluate(IMPOR_MDL, [list(f.read_bytes()), f.name])
    cek('6a impor .mdl octree sintetis: %d blok (harus %d)' % (M['n'], len(B)), M['n'] == len(B))
    dekat = lambda a, b: abs(a - b) <= 1e-6 * max(1.0, abs(b))
    z1 = O[2] + 30
    h = MI.harapan(B, z1=z1, bh=5, sg=2.5)
    r = pg.evaluate(LAPOR_DH, {'O': O, 'z1': z1})
    bb = {int(k): v for k, v in r['bench'].items()}
    ok_b = set(bb) == set(h['bench']) and all(dekat(bb[k], h['bench'][k]) for k in h['bench'])
    cek('6b RL maks memotong blok induk: volume %.1f m3 (harus %.1f), %d blok (harus %d), per bench %s'
        % (r['vol'], h['vol'], r['nb'], h['nb'], 'cocok' if ok_b else 'BEDA'),
        dekat(r['vol'], h['vol']) and dekat(r['ton'], h['ton']) and r['nb'] == h['nb'] == r['n'] and ok_b,
        '' if ok_b else {'app': dict(sorted(bb.items())), 'harap': dict(sorted(h['bench'].items()))})
    EC, NC = O[0] + 96, O[1] + 96
    poly = [[EC - 50, NC - 70], [EC + 60, NC - 70], [EC + 60, NC + 40], [EC - 50, NC + 40]]
    h = MI.harapan(B, poly=poly, tz=lambda x, y: O[2] + 60 + 0.1 * (x - O[0]), sg=2.5)
    r = pg.evaluate(LAPOR_DH, {'O': O, 'poly': poly, 'tz': True})
    cek('6c permukaan miring + poligon: volume %.1f m3 (harus %.1f), %d blok (harus %d)' % (r['vol'], h['vol'], r['nb'], h['nb']),
        dekat(r['vol'], h['vol']) and dekat(r['ton'], h['ton']) and r['nb'] == h['nb'] == r['n'])


tulis_data()
PERMUKAAN = subprocess.Popen([sys.executable, str(ROOT / 'uji_emas' / 'permukaan' / 'uji_permukaan_app.py'), str(HTML), '--ketat'],
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace')
srv, P = server(HTML)
P08 = r"""async (a)=>{var k=a.k,m,o,U=BX.ui,L=k.lapor,b=new Uint8Array(a.bytes),q=a.nama.length+5;
  while(String.fromCharCode.apply(null,b.subarray(q-a.nama.length-4,q))!==a.nama+'.mdl')q++;
  if(!k.header)b.fill(0,q+2,q+14);
  var f=new File([b],a.nama+'.mdl'),H=await SA.mdlHead(f);
  try{m=await SA.mdlRun(f,H,{x1:k.x1,lo:k.lo,hi:null,pit:!!k.pit,topo:false},[],k.pit||[],function(){},function(){return 0;});}
  catch(e){return {galat:e.message};}
  if(!k.seluruh){delete m.mdl.maxF;delete m.mdl.levels;}
  BX.m=m;BX.ui=U=bxDefUI(m);BX.ver++;BX.sc={};o=rpO();delete U.subMin;delete U.subPakai;if(k.isian)U.subMin=k.isian;
  Object.assign(o,{gr:'au',atts:['au'],cuts:'0',grp:L.bh?'bench':'none',bh:L.bh||5,z0:'',z1:L.z1==null?'':String(L.z1),poly:'',polyOut:false,fA:'',
    dom:'all',surf:'none',sx:[],frac:'',sfrac:false,show:false,sgMode:'a',sgAttr:'sg'});
  var dg=null;if(L.poly){window.MAP=window.MAP||{};MAP.F=MAP.F||[];dg={id:'uji_p08',name:'uji',pts:L.poly};MAP.F.push(dg);o.poly=dg.id;}
  var T=L.topo,A=a.asal;RP.ovr=T?{tz:function(x,y){return T[0]+T[1]*(x+offX-A[0])+T[2]*(y+offY-A[1]);}}:null;RP.res=null;
  try{rpRun();}finally{RP.ovr=null;if(dg)MAP.F.splice(MAP.F.indexOf(dg),1);}
  var R=RP.res;if(!R)return {galat:RP.note||'tidak ada hasil'};
  var r={dimuat:m.n,blok:0,volume:0,ton:0,au:0,bench:{},ukuran:R.sub&&[R.sub.x,R.sub.y,R.sub.z],asal:R.sub&&R.sub.asal,simpan:U.subPakai,
    awas:R.sub?rpSubAwas(R.sub):'',cetak:R.sub?RP.api.cara(R):'',kolom:(bxPanel(),!!document.querySelector('#bxBody .rpsub'))};
  Object.keys(R.rows[0].G).forEach(function(b){var g=R.rows[0].G[b];r.blok+=g.n;r.volume+=g.v;r.ton+=g.t;r.au+=g.s.au.tw;r.bench[b]=g.v;});r.au/=r.ton;
  delete U.subMin;return r;}"""


def kasus_p08(pg):
    """Bug P08 (4a-4d, spesifikasi/03_BATAS_PERMUKAAN.md) lawan uji_emas/permukaan/jawaban_p08.json, yang dihitung tanpa kode GC-Ex:
    4a ukuran sub-blok minimum diambil dari blok yang dimuat; 4b ketinggian permukaan dibulatkan per 0,5 m; 4c blok induk di tepi area
    hilang karena pusatnya di luar; 4d blok lebih dari 65.536 sub-blok dipecah lebih kasar. Versi 0.25.1 gagal di semuanya.
    Tambahan Drillhole: 4c untuk filter E/N/RL saat impor, dan ukuran minimum sesudah model dipecah di aplikasi (Sub-blok GC-Ex)."""
    d = ROOT / 'uji_emas' / 'permukaan'
    J = json.loads((d / 'jawaban_p08.json').read_text(encoding='utf-8'))
    dekat = lambda a, b, t=1e-9: abs(a - b) <= t * max(1.0, abs(b))
    tepi = next(k for k in J['kasus'] if k['model'] == 'p08_tepi')
    for k in J['kasus'] + [dict(tepi, nama='4c filter E/N/RL saat impor, pusat blok induk di luar batas', pit=None, x1=2018)]:
        h = k['harap']
        r = pg.evaluate(P08, {'k': k, 'nama': k['model'], 'bytes': list((d / (k['model'] + '.mdl')).read_bytes()), 'asal': J['asal']})
        if 'galat' in r:
            cek('8 %s' % k['nama'], False, r['galat']); continue
        # au disimpan 32 bit di aplikasi, jadi kadar sama sampai 1e-7
        ok = r['dimuat'] == h['dimuat'] and r['blok'] == h['blok'] and dekat(r['volume'], h['volume']) and dekat(r['ton'], h['ton']) and dekat(r['au'], h['au'], 1e-7)
        if 'bench' in h: ok = ok and set(r['bench']) == set(h['bench']) and all(dekat(r['bench'][b], v) for b, v in h['bench'].items())
        ok = ok and r['ukuran'] == h['ukuran'] and r['asal'] == h['asal'] and r['simpan'] == h['ukuran'] + [h['asal']] and 'sub-blok minimum' in r['cetak'] and r['kolom']
        ok = ok and ('tidak diketahui' in r['awas']) == (h['asal'] == 'muat')
        cek('8 %s: volume %.3f m3 (harus %.3f), %d blok dimuat (harus %d), sub-blok %s dari %s' % (k['nama'], r['volume'], h['volume'], r['dimuat'], h['dimuat'], r['ukuran'], r['asal']), ok,
            '' if ok else r)


def kepala_surpac(b, des):
    """Kepala .mdl seperti berkas nyata: deskripsi model sesudah nama, lalu tiga int32 1, tingkat blok induk (7), tingkat minimum (10)."""
    q = b.index(b'.mdl\0') + 5
    return b[:q] + des + b'\0' + struct.pack('>3i', 1, 7, 10) + b[q + 13:]


def kasus_kepala_mdl(pg):
    """Bug kepala .mdl (audit 30 Des 2026): model berdeskripsi ditolak ("Header .mdl tidak dikenali"), dan tingkat minimum diambil dari
    int32 kedua (tingkat blok induk), bukan ketiga, sehingga blok induk di tepi area hilang. Versi 0.25.4 gagal di semuanya.
    Jawabannya sama dengan jawaban_p08.json: hanya kepala berkasnya yang diubah."""
    d = ROOT / 'uji_emas' / 'permukaan'
    J = json.loads((d / 'jawaban_p08.json').read_text(encoding='utf-8'))
    dekat = lambda a, b: abs(a - b) <= 1e-9 * max(1.0, abs(b))
    for k in [k for k in J['kasus'] if k['nama'] in ('4c blok induk 48 m, pusatnya di luar area', '4a header .mdl')]:
        for des in (b'', b'Model fiktif'):
            h, b = k['harap'], kepala_surpac((d / (k['model'] + '.mdl')).read_bytes(), des)
            r = pg.evaluate(P08, {'k': k, 'nama': k['model'], 'bytes': list(b), 'asal': J['asal']})
            ok = 'galat' not in r and r['dimuat'] == h['dimuat'] and dekat(r['volume'], h['volume']) and r['ukuran'] == h['ukuran'] and r['asal'] == 'header'
            cek('12 kepala .mdl, deskripsi "%s", tingkat induk 7 minimum 10 (%s): volume %s m3 (harus %.3f)' % (des.decode(), k['model'], r.get('volume'), h['volume']), ok, '' if ok else r)
    b = (d / 'p08_tepi.mdl').read_bytes()
    r = pg.evaluate("async (a)=>{try{await SA.mdlHead(new File([new Uint8Array(a)],'uji.mdl'));return 'terbaca';}catch(e){return e.message;}}",
                    list(b.replace(b'Version 4.0\n', b'Version 4.0\nRotated\n', 1)))
    cek('12 model .mdl berotasi ditolak dengan pesan jelas: %s' % r, 'berotasi' in r)
    r = pg.evaluate("""async (a)=>{try{var baca=function(u){return SA.readMDL(new File([new Uint8Array(u)],'uji.mdl'),function(){});},
      s=function(m){return JSON.stringify([m.n,[].slice.call(m.x),[].slice.call(m.z),[].slice.call(m.num.au)]);},m=await baca(a[0]),R=bxMdlBytes(m,'uji.mdl'),
      e=new Uint8Array(await new Blob(R.parts).arrayBuffer());return {sama:s(m)===s(await baca(a[1])),ulang:s(m)===s(await baca(e)),des:new TextDecoder().decode(e).indexOf('uji.mdl\\0Model fiktif\\0')>0};}
      catch(e){return {galat:e.message};}}""", [list(kepala_surpac(b, b'Model fiktif')), list(b)])
    cek('12 .mdl berdeskripsi dibuka utuh, diekspor, dan dibuka lagi: %s' % r, r == {'sama': True, 'ulang': True, 'des': True})


RINGKAS_RL = r"""async (a)=>{var O=a.O,U=BX.ui;U.sgCol='';U.sg=2.5;var S={bench:5,ref:0,cut:'',cutA:''},A=['au'];
  var ubah=function(R){var B={};R.rows.forEach(function(r){B[Math.round(r.bot/5)]=r.vol;});return {vol:R.total.vol,n:R.total.n,bench:B};};
  var lok=ubah(bsLocal(S,A));
  SA.mdlFileLast=new File([new Uint8Array(a.bytes)],a.name);var z0=window.bsZf;
  window.bsZf=function(r){return r==='topo'?function(x,y){return O[2]+60+0.1*(x+offX-O[0]);}:null;};
  try{var arus=ubah(await bsStream(S,A,{topo:true}));}finally{window.bsZf=z0;}
  return {lok:lok,arus:arus};}"""

SIDIK_BX = """()=>{var m=BX.m,o={};Object.keys(m).sort().forEach(function(k){
  o[k]=JSON.stringify(m[k],function(_,v){if(ArrayBuffer.isView(v))v=Array.from(v);return typeof v==='number'?Math.round(v*1e3)/1e3:v;});});
  o.__collar=collars.length;return o;}"""

ROTASI = r"""async (a)=>{var f=new File([new Uint8Array(a.b)],'rotasi_uji.mdl');bxDlg();await bxDlgFile(f);bxDlgGo();
  var m=BX.m,L=function(v){return Array.from(v);},T=[],S=[],ox=offX,oy=offY;
  offX=a.O[0];offY=a.O[1]; /* titik gambar 32 bit: geser ke dekat model, bukan ke data latihan 9.000 km di utaranya */
  bxTraces(T,{});T.forEach(function(t){if(t.type==='mesh3d')for(var i=0;i<t.x.length;i++)S.push([t.x[i]+offX,t.y[i]+offY,t.z[i]]);});offX=ox;offY=oy;
  /* irisan 2D: jumlah luas poligon tiap 1 m di tiga arah pandang x 1 m = volume seluruh blok */
  var luas=function(P,n){var s=[0,0,0];for(var i=1;i+1<P.length;i++){var u=[0,1,2].map(function(k){return P[i][k]-P[0][k];}),v=[0,1,2].map(function(k){return P[i+1][k]-P[0][k];});
    s[0]+=u[1]*v[2]-u[2]*v[1];s[1]+=u[2]*v[0]-u[0]*v[2];s[2]+=u[0]*v[1]-u[1]*v[0];}return Math.abs(s[0]*n[0]+s[1]*n[1]+s[2]*n[2])/2;};
  var c=[a.O[0]+185-offX,a.O[1]+66-offY,319],V=[[0,0,1],[1,0,0],[0.6,0.8,0]].map(function(n){var v=0;
    for(var t=-400;t<400;t+=1)for(var i=0;i<m.n;i++){var r=BMR.jari(m,i,n),d=n[0]*(m.x[i]-offX-c[0])+n[1]*(m.y[i]-offY-c[1])+n[2]*(m.z[i]-c[2]);
      if(Math.abs(t+.5-d)<r)v+=luas(BMR.iris(m,i,{n:n,c:c,lo:t,hi:t+1}),n);}return v;});
  return {n:m.n,x:L(m.x),y:L(m.y),z:L(m.z),sx:L(m.sx),sy:L(m.sy),sz:L(m.sz),au:L(m.num.au).map(function(v){return isNaN(v)?null:v;}),
    ket:BMR.teks(m),sudut:S,iris:V};}"""


def kasus_rotasi(pg, pw):
    """13. Model .mdl berotasi dan miring (audit 30 Des 2026): dulu ditolak. Jawaban dari tools/uji/mdl_rotasi.py, tanpa kode GC-Ex."""
    sys.path.insert(0, str(ROOT / 'tools' / 'uji'))
    import mdl_rotasi as MR
    f = Path(tempfile.mkdtemp(prefix='uji_dh_rot_')) / 'rotasi_uji.mdl'
    B, O, mt = MR.tulis(f), MR.ASAL, MR.matriks(120.0, 40.0)
    b = list(f.read_bytes()); M = pg.evaluate(ROTASI, {'b': b, 'O': O})
    e = max(abs(M[c][i] - B[i][0][k]) for i in range(len(B)) for k, c in enumerate('xyz')) if M['n'] == len(B) else 1e9
    ok = e < 1e-6 and all(M['s' + c][i] == B[i][1][k] for i in range(len(B)) for k, c in enumerate('xyz'))
    ok = ok and all((M['au'][i] is None) if B[i][2] == MR.KOSONG else abs(M['au'][i] - B[i][2]) < 1e-6 for i in range(len(B)))
    cek('13a .mdl berotasi: %d blok (harus %d), selisih pusat maks %.1e m, ukuran dan kadar cocok; %s' % (M['n'], len(B), e, M['ket']), ok and '40' in M['ket'] and '120' in M['ket'])
    # tiap titik sudut 3D harus sudut salah satu blok: di sumbu model jatuh di kelipatan ukuran sub-blok terkecil
    mn = MR.ukuran(8)
    lok = lambda p: [sum(mt[i][k] * (p[i] - O[i]) for i in range(3)) for k in range(3)]
    eg = max((abs(c / mn[k] - round(c / mn[k])) * mn[k] for p in M['sudut'] for k, c in enumerate(lok(p))), default=1.0)
    cek('13b %d titik sudut kubus 3D di kisi model yang miring (galat maks %.1e m)' % (len(M['sudut']), eg), len(M['sudut']) >= 8 and eg < 1e-3)
    vol = sum(x[1][0] * x[1][1] * x[1][2] for x in B)
    cek('13c irisan 2D datar, utara-selatan, dan serong: luas x 1 m = %s m3 (harus %.0f)' % ([round(v) for v in M['iris']], vol), all(abs(v / vol - 1) < 2e-3 for v in M['iris']))
    kotak = [[4950, 7950], [5200, 7950], [5200, 8300], [4950, 8300], [4950, 7950]]
    for nama, lapor, uji in (('seluruh model', {}, None), ('RL maks 350', {'z1': 350}, lambda x, y, z: z <= 350),
                             ('di bawah topografi miring', {'topo': [340, .1, -.05]}, lambda x, y, z: z <= 340 + .1 * (x - O[0]) - .05 * (y - O[1])),
                             ('di dalam poligon', {'poly': kotak}, lambda x, y, z: 4950 < x < 5200 and 7950 < y < 8300)):
        h = MR.harapan(uji=uji)
        r = pg.evaluate(P08, {'k': {'header': True, 'seluruh': True, 'x1': None, 'lo': None, 'lapor': dict(lapor, bh=5)}, 'nama': 'rotasi_uji', 'bytes': b, 'asal': O[:2]})
        ok = 'galat' not in r and abs(r['volume'] / h['volume'] - 1) < 1e-9 and abs(r['au'] / h['au'] - 1) < 1e-6
        ok = ok and {int(k): round(v, 3) for k, v in r['bench'].items()} == {k: round(v, 3) for k, v in h['bench'].items()}
        cek('13d Reporting %s: volume %s m3 (harus %.0f), kadar %s (harus %.6f), per bench' % (nama, r.get('volume'), h['volume'], r.get('au'), h['au']), ok, '' if ok else r)
    pg.evaluate(ROTASI, {'b': b, 'O': O})
    r = pg.evaluate(RINGKAS_RL, {'O': [O[0], O[1], 270.0], 'bytes': b, 'name': f.name})
    # ringkasan memuat semua blok, termasuk yang kadarnya kosong
    for nama, got, uji in (('bsLocal', r['lok'], None), ('bsStream di bawah topografi', r['arus'], lambda x, y, z: z <= 330 + .1 * (x - O[0]))):
        h = MR.harapan(uji=uji, ringkas=True)
        ok = abs(got['vol'] / h['volume'] - 1) < 1e-9 and {int(k): round(v, 3) for k, v in got['bench'].items()} == {k: round(v, 3) for k, v in h['bench'].items()}
        cek('13e ringkasan per RL (%s): volume %.0f m3 (harus %.0f), per bench' % (nama, got['vol'], h['volume']), ok, '' if ok else got)
    A = pg.evaluate(SIDIK_BX)
    with pg.expect_download(timeout=180000) as dl: pg.evaluate('SA.downloadProj()')
    pr = f.with_suffix('.dh3d'); dl.value.save_as(str(pr))
    ctx2, pg2, err2 = konteks(pw)
    pg2.goto(P); pg2.wait_for_function('window.SA && SA.openProjFile && window.Plotly', timeout=120000); pg2.wait_for_timeout(800)
    r = pg2.evaluate("async (b)=>{try{var f=new File([new Uint8Array(b)],'rotasi_uji.mdl'),H=await SA.mdlHead(f),m=await SA.readMDL(f,function(){},{});return [m.n,m.x[0],H.rl];}catch(e){return [e.message];}}", b)
    rl = [min(B[i][0][2] - sum(abs(mt[2][k]) * B[i][1][k] for k in range(3)) / 2 for i in range(len(B))), max(B[i][0][2] + sum(abs(mt[2][k]) * B[i][1][k] for k in range(3)) / 2 for i in range(len(B)))]
    cek('13g .mdl berotasi sebagai berkas pertama (viewer belum dimuat), rentang RL %s' % r[-1], r[0] == len(B) and abs(r[1] - B[0][0][0]) < 1e-6 and max(abs(r[2][k] - rl[k]) for k in (0, 1)) < 1e-3, r)
    pg2.evaluate("(function(){var i=document.createElement('input');i.type='file';i.id='ujiBuka';i.onchange=function(){SA.openProjFile(i.files[0]);};document.body.appendChild(i);})()")
    pg2.set_input_files('#ujiBuka', str(pr))
    pg2.wait_for_function('window.BX && BX.m && BX.m.n > 0', timeout=600000); pg2.wait_for_timeout(2500)
    Z = pg2.evaluate(SIDIK_BX); beda = [k for k in A if A[k] != Z[k]]
    cek('13f simpan proyek lalu buka lagi: model berotasi identik', not beda and not err2, (beda, err2[:2]) if beda or err2 else '')
    ctx2.close()

    # yang belum didukung dihentikan dengan pesan, model tidak berubah
    r = pg.evaluate("""()=>{var A=[],a0=window.alert,m=BX.m;window.alert=function(t){A.push(String(t));};try{bxMdlExport();}finally{window.alert=a0;}
      return {n:A.length,rot:A.every(function(t){return /berotasi/.test(t);}),tetap:BX.m===m};}""")
    cek('13h ekspor .mdl model berotasi dihentikan dengan pesan: %s' % r, r == {'n': 1, 'rot': True, 'tetap': True})


HITUNG_ROT = r"""async (a)=>{var J=a.J,O=J.asal,W=window,simpan={},ganti=function(k,v){if(!(k in simpan))simpan[k]=W[k];W[k]=v;},A=[],L=function(v){return Array.from(v);},H={};
  var tunggu=async function(f){for(var t=0;t<1200&&f();t++)await new Promise(function(z){setTimeout(z,25);});};
  var baca=async function(){var m=await SA.readMDL(new File([new Uint8Array(a.b)],'rotasi_estimasi.mdl'),function(){});BX.m=m;BX.ui=bxDefUI(m);BX.ver++;BX.sc={};return m;};
  var blok=function(m,i){return [m.x[i],m.y[i],m.z[i],m.sx[i],m.sy[i],m.sz[i]];};
  var me0=ME.store,opt0=JSON.stringify(ME.opt),sel0=ME.sel,ox=offX,oy=offY,topo=J.kerangka.topo,pusat=[(J.kerangka.area[0]+J.kerangka.area[1])/2,(J.kerangka.area[2]+J.kerangka.area[3])/2];
  offX=O[0];offY=O[1];
  var ms={_x:J.solid.titik.map(function(p){return p[0]-O[0];}),_y:J.solid.titik.map(function(p){return p[1]-O[1];}),_z:J.solid.titik.map(function(p){return p[2];}),
    _i:J.solid.segitiga.map(function(t){return t[0];}),_j:J.solid.segitiga.map(function(t){return t[1];}),_k:J.solid.segitiga.map(function(t){return t[2];}),nv:8,nt:12};
  var C=function(){var o=[];J.lubang.forEach(function(h){h[4].forEach(function(s){o.push({id:h[0],f:s[0],t:s[1],len:s[1]-s[0],x:h[1]-O[0],y:h[2]-O[1],z:h[3]-(s[0]+s[1])/2,v:s[2],vc:s[2],xs:'',ex:null});});});return o;};
  var P={el:'Au',L:0,tc:0,nd:J.nd,m:J.model,P:J.pass},d={id:'rot',name:'ROT',col:'#c00',est:P,im:{on:true},sk:[{n:'uji',est:P}],skCo:J.cutoff},WF=wfInside(ms);
  try{
    ganti('alert',function(t){A.push(String(t));});ganti('updatePlot',function(){});ganti('imSync',function(){});ganti('gmTops',function(){return [d];});ganti('gmDom',function(id){return id==='rot'?d:null;});ganti('gmTopId',function(x){return x;});
    ganti('meGrpR',function(){return {mesh:ms,W:WF};});ganti('meComps',function(){return C();});ganti('meValid',function(){return null;});ganti('imPar',function(){return {on:true};});ganti('gmDirty',function(){});
    /* 1. estimasi + blok tambahan */
    var m=await baca(),n0=m.n;ME.store=null;ME.opt.add=true;ME.opt.force=false;ME.sel={};ME.opt.ex={};meRun();await tunggu(function(){return ME.job;});
    var B=ME.store?ME.store.B:null;H.est=B?B.x.map(function(_,i){return [B.x[i],B.y[i],B.z[i],B.sx[i],B.sy[i],B.sz[i],B.type[i],B.pass[i]?B.est[i]:null,B.kv[i],B.pass[i],B.ns[i]];}):A;
    H.pasang=[n0,m.n,L(m.num.au_est).filter(function(v){return v>-99;}).length,ME.msg];
    var T=[],X=[];BX.ui.attr='au_est';ox0=offX;bxTraces(T,{});T.forEach(function(t){if(t.type==='mesh3d')X=X.concat(L(t.x));});H.gambar=[X.length,Math.max.apply(null,X)];
    meRun();await tunggu(function(){return ME.job;});H.ulang=ME.store.B.x.length;
    /* 1b. waste di luar solid */
    await baca();ME.store=meNew();ME.store.el='Au';ganti('elements',['Au']);ganti('GM',Object.assign({},GM,{flags:{}}));
    var hd={},ga={},tk={};J.lubang.forEach(function(h){hd[h[0]]={maxD:60};tk[h[0]]=h;ga[h[0]]=h[4].map(function(s){return [h[0],s[0],s[1],0,[s[2]]];});});ganti('holeData',hd);ganti('groupedAssays',ga);
    ganti('getXYZ',function(id,md){var h=tk[id];return {x:h[1]-O[0],y:h[2]-O[1],z:h[3]-md};});
    Object.assign(wsPar(),{mode:'dom',maxd:2000,topo:0,pit:0,L:0,tc:0,mult:1});wsRun();await tunggu(function(){return WS.job;});
    B=ME.store&&ME.store.B;H.waste=B?B.x.map(function(_,i){return [B.x[i],B.y[i],B.z[i],B.sx[i],B.sy[i],B.sz[i],B.est[i],B.kv[i],B.pass[i],B.ns[i],B.type[i]];}):[];H.wsMsg=WS.msg;
    ['GM','holeData','groupedAssays','getXYZ'].forEach(function(k){W[k]=simpan[k];delete simpan[k];});
    /* 2. uji skenario */
    ME.store=null;await baca();ME.store=meNew();ME.store.sg=2.5;var s=await SK.uji('rot','uji');H.sk=s?s.gt.map(function(g){return [g.co,g.nb,g.vol,g.g];}):A;
    /* 3. pecah blok dan sb_frac */
    ME.store=null;await baca();SB.cfg={lv:1,nama:''};SB.go();await tunggu(function(){return SB.busy;});m=BX.m;H.pecah=[];for(var i=0;i<m.n;i++)H.pecah.push(blok(m,i).concat([m.num.sb_frac?m.num.sb_frac[i]:null,isNaN(m.num.au[i])?null:m.num.au[i]]));H.pecahRot=!!m.rot;
    /* 4. kerangka blok */
    ganti('spAct',function(w){return w==='topo'?{tin:1}:null;});ganti('rpTinFn',function(){return function(x,y){var z=topo[0]+topo[1]*(x-pusat[0])+topo[2]*(y-pusat[1]);return [z,z];};});
    var K=J.kerangka.area,ker=async function(t){await baca();AOI.cfg={x0:K[0],x1:K[1],y0:K[2],y1:K[3],zb:K[4],zt:K[5],bx:100,by:100,bz:8,snap:true,topo:t,pit:0,poly:'',mode:'isi',name:'',ox:0,oy:0,oz:0};AOI.go();await tunggu(function(){return AOI.busy;});
      var m=BX.m,o=[];for(var i=n0;i<m.n;i++)o.push([m.x[i],m.y[i],m.z[i]]);return {rot:!!m.rot,b:o,n0:m.aoi&&m.aoi.nBase};};
    H.aoi=[await ker(0),await ker(1)];H.aoiBawaan=(function(){var c=AOI.cfg;AOI.cfg=null;AOI.dlg();var o=[AOI.cfg.bx,AOI.cfg.by,AOI.cfg.bz];AOI.close();AOI.cfg=c;return o;})();
    /* 5. lapisan (ruang unfold) */
    var lp=J.lapisan,sl={L:SL.L,o:SL.o,S:SL.S,R:SL.R};m=await baca();
    SL.L=[{name:'LAP',codes:['X'],est:{on:true,met:'ok',mode:'3d',unf:'prop',nd:J.nd,m:J.model,P:J.pass}}];SL.o=Object.assign({},sl.o,{el:['Au'],base:false});SL.S=null;
    ganti('slEnsure',function(){return {};});ganti('slCode',function(){return null;});ganti('slPanel',function(){});
    ganti('slLayerAt',function(R,x,y,z){return z<=lp.atap&&z>lp.atap-lp.tebal?{k:0,top:lp.atap,bot:lp.atap-lp.tebal,q:[x,y,z]}:null;});
    ganti('slComps',function(){var o=C().map(function(c){return {id:c.id,x:c.x,y:c.y,z:(lp.atap-c.z)/lp.tebal*lp.rujukan,v:[c.v],f:c.f,t:c.t};});o.Tref=lp.rujukan;return o;});
    slRun();await tunggu(function(){return SL.job;});H.lap=m.num.sl_au?L(m.num.sl_au):A;SL.L=sl.L;SL.o=sl.o;SL.S=sl.S;SL.R=sl.R;
  }catch(e){H.galat=e.message+' '+(e.stack||'').slice(0,300);}
  finally{Object.keys(simpan).forEach(function(k){W[k]=simpan[k];});offX=ox;offY=oy;ME.store=me0;ME.opt=JSON.parse(opt0);ME.sel=sel0;AOI.cfg=null;SB.cfg=null;}
  H.pesan=A;return H;}"""


def kasus_hitung_berotasi(pg):
    """14. Menghitung ke dalam model berotasi (0.25.8). Jawaban dari tools/uji/rotasi_estimasi.py: rumus baku, tanpa kode GC-Ex."""
    d = ROOT / 'uji_emas' / 'rotasi'
    J = json.loads((d / 'jawaban_estimasi.json').read_text(encoding='utf-8'))
    r = pg.evaluate(HITUNG_ROT, {'J': J, 'b': list((d / 'rotasi_estimasi.mdl').read_bytes())})
    if 'galat' in r: cek('14 menghitung ke dalam model berotasi', False, (r['galat'], r['pesan'])); return
    kn = lambda b: tuple(round(v * 100) for v in b[:3])
    def beda(A, B, k):
        """selisih maksimum kolom k antara dua daftar blok yang dicocokkan menurut pusatnya; tak hingga bila daftarnya lain"""
        a, b = {kn(x): x for x in A}, {kn(x): x for x in B}
        if set(a) != set(b) or len(a) != len(A): return 1e9
        return max((0.0 if a[q][i] == b[q][i] else 1e9 if None in (a[q][i], b[q][i]) else abs(a[q][i] - b[q][i])) for q in a for i in k)
    E, G = J['blok'], r['est']
    cek('14a estimasi: %d blok di solid, %d di antaranya blok tambahan; selisih kadar maks %.1e, variansi %.1e' % (len(G), sum(b[6] == 2 for b in G), beda(G, E, [7]), beda(G, E, [8])),
        beda(G, E, [7, 8]) < 1e-6 and beda(G, E, [3, 4, 5, 6, 9, 10]) == 0)
    n2 = sum(b[6] == 2 for b in E)
    cek('14b hasil terpasang: %s blok, tergambar di 3D, run ulang tetap %d baris' % (r['pasang'][:3], r['ulang']), r['pasang'][1] == r['pasang'][0] + n2 and r['pasang'][2] == len(E) and r['gambar'][0] > 0 and r['ulang'] == len(E))
    w = [b + [3] for b in J['waste']]
    cek('14b waste: %d blok di luar solid (harus %d), selisih kadar maks %.1e' % (len(r['waste']), len(w), beda(r['waste'], w, [6])), beda(r['waste'], w, [6, 7]) < 1e-6 and beda(r['waste'], w, [3, 4, 5, 8, 9, 10]) == 0, '' if r['waste'] else r['wsMsg'])
    e = max(abs(a - b) / max(1, abs(b)) for x, y in zip(r['sk'], J['skenario']) for a, b in zip(x, y)) if len(r['sk']) == 4 else 1e9
    cek('14c uji skenario: blok, volume, dan kadar tiap cut-off (selisih relatif maks %.1e)' % e, e < 1e-6)
    P = [b[:6] + [f] for b, f in zip(J['pecah'], J['proporsi'])]
    cek('14d pecah blok di batas solid: %d blok (harus %d), proporsi sb_frac selisih maks %.1e' % (len(r['pecah']), len(P), beda(r['pecah'], P, [6])), beda(r['pecah'], P, [3, 4, 5]) == 0 and beda(r['pecah'], P, [6]) < 1e-6 and r['pecahRot'])
    for nama, a, h in zip(('tanpa', 'dengan'), r['aoi'], (J['kerangka']['tanpa'], J['kerangka']['dengan'])):
        cek('14e kerangka blok di kisi model, %s topografi: %d blok baru (harus %d)' % (nama, len(a['b']), len(h)), set(map(kn, a['b'])) == set(map(kn, h)) and len(a['b']) == len(h) and a['rot'])
    cek('14f ukuran bawaan kerangka = blok induk model: %s' % r['aoiBawaan'], r['aoiBawaan'] == [100, 100, 8])
    h = J['lapisan']['est']
    e = max(abs((a if a > -99 else -99) - (-99 if b is None else max(0, b))) for a, b in zip(r['lap'], h)) if len(r['lap']) == len(h) else 1e9
    cek('14g estimasi lapisan (unfold): %d blok, selisih maks %.1e' % (sum(v is not None for v in h), e), e < 1e-6)


def kasus_pecah_di_aplikasi(pg):
    """P08 4a: sesudah model .mdl dipecah lagi di aplikasi (Sub-blocking batas solid), sub-blok minimum ikut mengecil; L di header tetap
    milik berkas asal. Solid tiruan: setengah ruang E < 2013. Berkas p08_tepi bersub-blok 6 x 6 x 3 m, dipecah satu tingkat."""
    f = ROOT / 'uji_emas' / 'permukaan' / 'p08_tepi.mdl'
    r = pg.evaluate("""async (a)=>{var f=new File([new Uint8Array(a)],'p08_tepi.mdl'),H=await SA.mdlHead(f),m=await SA.mdlRun(f,H,{},[],[],function(){},function(){return 0;});
      BX.m=m;BX.ui=bxDefUI(m);BX.ver++;BX.sc={};var S0=rpSubMin(m),g=window.gmTops,q=meGrpR,bb=meBBox;
      window.gmTops=function(){return [{name:'uji'}];};meGrpR=function(){return {mesh:{},W:{f:function(x){return x+offX<2013;}}};};meBBox=function(){return [-1e9,1e9,-1e9,1e9,-1e9,1e9];};
      try{SB.cfg={lv:1,nama:''};SB.go();for(var t=0;t<200&&SB.busy;t++)await new Promise(function(z){setTimeout(z,50);});}finally{window.gmTops=g;meGrpR=q;meBBox=bb;}
      var S=rpSubMin(BX.m),k=1e9;for(var i=0;i<BX.m.n;i++)k=Math.min(k,BX.m.sx[i]);return {n0:m.n,n:BX.m.n,k:k,a:[S0.x,S0.y,S0.z],b:[S.x,S.y,S.z],asal:S.asal};}""", list(f.read_bytes()))
    cek('8 sub-blok minimum sesudah dipecah di aplikasi: %s -> %s (harus [6, 6, 3] -> [3, 3, 1.5]), %d -> %d blok' % (r['a'], r['b'], r['n0'], r['n']),
        r['a'] == [6, 6, 3] and r['b'] == [3, 3, 1.5] and r['k'] == 3 and r['asal'] == 'berkas' and r['n'] > r['n0'], r)


def kasus_ukuran_csv(pg):
    """Bug (24 Des 2026): ukuran blok CSV tanpa kolom ukuran ditebak dari cuplikan tiap n/50.000 baris. Pada kisi 100 x 100 x 20
    cuplikannya seirama dengan urutan baris: blok 10 m terbaca 40 m di X, sehingga volume dan tonase 4 kali."""
    r = pg.evaluate("""async ()=>{var L=['XC,YC,ZC,AU'],x0=Math.round(offX)+5,y0=Math.round(offY)+5;
      for(var i=0;i<200000;i++)L.push((x0+10*(i%100))+','+(y0+10*(Math.floor(i/100)%100))+','+(205+10*Math.floor(i/10000))+',1');
      var f=new File([L.join('\\n')],'kisi_uji.csv',{type:'text/csv'});bxDlg();await bxDlgFile(f);
      ['bxsx','bxsy','bxsz'].forEach(function(q){var e=document.getElementById(q);e.value='-1';e.dispatchEvent(new Event('change'));});await bxDlgGo();
      var v=function(m){var s=0;for(var i=0;i<m.n;i++)s+=m.sx[i]*m.sy[i]*m.sz[i];return {n:m.n,vol:s,uk:[m.sx[0],m.sy[0],m.sz[0]],warn:m.warn||''};},A=v(BX.m);
      var src=JSON.parse(JSON.stringify(BX.m.src));src.cfg.sxv=40;src.cfg.syv=src.cfg.szv=10;var ff=FP.findFile;FP.findFile=async function(){return {f:f,path:'sumber/kisi_uji.csv'};};
      try{var B=v((await FP.loadSrc(src,{},function(){})).m),C=v((await FP.loadSrc(BX.m.src,{},function(){})).m);}finally{FP.findFile=ff;}return {A:A,B:B,C:C};}""")
    benar = lambda m: m['n'] == 200000 and m['uk'] == [10, 10, 10] and abs(m['vol'] - 2e8) < 1
    cek('7a CSV %d blok tanpa kolom ukuran: ukuran %s (harus 10 x 10 x 10), volume %.0f m3' % (r['A']['n'], r['A']['uk'], r['A']['vol']), benar(r['A']))
    cek('7b folder proyek lama (ukuran tersimpan 40 m): terkoreksi %s dan diberitahukan; tanpa pemberitahuan bila sudah benar' % r['B']['uk'],
        benar(r['B']) and 'dikoreksi' in r['B']['warn'] and 'dikoreksi' not in r['C']['warn'], '' if benar(r['B']) else r['B'])


def kasus_putar_ringan(pg):
    """11. Memutar 3D (lambat di laptop, 0.25.3): tiap bingkai menggambar seluruh data dua kali (gambar + peta klik) pada resolusi 2x.
    Selama kamera bergerak peta klik harus ditunda dan resolusi = layar; sesudah berhenti keduanya kembali seperti semula."""
    pg.evaluate("""(function(){var p=plotDiv._fullLayout.scene._scene.glplot,gl=p.gl,U=window.__UP={gerak:0,peta:0,lebar:0,awal:0,ulang:0,penuh:p.canvas.width};
      /* peta klik digambar di antara awal bingkai (camera.tick) dan onrender */
      var da=gl.drawArrays.bind(gl),ct=p.camera.tick;p.camera.tick=function(){U.awal=1;return ct.apply(this,arguments);};
      gl.drawArrays=function(m,f,c){if(U.awal)U.peta++;return da(m,f,c);};
      var bf=gl.bindFramebuffer.bind(gl);gl.bindFramebuffer=function(t,f){if(f&&!U.awal)U.ulang++;return bf(t,f);};
      var o=p.onrender;p.onrender=function(){U.awal=0;U.gerak++;U.lebar=p.canvas.width;return o&&o.apply(this,arguments);};})()""")
    k = pg.evaluate("(function(){var r=plotDiv._fullLayout.scene._scene.glplot.canvas.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2,r.width];})()")
    pg.mouse.move(k[0], k[1]); pg.wait_for_timeout(600); pg.mouse.down()
    for i in range(6): pg.mouse.move(k[0] + 8 * i, k[1] + 3 * i); pg.wait_for_timeout(30)
    # Gerak dikirim dari halaman, satu per bingkai, dengan jam tiruan 16 ms per bingkai: hasilnya tidak bergantung pada kecepatan
    # komputer penguji. Di tengahnya halaman tersendat 400 ms (laptop lambat) dan gerak mouse terlambat beberapa bingkai;
    # itu bukan tanda kamera berhenti, jadi peta klik tetap harus ditunda.
    pg.evaluate("""([x,y])=>new Promise(function(ok){var c=plotDiv._fullLayout.scene._scene.glplot.canvas,i=0,jam=performance.now.bind(performance),V=jam();
      performance.now=function(){return V;};__UP.gerak=__UP.peta=__UP.ulang=0;
      requestAnimationFrame(function f(){i++;V+=i===20?400:16;
        if(i<17||i>23)c.dispatchEvent(new MouseEvent('mousemove',{bubbles:true,cancelable:true,view:window,buttons:1,clientX:x+4*i,clientY:y+1.5*i}));
        if(i<40)requestAnimationFrame(f);else{var d=V-jam();performance.now=function(){return jam()+d;};ok();}});})""", [k[0] + 40, k[1] + 15])
    a = pg.evaluate("({gerak:__UP.gerak,ulang:__UP.ulang,peta:__UP.peta,lebar:__UP.lebar,penuh:__UP.penuh})")
    cek('11a putar 3D: %d bingkai, %d gambar peta klik (harus 0), lebar kanvas %d (layar %d, diam %d)' % (a['gerak'], a['peta'], a['lebar'], k[2], a['penuh']),
        a['gerak'] >= 3 and a['peta'] == 0 and a['lebar'] <= k[2] + 1 < a['penuh'])
    cek('11d hanya lubang bor (tanpa objek tembus pandang): %d gambar kedua (harus 0)' % a['ulang'], a['ulang'] == 0)
    pg.mouse.up(); pg.wait_for_timeout(1200)
    b = pg.evaluate("({peta:__UP.peta,lebar:__UP.lebar,penuh:__UP.penuh})")
    cek('11b sesudah berhenti: resolusi kembali %d (harus %d) dan peta klik digambar lagi (%d)' % (b['lebar'], b['penuh'], b['peta']),
        b['lebar'] == b['penuh'] and b['peta'] > 0)


def kasus_pit_progres(pg):
    """Bug 0.25.2 (30 Des 2026): komentar yang tidak ditutup di rppit.js mematikan pembacaan versi Data Spasial, sehingga Reporting > Pit &
    progres selalu gagal ("v is not defined"). Memakai kisi 100 x 100 blok 10 m dari kasus 7 dan permukaan datar RL 380, 350, dan 320."""
    r = pg.evaluate("""async ()=>{var x0=Math.round(offX),y0=Math.round(offY),titik=function(z){var L=['X,Y,Z'];for(var i=-1;i<12;i++)for(var j=-1;j<12;j++)L.push((x0+100*i)+','+(y0+100*j)+','+z);return L.join('\\n');};
      for(var q of [['topo','awal',380],['topo','akhir',350],['pit','dangkal',350],['pit','dalam',320]])await spAdd(q[0],{files:[new File([titik(q[2])],q[1]+'.csv')]});
      var id=function(r,n){return 'sp:'+r+':'+spL(r).filter(function(v){return v.name.indexOf(n)>=0;})[0].id;};RP.o=null;var o=rpO();o.sg=2;o.cuts='0';
      var jalan=function(){RPX.run();if(!RPX.res)return RPX.msg;return RPX.res.rows.map(function(w){var n=0,v=0,t=0,G=w.res.rows[0].G;Object.keys(G).forEach(function(k){n+=G[k].n;v+=G[k].v;t+=G[k].t;});return [n,v,t];});};
      RPX.mode='tt';RPX.ta=id('topo','awal');RPX.tb=id('topo','akhir');var a=jalan();
      RPX.mode='pit';RPX.topo=id('topo','awal');RPX.pits=[id('pit','dangkal'),id('pit','dalam')];return {tt:a,pit:jalan()};}""")
    satu = [30000, 3e7, 6e7]
    cek('10a progres topografi RL 380 ke 350: %s (harus %s: blok, m3, t)' % (r['tt'], [satu]), r['tt'] == [satu])
    cek('10b per desain pit RL 350 dan 320: %s (harus %s)' % (r['pit'], [satu, [60000, 6e7, 12e7]]), r['pit'] == [satu, [60000, 6e7, 12e7]])


with sync_playwright() as pw:
    ctx, pg, err = konteks(pw); ctx2 = None
    try:
        pg.goto(P); pg.wait_for_timeout(1500)
        if pg.query_selector('#fpCard button.sb'): pg.click('#fpCard button.sb'); pg.wait_for_timeout(400)
        cap = pg.evaluate('window.GCEX_VER || null')
        cek('1 aplikasi kosong terbuka tanpa galat, GCEX_VER=%s (builder-dh.json %s)' % (cap, VER), not err and cap == VER, err[:2])

        # 2. impor lewat form asli
        inp = lambda k: pg.locator('input[onchange*="%s"]' % k).first
        for role in ('collar', 'survey', 'assay'):
            inp("slotFile('%s'" % role).set_input_files(str(TMP / (role + '.csv'))); pg.wait_for_timeout(800)
        pg.evaluate("document.getElementById('dsName').value='Uji_regresi_dh';try{SA.preview()}catch(e){};SA.go()")
        pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=180000)
        pg.wait_for_timeout(2500)
        A = json.loads(pg.evaluate(SIDIK))
        au_ok = all(abs(a[4][0] - au(int(a[0][-2:]) - 1, int(a[1]))) < 1e-9 for a in A['a'])
        cek('2 impor sintetis: %d lubang (harus 4), %d interval (harus 120), Au benar' % (len(A['c']), len(A['a'])),
            len(A['c']) == 4 and len(A['a']) == 120 and au_ok and not err, err[:2])

        # 3. desurvey: posisi ujung relatif terhadap collar
        def ujung(nama):
            pp = dict(A['p'])[nama]; return [pp[-1][i] - pp[0][i] for i in range(3)] if len(pp) >= 2 else None
        t, m = ujung('UJI-01'), ujung(MIRING)
        ex_m = [KD * math.cos(math.radians(60)), 0.0, -KD * math.sin(math.radians(60))]
        ok_t = t is not None and max(abs(t[0]), abs(t[1]), abs(t[2] + KD)) < 1e-3
        ok_m = m is not None and max(abs(m[i] - ex_m[i]) for i in range(3)) < 1e-2
        cek('3 desurvey: tegak %s, miring %s (harus [15, 0, -25.98])' % (t, m), ok_t and ok_m)

        # 11. putar 3D ringan (lambat di laptop, 30 Des 2026)
        kasus_putar_ringan(pg)

        # 4. simpan -> buka di profil baru
        with pg.expect_download(timeout=60000) as dl:
            pg.evaluate('SA.downloadProj()')
        f = TMP / 'proyek_uji.dh3d'; dl.value.save_as(str(f))
        ctx2, pg2, err2 = konteks(pw)
        pg2.goto(P); pg2.wait_for_function('window.SA && SA.openProjFile && window.Plotly', timeout=60000); pg2.wait_for_timeout(800)
        pg2.evaluate("(function(){var i=document.createElement('input');i.type='file';i.id='ujiBuka';i.style.display='none';"
                     "i.onchange=function(){SA.openProjFile(i.files[0]);};document.body.appendChild(i);})()")
        pg2.evaluate("""(function(){window.__nR=0;['react','newPlot'].forEach(function(k){var f=Plotly[k];Plotly[k]=function(g){if((g&&g.id||g)==='plotDiv')__nR++;return f.apply(this,arguments);};});
          var b=SA.boot;SA.boot=function(){__nR=0;var r=b.apply(this,arguments);window.__nBuka=__nR;return r;};})()""")
        pg2.set_input_files('#ujiBuka', str(f))
        pg2.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=180000)
        pg2.wait_for_timeout(2500)
        B = json.loads(pg2.evaluate(SIDIK))
        beda = [k for k in ('c', 'a', 'p') if A[k] != B[k]]
        cek('4 simpan (%d kB) -> buka di profil baru: collar, assay, jejak lubang identik' % (f.stat().st_size // 1024),
            not beda and not err2, 'berbeda: %s; galat: %s' % (beda, err2[:2]) if beda or err2 else '')

        nb = pg2.evaluate('window.__nBuka')
        cek('11c buka proyek: 3D digambar %s kali selama pembukaan (harus <= 2)' % nb, nb is not None and 1 <= nb <= 2)

        # 5. export .mdl kerangka AOI -> header >= 10 tingkat octree, baca ulang identik
        pg.evaluate("""(function(){uiTab('BM');var x=collars.map(function(c){return c[1];}),y=collars.map(function(c){return c[2];});
          AOI.dlg();Object.assign(AOI.cfg,{x0:Math.min.apply(null,x)-10,x1:Math.max.apply(null,x)+10,y0:Math.min.apply(null,y)-10,y1:Math.max.apply(null,y)+10,
          zb:250,zt:300,bx:5,by:5,bz:5,snap:false,topo:0,pit:0,poly:'',mode:'penuh',name:'AOI_uji_mdl'});AOI.body();AOI.go();})()""")
        pg.wait_for_function('window.BX&&BX.m&&BX.m.aoi&&!AOI.busy', timeout=60000); pg.wait_for_timeout(500)
        hasil5 = pg.evaluate("""(async function(){var m=BX.m;var S=NY.mdlSynth(m);if(S.err)return {err:S.err};var R=bxMdlBytes(S.mm,'uji_mdl.mdl'),f=new File(R.parts,'uji_mdl.mdl');var M=await SA.readMDL(f,function(){});
          var k=function(x,y,z){return Math.round(x*4)+'|'+Math.round(y*4)+'|'+Math.round(z*4);},mp={};for(var i=0;i<m.n;i++)mp[k(m.x[i],m.y[i],m.z[i])]=i;
          var hit=0;for(var j=0;j<M.n;j++)if(mp[k(M.x[j],M.y[j],M.z[j])]!==undefined)hit++;
          return {n:m.n,nR:M.n,hit:hit,L:S.L,bad:R.bad};})()""")
        ok5 = (not hasil5.get('err') and hasil5.get('L', 0) >= 10 and hasil5.get('n') == hasil5.get('nR') ==
               hasil5.get('hit') and not hasil5.get('bad'))
        cek('5 export .mdl AOI: %s tingkat (harus >=10), %s/%s blok cocok' % (hasil5.get('L'), hasil5.get('hit'), hasil5.get('n')),
            ok5, hasil5)
        # 6. blok induk octree dipecah ke sub-blok minimum di Reporting BM (bug 15 Des 2026)
        kasus_blok_induk(pg)
        # 7. ukuran blok CSV tanpa kolom ukuran (bug 24 Des 2026)
        kasus_ukuran_csv(pg)
        # 10. Reporting > Pit & progres (bug 0.25.2); memakai block model kasus 7
        kasus_pit_progres(pg)
        # 8. batas permukaan P08
        kasus_p08(pg)
        # 12. kepala .mdl dengan deskripsi dan tingkat blok induk (audit 30 Des 2026)
        kasus_kepala_mdl(pg)
        kasus_pecah_di_aplikasi(pg)
        # 13. model .mdl berotasi (audit 30 Des 2026)
        kasus_rotasi(pg, pw)
        kasus_hitung_berotasi(pg)
    except Exception as ex_:
        cek('galat tak terduga: %s' % str(ex_)[:300], False)
    finally:
        ctx.close()
        if ctx2: ctx2.close()
        srv.terminate()

luaran = PERMUKAAN.communicate(timeout=900)[0]
cek('9 batas permukaan S1-S5 (--ketat)', PERMUKAAN.returncode == 0, '' if PERMUKAAN.returncode == 0 else luaran[-1500:])
print('\nHASIL: ' + ('SEMUA LULUS' if not gagal else 'GAGAL %d kasus' % len(gagal)))
sys.exit(1 if gagal else 0)
