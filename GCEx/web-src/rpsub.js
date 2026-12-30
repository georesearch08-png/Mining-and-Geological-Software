/* ================= Blok INDUK octree dipecah ke sub-blok minimum (Reporting BM & ringkasan per RL) =================
   Umpan balik Mine Design Accuracy (15 Des 2026; acuan Pit Studio 0.1.39 gtSubMin / gtSubN): block model Surpac octree
   menyimpan blok induk besar (mis. 48 x 48 x 24 m) di area seragam. Menguji PUSAT blok induk langsung terhadap RL, poligon,
   permukaan, DTM, atau bench membuat blok yang terpotong dihitung utuh atau hilang utuh (Plan September 41.668 vs
   +-96.850 bcm). Seperti Surpac, blok dipecah ke ukuran sub-blok MINIMUM dan tiap sub-blok dinilai dari pusatnya; bagian
   volume = jumlah sub-blok yang lolos / jumlah sub-blok. Blok yang sudah berukuran minimum tetap satu titik (pusatnya).
   DH 0.25.2 (P08): ukuran minimum per sumbu, menurut urutan: isian pemakai (BX.ui.subMin) > header .mdl (akar / 2^L) > blok
   terkecil di seluruh berkas (m.mdl.maxF) > blok terkecil yang dimuat (dengan peringatan). Tanpa batas jumlah sub-blok:
   dihitung per kolom XY, banyaknya pusat Z yang lolos dihitung langsung (rpRentang).
   Padanan: backend/gcex_backend/laporan.py dan mdl_io.bench_summary. Block Model memakai berkas yang sama. */
var RPSUB_KET={isi:'isian pemakai',header:'header .mdl',berkas:'blok terkecil di berkas',muat:'blok terkecil yang dimuat'};
/* {x,y,z: ukuran dipakai; asal: kunci RPSUB_KET; oto: ukuran tanpa isian pemakai; berkas: blok terkecil di berkas bila header .mdl menyebut lebih kecil} */
/* ukuran blok tingkat l; ax = tingkat minimum per sumbu (berkas .mdl berotasi), kosong = sama untuk semua sumbu */
function mdlSisi(RT,ax,l){return[0,1,2].map(function(k){return RT[k]*Math.pow(2,-(ax?Math.min(l,ax[k]):l));});}
function rpSubMin(m){var D=m.mdl,R=D&&D.root,uk=function(l){return mdlSisi(R,D.ax,l);},oto,asal,beda=null,
    lf=D&&D.maxF!=null?D.maxF:null,lh=D&&D.ax?Math.max.apply(null,D.ax):D&&window.SA&&SA.mdlLv?SA.mdlLv(D.hraw,D.nmB):0;
  if(R&&lh>0&&lh>=(lf!=null?lf:D.levels||0)){oto=uk(lh);asal='header';if(lf!=null&&lh>lf)beda=uk(lf);}
  else if(R&&lf!=null){oto=uk(lf);asal='berkas';}
  else{var a=Infinity,b=Infinity,c=Infinity;for(var q=0;q<m.n;q++){var u=m.sx[q],v=m.sy[q],w=m.sz[q];if(u>0&&u<a)a=u;if(v>0&&v<b)b=v;if(w>0&&w<c)c=w;}oto=[a,b,c];asal=D?'muat':'berkas';}
  var I=(window.BX&&BX.m===m&&BX.ui&&BX.ui.subMin)||[],isi=[0,1,2].map(function(k){return +I[k]>0?+I[k]:0;}),P=oto.map(function(v,k){return isi[k]||v;});
  if(isi[0]||isi[1]||isi[2])asal='isi';
  return{x:P[0],y:P[1],z:P[2],asal:asal,oto:oto,berkas:beda};}
/* jumlah sub-blok per sumbu [nx, ny, nz] */
function rpSubN(S,sx,sy,sz){var f=function(s,mn){var k=Math.round(s/mn);return isFinite(k)&&k>1?k:1;};return[f(sx,S.x),f(sy,S.y),f(sz,S.z)];}
/* proporsi volume cara GC-Ex: hasilnya tidak bergantung pada banyaknya pecahan, jadi tetap dibatasi 65.536 per blok */
function rpSubBatas(N){N=N.slice();while(N[0]*N[1]*N[2]>65536)N=N.map(function(k){return Math.ceil(k/2);});return N;}
/* satu kolom: pusat sub-blok z = Z0 + c*dz, c = 0..nz-1. Hasil [a, b): c yang lolos z >= loI, z > loE, z <= hiI, z < hiE */
function rpRentang(Z0,dz,nz,loI,loE,hiI,hiE){var a=0,b=nz,L=Math.max(loI,loE),H=Math.min(hiI,hiE),
    bawah=function(c){var z=Z0+c*dz;return z<loI||z<=loE;},atas=function(c){var z=Z0+c*dz;return z>hiI||z>=hiE;};
  if(L>-Infinity){a=Math.max(0,Math.min(nz,Math.ceil((L-Z0)/dz)));while(a>0&&!bawah(a-1))a--;while(a<nz&&bawah(a))a++;}
  if(H<Infinity){b=Math.max(0,Math.min(nz,Math.floor((H-Z0)/dz)+1));while(b<nz&&!atas(b))b++;while(b>0&&atas(b-1))b--;}
  return[a,b];}
