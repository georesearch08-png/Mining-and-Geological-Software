# 02 — Spesifikasi hitungan (parameter dan rumus)

Dibaca langsung dari kode Drillhole 0.24.134. Kolom "Surpac" menyatakan status bukti: **T** = terbukti sama, **P** = diperiksa sebagian,
**B** = belum terbukti. Tidak ada satu pun yang boleh diubah menjadi T tanpa laporan Surpac pemilik.

| Bagian | Isi | Surpac |
|---|---|---|
| 2 | Jejak lubang bor | **B**, kemungkinan berbeda |
| 3 | Komposit | B |
| 4–5 | Variogram dan model | B (Surpac tidak punya fitting otomatis yang sama) |
| 6–7 | Kriging dan pencarian sampel | P (parameter dari log Surpac bisa diimpor; nilai blok belum disamakan) |
| 10 | Sub-blok di batas solid | B |
| 11 | Reporting tanpa permukaan | B (uji A dan B menunggu) |
| 12 | Reporting di batas permukaan | B (uji C menunggu), lihat 03 |

## 1. Dasar
- Koordinat lokal = koordinat asli − offset; `offX = floor(minX/1000)*1000`, sama untuk Y. Z tidak digeser.
- Nilai kosong: `NaN` di dalam aplikasi, `−99` di `.mdl` / CSV. Kadar ≤ −90 dianggap tidak ada data.
- Kunci posisi blok = `round(x*100)|round(y*100)|round(z*100)`.
- Presisi hitung 64 bit; atribut disimpan 32 bit di memori, 64 bit di `.mdl`.

## 2. Jejak lubang bor (desurvey)
- Arah satuan: `d = |dip|`, `v = [cos d · sin az, cos d · cos az, −sin d]`. Tanda dip diabaikan, lubang selalu mengarah ke bawah.
- Cara **tangen**: arah stasiun survey dipakai lurus sampai stasiun berikutnya; arah stasiun terakhir sampai dasar lubang.
- Survey pertama yang tidak di kedalaman 0 disalin ke 0. Lubang tanpa survey dianggap tegak.
- **Peringatan.** Ini bukan *minimum curvature*. Pada lubang uji yang sengaja sangat melengkung, ujungnya berbeda 7 sampai 12 m
  (`uji_emas/desurvey/`). Lubang lurus tidak berbeda. Posisi komposit ikut bergeser, jadi hasil estimasi ikut berbeda.
  Klon: sediakan pilihan *Tangen* (bawaan sampai ada bukti) dan *Minimum curvature*; bawaan akhir ditentukan hasil uji D.

Minimum curvature antara dua stasiun dengan arah `u`, `v`, jarak `L`:
`β = acos(u·v)`, `RF = 1` bila β < 1e-9, selain itu `RF = (2/β)·tan(β/2)`; `Δ = L/2 · (u+v) · RF`.

## 3. Komposit
**Untuk analisis (Geostatistik)**, per lubang:
- panjang `L` (kosong = median panjang sampel; 0 = sampel mentah);
- mulai di `floor(from₁/L)·L`, tiap `L` meter dari collar;
- sah bila ≥ 50% panjangnya terisi; kadar ditimbang panjang; titik di tengah interval.

**Untuk estimasi (Model Estimation)**, per rentang domain di tiap lubang:
- rentang dibagi rata menjadi `n = max(1, round(panjang/L))` bagian (tidak ada sisa pendek di kontak);
- sah bila terisi ≥ 50% (toleransi 1e-9);
- top-cut dipasang **sesudah** komposit: `min(kadar, topcut)`.

Kedua cara ini sengaja berbeda. Surpac mengomposit dengan caranya sendiri (panjang tetap dari collar atau dari batas domain, persentase
minimum bisa diatur), jadi pembandingan estimasi sebaiknya memakai **berkas komposit yang sama**.

## 4. Statistik dan variogram eksperimental
- Varians memakai n−1. Persentil linear pada `p·(n−1)`. Declustering sel, ukuran sel = spasi bor rata-rata.
- Transformasi: tanpa; log `ln(max(x, ½·min positif))`; normal score `(rank−0,5)/n` lalu invers normal (Acklam).
- Variogram arah: 36 arah tiap 5° di bidang sayatan, simetris.
- Pasangan masuk lag `k = round(h/lag)` bila `|h − k·lag| ≤ lt·lag`; `γ = Σ(Δz)² / 2n`; sill = varians (n−1).

