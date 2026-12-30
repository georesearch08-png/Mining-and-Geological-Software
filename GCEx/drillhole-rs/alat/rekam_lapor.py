"""Rekam kunci jawaban Reporting BM dari versi HTML (app-dh/index.html): cut-off, grup, batas permukaan, solid, poligon, SG, proporsi, metode tonase,
per desain pit, dan topo-ke-topo. Data latihan kecil dan `uji_emas/permukaan` (rekaan).
Pakai dari folder GCEx: python drillhole-rs/alat/rekam_lapor.py   -> drillhole-rs/data/lapor_bm.csv, lapor.json"""
import json, math
from rekam_bor import D, G
from rekam_domain import topo
from rekam_proyek import H, Halaman
P = G / 'uji_emas/permukaan'
STR = 'uji batas,1-Jan-26,,\n0, 0.000, 0.000, 0.000,\n' + '\n'.join('%d, %.1f, %.1f, 100.0,' % (n, y, x) for n, x, y in ((1, 2010, 7010), (1, 2070, 7012), (1, 2064, 7071), (1, 2010, 7010))) + '\n0, 0.0, 0.0, 0.0,\n' + \
    '\n'.join('%d, %.1f, %.1f, 100.0,' % (n, y, x) for n, x, y in ((2, 2080, 7080), (2, 2120, 7080), (2, 2120, 7130), (2, 2080, 7080))) + '\n0, 0.0, 0.0, 0.0,\n0, 0.0, 0.0, 0.0, END\n'
def blok(k, pakai=None):
    """Kisi 10 x 10 x 5 m di sekitar vein, yang jauh dari solid diperjarang; kadar, SG, proporsi, dan kategori dari rumus, sebagian kosong."""
    x0, x1, y0, y1, z0, z1 = [10 * math.floor(v / 10) for v in k]; r = ['XC,YC,ZC,XINC,YINC,ZINC,Au,Au_final,Ag,Cu_pct,sg3,sb_frac,domain_est,kelas']; i = 0
    for x in range(x0 + 5, x1 + 10, 10):
        for y in range(y0 + 5, y1 + 10, 10):
            for z in range(z0 + 2, z1 + 5, 5):
                i += 1; a = round((i * 37 % 101) / 25 + (z - z0) / 100, 3)
                if pakai and i % 60 and not pakai[i - 1]: continue
                r.append('%d,%d,%.1f,10,10,5,%s,%s,%s,%s,%s,%s,%s,%s' % (x, y, z + .5, a, -99 if i % 17 == 0 else round(a * 1.1, 3), round(a * 7 + 3, 2), round(i % 13 / 10, 2), 0 if i % 11 == 0 else round(2.2 + i % 5 / 10, 1),
                         0 if i % 5 == 0 else round(min(1, (i % 9) / 7), 3), '' if i % 4 == 0 else ('QV_Lensa1', 'QV_Splay_HW', 'QV_Lensa2')[i % 3], '' if i % 23 == 0 else ('Oksida', 'Transisi', 'Sulfida')[i % 3]))
    return '\n'.join(r) + '\n'
AWAL = r"""async(F)=>{var K;await spAdd('topo',{files:[new File([F.topo],'topo.csv')]});
  K=VS.kolom().filter(function(c){return c.n==='Vein'})[0].key;GM.opt.vsCol=K;VS.scan(K).forEach(function(s){VS.itemKode(K,s)});VS.terapkan(true);
  var d=GM.doms,L1=d.filter(function(x){return /Lensa1/.test(x.name)})[0],sp=d.filter(function(x){return /Splay/.test(x.name)})[0];gmSetPar(sp.id,L1.id);imSync(true);
  await mdImport({files:[new File([F.obj],'QV_Lensa2_Leapfrog.obj')]},'geo');
  var b=[1e18,-1e18,1e18,-1e18,1e18,-1e18];d.forEach(function(x){var q=meBBox(IM.R[x.id].mesh);for(var i=0;i<6;i++)b[i]=i%2?Math.max(b[i],q[i]):Math.min(b[i],q[i])});
  window.DOMS=[L1,sp,d.filter(function(x){return x!==L1&&x!==sp})[0]].map(function(x){return x.id});
  return {k:[b[0]+offX,b[1]+offX,b[2]+offY,b[3]+offY,b[4],b[5]],dom:DOMS.map(function(i){return gmDom(i).name}),un:elements}}"""
