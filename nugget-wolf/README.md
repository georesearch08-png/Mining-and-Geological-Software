# Nugget Wolf

Menjalankan kriging (atau memeriksa block model yang sudah ada), menilai apakah hasilnya terlalu halus, membandingkan grade-tonasenya
dengan yang semestinya pada ukuran SMU, dan memberi rentang P10 / P50 / P90 lewat simulasi bersyarat.
Tempat uji modul geostatistik sebelum digabung ke GC-Ex Drillhole.

Dua bentuk, satu mesin hitung: exe Windows portabel (`NuggetWolf.exe`) dan satu berkas HTML yang dibuka di browser. Keduanya tanpa
instalasi, tanpa internet, dan data tidak dikirim ke mana pun.

## Cara pakai
1. **Buka data**: komposit (CSV), wireframe domain (.dtm + .str, .dxf, .obj, .msh), dan bila ada block model hasil kriging (CSV).
   Belum punya komposit? Buka CSV **collar, survey, assay** (dan geologi bila litologi di tabel terpisah); jenis tabel dikenali dari
   judul kolomnya. Di simpul **Data bor** isi panjang komposit dan sumber domain (kolom litologi atau wireframe), lalu *Buat komposit*.
   Dengan domain dari kolom litologi, beberapa kode bisa digabung menjadi satu domain (mis. SAP dan RSAP menjadi Saprolit).
   Nama unsur dan satuan (g/t atau %) mengikuti judul kolom kadar dan bisa dibetulkan di simpul Komposit.
2. **Domain**: domain dari wireframe atau dari kolom CSV. Isi density dan top-cut yang sama dengan saat kriging.
   Tab **Top-cut**: histogram, log-probability plot, dan akibat sebuah nilai potong (komposit terpotong, CV, logam hilang).
3. **Variogram**: nugget, sill, range, dan arah untuk setiap domain. Pakai variogram kadar asli, bukan normal scores.
   Tab **Variogram**: variogram eksperimental segala arah, sepanjang lubang, atau searah sumbu model, dengan kurva model di atasnya.
   *Pas otomatis* di tab itu mengisi nugget, sill dan range dari variogram eksperimental (kuadrat terkecil berbobot).
   Kurvanya dibaca pada normal score lalu diubah kembali ke varians kadar, supaya beberapa komposit bonanza tidak menyetir hasilnya.
   *Arah dari wireframe* di panel Variogram mengisi dip direction, dip dan pitch dari bidang terbaik lewat wireframe domain itu.
   Alur yang dianjurkan: wireframe domain dibuat di Ore Works dari data bor yang sama (solid vein atau solid lapisan, ekspor STR + DTM),
   lalu wireframe dan tabel bor dibuka bersama di sini; komposit dibuat di dalam wireframe.
   Di panel Kriging, tombol *Tipe deposit* mengisi nilai awal pencarian semua domain: **Vein** (pass 2 / 3 / 4 × range, 4 komposit per
   lubang, tinggi blok sama dengan lebarnya) atau **Laterit** (pass 1 / 2 / 3 × range, 2 komposit per lubang, blok setinggi komposit). Lebar blok bawaan
   keduanya seperdelapan spasi bor, dibulatkan ke 0,5 m; ukuran blok tetap ditentukan pengguna.
   Tabel dengan beberapa kolom kadar dibaca sekaligus; unsur yang dikerjakan dipilih di bilah atas, dan tiap unsur punya variogram,
   top-cut, cut-off, dan pencarian sendiri.
4. **AOI & blok**: ukuran blok induk (bawaan seperdelapan spasi bor), sub-blok minimum (bawaan separuh induk), dan area of interest
   (bawaan sebaran bor ditambah 50 m). *Batas Z* AOI: drill hole (bawaan), poligon (elevasi terendah dan tertinggi boundary, dengan tambahan
   ke bawah dan ke atas), atau angka sendiri; arah tegaknya tetap kotak. Boundary = poligon yang digambar di tab AOI, atau garis dari `.str` / `.dxf`.
   Permukaan topografi (dikenali dari namanya, atau dipilih di panel Wireframe) memotong blok di atasnya.
5. **Kriging** bila belum punya block model: *Setel otomatis* membuat blok dari wireframe, menjalankan ordinary kriging multi-pass, dan
   memilih maksimum komposit tiap pass, untuk semua unsur berurutan. Bila sudah punya block model, tekan **Hitung**.
   *Mode estimasi*: seluruh AOI, di dalam boundary, atau blok yang masih kosong; lihat Pembaruan bulanan.