| Parameter | Bawaan |
|---|---|
| Toleransi sudut | 22,5° |
| Toleransi lag `lt` | 0,5 |
| Bandwidth | 2 × lag |
| Lag | `max(L, ½ spasi bor, 1)` dibulatkan 0,1 m |
| Jumlah lag | `ceil(0,5·bentang/lag)`, dibatasi 4–25 |
| Pasangan minimum | 10 |
| Komposit maksimum | 5.000 |
| Lag downhole | panjang komposit |
| Jumlah lag downhole | `round(0,6·bentang/lag)`, dibatasi 5–40 |

## 5. Fitting model otomatis (sferis)
1. Nugget dari variogram downhole (fraksi 0–0,95 langkah 0,025; 40 range logaritmik). Cadangan: omni, lalu 0,2 × sill.
2. Nugget minimum = perpotongan garis dua lag downhole pertama, dibatasi 0,95 × sill.
3. Range tiap arah dicari pada 36 titik logaritmik dari 0,25 lag sampai 1,2 × jarak maksimum.
4. Pitch = arah dengan range terbesar setelah dihaluskan (bobot 1:2:1). Semi-mayor = pitch + 90° di bidang yang sama.
5. Dua struktur dipakai bila galatnya < 0,8 × satu struktur (fraksi 0,1–0,9 langkah 0,05).
6. Galat = `Σ n(γ−m)² / max(m², 1e-12)`. Mayor dipaksa ≥ semi-mayor.
7. Pengaturan otomatis mencoba lag 0,5/0,75/1/1,25/1,5 × spasi dan toleransi 22,5/30/45°, memilih skor terbaik.

Gerbang mutu Autorun: domain < 30 komposit dilewati. Ditandai "tinjau" bila nugget > 80% atau < 5%, rasio mayor/semi < 1,05,
komposit < 50, range < 2 × L, atau range > 3 × bentang data.

## 6. Model untuk kriging
- Dinormalkan sehingga nugget + semua struktur = 1. Struktur: `c·(1 − 1,5h + 0,5h³)` untuk h < 1, selain itu 0.
- `h` = jarak setelah dibagi range masing-masing sumbu: mayor `A`, semi `B`, minor `Cn`.
- Minor: rasio isian `mn`; atau per struktur; atau sama dengan semi bila kosong.
- Sumbu: mayor = arah pitch di bidang, semi = pitch + 90°, minor = tegak lurus bidang.
- Kovarians jarak nol = 1 (nugget penuh). Di sisi kanan ditambahkan 1e-9 pada Z sehingga titik diskretisasi yang tepat di sampel
  **tidak** mendapat nugget.

## 7. Ordinary kriging blok
- Diskretisasi bawaan **3 × 3 × 2**; titik di `((i+0,5)/n − 0,5) × ukuran blok`. Dari log Surpac: 1 × 1 × 1 (log tidak mencatatnya; **samakan
  dengan setelan Surpac**).
- Matriks (n+1) dengan pengali Lagrange, eliminasi Gauss dengan pivot, pivot minimum 1e-12. Bobot negatif dibiarkan.
- `CBB` = rata-rata kovarians antar titik diskretisasi; `KV = CBB − Σwλ − μ`;
  `SoR = (CBB − KV + |μ|)/(CBB − KV + 2|μ|)`; `KE = (CBB − KV)/CBB`.
- Pencarian: elipsoid = range model (atau `P.sr` = [mayor, semi, minor] dari log Surpac) × pengali pass; urut jarak elipsoid; ambil
  sampai maksimum, dengan batas per lubang. **Tanpa oktan.**

| Pass | Pengali | Min sampel | Maks sampel | Maks per lubang |
|---|---:|---:|---:|---:|
| 1 | 1 | 6 | 16 | 4 |
| 2 | 1,5 | 4 | 16 | 4 |
| 3 | 2,5 | 2 | 12 | 0 (bebas) |

- Batas pengaruh kadar tinggi (pilihan): sampel di atas ambang hanya dipakai sampai jarak `d`.
- Pembanding ID²: bobot `1/max(h, 0,5)²`, sampel sama dengan kriging.
- Sumber sampel per domain: *soft* = semua sampel database (bawaan, sama dengan `constrain = N` di log Surpac), *hard* = hanya sampel domain.
  Blok selalu hanya yang pusatnya di dalam solid domain. Bila tumpang tindih, domain di urutan atas menang.