DEKAT = "(L)=>{var W=DOMS.map(function(i){return wfInside(IM.R[i].mesh)}).concat([wfInside(MD.models[0])]);return L.map(function(p){return W.some(function(w){return [-5,0,5].some(function(d){return w.f(p[0]-offX,p[1]-offY,p[2]+d)||w.f(p[0]-offX+d,p[1]-offY+d,p[2])})})})}"
KASUS = r"""(L)=>{var sah=function(k){if(!k)return k;var a=k.split(':');return a[0]==='gm'?'gm:'+DOMS[+a[1]]:a[0]==='sp'?'sp:'+a[1]+':'+spL(a[1])[+a[2]].id:k},csv=function(f){var o='',d=dgDl;dgDl=function(t){o=t};try{f()}finally{dgDl=d}return o.split('\r\n').map(function(l){return /^# Tanggal/.test(l)?'# Tanggal: -':l})};
  return L.map(function(p){var q=JSON.parse(JSON.stringify(p));RPTIN=new WeakMap();RP.o=null;var o=rpO(),bawaan=JSON.parse(JSON.stringify(o));delete BX.ui.subMin;if(q.subMin)BX.ui.subMin=q.subMin;delete q.subMin;var jenis=q.jenis;delete q.jenis;
    if(q.dom)q.dom=sah(q.dom);if(q.sx)q.sx.forEach(function(s){s.k=sah(s.k)});if(q.atts)q.atts.forEach(function(a){o.unit[a]=o.unit[a]||rpUnitDef(a)});if(q.unit){Object.assign(o.unit,q.unit);delete q.unit}Object.assign(o,q);
    var r={p:p,atts:o.atts.slice(),unit:Object.assign({},o.unit)};if(!jenis&&!Object.keys(p).length)r.bawaan=bawaan;RP.res=null;
    if(jenis==='metode'){RPM.busy=true;RPM.busy=false;var st=setTimeout;window.setTimeout=function(f){f()};try{RPM.run()}finally{window.setTimeout=st}if(!RPM.res)throw new Error(RPM.msg);r.csv=csv(RPM.csv);return r}
    if(jenis==='pit'||jenis==='tt'){RPX.mode=jenis;RPX.topo=sah(p.atas);RPX.ta=sah(p.atas);RPX.tb=sah(p.bawah);RPX.pits=(p.pits||[]).map(sah);RPX.allAtt=!!p.semua;RPX.ci=p.ci||0;RPX.run();if(!RPX.res)throw new Error(RPX.msg);r.csv=csv(RPX.csv);return r}
    rpRun();var R=RP.res;if(!R)throw new Error(JSON.stringify(p));r.nb=R.nb;r.out=R.nOut;r.fr=R.nOutFr;r.ket=rpDesc();r.nPar=R.nPar;r.nSf=R.nSf;r.sub=R.sub&&[R.sub.x,R.sub.y,R.sub.z,R.sub.asal];r.csv=csv(rpCsv);
    r.jum=R.rows.map(function(w){var T=rpTot(w.G);return [w.c,T.n,T.v,T.t].concat(R.atts.map(function(a){return T.s[a]?[T.s[a].tw,T.s[a].w]:null}))});return r})}"""
SEMUA = ['Au_final', 'Ag', 'Cu_pct', 'Au']
B = [{}, {'surf': 'none', 'grp': 'none'}, {'grp': 'dom', 'surf': 'none', 'cuts': '1;0,5'}, {'grp': 'cat', 'catAttr': 'kelas', 'atts': SEMUA}, {'dom': 'gm:0'}, {'dom': 'gm:2', 'grp': 'dom', 'bh': 2.5}, {'dom': 'wf:0', 'surf': 'none', 'bh': 10},
     {'dom': 'cat:kelas', 'cat': {'Oksida': False}, 'z0': '230', 'z1': '302.5'}, {'sgMode': 'a', 'sgAttr': 'sg3', 'grp': 'none'}, {'sgMode': 'a', 'sgAttr': 'sg3', 'sgKos': 'rep', 'sg': 2.75, 'fA': 'Ag', 'fOp': 'le', 'fV': '15'},
     {'frac': 'sb_frac', 'sfrac': True, 'sfN': 6}, {'fA': 'Au', 'fOp': 'eq', 'fV': '1', 'surf': 'none'}, {'subMin': [None, None, 1], 'dom': 'gm:0', 'bh': 2}, {'subMin': [2.5, 5, 2.5], 'dom': 'gm:0'}, {'jenis': 'metode', 'atts': SEMUA}, {'jenis': 'metode', 'surf': 'none', 'dom': 'gm:0'},
     {'sx': [{'k': 'wf:0', 'side': 'above'}], 'surf': 'none'}]
