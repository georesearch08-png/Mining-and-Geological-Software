"""Rekam kunci jawaban Domain Estimasi dan Ore Geometry dari versi HTML (app-dh/index.html), data latihan kecil.
Pakai dari folder GCEx: python drillhole-rs/alat/rekam_domain.py   -> drillhole-rs/data/domain_kecil.json"""
import json, sys
from rekam_bor import D, G
from rekam_proyek import Halaman
JS = r"""async(F)=>{var o={},nm=function(id){return gmDom(id).name},R4=function(v){return Math.round(v*1e4)/1e4};
  var flag=function(){var f={};Object.keys(GM.flags).sort().forEach(function(h){f[h]=GM.flags[h].map(function(x){return [x[0],x[1],nm(x[2])]})});return f};
  var solid=function(d){var R=IM.R[d.id];if(!R)return null;if(R.err)return {err:R.err};var m=R.mesh,s=Object.assign({},R.st),l=Math.max(1,Math.floor(m.nv/40)),v=[];['ms','topoN','spkS'].forEach(function(k){delete s[k]});
    for(var i=0;i<m.nv;i+=l)v.push([i,m._x[i],m._y[i],m._z[i]]);return {nama:d.name,par:d.par?nm(d.par):null,im:d.im,st:s,nv:m.nv,nt:m.nt,ntop:m.ntop,nbot:m.nbot,v:v,t:[0,m.nt>>1,m.nt-1].map(function(t){return [m._i[t],m._j[t],m._k[t]]})}};
  var semua=function(){imSync(true);return GM.doms.map(solid)};
  await spAdd('topo',{files:[new File([F.topo],'topo.csv')]});
  o.tz=[[505000,9011900],[504801.3,9011777.7],[504385,9011585],[504300,9011500]].map(function(p){return topoZ(p[0]-offX,p[1]-offY)});
  // 1. domain dari kolom kode
  var K=VS.kolom().filter(function(c){return c.n==='Vein'})[0].key;GM.opt.vsCol=K;o.kode=VS.scan(K).map(function(s){VS.itemKode(K,s);return [s.kode,s.n,s.nh,R4(s.l),GM.opt.vsMap[K][s.kode].on]});
  VS.terapkan(true);o.dom=GM.doms.map(function(d){return [d.name,d.col]});o.flag=flag();
  o.kontak=GM.doms.map(function(d){return gmContacts(d.id).L.map(function(c){return [c.id,c.hwD,c.fwD]})});
  var S=gmStats();o.stat=GM.doms.map(function(d){var s=S[d.id];return [Object.keys(s.h).length,s.n,s.l,s.vl,s.lv]});
  o.solid=semua();
  // 2. cabang, arah manual, elipsoid miring, tanpa topografi
  var d=GM.doms;var sp=d.filter(function(x){return /Splay/.test(x.name)})[0],L1=d.filter(function(x){return /Lensa1/.test(x.name)})[0];gmSetPar(sp.id,L1.id);
  var lain=d.filter(function(x){return x!==sp&&x!==L1});
  Object.assign(lain[0].im,{ori:'man',dip:65,ddir:130,top:'pinch',smo:3});Object.assign(lain[1].im,{aS:80,aD:30,pitch:30,res:3,pinD:0,smo:2});if(lain[2])Object.assign(lain[2].im,{rob:false,aoi:40,minT:2,tCap:4,smo:0});
  o.solid2=semua();var g=imGrpStat(L1.id);o.gabung=[g.sum,g.ov,g.vol];
  // 3. string otomatis di semua penampang, lalu solid yang memakainya
  $('sMode').value='S';$('slX').value=CX+offX;$('slY').value=CY+offY;$('slZ').value=(G.z0+G.z1)/2;$('slDip').value=90;$('slAz').value=45;$('thick').value=25;updRange(true);$('pos').value=0;
  GM.act=L1.id;gmDraft(true);o.str=GM.str.map(function(s){return [s.name,s.role,s.no,s.pl.pos,s.pts]});o.pl=GM.str[0].pl;o.solid3=(imSync(true),solid(L1));
  // 4. usulan dari kadar
  var a=gmAddDom('Uji auto');Object.assign(GM.opt,{el:'Au',cut:0.5,minL:2,dil:1,scope:'all',keep:true});gmAuto();o.auto=flag();gmUndo();
  $('pos').value=GM.str[0].pl.pos;GM.opt.scope='slab';GM.opt.keep=false;gmAuto();o.autoSlab=flag();gmUndo();
  // 5. domain dari wireframe
  await mdImport({files:[new File([F.wf],'QV_Lensa2_Leapfrog.obj')]},'geo');var n0=GM.doms.length;var w=JLR.wfDomain(0);if(JLR.wfFlag)JLR.wfFlag(w);var W=wfInside(MD.models[0]);
  o.wf={nama:w.name,im:w.im,vol:wfVol(MD.models[0]),buka:W.open,sisi:W.ne,flag:flag()};
  // 6. Ore Geometry
  Object.assign(OG.p,{el:'Au',cut:0.5,minL:1,dil:2,zTol:10,plane:'auto'});var og=function(){var R=ogIcpt(),L=ogLS(),A=ogAuto(),z=[],g=L.grid;for(var i=0;i<g.nx*g.ny;i+=Math.max(1,Math.floor(g.nx*g.ny/150)))z.push([i,g.z[Math.floor(i/g.nx)][i%g.nx]]);
    var ax=A&&ogAxisFrom(A.l,A.cen,A.len,'x',true);
    return {pl:R.pl,n:[R.nIc,R.nHit,R.nZero,R.nSkip],H:R.H.map(function(h){return [h.id,h.n,h.gtA,h.gt,h.len,h.tt,h.p]}),ls:{az:L.F.az,dip:L.F.dip,U:L.U,V:L.V,nx:g.nx,ny:g.ny,res:g.res,x0:g.x[0],y0:g.y[0],r1:L.r1,r2:L.r2,z:z},ax:ax&&{pl:ax.pl,tr:ax.tr,pitch:ax.pitch,len:ax.len,p1:ax.p1,el:A.el,thr:A.thr}}};
  o.og=og();Object.assign(OG.p,{cut:1,minL:2,dil:1,plane:'man',pdip:70,pddir:135,ls:'vein',lsR1:120,lsR2:60,lsAng:30,lsNug:0.1});o.og2=og();
  Object.assign(OG.p.gs,F.gs);var P=ogGsPts();o.gsP=[P.P.length,P.nRows,P.P.slice(0,5)];await ogShell(false);var S=OG.S;o.shell={nn:S.nn,res:S.res,org:S.org,ax:[S.Ax.pt.pl,S.Ax.pt.tr],eval:[S.nEval,S.sf],s:S.shells.map(function(s){return {cut:s.cut,T:s.T,nt:s.nt,nv:s.x.length,vol:s.vol,n:[s.nA,s.nAin,s.nB,s.nBin],v:[0,s.x.length>>1,s.x.length-1].map(function(i){return [i,s.x[i],s.y[i],s.z[i]]})}})};
  Object.assign(OG.p.gs,{mode:'num',cuts:'1',res:4});await ogShell(false);S=OG.S;o.shellN={nt:S.shells[0].nt,vol:S.shells[0].vol,eval:[S.nEval,S.sf]};
  return o}"""
def topo():
    r = (D / 'SIM_topo_xyz.csv').read_text().splitlines()
    return '\n'.join(r[:1] + [b for b in r[1:] if all(float(v) % 20 == 0 for v in b.split(',')[:2])]) + '\n'
if __name__ == '__main__':
    with Halaman() as pg:
        for k in ('collar', 'survey', 'assay', 'geologi'):
            r = 'geo' if k == 'geologi' else k
            pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(D / ('SIM_kecil_%s.csv' % k))); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
        pg.evaluate("document.getElementById('dsName').value='uji';SA.preview();SA.go()")
        pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000); pg.wait_for_timeout(1500)
        o = pg.evaluate(JS, {'topo': topo(), 'wf': (D / 'QV_Lensa2_Leapfrog.obj').read_text(), 'gs': {'mode': 'ind', 'cuts': '0.5, 1', 'comp': 2, 'ori': 'plane', 'pitch': 0, 'r1': 50, 'r2': 30, 'r3': 8, 'res': 5}})
        f = G / 'drillhole-rs/data/domain_kecil.json'; f.write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
        for k, v in o.items(): print(k, len(json.dumps(v)), json.dumps(v)[:300])