- Atribut hasil: `<unsur>_est`, `<unsur>_final`, `domain_est`, `est_pass`, `est_sor`, `est_ke`, `est_kv`, `est_nsamp`, `est_type`, `est_date`,
  `est_run`. Tak terisi = −99. `est_type`: 1 koreksi di solid, 2 blok tambahan, 3 waste.
- Estimasi inkremental: hanya blok yang lingkungan sampelnya berubah dihitung ulang; hasilnya harus sama dengan hitung penuh.
- KNA bawaan: 10 blok uji, min 4, maks 6/8/12/16/20/24/32, radius 0,75/1/1,5/2, maks per lubang 4, ukuran blok × 0,5/1/2. Rekomendasi = sampel
  tersedikit dengan SoR ≥ max(0,9; terbaik − 0,02).

### Orientasi Surpac (ZXY LRL)
Bearing `b` searah jarum jam. Plunge `p` positif mengangkat sumbu mayor. Dip `d` positif mengangkat semi. Dengan p dan d dibalik tandanya:

    mayor = [sin b·cos p,  cos b·cos p,  −sin p]
    s0    = [cos b, −sin b, 0]
    n0    = [sin b·sin p,  cos b·sin p,  cos p]
    semi  = cos d·s0 − sin d·n0
    minor = sin d·s0 + cos d·n0

Range semi = mayor ÷ (mayor/semi), minor = mayor ÷ (mayor/minor). Elipsoid cari = [maj, maj/semi-factor, maj/minor-factor].

### Yang harus sama agar kadar bisa dibandingkan dengan Surpac
berkas komposit, top-cut, ukuran dan titik asal blok, diskretisasi, variogram, orientasi, elipsoid, jumlah sampel min/maks, batas per lubang,
batas vertikal pencarian (GC-Ex tidak punya), jumlah pass, dan pembulatan atribut (`.mdl` biasanya 3 desimal).
Bila semuanya sama dan masih berbeda, bandingkan **bobot** satu blok, bukan rata-rata model.

## 8. Waste dan laterit
- Waste = blok yang pusatnya di luar semua solid. Komposit L 2 m dari interval tanpa flag. Bila domain terdekat ≤ 50 m: kriging dengan variogram
  domain itu; lebih jauh: IDW pangkat 2, maks 12 sampel, radius 60 m (`est_pass` 9; SoR/KE/KV −99). Bila variogram waste sendiri tersimpan, dipakai
  untuk semua blok waste.
- Laterit: sel 5 m, ekstrapolasi 30 m, IDW pangkat 2, maks 12 titik, komposit 1 m. Estimasi lapisan OK di ruang unfold: r1 60, r2 60, r3 3, nugget 0,2,
  min 3, maks 16, maks per lubang 4. Waste laterit: L 2, p 2, min 2, maks 12, r 60/60/3.

| Preset | Lapisan (densitas t/m³, kadar air %) |
|---|---|
| Laterit nikel | Limonit 1,6/35 · Saprolit 1,65/30 · Bedrock 2,4/5 |
| Bauksit | Overburden 1,5/25 · Bauksit 1,9/15 · Kaolin 1,8/20 · Batuan dasar 2,5/3 |
| Stratiform | HW 2,6/2 · Bijih 3,4/1 · FW 2,6/2 |

## 9. Klasifikasi (usulan, bukan keputusan Competent Person)
| Kelas | Pass ≤ | Sampel ≥ | SoR ≥ | Lubang ≥ | Spasi bor ≤ | Kode |
|---|---:|---:|---:|---:|---:|---:|
| Measured | 1 | 12 | 0,75 | 3 | 25 m | 1 |
| Indicated | 2 | 7 | 0,45 | 2 | 50 m | 2 |
| Inferred | 3 | – | – | – | – | 3 |

Selain itu 0; waste tidak pernah diberi kelas.

## 10. Solid, AOI, dan sub-blok
- Solid vein (RBF thin-plate, HW dan FW terpisah): tebal minimum 1 m, pinch-out 15 m, radius pengaruh 15 m, resolusi 2 m, kehalusan tingkat 1 dari
  [0; 3e-4; 2e-3; 1e-2], anisotropi 50/50, pitch 0. Kontak bor 100 × lebih ketat daripada titik string. Dipotong topografi.