6. **Validasi**: rata-rata terhadap nearest neighbour dan komposit, volume blok terhadap wireframe, swath plot, validasi silang, dan
   kalibrasi pass. **Klasifikasi**: usulan Measured, Indicated, Inferred dengan ambang yang bisa diubah.
7. **Simulasi** untuk rentang P10 / P50 / P90, dengan Turning Bands atau Sequential Gaussian. Terpisah dari kriging: tabnya kosong sampai simulasi dijalankan.
8. **UC & LUC** untuk tonase dan kadar SMU di dalam panel; lihat di bawah. Semua laporan bisa disimpan sebagai CSV.

Menu kiri mengikuti urutan kerja: Data, Estimasi, Recoverable resources, Laporan. Hanya satu kelompok yang terbuka, dan tab di atas mengikuti
kelompok itu. Menu yang belum bisa dipakai berwarna redup dan menyebut syaratnya.

## Uniform conditioning dan LUC

- Panel = beberapa SMU (bawaan: selebar spasi bor, tingginya ditambah sampai separuh panel berisi paling sedikit 8 SMU), dipotong domain. Hanya
  blok berkadar yang dihitung, jadi panel yang terisi sebagian memakai volume isinya. Sub-blok digabung ke SMU-nya.
- Kadar panel ditaksir sendiri dengan ordinary kriging dari 60 komposit terdekat (bisa diubah), bukan rata-rata kriging blok.
- UC: sebaran kadar SMU di dalam panel dari discrete Gaussian model yang sama dengan *Change of support*. Koefisien support panel diambil dari
  varians taksiran panel per domain, dan rata-rata SMU selalu sama dengan kadar panel. Information effect ikut bila dinyalakan di *Change of support*.
- LUC: sebaran itu dibagi menurut tonase ke SMU, menurut urutan kadar krigingnya. Hasilnya atribut `<unsur>_luc` dan `<unsur>_panel` di CSV
  dan `.mdl`, juga di *Warna blok*, section, dan filter. Kadar kriging tidak diubah.
- Pada enam endapan buatan, tonase di atas 3 g/t meleset rata-rata 11 % dengan UC dan LUC, dan 28 % dengan kriging yang halus. Letak tiap SMU
  tetap perkiraan: korelasi LUC dengan kadar SMU sebenarnya 0,67, kriging 0,74. Jangan dipakai untuk memilih ore dan waste per blok.

## Statistik deskriptif

Tab *Statistik* merangkum assay mentah atau komposit dalam satu layar (pas mulai 1440 x 880; di layar lebih kecil menggulung): enam angka kunci,
baris temuan, histogram, Q-Q plot (lognormal, normal, atau probability), box and whisker, matriks korelasi (Spearman atau Pearson), scatter,
tabel per domain atau litologi, dan rata-rata per bench. Klik kotak matriks untuk scatter-nya, klik baris tabel untuk menyaring semua grafik.

- Warna domain sama di semua grafik dan di 3D. Assay dibobot panjang intervalnya (bisa dimatikan); histogram, Q-Q, dan korelasi per sampel.
- Whisker sampai data terjauh dalam 1,5 x (P75 - P25), diukur di log10 bila skala log dipakai. Garis putus Q-Q = distribusi teoretis dengan
  rata-rata dan simpangan baku yang sama. Batang bench pucat = kurang dari 30 sampel.
- Data satu unsur: matriks korelasi diganti rata-rata per bench dan scatter memakai elevasi.
- *Ekspor*: tabel CSV atau gambar PNG. Profil rasio dan oksidasi di Dashboard geokimia Ore Works tidak disalin karena datanya tidak dibuka di sini.

## Filter blok di tampilan 3D

Tombol *Filter* di bilah pandang membuka jendela yang bisa dikecilkan. Pilih kelas kadar, klasifikasi (Measured, Indicated, Inferred), dan atribut
apa pun: angka dengan rentang dari – sampai, teks dengan kotak centang. Semua syarat berlaku bersamaan, juga dengan *Slicer*. Kelas kadar mengikuti
*Warna blok* yang sedang dilihat (kriging, NN, simulasi, atau LUC). Filter hanya mengubah tampilan 3D; hitungan, section, laporan, dan ekspor tetap
memakai semua blok.

