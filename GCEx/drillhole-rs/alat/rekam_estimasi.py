"""Rekam kunci jawaban Geostatistik, Model Estimation, dan skenario Studio Estimasi dari versi HTML (app-dh/index.html), data latihan kecil.
Pakai dari folder GCEx: python drillhole-rs/alat/rekam_estimasi.py   -> drillhole-rs/data/estimasi_kecil.json"""
import json
from rekam_bor import D, G
from rekam_domain import topo
from rekam_proyek import Halaman
JS = r"""async(F)=>{var o={},tunggu=function(f){return new Promise(function(ok,no){var n=0,t=setInterval(function(){if(f()){clearInterval(t);ok()}else if(++n>4000){clearInterval(t);no(new Error('terlalu lama: '+f))}},25)})};
  var set=function(p){Object.keys(p).forEach(function(k){var e=$(k);if(e.type==='checkbox')e.checked=p[k];else e.value=p[k]})},nil=function(A,l){var r=[];for(var i=0;i<A.length;i+=l)r.push(i);return r};
  await spAdd('topo',{files:[new File([F.topo],'topo.csv')]});
  var K=VS.kolom().filter(function(c){return c.n==='Vein'})[0].key;GM.opt.vsCol=K;VS.scan(K).forEach(function(s){VS.itemKode(K,s)});VS.terapkan(true);
  var d=GM.doms,L1=d.filter(function(x){return /Lensa1/.test(x.name)})[0],sp=d.filter(function(x){return /Splay/.test(x.name)})[0],L2=d.filter(function(x){return x!==L1&&x!==sp})[0];gmSetPar(sp.id,L1.id);imSync(true);
  o.dom=[L1.name,sp.name,L2.name];o.unsur=elements;
  var iris=function(dip,az,pos,tb){$('sMode').value='S';$('slX').value=CX+offX;$('slY').value=CY+offY;$('slZ').value=(G.z0+G.z1)/2;$('slDip').value=dip;$('slAz').value=az;$('thick').value=tb;updRange(true);$('pos').value=pos};
  /* 1. analisis sayatan */
  var stat=function(s){if(!s)return null;s=Object.assign({},s);delete s.sorted;return s};
  var hasil=function(){var R=GS.R;return {L:R.L,n:R.C.length,nh:R.nh,label:R.label,C:nil(R.C,Math.max(1,R.C.length>>4)).map(function(i){var c=R.C[i];return [i,c.id,c.f,c.t,c.len,c.v,c.x,c.y,c.z,c.s,c.w]}),st:stat(R.st),stc:stat(R.stc),spasi:R.spacing,sel:R.cell,dec:R.dec,ext:R.ext,P:R.P,sill:R.sill,D:[0,7,18,29].map(function(j){return R.E.D[j]}),O:R.E.O,DH:R.E.DH,fan:R.fan,nugDH:R.nugDH,M:R.M,ax:gsAxes(),teks:gsParamText(),
      top:gsrTopRec(R),fit:gsrFit(R.E,R.P,R.sill),lv:[gsgS1(R),gsgS2(R),gsgS3(R),gsgS4(R,gsgS3(R))].map(function(s){return [s.lv,s.t]}),pasang:okModel()}};
  $('elementFilter').value='Au';if(!GS.open)gsToggle();await tunggu(function(){return GS.R});o.gs=[];
  var kasus=function(dom,irisan,p){GM.act=dom&&dom.id;GS.domOnly=!!dom;iris.apply(null,irisan);set(Object.assign({gComp:'',gTop:'',gTr:'raw',gLag:'',gNL:'',gLT:0.5,gAT:22.5,gBW:'',gMinP:10,gNS:'0',gCell:'',mMin:''},p));gsRun();o.gs.push({dom:dom&&dom.name,iris:irisan,p:p,h:hasil()})};
  var rl=(G.z0+G.z1)/2;o.rl=rl;
  kasus(null,[0,0,rl,60],{});kasus(L2,[90,45,0,40],{gTr:'log',gNS:'2',gLag:12,gNL:9,gAT:45,gMinP:5});kasus(null,[60,135,0,150],{gComp:0,gTr:'ns',gTop:5,mMin:7,gNS:'1'});kasus(L1,[0,0,rl,400],{gTr:'ns',gTop:12});
  o.csv=[(gsDl=function(n,t){o._t=t},gsCsvComp(),o._t.split('\n').slice(0,4)),(gsCsvVar(),o._t.split('\n').slice(0,4))];delete o._t;
  /* 2. pencarian pengaturan terbaik */
  gsrAuto();await tunggu(function(){return !GSR.busy});o.auto={lag:+$('gLag').value,nl:+$('gNL').value,at:+$('gAT').value,minP:+$('gMinP').value,tr:$('gTr').value,tc:$('gTop').value,h:hasil()};
  /* 3. uji estimasi dan KNA */
  set({bmBX:10,bmBY:10,bmBZ:5,bmD:'3,3,2',okM1:1,okN1:4,okX1:12,okH1:4,okM2:1.5,okN2:3,okX2:12,okH2:4,okM3:2.5,okN3:2,okX3:8,okH3:0,bmDom:'all',bmTopo:true});
  var ok1=async function(){okRun();await tunggu(function(){return !OKJ});var j=function(A){return A.reduce(function(a,b){return a+b},0)};return {n:BM.n,cand:BM.cand,cnt:BM.cnt,cbb:BM.cbb,zmean:BM.zmean,jum:[BM.E,BM.KV,BM.SOR,BM.KE,BM.NS,BM.NEG].map(j),b:nil(BM.E,Math.max(1,BM.n>>4)).map(function(i){return [i,BM.X[i],BM.Y[i],BM.Z[i],BM.E[i],BM.KV[i],BM.SOR[i],BM.KE[i],BM.NS[i],BM.PS[i],BM.NEG[i]]})}};
  o.uji=await ok1();iris(90,45,0,40);set({bmDom:'slab',bmTopo:false});o.ujiSlab=await ok1();iris(0,0,rl,400);
  set({knaN:8,knaMin:4,knaPH:4,knaMax:'4,8,12,16,24',knaR:'0.75,1,1.5',knaB:'0.5,1,2'});knaRun();o.kna={tb:KNA.tb,res:KNA.res,rec:KNA.rec&&[KNA.rec.rf,KNA.rec.nmax],bres:KNA.bres};
  /* 4. kerangka blok, parameter domain, run */
  AOI.dlg();var b=[1e18,-1e18,1e18,-1e18,1e18,-1e18];[L1,sp,L2].forEach(function(x){var q=meBBox(IM.R[x.id].mesh);for(var i=0;i<6;i++)b[i]=i%2?Math.max(b[i],q[i]):Math.min(b[i],q[i])});
  o.aoiDef=JSON.parse(JSON.stringify(AOI.cfg));Object.assign(AOI.cfg,{x0:Math.floor(b[0]+offX),x1:Math.ceil(b[1]+offX),y0:Math.floor(b[2]+offY),y1:Math.ceil(b[3]+offY),zb:Math.floor(b[4]),zt:Math.ceil(b[5]),bx:10,by:10,bz:5,topo:1,name:'Kerangka uji'});o.aoi=JSON.parse(JSON.stringify(AOI.cfg));
  AOI.go();await tunggu(function(){return !AOI.busy&&BX.m});var m=BX.m;o.bm={n:m.n,ext:m.ext,sizes:m.sizes,out:m.aoi.out,xyz:nil(m.x,Math.max(1,m.n>>4)).map(function(i){return [i,m.x[i],m.y[i],m.z[i]]})};
  if(!meFromGs(L1.id))throw new Error('meFromGs');o.est=JSON.parse(JSON.stringify(L1.est));L2.est=JSON.parse(JSON.stringify(L1.est));
  var jalan=async function(ket){var U=JSON.stringify(ME.store);meRun();await tunggu(function(){return !ME.job});var S=ME.store,B=S.B,r={};MEF.forEach(function(k){if(k!=='dom'&&k!=='date')r[k]=B[k].reduce(function(a,c){return a+c},0)});var id=S.runs.length?S.runs[S.runs.length-1].id:0;
    var u=[];B.x.forEach(function(x,i){u.push([meKey(x,B.y[i],B.z[i]),i])});u.sort(function(a,c){return a[0]<c[0]?-1:1});
    return {ket:ket,n:B.x.length,jum:r,ex:Object.keys(B.ex||{}).map(function(e){return [e,B.ex[e].reduce(function(a,c){return a+c},0)]}),b:nil(u,Math.max(1,u.length>>5)).map(function(i){var q=u[i][1];return [u[i][0]].concat(MEF.filter(function(k){return k!=='date'}).map(function(k){return k==='dom'?gmDom(B.dom[q]).name:B[k][q]}))}),
      run:S.runs.filter(function(q){return q.id===id}).map(function(q){q=Object.assign({},q);['date','ms','user','domId'].forEach(function(k){delete q[k]});return q})}};
  o.par=hasil&&null;delete o.par;o.run=[];ME.opt.add=true;ME.opt.ex={};
  o.run.push(await jalan('pertama, soft'));o.run.push(await jalan('tanpa perubahan'));
  Object.assign(L2.est,{hard:true,va:'vein',sr:[60,45,20],lim:{d:35,pre:'SIM'},tc:3});if(elements.indexOf('Ag')>=0){ME.opt.ex={Ag:40}};o.run.push(await jalan('hard, dinamis, batas pengaruh, unsur tambahan'));
  L1.est.hard=true;o.run.push(await jalan('L1 hard'));var h=Object.keys(GM.flags).filter(function(k){return GM.flags[k].some(function(f){return f[2]===L1.id})})[0],f0=GM.flags[h].filter(function(f){return f[2]===L1.id})[0].slice();o.lepas=[h,f0[0],f0[1]];
  gmSetRange(h,f0[0],f0[1],null);gmDirty(true);imSync(true);o.run.push(await jalan('satu flag dilepas'));
  var A=meAN(),m=BX.m;o.pasang={n:m.n,num:Object.keys(m.num),cat:Object.keys(m.cat),jum:[A.est,A.fin,A.pass,A.type,A.run].map(function(k){return m.num[k].reduce(function(a,c){return a+c},0)}),dom:[m.cat[A.dom].dict,m.cat[A.dom].cnt]};
  o.valid=[L1,L2].map(function(x){return meValid(x)});gxDl=function(b,n){o._b=b};meCsv();o.csvBlok=(await o._b.text()).split('\r\n').slice(0,4);meRunCsv();o.csvRun=(await o._b.text()).split('\r\n').slice(0,1);delete o._b;
  /* 5. salin parameter dan skenario */
  JLR.salinPar(L2.id,L1.id,{vario:1,cari:1});o.salin=JSON.parse(JSON.stringify(L2.est));SK.simpan(L1.id,'A');L1.est.P[0].max=6;L1.est.tc=0;delete L1.est.hard;SK.simpan(L1.id,'B');await SK.ujiSemua(L1.id);o.sk=L1.sk.map(function(s){return {n:s.n,cv:s.cv,gt:s.gt,nIn:s.nIn}});o.skCo=L1.skCo;o.opini=SK.opini(L1.id);
  return o}"""
if __name__ == '__main__':
    with Halaman() as pg:
        for k in ('collar', 'survey', 'assay', 'geologi'):
            r = 'geo' if k == 'geologi' else k
            pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(D / ('SIM_kecil_%s.csv' % k))); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
        pg.evaluate("document.getElementById('dsName').value='uji';SA.preview();SA.go()")
        pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000); pg.wait_for_timeout(1500)
        o = pg.evaluate(JS, {'topo': topo()})
        f = G / 'drillhole-rs/data/estimasi_kecil.json'; f.write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
        for k, v in o.items(): print(k, len(json.dumps(v)), json.dumps(v, ensure_ascii=False)[:260])