/* pecah [a, b) menjadi ruas yang kuncinya sama (bench); kunci harus naik atau tetap menurut c. isi(kunci, banyak sub-blok) */
function rpRuas(a,b,kunci,isi){while(a<b){var k=kunci(a),e=b;if(kunci(b-1)!==k){var lo=a,hi=b-1;while(hi-lo>1){var t=(lo+hi)>>1;if(kunci(t)===k)lo=t;else hi=t;}e=hi;}isi(k,e-a);a=e;}}
/* penjaga: isian atau header yang keliru (mis. 1 cm) tidak boleh membuat aplikasi macet */
function rpSubJaga(n,S){if(n>2e8)throw new Error('Sub-blok minimum '+rpSubUk([S.x,S.y,S.z])+' m ('+RPSUB_KET[S.asal]+') terlalu kecil untuk model ini. Isi "Sub-blok minimum" di panel Block Model.');}
function rpSubUk(P){return P.map(function(v){return(+v).toLocaleString('id-ID',{maximumFractionDigits:4});}).join('×');}
/* keterangan untuk laporan & CSV */
function rpSubTeks(S){return 'sub-blok minimum '+rpSubUk([S.x,S.y,S.z])+' m ('+RPSUB_KET[S.asal]+')';}
function rpSubAwas(S){
  if(S.asal==='header'&&S.berkas)return 'Header .mdl menyebut sub-blok minimum '+rpSubUk(S.oto)+' m, sedangkan blok terkecil di berkas '+rpSubUk(S.berkas)+' m. Yang dipakai: header .mdl.';
  if(S.asal==='muat')return 'Ukuran sub-blok minimum di berkas tidak diketahui; dipakai blok terkecil yang dimuat. Bila model dimuat sebagian, isi ukurannya di panel Block Model.';
  return '';}
function rpSubSet(k,v){var U=BX.ui;if(!U)return;var I=k==='semua'?v:(U.subMin||[null,null,null]).slice();if(k!=='semua'){v=parseFloat(String(v).replace(',','.'));I[k]=v>0?v:null;}
  if(I&&I.some(function(q){return q>0;}))U.subMin=I;else delete U.subMin;if(window.SA&&SA.dirty)SA.dirty();try{bxPanel();}catch(e){}}
/* peringatan, dan pilihan bila header dan berkas berbeda; tetap terlihat walau petunjuk (.hint) disembunyikan (tutup.js) */
function rpSubPilih(S,ulang){var t=rpSubAwas(S);if(!t)return '';
  return '<div class=sgw style="font-size:11.5px;color:#8a5a00;background:#fff4d6;border:1px solid #f2a900;padding:4px 6px;border-radius:4px;margin-bottom:5px">&#9888; '+t+(S.berkas?' <button type=button onclick="rpSubSet(\'semua\',['+S.berkas.join(',')+'])'+(ulang?';rpRun()':'')+'">Pakai blok terkecil di berkas</button>':'')+'</div>';}
/* kotak "Sub-blok minimum" di panel Block Model */
function rpSubUi(){var m=BX.m,U=BX.ui;if(!m||!U)return '';var S=rpSubMin(m),I=U.subMin||[];
  return '<div class=rpsub><div class=lab>Sub-blok minimum (m)</div><div class=g3>'+['X','Y','Z'].map(function(a,k){return '<div><label>'+a+'</label><input type=number min=0 step=any value="'+(I[k]>0?I[k]:'')+'" placeholder="'+S.oto[k]+'" onchange="rpSubSet('+k+',this.value)"></div>';}).join('')+'</div>'+
    '<div class=hint style="color:var(--mu)">Dipakai Reporting dan ringkasan per RL: '+rpSubTeks(S)+'. Kosongkan untuk otomatis.</div>'+rpSubPilih(S)+'</div>';}
