/* bmrot.js — block model terotasi (rotasi bearing / sumbu Z), BM 0.24.112.
   Pemilik 22 Nov 2026: "Bagaimana agar GC-Ex bisa memproses block model yang terotasi? Misalnya ketika import block
   model, ditentukan rotasi yang diterapkan." Jawaban pemilik: rotasi yang dipakai di site = bearing saja; contoh .mdl
   terotasi dari Surpac belum ada -> tahap ini lewat import CSV dengan isian rotasi.

   Konvensi (sama dengan Surpac): Bearing = azimuth sumbu X model, searah jarum jam dari utara; 90 = tidak diputar.
     sumbu X model di lapangan ex = (sin b, cos b); sumbu Y model ey = (-cos b, sin b).
   Penyimpanan: m.x / m.y SELALU koordinat lapangan (pusat blok), m.sx / m.sy tetap ukuran blok searah sumbu model,
   m.rot = {b, ex, ey, mode, px, py}. Semua perhitungan berbasis pusat blok (batas pit / topografi / domain, laporan,
   statistik, tonase = volume x SG) otomatis benar karena volume blok tidak berubah oleh rotasi.
   Yang dihitung ulang memperhitungkan rotasi: kubus 3D (bxTraces, dihitung di kerangka lokal lalu diputar), sayatan 2D
   (bxTraces2D: denah = persegi panjang miring), pemilihan blok dalam slab (bxSlabHit), jejak bukaan topografi (topopit_bm).
   Alat berbasis grid sumbu-lapangan (dig block otomatis, garis luar blok, snap sudut blok, komposit flitch, as-mined)
   BELUM mendukung model terotasi: dicegat di sini dengan pesan, bukan memberi angka yang salah. */
