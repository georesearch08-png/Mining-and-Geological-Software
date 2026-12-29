/* ================= GC-Ex Drillhole 0.25: isi panel kanan dan log sesi (acuan: gambar pemilik, 29 Des 2026) =================
   - tab PROPERTI / DATA di atas panel Properti. PROPERTI: baris fakta objek terpilih (dibaca dari data proyek, tidak dihitung
     ulang oleh mesin estimasi) lalu kendali panel yang sudah ada. DATA: statistik unsur yang tampil (isi kartu Ringkasan).
   - log sesi di atas area 3D: tindakan pengguna (GEOLOG) dan jawaban aplikasi (GC-EX). Hanya selama aplikasi terbuka. */
(function () {
  if (window.PNL) return;
  var $ = function (i) { return document.getElementById(i); }, esc = function (t) { return String(t == null ? '' : t).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); };
  var ok = function (f, d) { try { var r = f(); return r === undefined ? d : r; } catch (e) { return d; } };
  var N = function (v, d) { return isFinite(v) ? Number(v).toLocaleString('id-ID', { minimumFractionDigits: d || 0, maximumFractionDigits: d || 0 }) : '-'; };
  var P = window.PNL = {};

  /* ---------- log sesi ---------- */
  var L = [], box = null;
  P.catat = function (t, siapa) {
    t = String(t || '').replace(/<[^>]+>/g, '').replace(/&[a-z#0-9]+;/g, ' ').replace(/\s+/g, ' ').trim(); if (!t) return;
    var a = L[L.length - 1]; if (a && a.t === t) return;
    L.push({ s: siapa === 'geolog' ? 'geolog' : 'gcex', t: t }); if (L.length > 200) L.shift(); gambarLog();
  };
  function gambarLog() {
    if (!box) return; var i = box.querySelector('.rgLi');
    i.innerHTML = L.map(function (o) { return '<div class="rgL ' + o.s + '"><b>' + (o.s === 'geolog' ? 'GEOLOG' : 'GC-EX') + '</b><span>' + esc(o.t) + '</span></div>'; }).join(''); i.scrollTop = i.scrollHeight;
  }
  P.log = function () {
    box = document.createElement('div'); box.id = 'rgLog';
    box.innerHTML = '<button type="button" class="rgLh" aria-expanded="false" title="Buka / lipat seluruh log sesi">Log sesi</button><div class="rgLi" role="log"></div><button type="button" class="rgMin" title="Kecilkan">&minus;</button>';
    box.lastChild.onclick = function () { RUANG.ubah('log', true); setTimeout(uiResize, 60); };
    box.firstChild.onclick = function () { var b = box.classList.toggle('buka'); box.firstChild.setAttribute('aria-expanded', b ? 'true' : 'false'); gambarLog(); setTimeout(uiResize, 30); };
    gambarLog(); return box;
  };
  (function () { var F = window.FP; if (!F || !F.toast) return; var o = F.toast; F.toast = function (h, bad) { ok(function () { P.catat(h); }); return o.apply(this, arguments); }; Object.keys(o).forEach(function (k) { F.toast[k] = o[k]; }); })();

  /* ---------- grafik kecil (SVG) ---------- */
  function bingkai(isi, ket) { return '<figure class="rgG"><svg viewBox="0 0 280 150" role="img" aria-label="' + esc(ket) + '">' + isi + '</svg><figcaption>' + esc(ket) + '</figcaption></figure>'; }
  function histo(V, ket) {
    V = V.filter(isFinite); if (V.length < 5) return ''; V.sort(function (a, b) { return a - b; });
    var lo = V[0], hi = V[Math.floor(V.length * 0.98)]; if (!(hi > lo)) return ''; var n = 20, B = new Array(n).fill(0);
    V.forEach(function (v) { B[Math.min(n - 1, Math.max(0, Math.floor((v - lo) / (hi - lo) * n)))]++; }); var mx = Math.max.apply(null, B), s = '';
    B.forEach(function (b, i) { var h = b / mx * 112; s += '<rect x="' + (14 + i * 12.8) + '" y="' + (124 - h).toFixed(1) + '" width="11.4" height="' + h.toFixed(1) + '"/>'; });
    var f = function (v) { return +v.toPrecision(2); };
    return bingkai(s + '<path d="M12 124.5H272"/><text x="14" y="139">' + f(lo) + '</text><text x="142" y="139" text-anchor="middle">' + f((lo + hi) / 2) + '</text><text x="270" y="139" text-anchor="end">≥ ' + f(hi) + '</text>', ket);
  }
  function vario(d, E) {
    var m = E.m, c0 = +m.c0, cs = m.cs.map(Number), sil = c0 + cs.reduce(function (a, b) { return a + b; }, 0), R = [m.A, m.B, m.Cn].map(function (a) { return a.map(Number); });
    var mx = Math.max.apply(null, R[0]) * 1.25; if (!(sil > 0) || !(mx > 0)) return '';
    var g = function (r, h) { return c0 + cs.reduce(function (s, c, k) { var x = h / r[k]; return s + c * (x >= 1 ? 1 : 1.5 * x - 0.5 * x * x * x); }, 0); }, X = function (h) { return 32 + h / mx * 236; }, Y = function (v) { return 124 - v / sil * 100; }, s = '';
    [2, 1, 0].forEach(function (q) { var p = 'M' + X(0) + ' ' + Y(c0).toFixed(1); for (var i = 1; i <= 60; i++) { var h = mx * i / 60; p += 'L' + X(h).toFixed(1) + ' ' + Y(g(R[q], h)).toFixed(1); } s += '<path class="v' + q + '" d="' + p + '"/>'; });
    return bingkai('<path d="M32 14V124.5H270"/><text x="28" y="27" text-anchor="end">' + +sil.toPrecision(2) + '</text><text x="32" y="139">0</text><text x="151" y="139" text-anchor="middle">' + N(mx / 2) + '</text><text x="270" y="139" text-anchor="end">' + N(mx) + ' m</text>' + s,
      d.name + ' · ' + R.map(function (r) { return N(Math.max.apply(null, r)); }).join(' / ') + ' m');
  }

  /* ---------- fakta per objek ---------- */
  var CIP = ['#d64a86', '#4a86dd', '#38b08a', '#f0a030', '#8e5bd0', '#e6c23c'];
  var tops = function () { return ok(function () { return gmTops(); }, []); }, par = function (d) { return ok(function () { return meParOf(d); }, null); };
  /* volume wireframe tertutup (jumlah tetrahedron bertanda); wireframe terbuka tidak diberi angka volume */
  function volume(m) {
    if (m._rgV && m._rgV.x === m._x) return m._rgV.v; var v = null;
    if (m._x && m._i && m._i.length <= 200000) {
      var S = new Map(), id = new Map(), K = new Int32Array(m._x.length), a = 0, f, q;
      for (q = 0; q < m._x.length; q++) { var k = m._x[q].toFixed(3) + ',' + m._y[q].toFixed(3) + ',' + m._z[q].toFixed(3); if (!id.has(k)) id.set(k, id.size); K[q] = id.get(k); }
      var tepi = function (p, r) { if (p === r) return; var e = p < r ? p * 4194304 + r : r * 4194304 + p; S.set(e, (S.get(e) || 0) + 1); };
      for (f = 0; f < m._i.length; f++) { var i = m._i[f], j = m._j[f], l = m._k[f]; tepi(K[i], K[j]); tepi(K[j], K[l]); tepi(K[l], K[i]);
        a += m._x[i] * (m._y[j] * m._z[l] - m._z[j] * m._y[l]) - m._y[i] * (m._x[j] * m._z[l] - m._z[j] * m._x[l]) + m._z[i] * (m._x[j] * m._y[l] - m._y[j] * m._x[l]); }
      var tutup = true; S.forEach(function (c) { if (c % 2) tutup = false; }); v = tutup ? Math.abs(a) / 6 : null;
    }
    m._rgV = { x: m._x, v: v }; return v;
  }
  function nilai(a) { var A = ok(function () { return BX.m.num[a]; }, null), o = []; if (A) for (var i = 0, s = Math.max(1, Math.floor(A.length / 40000)); i < A.length; i += s) if (A[i] > -90) o.push(+A[i]); return o; }
  function fakta(id) {
    var F = [], G = '', b = function (k, v, c) { if (v !== '' && v != null) F.push([k, v, c]); }, m = ok(function () { return BX.m; }, null);
    if (/^db($|\.(collar|survey|assay|geo|traj|lbl)$)/.test(id)) {
      b('Lubang', N(collars.length)); b('Survey', N(surveys.length)); b('Interval assay', N(assays.length)); b('Interval geologi', N(geoRows.length)); b('Unsur', elements.join(' · ')); b('Total panjang', N(Object.keys(holeData).reduce(function (a, h) { return a + (+holeData[h].maxD || 0); }, 0)) + ' m');
      if (/^db(\.assay)?$/.test(id)) G = histo((lastVals || []).slice(), 'Kadar ' + $('elementFilter').value + ' · ' + N((lastVals || []).length) + ' sampel');
    } else if (/^sp\.topo/.test(id)) {
      var v = ok(function () { return spAct('topo'); }, null), T = ok(function () { return OV.topoF; }, null); if (v) b('Sumber', v.src || v.name);
      if (T && T.x.length) { b('Titik', N(T.x.reduce(function (a, x) { return a + (x == null ? 0 : 1); }, 0))); b('Rentang RL', N(T.b.z0, 1) + ' – ' + N(T.b.z1, 1) + ' m'); }
      b('Tampilan', ($('ovTopoS').checked ? 'permukaan' : '') + ($('ovTopoS').checked && $('ovTopoL').checked ? ' + ' : '') + ($('ovTopoL').checked ? 'garis' : ''));
    } else if (/^wf/.test(id)) {
      ok(function () { MD.models.forEach(function (w) { if (w.jenis === 'surf') return; var V = volume(w); b(w.name, V == null ? 'terbuka · ' + N(w.nt) + ' segitiga' : N(V) + ' m³', w.col); }); });
    } else if (/^(dom|gm|me)(\.|$)/.test(id)) {
      tops().forEach(function (d, i) { b(d.name, JLR.siap(d.id) ? 'siap' : 'belum siap', CIP[i % 6]); });
      var R = ok(function () { return ME.store.runs; }, []) || []; if (/^me/.test(id)) { b('Jumlah run', N(R.length)); var r = R[R.length - 1]; if (r) b('Run terakhir', '#' + r.id + ' · ' + N(r.nEst || 0) + ' blok'); }
    } else if (id === 'gs.kom') {
      tops().forEach(function (d, i) { var E = par(d); b(d.name, E ? (+E.L ? E.L + ' m' : 'sampel asli') + ' · ' + (+E.tc ? 'top-cut ' + E.tc : 'tanpa top-cut') : 'belum ada', CIP[i % 6]); });
    } else if (/^gs(\.|$)/.test(id)) {
      tops().forEach(function (d, i) { var E = par(d); b(d.name, E ? (+E.m.c0).toFixed(2) + ' + ' + E.m.cs.map(function (c) { return (+c).toFixed(2); }).join(' + ') + ' · ' + [E.m.A, E.m.B, E.m.Cn].map(function (a) { return N(Math.max.apply(null, a.map(Number))); }).join(' × ') + ' m' : 'belum ada', CIP[i % 6]); });
      var da = tops().filter(function (d) { return par(d) && gmTopId(GM.act) === d.id; })[0] || tops().filter(par)[0]; if (da) { b('Struktur', 'spherical'); G = vario(da, par(da)); }
    } else if (m && /^(bm|rg\.|val|rep)/.test(id)) {
      var A = BX.ui.attr; b('Atribut warna', A); b('Blok', N(m.n)); b('Ukuran', [m.sx[0], m.sy[0], m.sz[0]].map(function (x) { return +(+x).toFixed(2); }).join(' × ') + ' m'); b('Rentang RL', N(m.ext[4]) + ' – ' + N(m.ext[5]) + ' m');
      if (m.num[A]) { var W = nilai(A); if (W.length) { W.sort(function (x, y) { return x - y; }); b('Median', +W[W.length >> 1].toPrecision(3)); G = histo(W, A + ' · blok'); } }
    }
    return { F: F, G: G };
  }

  /* ---------- tab PROPERTI / DATA ---------- */
  function ui() {
    var s = $('side'), h = $('ptPH'); if (!s || !h || $('rgTab')) return;
    var t = document.createElement('div'); t.id = 'rgTab'; t.setAttribute('role', 'tablist');
    t.innerHTML = '<button type="button" role="tab" data-t="prop">Properti</button><button type="button" role="tab" data-t="data">Data</button>';
    t.onclick = function (e) { var b = e.target.closest('button[data-t]'); if (b) pilih(b.dataset.t); }; s.insertBefore(t, h);
    var f = document.createElement('div'); f.id = 'rgFakta'; h.parentNode.insertBefore(f, h.nextSibling);
    var d = document.createElement('div'); d.id = 'rgData'; f.parentNode.insertBefore(d, f.nextSibling); pilih('prop');
  }
  function pilih(k) { document.body.classList.toggle('rg-data', k === 'data'); [].forEach.call($('rgTab').children, function (b) { b.setAttribute('aria-selected', b.dataset.t === k ? 'true' : 'false'); }); isi(); }
  function isi() {
    var id = window.PT && PT.sel || '', r = ok(function () { return fakta(id || 'db.collar'); }, null) || { F: [], G: '' };
    var h = r.F.map(function (x) { return '<div class="rgF"><span>' + (x[2] ? '<i style="background:' + esc(x[2]) + '"></i>' : '') + esc(x[0]) + '</span><b title="' + esc(x[1]) + '">' + esc(x[1]) + '</b></div>'; }).join('') + r.G, f = $('rgFakta');
    if (f && f._h !== h) { f._h = h; f.innerHTML = h; }
    var pp = !id && document.querySelector('#ptPH .pp'); if (pp && pp.textContent !== 'Data & filter') pp.textContent = 'Data & filter';
    var d = $('rgData'), q = $('stats') ? $('stats').innerHTML : ''; if (d && d._h !== q) { d._h = q; d.innerHTML = q; }
  }
  var pSel, nRun = -1, buka = 0;
  P.sinkron = function () {
    ui(); var k = window.PT && PT.sel, n = ok(function () { return ME.store.runs.length; }, 0);
    if (!buka && window.collars && collars.length) { buka = 1; P.catat((SA.pname || 'Proyek') + ' terbuka: ' + N(collars.length) + ' lubang, ' + N(assays.length) + ' interval assay' + (BX.m ? ', ' + N(BX.m.n) + ' blok' : '')); }
    if (k !== pSel) {
      if (pSel !== undefined && k) { if (document.body.classList.contains('rg-data')) pilih('prop'); var x = PT.find(k), r = ok(function () { return fakta(k).F; }, []); if (x) { P.catat('Buka ' + x.t, 'geolog'); if (r.length) P.catat(r.slice(0, 3).map(function (y) { return y[0] + ' ' + y[1]; }).join(' · ')); } }
      pSel = k;
    }
    if (nRun >= 0 && n > nRun) { var q = ME.store.runs[n - 1]; P.catat('Run #' + q.id + ' selesai: ' + N(q.nEst || 0) + ' blok terestimasi' + (q.nFail ? ', ' + N(q.nFail) + ' blok tanpa cukup sampel' : '')); }
    nRun = n; isi();
  };
})();
