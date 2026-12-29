/* ================= GC-Ex Drillhole 0.25: isi menu Demo mengikuti tampilan baru dan jalan masuk proyek =================
   Pemilik 29 Des 2026: "Pastikan menu demo diperbarui" dan "sesuaikan dengan 2 jalan masuk".
   - Mulai dari nol: domain, string, solid dan kerangka blok dibuat di GC-Ex.
   - Lanjutkan: wireframe impor dijadikan domain, lalu estimasi; langkah pembuatan solid tidak ikut (alatnya memang tidak tampil).
   - Urutan bagian sama dengan urutan Project Tree; langkah baru memperkenalkan Split, Log sesi, Lapisan, dan Properti | Data. */
(function () {
  if (window.DMD || typeof dmSteps !== 'function') return; window.DMD = 1;
  var $ = function (i) { return document.getElementById(i); }, ok = function (f, d) { try { var r = f(); return r === undefined ? d : r; } catch (e) { return d; } };
  var lanjut = function () { return ok(function () { return JLR.mode === 'lanjut'; }, false); };
  var TAB = function (v) { return '#vTab [data-v="' + v + '"]'; }, MODEL = 'Pemodelan vein', DOM = 'Domain Estimasi';
  var BAB = { 'Data & filter': 'Database Bor', 'Database': 'Database Bor', 'Assay': 'Database Bor', 'Warna': 'Database Bor', 'Geologi': 'Database Bor', 'Geomodeller Vein': MODEL, 'Model & Overlay': 'Overlay' };
  var URUT = ['Pembuka', 'Tampilan', 'Database Bor', 'Sayatan', MODEL, DOM, 'Geostatistik', 'Block Model', 'Model Estimation', 'Autorun', 'Laporan', 'Overlay', 'Plan Bor', 'Penutup'];
  /* urutan di dalam Database Bor: warna kadar dulu, geologi terakhir */
  var DALAM = { 'Import data lewat tombol \u22ef': 0, 'Data per lubang (pop-up)': 1, 'Ganti unsur': 2, 'Cutoff tampilan': 3, 'Kelas kadar': 4, 'Filter bench': 5, 'Log geologi di trajectory': 6, 'Ganti atribut geologi': 7 };
  /* hanya di satu jalan masuk */
  var NOL = ['Domain vein, flag interval & string kontrol', 'Model vein HW / FW \u2192 solid (RBF)', 'Vein system: banyak vein sekaligus', 'Autorun wireframe & estimasi', 'Kerangka blok AOI & sub-blocking'], LANJUT = ['Wireframe Leapfrog menjadi domain'];
  var EL = { 'Sayatan 2D (plan)': TAB('lev'), 'Garis sayatan manual': '#pSlice #sMode', 'Sayatan searah pengeboran': '#slabBar', 'Domain vein, flag interval & string kontrol': '.ptr[data-id="gm"]',
    'Model vein HW / FW \u2192 solid (RBF)': '.ptr[data-id="gm"]', 'Layer & export ke software resmi': '#lapis', 'Estimasi Ordinary Kriging': 'gsBE' };
  function baru() {
    return [
      { s: 'Tampilan', t: 'Tab Split, Level plan, Penampang, 3D', el: '#vTab', dur: 11, d: 'Split menampilkan 3D dan penampang berdampingan; tab lain menampilkan satu gambar penuh.',
        run: function (A) { A(0.8, function () { dmClick(TAB('split')); }); A(4.5, function () { dmClick(TAB('pen')); }); A(8, function () { dmClick(TAB('3d')); }); } },
      { s: 'Tampilan', t: 'Lapisan', el: '#lapis', dur: 7, d: 'Topografi, wireframe, data bor, dan block model dinyalakan atau dimatikan dengan satu klik.',
        run: function (A) { A(1, function () { dmClick('#lapis button[data-k=""]'); }); A(4, function () { dmClick('#lapis button[data-k=""]'); }); } },
      { s: 'Tampilan', t: 'Properti dan Data', el: '#rgTab', dur: 8, d: 'Properti menampilkan angka penting dari baris yang dipilih di Project Tree; Data menampilkan statistik kadar.',
        run: function (A) { A(0, function () { PT.select('db'); }); A(2, function () { dmClick2('#rgTab [data-t=data]'); }); A(5.5, function () { dmClick2('#rgTab [data-t=prop]'); }); } },
      { s: 'Tampilan', t: 'Kecilkan yang menghalangi', el: '#tpLeg button', dur: 8, d: 'Log sesi, legenda, kompas, skala, dan bilah Sayatan punya tombol kecil untuk dikecilkan dan dibuka lagi.',
        run: function (A) { var k = ok(function () { return TP.leg.min; }, false); A(1, function () { dmClick('#tpLeg button'); }); A(4.5, function () { if (TP.leg.min !== k) dmClick('#tpLeg button'); }); } }
    ];
  }
  /* klik biasa untuk tombol yang kliknya ditangani induknya */
  function dmClick2(x) { var t = dmPoint(x, false) || 0; setTimeout(function () { var e = document.querySelector(x); if (DM.on && e) e.click(); }, t); }

  var _s = dmSteps;
  window.dmSteps = dmSteps = function () {
    var S = _s.apply(this, arguments); if (!S || S.length < 5) return S;
    var L = lanjut(), buang = L ? NOL : LANJUT;
    S = S.filter(function (x) { return buang.indexOf(x.t) < 0; }).concat(baru());
    S.forEach(function (x) {
      x.s = BAB[x.s] || x.s; var r = x.run;
      if (x.t === 'Wireframe Leapfrog menjadi domain') {
        x.s = DOM; x.t = 'Jadikan wireframe sebagai domain'; x.el = '.ptr[data-id="wf"]'; x.d = 'Solid dari Leapfrog, Surpac, atau Ore Works dipakai langsung sebagai batas domain estimasi.';
        x.run = function (A) { A(0, function () { PT.select('wf'); }); A(2, function () { if (gmTops().length) return; var al = window.alert; window.alert = function (t) { PNL.catat(t); }; try { JLR.wfDomain(0); } finally { window.alert = al; } }); A(4, function () { PT.select('dom'); dmPoint('.ptr[data-id="dom"]'); }); };
      }
      if (x.t === 'Layer & export ke software resmi' && L) x.s = DOM;
      if (x.t === 'Ganti atribut geologi') { var d = x.dur; x.dur = d + 1.5; x.run = function (A) { r(A); A(d, function () { dmClick('tmG'); }); }; }
      /* sasaran yang tombolnya kini di tempat lain */
      if (EL[x.t]) x.el = EL[x.t];
      if (x.t === 'Sayatan 2D (plan)') { x.t = 'Level plan'; x.run = function (A) { A(0.8, function () { dmClick(TAB('lev')); }); A(x.dur - 1, function () { dmClick(TAB('3d')); }); }; }
      if (x.t === 'Garis sayatan manual') x.run = function (A) { A(0.8, function () { dmSet('sMode', 'P'); }); A(2, function () { dmClick('#pSlice [onclick^=drawOpen]'); }); };
      if (x.t === 'Sayatan searah pengeboran') { var v = r; x.run = function (A) { v(function (t, f) { A(t, t >= 3 ? function () { viewSection(); } : f); }); }; }
      if (x.t === 'Geser slab') x.run = function (A) { [1, 1, -1, -1].forEach(function (d, j) { A(0.8 + j * 1.6, function () { dmClick2('#slabBar button[data-d="' + d + '"]'); }); }); };
      if (/^Jalur proyek/.test(x.t)) {
        x.el = '#rgJalur'; x.d = L ? 'Proyek ini melanjutkan model dari Surpac, Leapfrog, atau Ore Works; alat pembuat solid tidak ditampilkan.' : 'Proyek ini dimulai dari data bor; domain, solid, dan kerangka blok dibuat di GC-Ex.';
        x.run = function (A) { A(1, function () { dmPoint('#rgJalur'); }); A(5, function () { dmPoint('#mnBar'); }); };
      }
    });
    var k = function (x) { var i = URUT.indexOf(x.s); return i < 0 ? URUT.length - 1.5 : i; };
    return S.map(function (x, i) { return [k(x), x.s === 'Database Bor' ? (DALAM[x.t] == null ? 5.5 : DALAM[x.t]) : x.t === 'Jadikan wireframe sebagai domain' ? -1 : 0, i, x]; })
      .sort(function (a, b) { return a[0] - b[0] || a[1] - b[1] || a[2] - b[2]; }).map(function (q) { return q[3]; });
  };
  /* kotak Sayatan garis bebas dari langkah sebelumnya tidak boleh tertinggal menutupi gambar */
  var _g = dmGo; window.dmGo = dmGo = function () { ok(function () { if (S3.mode) s3Off(); }); return _g.apply(this, arguments); };
  var _st = dmStart; window.dmStart = dmStart = function () { ok(function () { if ($('rgTab')) $('rgTab').querySelector('[data-t=prop]').click(); }); return _st.apply(this, arguments); };

  /* menu Demo: dua data latihan, satu untuk tiap jalan masuk */
  var _m = dmMenu; window.dmMenu = dmMenu = function () {
    var r = _m.apply(this, arguments), b = $('dmDlat'), m = $('dmMenu');
    if (b && !$('dmDlatNol')) {
      var pasang = function (e, nol) { e.innerHTML = '&#8681; Data latihan &mdash; ' + (nol ? 'Mulai dari nol' : 'Lanjutkan'); e.title = 'Impor data simulasi buku tutorial untuk jalan masuk ini, lalu jalankan tur'; e.onclick = function () { JLR.dlat(nol, true); }; };
      var n = b.cloneNode(false); n.id = 'dmDlatNol'; pasang(b, false); pasang(n, true); b.parentNode.insertBefore(n, b);
      new MutationObserver(function () { n.style.display = b.style.display; }).observe(b, { attributes: true, attributeFilter: ['style'] }); n.style.display = b.style.display;
    }
    var h = m && m.querySelector('.mh'); if (h) h.textContent = 'Tur otomatis: ' + (lanjut() ? 'Lanjutkan' : 'Mulai dari nol');
    return r;
  };
  /* tombol kecilkan pada bilah Demo */
  var R = document.querySelector('#dmBar .dmR'); if (R) { var c = document.createElement('button'); c.type = 'button'; c.id = 'dmMin'; c.innerHTML = '&minus;'; c.title = 'Kecilkan'; c.onclick = function () { var y = $('dmBar').classList.toggle('kecil'); c.innerHTML = y ? '+' : '&minus;'; c.title = y ? 'Buka' : 'Kecilkan'; }; R.appendChild(c); }
})();
