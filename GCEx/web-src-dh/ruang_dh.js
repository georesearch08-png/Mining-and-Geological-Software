/* ================= GC-Ex Drillhole 0.25: susunan ruang kerja (acuan: video pemilik, 29 Des 2026) =================
   Hanya pintu dan tata letak; semua tombol memanggil fungsi yang sudah ada (node Project Tree, setCam, toggle2D, meRunAct ...).
   - bilah atas: "+ Run baru", "Jalankan kriging", menu Tampilan / Domain / Variogram / Estimasi / Laporan / Alat.
     Menu Berkas = tombol "Proyek" yang sudah ada, Bantuan = "Demo". Node yang tidak ada di jalur aktif tidak ditampilkan.
   - tab di atas area tampilan: 3D, Penampang, Level plan, Peta, Log
   - Lapisan di bawah Project Tree: topografi, wireframe, data bor, block model */
(function () {
  if (window.RUANG) return;
  var $ = function (i) { return document.getElementById(i); };
  var ok = function (f, d) { try { var r = f(); return r === undefined ? d : r; } catch (e) { return d; } };
  var klik = function (id) { return function () { var b = $(id); if (b) b.click(); }; };
  var node = function (id, t) { return { t: t, ada: function () { return !!PT.find(id); }, fn: function () { PT.select(id); } }; };
  var SEP = { sep: 1 };

  /* ---------- menu ---------- */
  var LSg = function (k, v) { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch (e) { return null; } };
  /* setelan tampilan milik komputer: kotak sumbu 3D, log sesi, kartu Ringkasan */
  var saklar = function (k, bawaan) { var v = LSg('gcex_rg_' + k); return v == null ? bawaan : v === '1'; };
  var ubah = function (k, bawaan) { LSg('gcex_rg_' + k, saklar(k, bawaan) ? '0' : '1'); kelas(); updatePlot(); };
  function kelas() { var c = document.body.classList; c.toggle('rg-log', saklar('log', true)); c.toggle('rg-ring', saklar('ring', false)); }
  var LATAR = function (v, t) { return { t: 'Latar 3D: ' + t, on: function () { return ($('tbBg') || {}).value === v; }, fn: function () { var s = $('tbBg'); s.value = v; s.onchange(); } }; };
  var MENU = [
    ['Tampilan', [{ t: 'Semua data', fn: function () { SHELL.semua(); } }, { t: 'Tegak lurus sayatan', fn: function () { viewSection(); } }, { t: 'Slicer', fn: klik('btnSecM') }, { t: 'Layer', fn: klik('lyrBtn') }, SEP,
      { t: 'Mode gelap', on: function () { return $('darkMode').checked; }, fn: klik('darkMode') }, LATAR('polos', 'Polos'), LATAR('lembut', 'Gradasi lembut'), LATAR('navy', 'Gradasi navy'), SEP,
      { t: 'Sumbu koordinat', on: function () { return saklar('sumbu', false); }, fn: function () { ubah('sumbu', false); } }, { t: 'Log sesi', on: function () { return saklar('log', true); }, fn: function () { ubah('log', true); setTimeout(uiResize, 60); } },
      { t: 'Kartu Ringkasan', on: function () { return saklar('ring', false); }, fn: function () { ubah('ring', false); } }, SEP,
      node('set.v', 'Tampilan & performa'), node('set.o', 'Overlay'), { t: 'Layar penuh', fn: klik('fsBtn') }]],
    ['Domain', [node('wf', 'Import Wireframe Geologi'), node('dom', 'Domain Estimasi'), node('st', 'Struktur Geologi'), node('og', 'Ore Geometry'), node('gm', 'Geomodeller Vein System Deposit'), node('sl', 'Geomodeller Stratified-Laterite Deposit')]],
    ['Variogram', [node('gs.kom', 'Komposit & top-cut'), node('gs.var', 'Model variogram')]],
    ['Estimasi', [node('bm', 'Block Model'), node('me.2', 'Domain & parameter'), node('me.3', 'Jalankan'), node('me.4', 'Hasil'), SEP, node('rg.sor', 'Slope of regression'), node('rg.cls', 'Kelas keyakinan'), node('val', 'Validasi BM'),
      { t: 'Studio Estimasi', ada: function () { return document.body.classList.contains('jlr-studio') && $('stBtn'); }, fn: klik('stBtn') }]],
    ['Laporan', [node('rep', 'Reporting BM'), node('bm.rl', 'Ringkasan seluruh model per RL'), SEP, node('out', 'Layout & Ekspor'), node('out.png', 'Simpan gambar PNG')]],
    ['Alat', [{ t: 'Cari menu', fn: klik('cmdBtn') }, { t: 'Cari di Project Tree', fn: function () { cariPohon(true); } }, { t: 'Ukur jarak', ada: function () { return document.querySelector('.gxUkurB'); }, fn: function () { document.querySelector('.gxUkurB').click(); } },
      node('db.vg', 'Validasi & edit tabel'), node('mp', 'Peta (Mapping)'), { t: 'Teks penjelas di panel', on: function () { return document.body.classList.contains('gxHintOn'); }, fn: klik('hintBtn') }]]
  ];
  var buka = null;
  function tutup() { var p = $('mnPop'); if (p) p.remove(); if (buka) buka.setAttribute('aria-expanded', 'false'); buka = null; }
  function tampil(b, isi) {
    var sama = buka === b; tutup(); if (sama) return;
    var L = isi.filter(function (o) { return o.sep || !o.ada || ok(o.ada, false); }).filter(function (o, i, A) { return !o.sep || (i > 0 && i < A.length - 1 && !A[i - 1].sep); });
    var p = document.createElement('div'); p.id = 'mnPop'; p.setAttribute('role', 'menu');
    L.forEach(function (o) {
      if (o.sep) { p.appendChild(document.createElement('hr')); return; }
      var x = document.createElement('button'); x.type = 'button'; x.setAttribute('role', 'menuitem'); x.textContent = o.t; if (o.on) { var y = !!ok(o.on, false); x.setAttribute('role', 'menuitemcheckbox'); x.setAttribute('aria-checked', y ? 'true' : 'false'); }
      x.onclick = function () { tutup(); o.fn(); }; p.appendChild(x);
    });
    document.body.appendChild(p); var r = b.getBoundingClientRect();
    p.style.left = Math.min(r.left, innerWidth - p.offsetWidth - 6) + 'px'; p.style.top = r.bottom + 4 + 'px';
    buka = b; b.setAttribute('aria-expanded', 'true');
    p.addEventListener('keydown', function (e) {
      var d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0; if (!d) return; e.preventDefault();
      var B = [].slice.call(p.querySelectorAll('button')); B[(B.indexOf(document.activeElement) + d + B.length) % B.length].focus();
    });
    if (p.querySelector('button')) p.querySelector('button').focus({ preventScroll: true });
  }
  document.addEventListener('mousedown', function (e) { if (buka && !e.target.closest('#mnPop,#mnBar')) tutup(); }, true);
  document.addEventListener('keydown', function (e) { if (buka && e.key === 'Escape') { var b = buka; tutup(); b.focus(); e.stopPropagation(); } }, true);
  function tombol(id, t, title, fn) { var b = document.createElement('button'); b.type = 'button'; b.id = id; b.textContent = t; b.title = title; b.onclick = fn; return b; }
  function bilah() {
    var top = $('top'), ttl = $('ttl'); if (!top || !ttl || $('mnBar')) return;
    var dm = $('dmBtn') && $('dmBtn').parentNode, bar = document.createElement('nav'); bar.id = 'mnBar'; bar.setAttribute('aria-label', 'Menu');
    MENU.forEach(function (m) {
      var b = document.createElement('button'); b.type = 'button'; b.setAttribute('aria-haspopup', 'menu'); b.setAttribute('aria-expanded', 'false');
      b.textContent = m[0] + ' ▾'; b.onclick = function () { tampil(b, m[1]); }; bar.appendChild(b);
    });
    var ref = ttl;
    top.insertBefore(tombol('mnRun', '+ Run baru', 'Buka parameter estimasi domain aktif', function () { PT.select('me.2'); }), ref);
    top.insertBefore(tombol('mnKrig', 'Jalankan kriging', '', function () { meRunAct(); }), ref);
    top.insertBefore(bar, ttl);
    if (dm) { top.insertBefore(dm, ttl); $('dmBtn').lastChild.textContent = 'Demo ▾'; $('dmBtn').title = 'Tur otomatis'; }
    /* identitas di kiri: nama proyek + nomor run; info unsur / sayatan (#ttl) turun ke status bar */
    var jd = document.createElement('span'); jd.id = 'rgJudul'; top.insertBefore(jd, $('mnRun'));
    /* jalan masuk proyek (Mulai dari nol / Lanjutkan) selalu terlihat; klik = detail dan pindah jalur */
    top.insertBefore(tombol('rgJalur', '', 'Jalur proyek — klik untuk detail, ubah acuan, atau jejak', function () { JLR.dlg(); }), $('mnRun'));
    var kn = document.createElement('span'); kn.id = 'rgNama'; kn.textContent = 'Grade Control Excellence'; top.appendChild(kn);
    var st = $('status'), w = document.createElement('span'); w.id = 'sbTtl'; w.appendChild(ttl); st.insertBefore(w, st.firstChild);
  }

  /* ---------- tab tampilan ---------- */
  var ke2D = function (v) { if (window.MAP && MAP.on) uiTab('Slice'); if (!!VIEW2D !== v) toggle2D(); };
  /* Penampang / Level plan memakai bidang Slicer yang sama; kemiringan terakhir diingat saat kembali dari Level plan */
  var mendatar = function () { return ok(function () { return secGeom().m === 'H'; }, true); }, dip = 90;
  var tegak = function () { if (!mendatar()) return; if (!isFinite(parseFloat($('slX').value))) SLICER.pusat(CX + offX, CY + offY, (G.z0 + G.z1) / 2); SLICER.set(dip, null); };
  var datar = function () { if (mendatar()) return; dip = secGeom().dip || 90; SLICER.set(0, null); };
  var pisah = false;
  var setPisah = function (v) { if (pisah === v) return; pisah = v; document.body.classList.toggle('rg-pisah', v); if (!v) ok(function () { Plotly.purge('plotDiv2'); }); setTimeout(uiResize, 30); };
  /* Split: 3D di kiri (tetap bisa diputar), sayatan aktif sebagai penampang di kanan. Digambar oleh updatePlot yang sama:
     satu putaran 2D diarahkan ke #plotDiv2, lalu putaran 3D seperti biasa. Cache pilihan blok & rentang sumbu 3D dijaga. */
  var _up = window.updatePlot;
  window.updatePlot = updatePlot = function () {
    if (pisah && !VIEW2D && !DRAFT && $('plotDiv2')) {
      var rf = RNGFIX, sc = BX.sc; RNGFIX = { key: '' }; VIEW2D = true; window.__sek = 'plotDiv2';
      try { _up.apply(this, arguments); } catch (e) { console.warn('[Split]', e); } finally { VIEW2D = false; window.__sek = null; RNGFIX = rf; BX.sc = sc; }
    }
    var r = _up.apply(this, arguments); setTimeout(function () { ok(leg2D); }, 0); setTimeout(function () { ok(leg2D); ok(legTurun); }, 350); return r;
  };
  Object.keys(_up).forEach(function (k) { updatePlot[k] = _up[k]; });
  var TAB = [
    ['split', 'Split', 'Tampilan 3D dan penampang berdampingan', function () { ke2D(false); tegak(); setPisah(true); updatePlot(); }],
    ['lev', 'Level plan', 'Sayatan mendatar pada satu elevasi', function () { datar(); ke2D(true); }],
    ['pen', 'Penampang', 'Sayatan aktif sebagai penampang 2D', function () { tegak(); ke2D(true); }],
    ['3d', '3D', 'Tampilan 3D', function () { ke2D(false); }],
    ['log', 'Log', 'Data per lubang: collar, survey, assay, geologi', function () { HD.buka(); }],
    ['peta', 'Peta', 'Peta (Mapping)', function () { PT.select('mp'); }]
  ];
  function tabUI() {
    var st = $('stage'); if (!st || $('vTab')) return;
    var w = document.createElement('div'); w.id = 'stageW'; st.parentNode.insertBefore(w, st);
    var t = document.createElement('div'); t.id = 'vTab'; t.setAttribute('role', 'tablist'); t.setAttribute('aria-label', 'Tampilan');
    TAB.forEach(function (d) { var b = document.createElement('button'); b.type = 'button'; b.setAttribute('role', 'tab'); b.dataset.v = d[0]; b.textContent = d[1]; b.title = d[2]; b.onclick = function () { if (d[0] !== 'split' && d[0] !== 'log') setPisah(false); d[3](); if (window.PNL) PNL.catat('Tampilan ' + d[1], 'geolog'); setTimeout(sinkron, 0); }; t.appendChild(b); });
    var lg = tombol('rgLogB', 'Log sesi', 'Tampilkan log sesi', function () { ubah('log', true); setTimeout(uiResize, 60); }); t.appendChild(lg);
    w.appendChild(t); if (window.PNL) w.appendChild(PNL.log());
    var br = document.createElement('div'); br.id = 'stageR'; w.appendChild(br); br.appendChild(st);
    var s2 = document.createElement('div'); s2.id = 'stage2'; s2.innerHTML = '<div id="plotDiv2"></div>'; br.appendChild(s2);
  }
  function aktif() { return ok(function () { return MAP.on; }, false) ? 'peta' : ok(function () { return VIEW2D; }, false) ? (mendatar() ? 'lev' : 'pen') : pisah ? 'split' : '3d'; }

  /* ---------- lapisan ---------- */
  var LAP = [['sp.topo', 'Topografi', '#cdbd9b'], ['wf', 'Wireframe', '#4a86dd'], ['', 'Data bor', '#45b06a'], ['bm', 'Block model', '#e6c23c']];
  /* {ada, on, set}: keadaan dibaca dari node / kotak centang yang sama dengan Project Tree dan panel Layer */
  function lap(k) {
    if (!k) { var c = $('showDH'); return { ada: !!(window.collars && collars.length), on: !!(c && c.checked), set: function (v) { PT.u.setCb('showDH', v); } }; }
    var n = ok(function () { return PT.find(k); }, null);
    if (k === 'wf') { var K = ((n && n.kids) || []).filter(function (x) { return x.onChk; }); return { ada: K.length > 0, on: K.some(function (x) { return x.chk; }), set: function (v) { K.forEach(function (x) { if (!!x.chk !== v) x.onChk(v); }); } }; }
    var ada = !!(n && n.onChk) && (k === 'bm' ? n.chk !== undefined : ok(function () { return spL('topo').length; }, 0) > 0);
    return { ada: ada, on: !!(n && n.chk), set: function (v) { n.onChk(v); } };
  }
  function lapUI() {
    var w = $('ptWrap'); if (!w || $('lapis')) return;
    var d = document.createElement('div'); d.id = 'lapis'; d.innerHTML = '<h5>Lapisan</h5>';
    LAP.forEach(function (x) { var b = document.createElement('button'); b.type = 'button'; b.dataset.k = x[0]; b.innerHTML = '<i style="background:' + x[2] + '"></i><span>' + x[1] + '</span><span></span>';
      b.onclick = function () { var s = lap(x[0]); s.set(!s.on); setTimeout(function () { PT.render(true); sinkron(); }, 60); }; d.appendChild(b); });
    w.appendChild(d);
  }

  /* ---------- Project Tree: kepala kelompok, baris Estimasi, pencarian lewat tombol ---------- */
  var GRUP = [['Data', /^(sp|wf|db|mp)$/], ['Pemodelan', /^(st|dom|og|gm|sl)$/], ['Estimasi', /^(gs|bm|me|rg\.sor|rg\.cls|val|rep)$/], ['Keluaran', /^(out|set)$/]];
  var atribut = function (re) { return ok(function () { return Object.keys(BX.m.num).concat(Object.keys(BX.m.cat)).filter(function (k) { return re.test(k); })[0]; }, '') || ''; };
  var warnaBlok = function (a) { if ($('bxShow') && !$('bxShow').checked) $('bxShow').checked = true; if (BX.ui.attr !== a) { bxSet('attr', a); updatePlot(); } };
  function pohon(L) {
    if (L.some(function (n) { return n.id === 'rg.sor'; })) return L;
    var gs = L.filter(function (n) { return n.id === 'gs'; })[0], P = ok(function () { return meParOf(gmDom(gmTopId(GM.act))); }, null), nV = ok(function () { return gmTops().filter(function (d) { return meParOf(d); }).length; }, 0);
    if (gs) gs.kids = [{ id: 'gs.kom', t: 'Komposit & top-cut', ic: 'attr', b: P && +P.L ? P.L + ' m' : '', hint: 'Panjang komposit dan top-cut (panel Geostatistik)', go: function () { JLR.tahap('kom'); }, card: { acts: [{ t: 'Buka panel Geostatistik', fn: function () { JLR.tahap('kom'); } }] } },
      { id: 'gs.var', t: 'Model variogram', ic: 'gs', b: nV || '', hint: 'Variogram eksperimental dan model (panel Geostatistik)', go: function () { JLR.tahap('var'); }, card: { acts: [{ t: 'Buka panel Geostatistik', fn: function () { JLR.tahap('var'); } }] } }].concat(gs.kids || []);
    var im = L.map(function (n) { return n.id; }).indexOf('me'), sor = atribut(/^est_sor$/i), cls = atribut(/^klasifikasi$/i);
    if (im >= 0) L.splice(im + 1, 0,
      { id: 'rg.sor', t: 'Slope of regression', ic: 'chart', dim: !sor, tab: 'BM', sub: 'Warna', hint: sor ? 'Warnai block model menurut slope of regression' : 'Belum ada: jalankan estimasi dulu', go: function () { if (sor) warnaBlok(sor); } },
      { id: 'rg.cls', t: 'Kelas keyakinan', ic: 'color', dim: !cls, tab: cls ? 'BM' : 'Rep', sub: cls ? 'Warna' : 'Hasil', hint: cls ? 'Warnai block model menurut kelas keyakinan' : 'Belum ada: hitung klasifikasi di Reporting BM', go: function () { if (cls) warnaBlok(cls); } });
    var k = 0; L.forEach(function (n) { for (var g = k; g < GRUP.length; g++) if (GRUP[g][1].test(n.id)) { n.grup = GRUP[g][0]; k = g + 1; break; } });
    return L;
  }
  function pohonUI() {
    if (!window.PT || !PT.def || PT.def.nodes._rg) return; var f = PT.def.nodes;
    PT.def.nodes = function () { var L = f.apply(this, arguments); return ok(function () { return pohon(L); }, L); };
    Object.keys(f).forEach(function (k) { PT.def.nodes[k] = f[k]; }); PT.def.nodes._rg = 1; PT.render(true);
  }
  function cariPohon(v) { var w = $('ptWrap'), q = $('ptQ'); if (!w || !q) return; w.classList.toggle('rg-cari', v); if (v) q.focus(); else if (q.value) { q.value = ''; SHELL.cari(''); } }
  function cariUI() {
    var b = document.querySelector('#ptWrap .ptb'); if (!b || $('rgCari') || !$('ptCari')) return;
    var c = document.createElement('button'); c.type = 'button'; c.id = 'rgCari'; c.title = 'Cari di Project Tree'; c.innerHTML = '&#9906;';
    c.onclick = function () { cariPohon(!$('ptWrap').classList.contains('rg-cari')); }; b.insertBefore(c, b.firstChild);
  }
  /* ---------- bilah alat ringkas: tombol yang pintunya kini di menu tidak digambar dua kali ---------- */
  function ringkas() {
    /* tombol Proyek dibuat belakangan (saat proyek dibuka): menu pertama, bernama Berkas */
    var pj = $('pjWrap'), mb = $('mnBar'); if (pj && mb && mb.previousElementSibling !== pj) { mb.parentNode.insertBefore(pj, mb); pj.querySelector('#pjBtn span').textContent = 'Berkas'; }
    var t = document.querySelector('#bmTb .tools'); if (!t) return;
    [].forEach.call(t.querySelectorAll('.tb,.seg button,label.tg,:scope>span'), function (e) {
      var tetap = /^(btnSecM|gsBtn|stBtn|tutupBtn)$/.test(e.id) || (e.closest('.seg') && !/viewSection/.test(e.getAttribute('onclick') || '')) || !!e.querySelector('#ortho');
      e.classList.toggle('rg-x', !tetap);
    });
    var jl = $('rgJalur'); if (jl) { var jt = window.JLR && JLR.mode ? (JLR.mode === 'nol' ? 'Mulai dari nol' : 'Lanjutkan') : ''; if (jl.textContent !== jt) jl.textContent = jt; jl.hidden = !jt; }
    var j = $('rgJudul'); if (j) { var z = ok(function () { return ZONE; }, '') || ok(function () { return SA.pname; }, '') || '', n = ok(function () { return ME.store.runs.length; }, 0), x = z + (n ? ' · Run ' + n : ''); if (j.textContent !== x) { j.textContent = x; j.title = x; } }
  }
  function sinkron() {
    var t = $('vTab'), a = aktif(); if (t) [].forEach.call(t.querySelectorAll('[role=tab]'), function (b) { b.setAttribute('aria-selected', b.dataset.v === a ? 'true' : 'false'); if (b.dataset.v === 'peta') b.hidden = !ok(function () { return PT.find('mp'); }, null); });
    var d = $('lapis'); if (d) [].forEach.call(d.querySelectorAll('button'), function (b) {
      var s = lap(b.dataset.k), x = s.ada ? (s.on ? 'tampil' : 'mati') : 'kosong', e = b.lastElementChild;
      b.disabled = !s.ada; b.setAttribute('aria-pressed', s.ada && s.on ? 'true' : 'false'); if (e.dataset.x !== x) { e.dataset.x = x; e.textContent = x; }
    });
    var k = $('mnKrig'); if (k) { var y = ok(function () { return JLR.siap(GM.act); }, false); k.disabled = !y; k.title = y ? 'Jalankan estimasi domain aktif' : 'Perlu block model, domain aktif, dan parameter estimasi (tombol + Run baru)'; }
  }
  /* panel Geostatistik terbuka di layar yang tidak lebar: Properti pindah sementara ke bawah Project Tree, kembali saat ditutup */
  if (typeof gsToggle === 'function') { var _g = gsToggle, pindah = false; gsToggle = window.gsToggle = function () {
    var r = _g.apply(this, arguments);
    ok(function () {
      if (GS.open && innerWidth < 1800 && !document.body.classList.contains('studio') && $('side').parentNode.id === 'propR') { pindah = true; SHELL.dock('kiri'); localStorage.setItem('gcex_bm_prop', 'kanan'); }
      else if (!GS.open && pindah) { pindah = false; if ($('side').parentNode.id === 'ptCol') SHELL.dock('kanan'); }
    });
    return r;
  }; }
  /* mode Gelap milik komputer, bukan milik proyek */
  if (typeof dmRestore === 'function') { var _r = dmRestore; dmRestore = window.dmRestore = function (s) { if (s && s.v && window.TEMA_DH) s.v.darkMode = TEMA_DH.gelap(); return _r.apply(this, arguments); }; }
  if (window.TEMA_DH) TEMA_DH.pasang();
  function jalan() { ok(kelas); ok(bilah); ok(tabUI); ok(lapUI); ok(pohonUI); ok(cariUI); ok(ringkas); ok(sinkron); ok(leg2D); ok(legTurun); if (window.PNL) ok(PNL.sinkron); }
  /* area gambar sempit (mis. panel Geostatistik terbuka): legenda turun ke bawah bilah Sayatan, tidak saling menutupi */
  function legTurun() {
    var g = $('tpLeg'), b = $('slabBar'), st = $('stage'); if (!g || !st) return; var r = b && b.offsetWidth ? b.getBoundingClientRect() : null, q = g.getBoundingClientRect(), s = st.getBoundingClientRect();
    var t = r && q.width && r.right > q.left - 6 ? Math.round(r.bottom - s.top + 8) + 'px' : ''; if (g.style.top !== t) g.style.top = t;
  }
  /* legenda gambar 2D (milik Plotly): tombol kecil di pojoknya, keadaan sama dengan legenda 3D (TP.leg.min) */
  function leg2D() {
    var st = $('stage'); if (!st || !window.TP || !TP.leg) return; var b = $('rgLeg2');
    if (!b) { b = tombol('rgLeg2', '', '', function () { TP.legMin(); }); st.appendChild(b); }
    var L = !TP.leg.min && document.querySelector('#plotDiv .infolayer .legend'), r = L && L.getBoundingClientRect(), s = st.getBoundingClientRect();
    b.hidden = !ok(function () { return VIEW2D; }, false) || (!TP.leg.min && !(r && r.width > 10));
    if (b.hidden) return;
    b.textContent = TP.leg.min ? 'Legenda +' : '−'; b.title = TP.leg.min ? 'Buka' : 'Kecilkan'; b.classList.toggle('kecil', !!TP.leg.min);
    b.style.top = (r ? r.top - s.top + 4 : 12) + 'px'; b.style.right = (r ? s.right - r.right + 4 : 12) + 'px';
  }
  window.RUANG = { ubah: ubah, jalan: jalan, sinkron: sinkron, sumbu: function () { return saklar('sumbu', false); } };
  jalan(); ok(function () { updatePlot(); }); setInterval(jalan, 1000);
})();

