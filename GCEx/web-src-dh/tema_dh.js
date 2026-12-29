/* ================= GC-Ex Drillhole 0.25: pilihan tema per komputer =================
   Dijalankan di awal halaman (sebelum halaman impor tergambar). Bawaan: palet "GC-Ex native" + Gelap.
   Komputer yang sudah pernah memilih palet lain tetap memakai palet itu dalam mode terang. Mode Gelap tidak lagi
   ikut berkas proyek (dmSnap), supaya membuka proyek lama tidak mengubah tampilan. */
(function () {
  var L = function (k, v) { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch (e) { return null; } };
  var T = window.TEMA_DH = {
    gelap: function () { var v = L('gcex_gelap_dh'); return v == null ? (L('gcex_palet_dh') || 'native') === 'native' : v === '1'; },
    setel: function (v) { L('gcex_gelap_dh', v ? '1' : '0'); T.pasang(); },
    pasang: function () { var g = T.gelap(), c = document.getElementById('darkMode'); document.body.classList.toggle('dark', g); if (c) c.checked = g; }
  };
  document.body.dataset.palet = L('gcex_palet_dh') || 'native';
  T.pasang();
  document.addEventListener('DOMContentLoaded', T.pasang);
  /* hanya perubahan oleh pengguna; Demo memanggil onchange langsung sehingga tidak tersimpan */
  document.addEventListener('change', function (e) { if (e.target && e.target.id === 'darkMode') L('gcex_gelap_dh', e.target.checked ? '1' : '0'); }, true);
})();