- Selubung: COG 0,2; dilusi internal 3 m; panjang min 1 m; sampel lunak sejauh 2 m; cabang disatukan.
- Kerangka AOI: blok 5 × 5 × 2,5 m, margin 50 m, disejajarkan ke titik asal `.mdl` aktif.
- Pecah blok di batas solid: 2 × 2 × 2 berulang, bawaan 2 tingkat (1–3). Blok dianggap terpotong bila 27 titik uji (3 × 3 × 3) bercampur.
- `sb_frac` (proporsi volume di dalam solid): 10 × 10 × 10 titik tengah sel per blok perbatasan.
- Uji titik di dalam solid: sinar +Z, jumlah potongan ganjil; titik digeser 1,37e-6 dan 2,71e-6 agar tidak mengenai tepi.

## 11. Reporting block model
Urutan saringan per sub-blok: rentang RL → poligon → filter atribut → topografi / desain → DTM tambahan → domain → kadar tidak sah (≤ −90) → SG →
proporsi 0. Urutannya wajib sama karena jumlah blok terbuang per alasan ditampilkan.

- **Blok induk dipecah** ke sub-blok minimum; tiap sub-blok dinilai dari pusatnya. Rinciannya di 03.
- Ukuran sub-blok minimum: isian pemakai, lalu header `.mdl`, lalu blok terkecil di berkas, lalu blok terkecil yang dimuat (03 bagian 4a).
- Rentang RL **inklusif**. Kelompok bench Reporting `floor(z/tinggi)`; *Ringkasan per RL* `ceil((z−acuan)/tinggi − 1e-9) − 1`, yaitu (bawah, atas].
  Kedua aturan berbeda bila pusat tepat di batas bench.
- `Tonase = dx·dy·dz · SG · proporsi`. Kadar rata-rata **ditimbang tonase**; blok tanpa nilai suatu unsur tidak ikut penimbang unsur itu.
- Cut-off: `kadar ≥ cut-off`. Bawaan 0; 0,3; 0,5; 1; 2. Bench 5 m.
- SG kosong: memakai nilai bawaan atribut di `.mdl` (seperti Surpac); pilihan lain 0 atau pengganti. SG tetap bawaan 2,6.
- Logam: g/t atau ppm → gram (`t × kadar`); % → ton (`t × kadar / 100`).

**Model berotasi**
- `.mdl` berotasi: pusat blok diputar ke lapangan, sisi blok mengikuti sumbu model, juga bila sumbu tegaknya miring (04 bagian 1).
- Laporan dan ringkasan per RL: blok dibagi ke sub-blok minimum di sumbunya sendiri, pusat tiap sub-blok diputar ke lapangan, lalu dinilai satu per
  satu (RL, poligon, permukaan, domain, bench). Proporsi volume terhadap permukaan **ditolak** untuk model berotasi.
- Menghitung ke dalam model berotasi (Drill Hole HTML 0.25.9; native: estimasi, uji skenario, AOI): pusat blok, titik diskretisasi, titik uji
  batas solid, dan blok baru mengikuti sumbu blok lalu diputar ke lapangan. Sampel, variogram, solid, topografi, dan batas area tetap di lapangan.
  Kisi blok baru berpangkal di origin `.mdl` (tanpa `.mdl`: sudut blok pertama). Kunci jawaban: `uji_emas/rotasi/jawaban_estimasi.json`.
- Ekspor `.mdl` dari model berotasi **ditolak** dengan pesan.

## 12. Permukaan
- Berkas `.dtm` / 3DFACE dipakai apa adanya. **Untuk hasil setara Surpac pakai `.dtm` yang sama dengan Surpac**, bukan string.
- Dari string: dirapatkan tiap 2 m, titik < 1 mm disatukan, Delaunay, segitiga dengan sisi > 8 × median dibuang (untuk string hanya dari tepi luar).
- Titik sebaran tanpa segitiga: IDW 1/d², sel 10 m, radius 1–3 sel, minimum 3 titik.

## 13. Kunci jawaban
| Berkas | Menguji |
|---|---|
| `backend/tests/data/geostat_js.json` | variogram 36 arah, omni, downhole, dan model hasil fitting |
| `…/krige_js.json` | 1.000 blok: kadar, KV, SoR, KE, pass, jumlah sampel |
| `…/laporan_js.json` | 5 laporan + kasus blok induk |
| `…/subblok_js.json` | `sb_frac` 1.470 blok |
| `uji_emas/permukaan/` | batas topografi dan desain, dihitung tanpa kode GC-Ex |
| `uji_emas/desurvey/` | jejak lubang, tiga cara |
| `uji_emas/surpac_AB`, `surpac_CD` | untuk dijalankan di Surpac |

Empat berkas pertama berasal dari kode GC-Ex sendiri. Jadi mereka membuktikan **sama dengan versi lama**, bukan sama dengan Surpac.
