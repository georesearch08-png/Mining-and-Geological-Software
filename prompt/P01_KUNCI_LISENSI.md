# P01 — Memasang kunci lisensi baru

Dikerjakan sekali, sebelum aplikasi dibagikan ke orang lain. Pemilik membuat kuncinya di laptop dengan `tools/lisensi/BUAT_KUNCI_BARU.html`
(Edge atau Chrome), menyimpan berkas kunci privat di flashdisk, lalu mengirim **kunci publik** (43 huruf) ke sesi Claude.

Tugas Claude:
1. Jangan membuat kunci sendiri. Jangan meminta atau menerima kunci privat.
2. Jalankan `python tools/identitas_klon.py --kunci-publik=<kunci publik>`.
3. Naikkan versi di `builder-dh.json`, jalankan `python web-src-dh/build_dh.py`, `tools/uji/uji_regresi_dh.py`, dan `tools/uji/uji_token_backend.py`.
4. Buat pull request, lalu tunggu persetujuan pemilik.

**Lulus bila:** installer baru menerima lisensi dari kunci baru di laptop pemilik.
