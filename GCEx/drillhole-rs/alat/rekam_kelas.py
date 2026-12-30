"""Rekam kunci jawaban klasifikasi keyakinan (cls_dh.js) dan ekspor .mdl (bxMdlBytes, mdlSynth) dari versi HTML, data rekaan.
Pakai dari folder GCEx: python drillhole-rs/alat/rekam_kelas.py   -> drillhole-rs/data/kelas.json"""
import json
from rekam_proyek import H, Halaman
JS = r"""async(a)=>{var o={},sha=async function(p){var h=await crypto.subtle.digest('SHA-256',await new Blob(p).arrayBuffer());return Array.from(new Uint8Array(h)).map(function(b){return ('0'+b.toString(16)).slice(-2)}).join('')},
    F=async function(p){return [(await new Blob(p).arrayBuffer()).byteLength,await sha(p)]};
  /* atribut estimasi dari rumus: sebagian kosong, sebagian -99, sebagian waste */
  var isi=function(m){var n=m.n,f=function(g){var v=new Float32Array(n);for(var i=0;i<n;i++)v[i]=g(i);return v};Object.assign(m.num,{au_est:f(function(i){return i%7/2}),au_final:f(function(i){return i%7/2+.25}),est_pass:f(function(i){return i%4}),est_sor:f(function(i){return i%9==0?-99:i%11/10}),est_ke:f(function(i){return i%13/12}),
     est_nsamp:f(function(i){return i%17}),est_nhole:f(function(i){return i%5}),est_spasi:f(function(i){return i%19==0?-99:i%61}),est_type:f(function(i){return i%23==0?3:1})})};
  var R=await SA.readBMcsv(new File([a.csv],'mini_bm.csv'));BX.m=SA.buildBM(R,SA.bmAuto(R,'mini_bm'));isi(BX.m);
  o.kelas=[{},{use:'ke',pM:2,nM:5,sM:0.3,hM:1,kM:40,pI:3,nI:3,sI:0.1,hI:1,kI:60}].map(function(p){var c=clsBuild(true,p);return {p:BX.m.clsO,n:c,k:Array.from(BX.m.cat.klasifikasi.codes).join(''),a:Array.from(BX.m.num.klasifikasi_kode).reduce(function(x,y){return x+y},0)}});
  delete BX.m.num.est_sor;delete BX.m.num.est_nhole;o.kurang=clsBuild(true,{});
  var S=NY.mdlSynth(BX.m);o.baru={err:S.err||null,L:S.L,st:S.err?null:S.st.map(function(x){return x.name}),f:S.err?null:await F(bxMdlBytes(S.mm,'uji.mdl').parts)};
  var f=new File([new Uint8Array(a.mdl)],'mini.mdl'),m=await SA.readMDL(f,function(){});o.tail=m.mdl.tail?Array.from(m.mdl.tail).slice(0,8).concat(m.mdl.tail.length):null;m.mdl.tail=null;o.asli=await F(bxMdlBytes(m,'uji.mdl').parts);
  BX.m=m;isi(m);m.mdl.add=[['au_est',3,-99],['au_final',3,0],['est_pass',0,0],['est_sor',3,-99],['est_ke',3,-99],['est_nsamp',0,0],['est_type',0,0]].map(function(q){return {name:q[0],type:2,dec:q[1],def:q[2]}});clsBuild(true,{});o.tambah=await F(bxMdlBytes(m,'uji.mdl').parts);return o}"""
if __name__ == '__main__':
    with Halaman() as pg:
        for k in ('collar', 'survey', 'assay', 'geologi'):
            r = 'geo' if k == 'geologi' else k
            pg.locator("input[onchange*=\"slotFile('%s'\"]" % r).first.set_input_files(str(H / ('mini_%s.csv' % k))); pg.wait_for_function("SA.slot['%s'].length>0" % r, timeout=60000)
        pg.evaluate("document.getElementById('dsName').value='uji';SA.preview();SA.go()"); pg.wait_for_function("document.getElementById('imp').classList.contains('off') && window.collars && collars.length>0", timeout=240000)
        o = pg.evaluate(JS, {'csv': (H / 'mini_bm.csv').read_text(), 'mdl': list((H / 'mini.mdl').read_bytes())})
        (H / 'kelas.json').write_text(json.dumps(o, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8'); print(json.dumps(o)[:1800])