/* ---------- skala dan kompas bisa digeser (pemilik 29 Des 2026) ----------
   Geseran memakai CSS translate, jadi letak bawaan yang dihitung skala.js tetap berlaku. Klik dua kali = kembali. */
(function () {
  var SEL = '#cpBox,.gxSkala', J = null, tunda = 0, usai = 0;
  function pasang(b, x, y) { b._gsr = x || y ? [x, y] : null; b.style.translate = b._gsr ? x + 'px ' + y + 'px' : ''; }
  /* tidak bisa keluar dari area gambarnya */
  function jepit(b, x, y) {
    var g = b._gsr || [0, 0], r = b.getBoundingClientRect(), p = b.parentNode.getBoundingClientRect(), t = 4;
    if (!r.width) return;
    var l = r.left - g[0], a = r.top - g[1];
    pasang(b, Math.round(Math.max(p.left + t - l, Math.min(p.right - t - r.width - l, x))), Math.round(Math.max(p.top + t - a, Math.min(p.bottom - t - r.height - a, y))));
  }
  function kotak(e) { return e.target.closest && !e.target.closest('.gxX') && !(window.UKUR && UKUR.aktif) ? e.target.closest(SEL) : null; }
  document.addEventListener('pointerdown', function (e) {
    var b = kotak(e); usai = 0; if (!b || e.button) return;
    var g = b._gsr || [0, 0]; J = { b: b, id: e.pointerId, x: e.clientX - g[0], y: e.clientY - g[1], x0: e.clientX, y0: e.clientY, on: 0 };
  }, true);
  document.addEventListener('pointermove', function (e) {
    if (!J || e.pointerId !== J.id) return;
    if (!J.on && Math.hypot(e.clientX - J.x0, e.clientY - J.y0) < 4) return;
    J.on = 1; J.b.classList.add('geser'); jepit(J.b, e.clientX - J.x, e.clientY - J.y); e.preventDefault(); e.stopPropagation();
  }, true);
  ['pointerup', 'pointercancel'].forEach(function (n) { document.addEventListener(n, function (e) { if (!J || e.pointerId !== J.id) return; J.b.classList.remove('geser'); usai = J.on; J = null; }, true); });
  /* gambar di bawahnya tidak ikut berputar / bergeser */
  document.addEventListener('mousedown', function (e) { if (kotak(e)) { e.stopPropagation(); e.preventDefault(); } }, true);
  /* kamera 3D membaca gerak mouse di window */
  ['mousemove', 'mouseover', 'mouseout', 'mouseenter', 'mouseleave'].forEach(function (n) { document.addEventListener(n, function (e) { if (J) e.stopPropagation(); }, true); });
  document.addEventListener('click', function (e) {
    if (usai) { usai = 0; e.stopPropagation(); e.preventDefault(); return; }
    var b = kotak(e); if (!b || b.id !== 'cpBox') return;
    /* tunggu sebentar: klik dua kali mengembalikan letak tanpa memutar tampilan */
    e.stopPropagation(); clearTimeout(tunda); if (e.detail < 2) tunda = setTimeout(cpNorth, 260);
  }, true);
  document.addEventListener('dblclick', function (e) { var b = kotak(e); if (!b) return; clearTimeout(tunda); e.stopPropagation(); pasang(b, 0, 0); if (window.SKL && b.id !== 'cpBox') SKL.upd(b.parentNode); }, true);
  window.addEventListener('resize', function () { setTimeout(function () { document.querySelectorAll(SEL).forEach(function (b) { if (b._gsr) jepit(b, b._gsr[0], b._gsr[1]); }); }, 300); });
  var k = document.getElementById('cpBox'); if (k) k.title = 'Klik: menghadap Utara. Geser: pindahkan. Klik dua kali: kembali ke tempat semula.';
})();
