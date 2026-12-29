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
  var MENU = [
    ['Tampilan', [{ t: 'Semua data', fn: function () { SHELL.semua(); } }, { t: 'Slicer', fn: klik('btnSecM') }, { t: 'Layer', fn: klik('lyrBtn') }, SEP,
      node('set.v', 'Tampilan & performa'), node('set.o', 'Overlay'), { t: 'Layar penuh', fn: klik('fsBtn') }]],
    ['Domain', [node('wf', 'Import Wireframe Geologi'), node('st', 'Struktur Geologi'), node('og', 'Ore Geometry'), node('gm', 'Geomodeller Vein System Deposit'), node('sl', 'Geomodeller Stratified-Laterite Deposit')]],
    ['Variogram', [{ t: 'Komposit & top-cut', fn: function () { JLR.tahap('kom'); } }, { t: 'Variogram', fn: function () { JLR.tahap('var'); } }]],
    ['Estimasi', [node('bm', 'Block Model'), node('me.2', 'Domain & parameter'), node('me.3', 'Jalankan'), node('me.4', 'Hasil'), SEP, node('val', 'Validasi BM'),
      { t: 'Studio Estimasi', ada: function () { return document.body.classList.contains('jlr-fokus') && $('stBtn'); }, fn: klik('stBtn') }]],
    ['Laporan', [node('rep', 'Reporting BM'), node('bm.rl', 'Ringkasan seluruh model per RL'), SEP, node('out', 'Layout & Ekspor'), node('out.png', 'Simpan gambar PNG')]],
    ['Alat', [{ t: 'Cari menu', fn: klik('cmdBtn') }, { t: 'Ukur jarak', ada: function () { return document.querySelector('.gxUkurB'); }, fn: function () { document.querySelector('.gxUkurB').click(); } },
      node('db.vg', 'Validasi & edit tabel'), node('mp', 'Peta (Mapping)')]]
  ];
  var buka = null;
  function tutup() { var p = $('mnPop'); if (p) p.remove(); if (buka) buka.setAttribute('aria-expanded', 'false'); buka = null; }
  function tampil(b, isi) {
    var sama = buka === b; tutup(); if (sama) return;
    var L = isi.filter(function (o) { return o.sep || !o.ada || ok(o.ada, false); }).filter(function (o, i, A) { return !o.sep || (i > 0 && i < A.length - 1 && !A[i - 1].sep); });
    var p = document.createElement('div'); p.id = 'mnPop'; p.setAttribute('role', 'menu');
    L.forEach(function (o) {
      if (o.sep) { p.appendChild(document.createElement('hr')); return; }
      var x = document.createElement('button'); x.type = 'button'; x.setAttribute('role', 'menuitem'); x.textContent = o.t;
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
    var pj = $('pjWrap'), dm = $('dmBtn') && $('dmBtn').parentNode, bar = document.createElement('nav'); bar.id = 'mnBar'; bar.setAttribute('aria-label', 'Menu');
    MENU.forEach(function (m) {
      var b = document.createElement('button'); b.type = 'button'; b.setAttribute('aria-haspopup', 'menu'); b.setAttribute('aria-expanded', 'false');
      b.textContent = m[0] + ' ▾'; b.onclick = function () { tampil(b, m[1]); }; bar.appendChild(b);
    });
    var ref = pj || ttl;
    top.insertBefore(tombol('mnRun', '+ Run baru', 'Buka parameter estimasi domain aktif', function () { PT.select('me.2'); }), ref);
    top.insertBefore(tombol('mnKrig', 'Jalankan kriging', '', function () { meRunAct(); }), ref);
    top.insertBefore(bar, ttl); if (dm) top.insertBefore(dm, ttl);
  }

  /* ---------- tab tampilan ---------- */
  var ke2D = function (v) { if (window.MAP && MAP.on) uiTab('Slice'); if (!!VIEW2D !== v) toggle2D(); };
  /* Penampang / Level plan memakai bidang Slicer yang sama; kemiringan terakhir diingat saat kembali dari Level plan */
  var mendatar = function () { return ok(function () { return secGeom().m === 'H'; }, true); }, dip = 90;
  var tegak = function () { if (!mendatar()) return; if (!isFinite(parseFloat($('slX').value))) SLICER.pusat(CX + offX, CY + offY, (G.z0 + G.z1) / 2); SLICER.set(dip, null); };
  var datar = function () { if (mendatar()) return; dip = secGeom().dip || 90; SLICER.set(0, null); };
  var TAB = [
    ['3d', '3D', 'Tampilan 3D', function () { ke2D(false); }],
    ['pen', 'Penampang', 'Sayatan aktif sebagai penampang 2D', function () { tegak(); ke2D(true); }],
    ['lev', 'Level plan', 'Sayatan mendatar pada satu elevasi', function () { datar(); ke2D(true); }],
    ['peta', 'Peta', 'Peta (Mapping)', function () { PT.select('mp'); }],
    ['log', 'Log', 'Data per lubang: collar, survey, assay, geologi', function () { HD.buka(); }]
  ];
  function tabUI() {
    var st = $('stage'); if (!st || $('vTab')) return;
    var w = document.createElement('div'); w.id = 'stageW'; st.parentNode.insertBefore(w, st);
    var t = document.createElement('div'); t.id = 'vTab'; t.setAttribute('role', 'tablist'); t.setAttribute('aria-label', 'Tampilan');
    TAB.forEach(function (d) { var b = document.createElement('button'); b.type = 'button'; b.setAttribute('role', 'tab'); b.dataset.v = d[0]; b.textContent = d[1]; b.title = d[2]; b.onclick = function () { d[3](); setTimeout(sinkron, 0); }; t.appendChild(b); });
    w.appendChild(t); w.appendChild(st);
  }
  function aktif() { return ok(function () { return MAP.on; }, false) ? 'peta' : ok(function () { return VIEW2D; }, false) ? (mendatar() ? 'lev' : 'pen') : '3d'; }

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

  function sinkron() {
    var t = $('vTab'), a = aktif(); if (t) [].forEach.call(t.children, function (b) { b.setAttribute('aria-selected', b.dataset.v === a ? 'true' : 'false'); if (b.dataset.v === 'peta') b.hidden = !ok(function () { return PT.find('mp'); }, null); });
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
  function jalan() { ok(bilah); ok(tabUI); ok(lapUI); ok(sinkron); }
  window.RUANG = { jalan: jalan, sinkron: sinkron };
  jalan(); setInterval(jalan, 1000);
})();