A = [{'grp': 'none'}, {'surf': 'pit', 'cuts': '0,1'}, {'surf': 'pit', 'sfrac': True, 'sfN': 8}, {'poly': 'st:0:*', 'grp': 'none'}, {'poly': 'st:0:2', 'polyOut': True, 'bh': 10}, {'surf': 'none', 'sx': [{'k': 'sp:pit:0', 'side': 'above'}, {'k': 'sp:topo:1', 'side': 'below'}]},
     {'sgMode': 'a', 'sgAttr': 'sg', 'z1': '118.2', 'bh': 3}, {'jenis': 'pit', 'atas': 'sp:topo:1', 'pits': ['sp:pit:0', 'sp:topo:0'], 'ci': 1}, {'jenis': 'tt', 'atas': 'sp:topo:1', 'bawah': 'sp:pit:0', 'semua': True}, {'jenis': 'metode', 'surf': 'pit'}]
def betulkan(t):
    """HTML 0.25.2: komentar yang tidak ditutup di rppit.js mematikan pembacaan versi Data Spasial, sehingga "Pit & progres" selalu gagal ("v is not
    defined"). Barisnya dibuang di sini saja supaya rumusnya bisa dicocokkan."""
    b = '\n    /* 0.24.75: survei yang diimport dari panel ini disimpan sebagai node Data Referensi BESERTA titik aslinya; hitungan\n    var a = '
    return t.replace(b, '\n    var a = ')
if __name__ == '__main__':
    with Halaman(betulkan) as pg:
        for k in ('collar', 'survey', 'assay', 'geologi'):
            r = 'geo' if k == 'geologi' else k
            pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(D / ('SIM_kecil_%s.csv' % k))); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
        pg.evaluate("document.getElementById('dsName').value='uji';SA.preview();SA.go()")
        pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000); pg.wait_for_timeout(1500)
        o = pg.evaluate(AWAL, {'topo': topo(), 'obj': (D / 'QV_Lensa2_Leapfrog.obj').read_text()}); k = o.pop('k')
        t = blok(k); q = pg.evaluate(DEKAT, [[float(v) for v in b.split(',')[:3]] for b in t.splitlines()[1:]]); t = blok(k, q); (H / 'lapor_bm.csv').write_text(t)
        pg.evaluate("async(t)=>{var R=await SA.readBMcsv(new File([t],'lapor_bm.csv'));BX.m=SA.buildBM(R,SA.bmAuto(R,'lapor_bm'));BX.ui=bxDefUI(BX.m);BX.ver++}", t)
        o['b'] = pg.evaluate(KASUS, B)
        isi = lambda n: [n, list((P / n).read_bytes())]
        for role, n in (('topo', 'uji_c_topo'), ('pit', 'uji_c_pit')):
            pg.evaluate("async(a)=>{await spAdd(a[0],{files:a[1].map(function(q){return new File([new Uint8Array(q[1])],q[0])})})}", [role, [isi(n + e) for e in ('.str', '.dtm')]])
        pg.evaluate("async(t)=>{await mdStr({files:[new File([t],'batas.str')]})}", STR)
        pg.evaluate("async(a)=>{var f=new File([new Uint8Array(a[1])],a[0]),H=await SA.mdlHead(f);BX.m=await SA.mdlRun(f,H,{},[],[],function(){},function(){return 0});BX.ui=bxDefUI(BX.m);BX.ver++}", isi('uji_c.mdl'))
        o['str'] = STR; o['md'] = pg.evaluate("JSON.parse(JSON.stringify(MD.str.map(function(s){return {name:s.name,x:Array.from(s.x),y:Array.from(s.y),sn:s.sn&&Array.from(s.sn)}})))")
        o['a'] = pg.evaluate(KASUS, A)
        (H / 'lapor.json').write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
        print(t.count('\n'), 'blok,', (H / 'lapor.json').stat().st_size, 'byte'); print(o['dom'], o['un'], json.dumps(o['md'])[:300])
        for r in o['b'] + o['a']: print(json.dumps(r['p'])[:110], '|', r.get('nb'), r.get('out'), r.get('ket'), r.get('jum', [''])[0], len(r['csv']))