Klasifikasi adalah atribut block model: ditulis ke `.mdl` dan CSV sebagai `klasifikasi` (teks) dan `klasifikasi_kode` (1 Measured, 2 Indicated,
3 Inferred, 0 belum ada), dan dibaca lagi dari keduanya. Bila `.mdl` yang dibuka sudah punya atribut kelas sendiri, atribut itu yang diperbarui.

## Section, gambar, dan laporan PDF
- *Mode terang* di menu atas memberi latar putih di semua tab dan di 3D. Warna kadar otomatis: jingga untuk g/t, biru untuk kadar persen;
  palet dan batas kelas bisa diganti di panel **Section & PDF**.
- Tab **Section**: cross section, long section, horizontal section, dan peta tebal. Azimut bawaan cross section searah dip wireframe terbesar
  (dibulatkan ke timur atau utara bila selisihnya paling banyak 3°); azimut, koridor bor, dan vertical exaggeration bisa diubah.
- Long section dan peta menampilkan kadar rata-rata berbobot tebal dan tebal tegak lurus bidang gambar (horizontal di long section, tegak di
  peta), bukan true thickness.
- *Simpan gambar* (PNG) dan *Simpan PDF* untuk satu section; *Laporan PDF* untuk semuanya: ringkasan, denah letak section, semua section, peta
  tebal, swath plot, dan grade-tonase. Density bawaan yang belum diganti disebut di halaman pertama. Vertical exaggeration otomatis naik
  untuk lapisan tipis. Kertas A4 mendatar, skala bulat, selalu berlatar putih.

## Pembaruan bulanan
1. **Buka data**: `.mdl` bulan lalu, berkas parameter bulan lalu (`.nwolf.json`), data bor dan wireframe terbaru, dan boundary bila perlu.
   Di jendela impor `.mdl`, pilih atribut kadar, domain, pass, dan density.
2. Panel **Kriging**, *Mode estimasi*: *Estimasi ulang* (seluruh AOI atau di dalam boundary), *Isi yang kosong*, atau *Blok yang masih
   kosong*. Kosong dinilai per unsur. *Mulai dari nol* membuat block model baru dan melepas model yang dibuka.
3. Kisi, atribut, dan blok di luar lingkup estimasi tetap; bila wireframe bertambah luas, blok barunya dibuat di kisi yang sama. Blok yang
   sudah ada tidak dipecah ulang. Komposit di luar boundary tetap dipakai.
4. Wolf memberi tahu bila variogram, top-cut, atau pencarian berbeda dari berkas parameter, dan berapa blok di luar boundary yang masih
   dalam radius pass 1 dari komposit di dalamnya.
5. **Laporan**: `.mdl` baru (blok yang diestimasi diberi `tgl_estimasi` dan `no_estimasi`) dan CSV sebelum lawan sesudah: tonase, kadar, dan
   metal total, per domain, dan per kelas. Ringkasannya di **Validasi**, *Sebelum dan sesudah*.

## Yang dihitung
- Target varians: f = (sill − γ̄(V,V)) / sill, dengan V = SMU.
- Nisbah varians = Var(kriging) / Var(nearest neighbour), per domain dan per pass. Sesuai bila dalam toleransi (bawaan 10 %) dari f.
- Kriging: ordinary kriging blok (4 × 4 × 4 titik), hard boundary, radius searah variogram dalam kelipatan range, batas komposit per lubang.
- Setel otomatis: maksimum komposit yang membuat nisbah varians paling dekat ke f. Baik untuk tonase dan kadar global; kesalahan per blok
  justru naik, jadi jangan dipakai untuk grade control.
- Sub-blok: tiap sub-blok minimum dinilai dari titik pusatnya, delapan yang domainnya sama digabung lagi. Kadarnya = kadar blok induk.
- Density per blok: inverse distance kuadrat dari pengukuran (kolom density di komposit atau assay, atau tabel density) di dalam domain
  yang sama; blok yang tidak terjangkau memakai angka density domain.
- Klasifikasi: jumlah komposit dan lubang di dalam jarak tertentu (Measured 0,5 × range, Indicated 1 × range), slope of regression, dan
  spasi bor setempat. Jarak menggantikan nomor pass, jadi radius pencarian yang lebih besar tidak melonggarkan kelas. Slope of regression
  Indicated paling kecil 0,6 (Drill Hole 0,45); ambang lainnya sama dengan GC-Ex Drill Hole. Berkas parameter lama membawa ambangnya sendiri.