(function () {
  'use strict';
  var RAD = Math.PI / 180;
  /* 0.24.131: rotasi penuh dari berkas .mdl (bearing + kemiringan). ex, ey, ez = arah sumbu X, Y, Z model di lapangan;
     miring = sumbu Z model tidak tegak. Rotasi dari CSV hanya bearing, jadi ez-nya tegak. */
  var EZ = [0, 0, 1], sum3 = function (R) { return [R.ex, R.ey, R.ez || EZ]; }, k3 = function (v) { return v[2] || 0; };
  var normB = function (b) { b = ((+b % 360) + 360) % 360; return b; };
  var sumbu = function (b) { var r = b * RAD; return { ex: [Math.sin(r), Math.cos(r)], ey: [-Math.cos(r), Math.sin(r)] }; };
  var lokCache = new WeakMap();

  var BMR = window.BMR = {
    /* rot = {b: bearing (deg), mode: 'dunia' | 'lokal', px, py}; dipanggil SA.buildBM setelah koordinat terbaca */
    terapkan: function (m, rot) {
      if (!rot || !isFinite(+rot.b)) return m;
      var b = normB(rot.b); if (Math.abs(b - 90) < 1e-9) return m;           /* 90 = tidak diputar */
      var A = sumbu(b), n = m.n, i;
      var px = rot.px, py = rot.py;
      if (rot.mode === 'lokal') {
        /* koordinat file = koordinat lokal model; diputar terhadap titik putar (bawaan: sudut minimum model) */
        if (!(isFinite(px) && px !== null && px !== '') || !(isFinite(py) && py !== null && py !== '')) {
          var x0 = Infinity, y0 = Infinity;
          for (i = 0; i < n; i++) { var a = m.x[i] - m.sx[i] / 2, c = m.y[i] - m.sy[i] / 2; if (a < x0) x0 = a; if (c < y0) y0 = c; }
          px = x0; py = y0;
        }
        px = +px; py = +py;
        for (i = 0; i < n; i++) {
          var dx = m.x[i] - px, dy = m.y[i] - py;
          m.x[i] = px + dx * A.ex[0] + dy * A.ey[0];
          m.y[i] = py + dx * A.ex[1] + dy * A.ey[1];
        }
      }
      m.rot = { b: b, ex: A.ex, ey: A.ey, mode: rot.mode === 'lokal' ? 'lokal' : 'dunia', px: rot.mode === 'lokal' ? px : null, py: rot.mode === 'lokal' ? py : null };
      /* batas model (m.ext) dihitung SA.buildBM sesudah ini dari pusat blok yang sudah diputar */
      return m;
    },

    /* geseran [u, v, w] di sumbu blok -> geseran di lapangan */
    putar: function (R, p) { var S = sum3(R); return [0, 1, 2].map(function (j) { return p[0] * (S[0][j] || 0) + p[1] * (S[1][j] || 0) + p[2] * (S[2][j] || 0); }); },
    /* kisi model berotasi: ke(a, b, c) lokal -> lapangan, dari(x, y, z) lapangan -> lokal. Pangkal = origin .mdl, atau sudut blok pertama */
    kisi: function (m) {
      var R = m.rot, S = sum3(R), g = m.mdl ? null : BMR.putar(R, [m.sx[0] / 2, m.sy[0] / 2, m.sz[0] / 2]), O = m.mdl ? m.mdl.origin : [m.x[0] - g[0], m.y[0] - g[1], m.z[0] - g[2]];
      return {
        ke: function (a, b, c) { var p = BMR.putar(R, [a, b, c]); return [O[0] + p[0], O[1] + p[1], O[2] + p[2]]; },
        dari: function (x, y, z) { var d = [x - O[0], y - O[1], z - O[2]]; return S.map(function (e) { return d[0] * e[0] + d[1] * e[1] + d[2] * k3(e); }); },
        /* kotak lapangan [x0, x1, y0, y1, z0, z1] -> kotak pembatasnya di sumbu model */
        kotak: function (b) { var K = [1e18, -1e18, 1e18, -1e18, 1e18, -1e18]; for (var q = 0; q < 8; q++) this.dari(b[q & 1], b[2 + (q >> 1 & 1)], b[4 + (q >> 2)]).forEach(function (v, k) { K[2 * k] = Math.min(K[2 * k], v); K[2 * k + 1] = Math.max(K[2 * k + 1], v); }); return K; }
      };
    },
    /* isi model diubah di tempat (hasil estimasi, blok tambahan): cache kerangka lokal tidak berlaku lagi */
    lupa: function (m) { lokCache.delete(m); },
    /* setengah panjang bayangan blok i pada arah n */
    jari: function (m, i, n) { var S = sum3(m.rot), a = function (e) { return Math.abs(n[0] * e[0] + n[1] * e[1] + n[2] * k3(e)); }; return (m.sx[i] * a(S[0]) + m.sy[i] * a(S[1]) + m.sz[i] * a(S[2])) / 2; },
    /* pusat tiap sub-blok (koordinat lapangan); blok dibagi N = [nx, ny, nz] di sumbunya sendiri */
    pecah: function (m, i, N, f) {
      var S = sum3(m.rot), s = [m.sx[i], m.sy[i], m.sz[i]], d = s.map(function (v, k) { return v / N[k]; });
      for (var a = 0; a < N[0]; a++) for (var b = 0; b < N[1]; b++) for (var c = 0; c < N[2]; c++) {
        var u = (a + 0.5) * d[0] - s[0] / 2, v = (b + 0.5) * d[1] - s[1] / 2, w = (c + 0.5) * d[2] - s[2] / 2;
        f(m.x[i] + u * S[0][0] + v * S[1][0] + w * S[2][0], m.y[i] + u * S[0][1] + v * S[1][1] + w * S[2][1], m.z[i] + u * k3(S[0]) + v * k3(S[1]) + w * S[2][2]);
      }
    },
    /* irisan blok i dengan bidang tengah slab q = {n, c, lo, hi}; bidang digeser ke dalam blok bila slab hanya menyentuhnya.
       Hasil: titik poligon berurutan (koordinat tampilan, sudah dikurangi offX / offY) */
    iris: function (m, i, q) {
      var S = sum3(m.rot), n = q.n, P = [m.x[i] - offX, m.y[i] - offY, m.z[i]], h = [m.sx[i] / 2, m.sy[i] / 2, m.sz[i] / 2];
      var dot = function (a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * (b[2] || 0); }, r = BMR.jari(m, i, n) * (1 - 1e-6);
      var d0 = dot(n, P) - dot(n, q.c), t = Math.max(-r, Math.min(r, (q.lo + q.hi) / 2 - d0)), g = S.map(function (e, k) { return dot(n, e) * h[k]; }), O = [];
      for (var k = 0; k < 3; k++) for (var c = 0; c < 4; c++) { /* 12 rusuk */
        var a = (k + 1) % 3, b = (k + 2) % 3, sa = c & 1 ? 1 : -1, sb = c & 2 ? 1 : -1; if (Math.abs(g[k]) < 1e-12) continue;
        var w = (t - sa * g[a] - sb * g[b]) / g[k]; if (w < -1 || w > 1) continue;
        var L = []; L[k] = w * h[k]; L[a] = sa * h[a]; L[b] = sb * h[b];
        O.push([0, 1, 2].map(function (j) { return P[j] + L[0] * (S[0][j] || 0) + L[1] * (S[1][j] || 0) + L[2] * S[2][j]; }));
      }
      if (O.length < 3) return [];
      var C = [0, 1, 2].map(function (j) { return O.reduce(function (z, p) { return z + p[j]; }, 0) / O.length; }), bz = Math.abs(n[2]) > 0.9 ? [1, 0, 0] : [0, 0, 1];
      var sil = function (a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }, u = sil(n, bz), v = sil(n, u);
      var sd = function (p) { var e = [p[0] - C[0], p[1] - C[1], p[2] - C[2]]; return Math.atan2(dot(e, v), dot(e, u)); };
      return O.sort(function (a, b) { return sd(a) - sd(b); });
    },

    /* tampilan kerangka lokal (untuk menggambar kubus): x / y lokal terhadap P0 = (ext[0], ext[2]); ke(lx,ly) -> lapangan */
    lokal: function (m) {
      var R = m.rot; if (!R) return null;
      var c = lokCache.get(m); if (c) return c;
      if (R.miring) return BMR.lokal3(m);
      var n = m.n, P0 = [m.ext[0], m.ext[2]], X = new Float64Array(n), Y = new Float64Array(n), e = [1e18, -1e18, 1e18, -1e18, m.ext[4], m.ext[5]];
      for (var i = 0; i < n; i++) {
        var dx = m.x[i] - P0[0], dy = m.y[i] - P0[1], lx = dx * R.ex[0] + dy * R.ex[1], ly = dx * R.ey[0] + dy * R.ey[1];
        X[i] = lx; Y[i] = ly; if (lx < e[0]) e[0] = lx; if (lx > e[1]) e[1] = lx; if (ly < e[2]) e[2] = ly; if (ly > e[3]) e[3] = ly;
      }
      var v = { n: n, x: X, y: Y, z: m.z, sx: m.sx, sy: m.sy, sz: m.sz, ext: e, s0: m.s0, num: m.num, cat: m.cat };
      c = { m: v, ke: function (lx, ly, lz) { return [P0[0] + lx * R.ex[0] + ly * R.ey[0], P0[1] + lx * R.ex[1] + ly * R.ey[1], lz]; } };
      lokCache.set(m, c); return c;
    },

    lokal3: function (m) {
      var R = m.rot, n = m.n, P = [m.x[0], m.y[0], m.z[0]], S = [R.ex, R.ey, R.ez], A = [0, 1, 2].map(function () { return new Float64Array(n); }), e = [1e18, -1e18, 1e18, -1e18, 1e18, -1e18];
      for (var i = 0; i < n; i++) { var d = [m.x[i] - P[0], m.y[i] - P[1], m.z[i] - P[2]];
        for (var k = 0; k < 3; k++) { var v = d[0] * S[k][0] + d[1] * S[k][1] + d[2] * S[k][2]; A[k][i] = v; if (v < e[2 * k]) e[2 * k] = v; if (v > e[2 * k + 1]) e[2 * k + 1] = v; } }
      var c = { miring: true, m: { n: n, x: A[0], y: A[1], z: A[2], sx: m.sx, sy: m.sy, sz: m.sz, ext: e, s0: m.s0, num: m.num, cat: m.cat },
        ke: function (a, b, g) { return [0, 1, 2].map(function (j) { return P[j] + a * S[0][j] + b * S[1][j] + g * S[2][j]; }); } };
      lokCache.set(m, c); return c;
    },

    /* setengah lebar blok di sumbu X / Y / Z lapangan (untuk kotak pembatas) */
    hx: function (m, i) { var R = m.rot; return R ? BMR.jari(m, i, [1, 0, 0]) : m.sx[i] / 2; },
    hy: function (m, i) { var R = m.rot; return R ? BMR.jari(m, i, [0, 1, 0]) : m.sy[i] / 2; },
    hz: function (m, i) { var R = m.rot; return R && R.miring ? BMR.jari(m, i, [0, 0, 1]) : m.sz[i] / 2; },

    teks: function (m) { var R = m && m.rot; if (!R) return '';
      if (R.miring) return 'Rotasi dari file .mdl: kemiringan ' + (Math.acos(Math.max(-1, Math.min(1, R.ez[2]))) / RAD).toFixed(1) + '° ke azimuth ' + normB(Math.atan2(R.ez[0], R.ez[1]) / RAD).toFixed(1) + '°';
      return 'Rotasi: bearing ' + (+R.b.toFixed(3)) + '° (sumbu X model)' + (R.mode === 'lokal' ? ', diputar dari koordinat lokal terhadap titik ' + R.px.toFixed(2) + ' / ' + R.py.toFixed(2) : ', koordinat file sudah koordinat lapangan'); },

    dlgHTML: function () {
      return '<div class=cmh>Rotasi model (opsional)</div><div class=cm>' +
        '<div><label>Bearing sumbu X model (seperti Surpac; 90 = tidak diputar)</label><input type=number step=any id=bxrb value=90></div>' +
        '<div><label>Koordinat X / Y di file adalah</label><select id=bxrm onchange="var e=document.getElementById(\'bxrpw\');if(e)e.style.display=this.value===\'lokal\'?\'\':\'none\'">' +
        '<option value=dunia>Koordinat lapangan (pusat blok sudah benar; hanya arah blok yang diputar)</option>' +
        '<option value=lokal>Koordinat lokal model (diputar ke lapangan terhadap titik putar)</option></select></div>' +
        '<div id=bxrpw style=display:none><label>Titik putar X / Y (koordinat lokal; kosong = sudut minimum model)</label>' +
        '<div style="display:flex;gap:6px"><input type=number step=any id=bxrpx placeholder=X><input type=number step=any id=bxrpy placeholder=Y></div></div></div>';
    },
    dlgGet: function () {
      var e = document.getElementById('bxrb'); if (!e || e.value === '') return null;
      var b = +e.value; if (!isFinite(b)) return null;
      if (Math.abs(normB(b) - 90) < 1e-9) return null;
      var g = function (id) { var v = document.getElementById(id); return v && v.value !== '' && isFinite(+v.value) ? +v.value : null; };
      return { b: b, mode: (document.getElementById('bxrm') || {}).value === 'lokal' ? 'lokal' : 'dunia', px: g('bxrpx'), py: g('bxrpy') };
    }
  };

  /* ---- alat berbasis grid sumbu-lapangan: belum mendukung model terotasi ---- */
  var PESAN = 'Block model ini terotasi. Fitur ini (dig block otomatis, garis luar blok, snap sudut blok, komposit / tonase flitch, as-mined) belum mendukung block model terotasi — hasilnya akan salah, jadi dihentikan. Tampilan 3D, sayatan, filter, statistik dan laporan grade × tonase tetap bisa dipakai.';
  var sudah = false;
  var beritahu = function (keras) { if (keras) { alert(PESAN); return; } if (sudah) return; sudah = true; try { if (window.msg) msg(PESAN, true); } catch (e) { } };
  var cegat = function (nm, keras, nilai) {
    var f = window[nm]; if (typeof f !== 'function') return;
    var g = function () { if (window.BX && BX.m && BX.m.rot) { beritahu(keras); return nilai; } return f.apply(this, arguments); };
    try { window[nm] = g; } catch (e) { }
  };
  [['amRun', true], ['dbAuto', true], ['bxOutline', true], ['lyTon', false, null], ['lyComp', false, null],
   ['dbCorners', false, null], ['bxCorners', false, null], ['dmBMPick', false]].forEach(function (a) { cegat(a[0], a[1], a[2]); });
})();
