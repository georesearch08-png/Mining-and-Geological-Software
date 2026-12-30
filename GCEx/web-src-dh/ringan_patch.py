"""0.25.4: Drill Hole lambat di laptop (laporan pemilik 30-12-2026).
1. Memutar 3D: Plotly menggambar seluruh geometri DUA kali per bingkai (gambar + peta klik) pada resolusi 2x lebar x 2x tinggi.
   Selama kamera bergerak kini peta klik ditunda dan resolusi mengikuti layar; 0,25 detik sesudah berhenti keduanya kembali.
   Waktu diam dijumlah per bingkai (maks 60 ms per bingkai, 0.25.7): halaman yang tersendat bukan tanda kamera berhenti.
2. Lapisan tak kasatmata tidak lagi memicu gambar kedua untuk objek tembus pandang.
3. Membuka proyek: updatePlot dipanggil beberapa kali berturut-turut selama SA.boot. Gambar pertama tetap (modul memerlukannya),
   sisanya digabung menjadi satu gambar di akhir."""

PLOTLY = [
    ('function q(){if(!U()){N();var t=F.camera.tick();',
     'function q(){if(!U()){var _n=performance.now(),_j=Math.min(2e3,_n-(F._gQ||0));F._gQ=_n;var t=F.camera.tick();'
     'if(t){if(F._gL&&!F._gerak&&_n-F._gL<250+2*_j){F._gerak=!0;F._gP=F.pixelRatio;F.pixelRatio=Math.min(F._gP,Math.max(1,window.devicePixelRatio||1))}F._gL=_n;F._gD=0}'
     'else if(F._gerak&&(F._gD+=Math.min(_j,60))>250){F._gerak=!1;F.pixelRatio=F._gP;O=I=!0}N();'),
    ('I&&(I=!1,function(){if(!U()){', 'I&&!F._gerak&&(I=!1,function(){if(!U()){'),
    ('F._mouseRotating=!1;for(var s=0;s<n;++s){', 'F._mouseRotating=!1;for(var s=0;s<n&&!F._gerak;++s){'),
    # lapisan '_rentang' (dua titik tak kasatmata) ikut terhitung tembus pandang, sehingga seluruh lubang bor digambar dua kali
    ('C.isTransparent&&C.isTransparent()&&(M=!0)', 'C.isTransparent&&C.isTransparent()&&0!==C.opacity&&(M=!0)'),
]
BOOT = [
    ('function updatePlot(){var T0=performance.now(),draft=DRAFT;',
     'function updatePlot(){if(window.__muat){if(__muat.n++){__muat.lagi=1;return;}}var T0=performance.now(),draft=DRAFT;'),
    ("  evalJs(E('vsrc').textContent);SA.projUI();if(W)SA.applyWork(W);",
     "  window.__muat={n:0,lagi:0};try{evalJs(E('vsrc').textContent);SA.projUI();if(W)SA.applyWork(W);"),
    ("SA.bmPend=null;}\n  SA.autosave();};",
     "SA.bmPend=null;}\n  }finally{var _mt=window.__muat;window.__muat=null;if(_mt&&_mt.lagi)updatePlot();}\n  SA.autosave();};"),
]


def patch(s):
    for a, b in PLOTLY + BOOT:
        assert s.count(a) == 1, 'titik patch ringan (%d): %s' % (s.count(a), a[:60])
        s = s.replace(a, b)
    return s