- Validasi silang: satu komposit atau satu lubang disembunyikan, lalu ditaksir dengan variogram dan pencarian yang sama seperti blok.
- Kriging variance (KV) selalu dalam satuan kadar kuadrat. Bila total sill 1 (selisih di bawah 0,005), variogram dianggap dinormalisasi dan KV dikali
  varians komposit domain sesudah top-cut. Kadar, slope of regression, dan kriging efficiency tidak berubah. Sebelum 0.11.0 KV tidak dikali.
- Simulasi: Turning Bands (bawaan) atau Sequential Gaussian Simulation pada normal score, dikondisikan ke komposit. Keduanya memakai
  variogram, domain, nugget, dan pembakuan histogram yang sama. Sequential Gaussian mengunjungi 8 titik per blok dengan satu urutan acak
  untuk semua realisasi, memakai 20 komposit dan 20 titik terdekat. P10 = nilai rendah (10 % realisasi di bawahnya).
- Data bor: desurvey minimum curvature, juga untuk titik di antara dua stasiun (sebelum 0.11.0 azimut dan dip disisipkan terpisah); komposit panjang tetap dipotong dari atas tiap rangkaian sampel berdomain sama, kadar berbobot
  panjang, sisa pendek di ujung digabung ke komposit sebelumnya. Nilai <x dan negatif kecil = ½ batas deteksi; −1 ke bawah = tanpa assay.
- Variogram eksperimental: semivariogram klasik per kelas lag; top-cut domain dipakai. Metal kadar persen dilaporkan dalam ton.
- Block model bisa disimpan sebagai `.mdl` Surpac 4.0 (menu Laporan). Penulisnya disalin dari GC-Ex Drill Hole: octree paling sedikit
  10 tingkat, rekaman urut octree, atribut kosong = -99; sebuah uji mengunci keluarannya sama byte demi byte dengan engine Drill Hole.
- Teori SMU: discrete Gaussian model pada komposit yang di-decluster dengan volume nearest neighbour.
- Information effect (pilihan di *Change of support*, bawaan mati): f diganti varians taksiran SMU dari kisi data grade control berspasi X × Y × Z
  (simple kriging, 64 titik terdekat, dirata-rata dari 27 letak kisi terhadap SMU). Berlaku untuk teori SMU, UC, dan LUC; simulasi tidak.

## Batas versi ini
- Titik tengah blok menentukan domainnya. Block model CSV dianggap tidak terotasi; `.mdl` berotasi atau miring dibaca dari kepala berkasnya.
- Format `.mdl` berotasi dipelajari dari ekspor Leapfrog Geo. Berkas yang disimpan Surpac sendiri belum ada contohnya, dan `.mdl` berotasi
  yang ditulis Wolf belum dicek di Surpac.
- Atribut kalkulasi (rumus) di `.mdl` disimpan apa adanya, tetapi tidak bisa dipilih sebagai kadar.
- Information effect menganggap sampel grade control semutu komposit bor dan pemilihan sempurna menurut taksirannya; dilution dan ore loss
  operasional tidak termasuk. Pada penambangan tiruan, metal yang hilang sedikit lebih besar daripada ramalannya (0,080 lawan 0,067).
- Setel otomatis mengurangi jumlah komposit, sehingga blok bisa turun menjadi Inferred. Untuk klasifikasi, jalankan kriging dengan
  komposit yang cukup (paling sedikit 7 untuk Indicated, 12 untuk Measured).
- Radius bawaan **Vein** (2 / 3 / 4 × range) baru diuji di satu data gold: varians 104 % dari target f, bias sekitar +5 %.
- Pencarian belum mengikuti lengkungan vein (dynamic anisotropy).
- Pas otomatis variogram memakai satu struktur dan tidak mengubah arah sumbu; sill total dikunci ke varians komposit. Hasilnya titik awal,
  bukan pengganti pemeriksaan kurva di tiap arah. Model dua struktur tetap diisi dengan tangan.
- Ekspor `.mdl` menolak blok yang tidak sejajar kisi octree (ukuran harus ukuran terkecil x 2^n, sama di ketiga sumbu); pakai CSV untuk itu.
  Berkasnya belum dibuka di Surpac asli.
- Rentang simulasi agak terlalu sempit: pada 40 endapan buatan, nilai sebenarnya masuk P10–P90 71 %, bukan 80 %. Variogram dan volume
  wireframe dianggap pasti.
- Belum dibandingkan dengan Isatis, Surpac, atau perangkat lunak lain.
- Hasil adalah bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi JORC / KCMI tetap wewenang Competent Person.
