//! Pembaruan block model yang dibuka: tiga mode estimasi, blok tambahan di kisi yang sama, `.mdl` baru, dan laporan sebelum lawan sesudah.
use crate::app::{App, Simpul, Sumber, Tab};
use crate::grafik::ribuan;
use crate::panel::{awas, catatan, persen};
use crate::tema::{self, tebal};
use eframe::egui::{self, RichText, Ui};
use nw_core::bm::{Bm, Sel};
use nw_core::data::{self, Blok, Catatan, Peta};
use nw_core::hitung::{Cara, Lingkup, Tanda};
use nw_core::kelas::Kelas;
use nw_core::kerangka::di_aoi;
use nw_core::kriging::{Induk, Kriging, Mutu};
use nw_core::lapor;
use nw_core::mdl::Atribut;
use nw_core::perbarui::{self, Banding, Keadaan, Kelompok};
use std::borrow::Cow;
use std::collections::BTreeMap;

const TANGGAL: &str = "tgl_estimasi";
const NOMOR: &str = "no_estimasi";
pub(crate) const KELAS: [&str; 10] = ["klasifikasi", "class", "classification", "kelas", "rescat", "res_cat", "category", "kategori", "klasifikasi_kode", "class_code"];

/// Berkas `.mdl` asal dan atribut yang dipakai.
pub struct Berkas {
    pub bm: Bm,
    /// atribut kadar tiap unsur
    kadar: BTreeMap<String, usize>,
    pas: Option<usize>,
    domain: Option<usize>,
    density: Option<usize>,
    pub kelas: Option<usize>,
    /// blok yang ditambahkan di kisi yang sama
    tambah: Vec<Sel>,
}
/// Keadaan block model saat dibuka. Blok ke-`n` dan sesudahnya ditambahkan aplikasi.
pub struct Dibuka {
    n: usize,
    kadar: BTreeMap<String, Vec<Option<f64>>>,
    domain: Vec<String>,
    pub density: Vec<Option<f64>>,
    kelas: Vec<Option<Kelas>>,
    pub berkas: Option<Berkas>,
    /// blok yang sudah diestimasi ulang, per unsur
    kena: BTreeMap<String, Vec<bool>>,
    /// blok yang domain, density, dan kelasnya boleh ikut berubah: tidak termasuk blok yang hanya diisi unsur baru
    umum: Vec<bool>,
    /// blok yang sedang diestimasi
    kini: Vec<bool>,
    /// x min, x maks, y min, y maks, z min, z maks model saat dibuka
    pub kotak: [f64; 6],
    /// blok di luar boundary dalam radius pass 1 dari komposit di dalamnya
    pub jangkau: usize,
}
impl Dibuka {
    /// Titik asal kisi dan ukuran blok induk; `None` bila modelnya dari CSV.
    pub fn induk(&self) -> Option<Induk> {
        self.berkas.as_ref().map(|b| (b.bm.kisi.asal, b.bm.kisi.uk_induk()))
    }
    pub fn tambahan(&self) -> usize {
        self.berkas.as_ref().map_or(0, |b| b.tambah.len())
    }
}

impl App {
    /// `.mdl` menggantikan block model yang ada; semua atributnya disimpan untuk ditulis lagi.
    pub(crate) fn buka_mdl(&mut self, nama: String, m: Bm, kolom: Vec<((String, bool), Peta)>) {
        let peta = kolom.first().map_or_else(|| self.impor[0].peta.clone(), |k| k.1.clone());
        // tiga kolom pertama di jendela impor adalah X, Y, Z
        let atr = |k: Option<usize>| k.and_then(|k| k.checked_sub(3)).filter(|a| !m.atr[*a].kalkulasi);
        let (pas, domain, density) = (atr(peta.label), atr(peta.domain), atr(peta.density));
        let mut isi: Vec<Blok> = m.sel.iter().map(|s| m.blok(*s)).collect();
        if let Some(a) = domain {
            isi.iter_mut().zip(m.teks(a)).for_each(|(b, t)| b.domain = data::kode(&t));
        }
        if let Some(a) = density {
            isi.iter_mut().zip(m.angka(a)).for_each(|(b, v)| b.density = Some(v).filter(|v| *v > 0.0));
        }
        let teks_pas = pas.map(|a| m.teks(a));
        let nilai = |a: usize| -> Vec<(Option<f64>, String)> {
            m.angka(a).into_iter().enumerate().map(|(i, v)| (Some(v).filter(|v| *v > -1.0), teks_pas.as_ref().map_or(String::new(), |t| data::kode(&t[i])))).collect()
        };
        if self.k.isi.is_empty()
            && let Some(((u, p), _)) = kolom.first()
        {
            (self.par.unsur, self.par.persen) = (u.clone(), *p);
        }
        self.lembar.iter_mut().for_each(|l| (l.nilai, l.krig, l.mutu) = (vec![], None, vec![]));
        let mut kadar = BTreeMap::new();
        for ((u, p), k) in &kolom {
            let Some(a) = atr(k.kadar) else { continue };
            kadar.insert(u.clone(), a);
            if *u == self.par.unsur {
                isi.iter_mut().zip(nilai(a)).for_each(|(b, n)| (b.kadar, b.pas) = n);
            } else {
                self.lembar_unsur(u, *p).nilai = nilai(a);
            }
        }
        let kelas = KELAS.iter().filter_map(|n| m.cari(n)).filter(|a| !m.atr[*a].kalkulasi).find(|a| m.teks(*a).iter().any(|t| Kelas::dari_teks(t).is_some()));
        let catatan = Catatan { baris: isi.len(), tanpa_kadar: isi.iter().filter(|b| b.kadar.is_none()).count(), ..Default::default() };
        self.b_density = density.is_some();
        self.b = Sumber { nama, isi, catatan };
        (self.b_buatan, self.krig, self.cat_kerangka, self.mutu) = (false, None, None, vec![]);
        let uk = m.kisi.uk_induk();
        self.model_dibuka(uk, Some(Berkas { bm: m, kadar, pas: pas.filter(|_| kolom.len() == 1), domain, density, kelas, tambah: vec![] }), None);
    }
    /// `kelas` = kelas dari kolom CSV. Sesudah `b` dan `lembar` diisi dari berkas: keadaan awalnya dicatat, dan estimasi berikutnya memperbarui model ini.
    pub(crate) fn model_dibuka(&mut self, uk: [f64; 3], berkas: Option<Berkas>, kelas: Option<Vec<Option<Kelas>>>) {
        let b = &self.b.isi;
        let mut kadar: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
        kadar.insert(self.par.unsur.clone(), b.iter().map(|b| b.kadar).collect());
        for l in self.lembar.iter().filter(|l| !l.nilai.is_empty()) {
            kadar.insert(l.unsur.clone(), l.nilai.iter().map(|n| n.0).collect());
        }
        let kelas = berkas.as_ref().and_then(|b| Some(b.bm.teks(b.kelas?).iter().map(|t| Kelas::dari_teks(t)).collect())).or(kelas).unwrap_or(vec![None; b.len()]);
        self.par.putar = berkas.as_ref().and_then(|b| b.bm.kisi.putar);
        self.buka = Some(Dibuka {
            n: b.len(),
            kadar,
            domain: b.iter().map(|b| b.domain.clone()).collect(),
            density: b.iter().map(|b| b.density).collect(),
            kelas,
            berkas,
            kena: BTreeMap::new(),
            umum: vec![false; b.len()],
            kini: vec![],
            // setengah diagonal blok: cukup untuk arah sumbu mana pun
            kotak: b.iter().fold([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY], |g, b| {
                let r = b.uk.iter().map(|u| u * u).sum::<f64>().sqrt() / 2.0;
                [0, 1, 2, 3, 4, 5].map(|k| if k % 2 == 0 { g[k].min(b.p[k / 2] - r) } else { g[k].max(b.p[k / 2] + r) })
            }),
            jangkau: 0,
        });
        (self.par.smu, self.par.blok) = (uk, None);
        if self.par.cara == Cara::Nol {
            self.par.cara = Cara::Ulang;
        }
        self.simpul = Simpul::Blok;
        // wireframe di depan blok mengubah warna kadarnya
        self.lapis[0] = false;
        self.data_berubah();
    }
    /// Kembali ke block model buatan aplikasi. Berkasnya tidak berubah.
    pub fn lepas_model(&mut self) {
        if self.buka.take().is_none() {
            return;
        }
        self.b = Default::default();
        (self.krig, self.b_density, self.par.putar, self.par.cara) = (None, false, None, Cara::Nol);
        if self.par.lingkup == Lingkup::Kosong {
            self.par.lingkup = Lingkup::Aoi;
        }
        self.lembar.iter_mut().for_each(|l| (l.nilai, l.krig, l.mutu) = (vec![], None, vec![]));
        self.data_berubah();
    }
    /// Estimasi berikutnya memperbarui block model yang dibuka, bukan membuat yang baru.
    pub fn memperbarui(&self) -> bool {
        self.buka.is_some() && (self.par.lingkup == Lingkup::Kosong || self.par.cara != Cara::Nol)
    }

    /// Blok tambahan untuk wireframe yang bertambah luas, lalu blok mana saja yang berada di dalam lingkup estimasi.
    pub(crate) fn siapkan_pembaruan(&mut self) -> Result<(), String> {
        let aoi = self.aoi();
        let d = self.buka.as_ref().unwrap();
        if let Some(f) = d.berkas.as_ref().filter(|_| self.par.dari_wireframe && !self.mesh.is_empty()) {
            let (l, c) = f.bm.tambahan(&self.mesh, self.topo.as_ref().map(|t| &t.1), aoi, self.par.batas())?;
            let baru: Vec<Blok> = l.iter().map(|(s, d)| Blok { domain: d.clone(), ..f.bm.blok(*s) }).collect();
            let sel: Vec<Sel> = l.into_iter().map(|x| x.0).collect();
            self.cat_kerangka = Some(c);
            if sel != f.tambah {
                let d = self.buka.as_mut().unwrap();
                let (n, m) = (d.n, d.n + sel.len());
                d.density.resize(n, None);
                d.density.resize(m, None);
                d.kelas.resize(m, None);
                d.umum.resize(n, false);
                d.umum.resize(m, false);
                for k in d.kena.values_mut() {
                    k.resize(n, false);
                    k.resize(m, false);
                }
                d.berkas.as_mut().unwrap().tambah = sel;
                self.b.isi.truncate(n);
                self.b.isi.extend(baru);
                self.b.catatan.baris = m;
                self.mutu.truncate(n);
                for l in &mut self.lembar {
                    if !l.nilai.is_empty() {
                        l.nilai.truncate(n);
                        l.nilai.resize(m, (None, String::new()));
                    }
                    l.mutu.truncate(n);
                }
                self.data_berubah();
            }
        }
        let batas = self.par.batas();
        let d = self.buka.as_ref().unwrap();
        // semua sub-blok satu induk ikut bersama-sama
        let pusat = |b: &Blok| d.berkas.as_ref().map_or(b.p, |f| f.bm.kisi.pusat_induk(b.p, b.uk));
        let dalam: Vec<bool> = self.b.isi.iter().map(|b| di_aoi(aoi, batas, pusat(b))).collect();
        self.buka.as_mut().unwrap().kini = dalam;
        Ok(())
    }
    /// Blok yang diestimasi untuk unsur yang dikerjakan: di dalam lingkup, punya domain, dan (bila diminta) masih kosong.
    fn blok_kini(&self) -> Option<Vec<bool>> {
        let d = self.buka.as_ref()?;
        let kosong = self.par.isi_kosong();
        Some(self.b.isi.iter().zip(&self.tanda.blok).zip(&d.kini).map(|((b, t), k)| *k && t.is_some() && !(kosong && b.kadar.is_some())).collect())
    }
    /// Penandaan domain untuk kriging: blok di luar lingkup estimasi dianggap tanpa domain, kompositnya tetap dipakai semua.
    pub(crate) fn tanda_kriging(&self) -> Result<Cow<'_, Tanda>, String> {
        let Some(l) = self.blok_kini() else { return Ok(Cow::Borrowed(&self.tanda)) };
        if !l.contains(&true) {
            return Err(if self.par.isi_kosong() { "tidak ada blok kosong yang punya domain di dalam lingkup estimasi" } else { "tidak ada blok yang punya domain di dalam lingkup estimasi" }.into());
        }
        let mut t = self.tanda.clone();
        t.blok.iter_mut().zip(&l).filter(|x| !x.1).for_each(|x| *x.0 = None);
        Ok(Cow::Owned(t))
    }
    /// Menulis hasil kriging ke layar; hasilnya jumlah blok yang diestimasi dan yang tidak terjangkau.
    pub(crate) fn tulis_kriging(&mut self, k: &Kriging) -> (usize, usize) {
        let l = self.blok_kini().unwrap_or(vec![true; self.b.isi.len()]);
        k.tulis_di(&mut self.b.isi, |i| l[i]);
        self.b.catatan.tanpa_kadar = self.b.isi.iter().filter(|b| b.kadar.is_none()).count();
        self.mutu.resize(l.len(), None::<Mutu>);
        self.mutu.iter_mut().zip(&k.mutu).zip(&l).filter(|x| *x.1).for_each(|((a, b), _)| *a = *b);
        let kosong = self.par.isi_kosong();
        if let Some(d) = &mut self.buka {
            let kena = d.kena.entry(self.par.unsur.clone()).or_insert_with(|| vec![false; l.len()]);
            for i in (0..l.len()).filter(|&i| l[i]) {
                kena[i] = true;
                d.umum[i] |= !kosong || !d.kadar.values().any(|k| k.get(i).copied().flatten().is_some());
            }
        }
        (l.iter().filter(|x| **x).count(), l.iter().zip(&k.hasil).filter(|x| *x.0 && x.1.is_none()).count())
    }
    /// Kelas dari berkas tetap dipakai untuk blok yang tidak diestimasi ulang.
    pub(crate) fn kelas_lama(&mut self) {
        let Some(d) = &self.buka else { return };
        for (i, g) in self.golongan.iter_mut().enumerate() {
            if d.kelas[i].is_some() && !d.umum[i] {
                *g = d.kelas[i];
            }
        }
    }
    /// Kalimat sesudah pembaruan: blok tambahan, dan blok di luar boundary yang masih terjangkau data di dalamnya.
    pub(crate) fn catatan_pembaruan(&mut self) -> Vec<String> {
        let r = nw_core::js::ribuan;
        let Some(d) = &self.buka else { return vec![] };
        let mut o = vec![];
        if d.tambahan() > 0 {
            o.push(format!("{} blok ditambahkan di kisi yang sama", r(d.tambahan())));
        }
        let luar = self.blok_luar();
        if luar > 0 && self.par.batas().is_empty() {
            o.push(format!("{} blok berdomain di luar AOI tidak diubah", r(luar)));
        }
        let batas = self.par.batas();
        let n = if batas.is_empty() { 0 } else { perbarui::terjangkau(&self.k.isi, &self.b.isi, &self.tanda, &self.par, |p| di_aoi(None, batas, p), &d.kini) };
        if n > 0 {
            o.push(format!("{} blok di luar boundary masih dalam radius pass 1 dari komposit di dalamnya", r(n)));
        }
        self.buka.as_mut().unwrap().jangkau = n;
        o
    }

    /// Blok yang punya domain tetapi di luar lingkup estimasi terakhir.
    pub fn blok_luar(&self) -> usize {
        self.buka.as_ref().map_or(0, |d| d.kini.iter().zip(&self.tanda.blok).filter(|(k, t)| !**k && t.is_some()).count())
    }

    /// Pilihan mode estimasi di panel Kriging.
    pub(crate) fn pilih_mode(&mut self, ui: &mut Ui) {
        ui.label(tebal("Mode estimasi"));
        let ada = self.buka.is_some();
        let lama = (self.par.lingkup, self.par.cara);
        for (l, n) in [(Lingkup::Aoi, "1. Seluruh AOI"), (Lingkup::Boundary, "2. Di dalam boundary"), (Lingkup::Kosong, "3. Blok yang masih kosong")] {
            ui.add_enabled_ui(ada || l != Lingkup::Kosong, |ui| ui.radio_value(&mut self.par.lingkup, l, n).on_disabled_hover_text("Buka dulu block model (.mdl atau CSV)."));
            if self.par.lingkup != l || l == Lingkup::Kosong {
                continue;
            }
            ui.indent(n, |ui| {
                for (c, n, t) in [
                    (Cara::Nol, "Mulai dari nol", "Block model baru dari wireframe. Model yang terbuka dilepas; berkasnya tidak berubah."),
                    (Cara::Ulang, "Estimasi ulang", "Kisi dan atribut model yang dibuka tetap; semua kadar di dalam lingkup ini dihitung lagi."),
                    (Cara::Kosong, "Isi yang kosong", "Hanya blok tanpa kadar di dalam boundary, dinilai per unsur."),
                ] {
                    if c == Cara::Kosong && l == Lingkup::Aoi {
                        continue;
                    }
                    ui.add_enabled_ui(ada || c == Cara::Nol, |ui| ui.radio_value(&mut self.par.cara, c, n).on_hover_text(t).on_disabled_hover_text("Buka dulu block model (.mdl atau CSV)."));
                }
            });
        }
        if self.par.lingkup == Lingkup::Aoi && self.par.cara == Cara::Kosong {
            self.par.cara = Cara::Ulang;
        }
        if self.par.lingkup == Lingkup::Boundary && self.par.poligon.is_empty() {
            awas(ui, "Belum ada boundary. Gambar di peta, atau buka .str / .dxf berisi garis.");
            if ui.button("Gambar di peta").clicked() {
                self.ke(Simpul::Aoi, Tab::Aoi);
                self.denah.gambar = Some(vec![]);
            }
        }
        if lama != (self.par.lingkup, self.par.cara) {
            self.kotor = true;
        }
        if self.memperbarui() {
            catatan(ui, "Blok di luar lingkup ini tidak diubah. Komposit di luarnya tetap dipakai untuk menaksir blok di dalam.");
            match &self.par_acuan {
                None => catatan(ui, "Buka juga berkas parameter bulan lalu (.nwolf.json), supaya Wolf bisa memeriksa apakah variogram, top-cut, dan pencariannya masih sama."),
                Some(p) => {
                    let b = self.par.beda(p);
                    if !b.is_empty() {
                        awas(ui, format!("Variogram, top-cut, atau pencarian berubah dari berkas parameter: {}. Kadar bisa patah di garis batas dengan blok lama. Bila perubahannya disengaja, estimasi ulang seluruh AOI.", b.join(", ")));
                    }
                }
            }
            if let Some(d) = self.buka.as_ref().filter(|d| d.jangkau > 0) {
                awas(ui, format!("{} blok di luar boundary masih dalam radius pass 1 dari komposit di dalamnya. Bila ada data baru di dekat tepi, perlebar boundary lalu jalankan lagi.", nw_core::js::ribuan(d.jangkau)));
            }
        }
        ui.separator();
    }

    /// Halaman Validasi: sebelum lawan sesudah pembaruan.
    pub(crate) fn isi_banding(&mut self, ui: &mut Ui) {
        ui.label(tebal("Sebelum dan sesudah pembaruan").size(17.0));
        if !self.ada_banding() {
            return catatan(ui, "Buka block model bulan lalu (.mdl), lalu jalankan Kriging dengan mode Estimasi ulang atau Blok yang masih kosong.");
        }
        let (sat, (bagi, sm)) = (self.par.satuan(), self.par.metal());
        ui.horizontal(|ui| {
            ui.label(format!("Cut-off {}", self.par.unsur));
            ui.add(egui::DragValue::new(&mut self.cut_kelas).speed(0.05).range(0.0..=1e6).suffix(format!(" {sat}")));
        });
        let c = self.cut_kelas;
        if self.beda.as_ref().is_none_or(|b| b.0 != c) {
            self.beda = Some((c, self.banding(c)));
        }
        ui.add_space(6.0);
        egui::Grid::new("banding").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["", "kt sebelum", "kt sesudah", "Selisih"] {
                ui.label(tebal(t));
            }
            for t in [format!("{sat} sebelum"), format!("{sat} sesudah"), "Selisih".into(), format!("{sm} sebelum"), format!("{sm} sesudah"), "Selisih".into()] {
                ui.label(tebal(t));
            }
            ui.end_row();
            let mut lalu = Kelompok::Total;
            for r in &self.beda.as_ref().unwrap().1 {
                if r.kelompok != lalu {
                    lalu = r.kelompok;
                    ui.label(RichText::new(if lalu == Kelompok::Domain { "Per domain" } else { "Per kelas" }).color(tema::redup()));
                    ui.end_row();
                }
                ui.label(tebal(&r.nama));
                let [a, b] = r.titik;
                for (x, y, d) in [(a.ton / 1e3, b.ton / 1e3, 1), (a.kadar(), b.kadar(), 2), (a.metal / bagi, b.metal / bagi, 1)] {
                    let isi = |v: f64| if v.is_finite() { ribuan(v, d) } else { "-".into() };
                    ui.monospace(isi(x));
                    ui.monospace(isi(y));
                    ui.monospace(if x > 0.0 && y.is_finite() { persen(100.0 * (y / x - 1.0), 1) } else { "-".into() });
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        catatan(ui, format!("{}. Blok yang tidak diestimasi ikut dihitung di kedua sisi. Rincian per cut-off dan volume lawan wireframe ada di Laporan, Sebelum dan sesudah (CSV).", self.teks_mode()));
        awas(ui, "Tonase per kelas adalah usulan awal, bukan pernyataan Mineral Resource. Penetapan kelas tetap wewenang Competent Person (JORC / KCMI).");
    }

    // ------------------------------------------------------------ keluaran

    pub(crate) fn mdl_pembaruan(&mut self, nama: &str) -> Result<Vec<u8>, String> {
        let hari = hari_ini();
        self.dengan_lembar(|a, l, density| {
            let d = a.buka.as_ref().unwrap();
            let f = d.berkas.as_ref().unwrap();
            let n = a.b.isi.len();
            let semua: Vec<bool> = (0..n).map(|i| d.kena.values().any(|k| k[i])).collect();
            let kelas: Vec<bool> = (0..n).map(|i| semua[i] && a.golongan[i] != d.kelas[i]).collect();
            let rapat: Vec<bool> = (0..n).map(|i| d.umum[i] && d.density[i].is_none()).collect();
            let nama_atr = |i: Option<usize>| i.map(|i| f.bm.atr[i].nama.clone());
            let mut o: Vec<(Atribut, &[bool])> = vec![];
            for mut x in lapor::atribut(&a.b.isi, &a.tanda, l, density, &a.golongan) {
                let (Atribut::Angka(n, _) | Atribut::Teks(n, _)) = &mut x;
                let kena: &[bool] = match n.as_str() {
                    "density" => {
                        *n = nama_atr(f.density).unwrap_or(n.clone());
                        &rapat
                    }
                    "domain" => {
                        // nama wireframe tidak dicampur dengan kode domain lama yang tidak sama sekali cocok
                        let cocok = d.domain.iter().any(|t| a.tanda.nama.contains(t));
                        *n = if cocok { nama_atr(f.domain).unwrap_or(n.clone()) } else if f.domain.is_some() { "domain_nw".into() } else { n.clone() };
                        &d.umum
                    }
                    "klasifikasi" | "klasifikasi_kode" => &kelas,
                    _ => {
                        let Some(u) = l.iter().map(|l| l.unsur).find(|u| n.strip_prefix(u).is_some_and(|s| s.starts_with('_')) || (l.len() == 1 && n == "pass")) else { continue };
                        // unsur yang tidak diestimasi tidak disentuh
                        let Some(kena) = d.kena.get(u) else { continue };
                        if *n == format!("{u}_est") {
                            *n = nama_atr(f.kadar.get(u).copied()).unwrap_or(n.clone());
                        } else if n.ends_with("pass") {
                            *n = nama_atr(f.pas).unwrap_or(n.clone());
                        }
                        kena
                    }
                };
                // atribut lama yang berupa angka (mis. pass) tetap angka
                let angka = match &x {
                    Atribut::Teks(n, v) if f.bm.cari(n).is_some_and(|i| !f.bm.atr[i].teks()) => {
                        let l: Vec<f64> = v.iter().map(|t| data::angka(t).unwrap_or(f64::NAN)).collect();
                        v.iter().zip(&l).zip(kena).all(|((t, a), k)| !k || t.is_empty() || a.is_finite()).then(|| Atribut::Angka(n.clone(), l))
                    }
                    _ => None,
                };
                o.push((angka.unwrap_or(x), kena));
            }
            // kelas dengan istilah yang sudah dipakai di berkas
            if let Some(i) = f.kelas.filter(|i| !f.bm.atr[*i].nama.to_lowercase().starts_with("klasifikasi")) {
                let lama = f.bm.teks(i);
                let istilah = |k: Kelas| d.kelas.iter().position(|x| *x == Some(k)).map(|j| lama[j].clone());
                let t = [Kelas::Measured, Kelas::Indicated, Kelas::Inferred].map(|k| istilah(k).unwrap_or(k.nama().into()));
                let n = f.bm.atr[i].nama.clone();
                o.retain(|x| !matches!(&x.0, Atribut::Angka(n, _) | Atribut::Teks(n, _) if n.starts_with("klasifikasi")));
                let x = if f.bm.atr[i].teks() {
                    Atribut::Teks(n, a.golongan.iter().map(|k| k.map_or("", |k| t[k as usize].as_str())).collect())
                } else {
                    Atribut::Angka(n, a.golongan.iter().map(|k| k.map_or(f64::NAN, |k| k as u8 as f64 + 1.0)).collect())
                };
                o.push((x, &kelas));
                return Self::tulis_pembaruan(f, nama, o, &semua, &hari);
            }
            Self::tulis_pembaruan(f, nama, o, &semua, &hari)
        })
    }
    /// Mutu kriging (nsamp sampai ke) blok yang tidak diestimasi ulang diambil dari `.mdl` yang dibuka.
    pub(crate) fn isi_mutu_lama(&self, x: &mut [Atribut]) {
        let Some((d, f)) = self.buka.as_ref().and_then(|d| Some((d, d.berkas.as_ref()?))) else { return };
        for x in x {
            let Atribut::Angka(n, v) = x else { continue };
            let Some(u) = n.rsplit_once('_').filter(|(_, m)| ["nsamp", "nhole", "spasi", "kv", "sor", "ke"].contains(m)).map(|(u, _)| u) else { continue };
            let (Some(i), kena) = (f.bm.cari(n), d.kena.get(u)) else { continue };
            for (j, lama) in f.bm.angka(i).into_iter().enumerate() {
                // -99 = belum diestimasi di .mdl
                if !kena.is_some_and(|k| k[j]) && lama > -99.0 {
                    v[j] = lama;
                }
            }
        }
    }
    fn tulis_pembaruan<'a>(f: &Berkas, nama: &str, mut o: Vec<(Atribut<'a>, &'a [bool])>, semua: &'a [bool], hari: &'a str) -> Result<Vec<u8>, String> {
        let nomor = f.bm.cari(NOMOR).map_or(0.0, |i| f.bm.angka(i).into_iter().filter(|v| v.is_finite()).fold(0.0, f64::max)) + 1.0;
        o.push((Atribut::Teks(TANGGAL.into(), vec![hari; semua.len()]), semua));
        o.push((Atribut::Angka(NOMOR.into(), vec![nomor; semua.len()]), semua));
        f.bm.tulis(nama, &f.tambah, &o)
    }

    /// Sudah ada blok yang diestimasi ulang, jadi sebelum dan sesudah bisa dibandingkan.
    pub fn ada_banding(&self) -> bool {
        self.buka.as_ref().is_some_and(|d| d.kena.values().flatten().any(|k| *k))
    }
    /// Menjalankan `f` dengan keadaan lama dan baru tiap unsur: nama, persen, lama, baru.
    fn dengan_banding<R>(&mut self, f: impl FnOnce(&App, Vec<(&str, bool, Keadaan, Keadaan)>) -> R) -> R {
        self.dengan_lembar(|a, l, density| {
            let d = a.buka.as_ref().unwrap();
            let volume: Vec<f64> = a.b.isi.iter().map(|b| b.uk[0] * b.uk[1] * b.uk[2]).collect();
            // blok tanpa domain sekarang (di luar wireframe baru) tetap memakai domain lamanya
            let kini = |i: usize| a.tanda.blok[i].map(|t| a.tanda.nama[t as usize].as_str());
            let baru: Vec<&str> = (0..volume.len()).map(|i| kini(i).unwrap_or_else(|| d.domain.get(i).map_or("", |s| s))).collect();
            let punya = d.domain.iter().any(|t| !t.is_empty());
            let lama: Vec<&str> = (0..d.n).map(|i| if punya { d.domain[i].as_str() } else { baru[i] }).collect();
            let ton: Vec<f64> = (0..volume.len()).map(|i| {
                // di luar wireframe baru tidak ada domain untuk mencari density-nya
                let r = if density[i].is_finite() { density[i] } else { a.par.domain.get(baru[i]).map_or(nw_core::hitung::ParDomain::default().density, |p| p.density) };
                volume[i] * r
            }).collect();
            let o = l.iter().map(|l| {
                let kadar = d.kadar.get(l.unsur).cloned().unwrap_or(vec![None; d.n]);
                (l.unsur, l.persen, Keadaan { volume: volume[..d.n].to_vec(), ton: ton[..d.n].to_vec(), domain: lama.clone(), kelas: &d.kelas, kadar }, Keadaan { volume: volume.clone(), ton: ton.clone(), domain: baru.clone(), kelas: &a.golongan, kadar: l.kadar.clone() })
            }).collect();
            f(a, o)
        })
    }
    /// Perbandingan unsur yang dikerjakan pada satu cut-off, untuk layar.
    pub fn banding(&mut self, cutoff: f64) -> Vec<Banding> {
        self.dengan_banding(|_, l| l.first().map_or(vec![], |(_, _, a, b)| perbarui::banding(a, b, cutoff)))
    }
    pub fn csv_banding(&mut self) -> String {
        let mut catatan = vec![format!("Block model asal,{}", self.b.nama), format!("Tanggal estimasi,{}", hari_ini()), format!("Mode,{}", self.teks_mode())];
        let d = self.buka.as_ref().unwrap();
        for (u, k) in &d.kena {
            catatan.push(format!("Blok diestimasi {u},{}", k.iter().filter(|k| **k).count()));
        }
        catatan.push(format!("Blok ditambahkan,{}", d.tambahan()));
        catatan.push(format!("Blok di luar boundary dalam radius pass 1 dari komposit di dalamnya,{}", d.jangkau));
        catatan.push(format!("Variogram; top-cut; atau pencarian berubah,{}", match &self.par_acuan {
            None => "tidak diperiksa: berkas parameter lama belum dibuka".into(),
            Some(p) => { let b = self.par.beda(p); if b.is_empty() { "tidak".into() } else { b.join("; ") } }
        }));
        self.dengan_banding(|a, l| {
            let cut = |u: &str| if u == a.par.unsur { a.par.cutoff.as_slice() } else { a.par.lain.iter().find(|l| l.unsur == u).map_or(&a.par.cutoff[..], |l| &l.cutoff) };
            let l: Vec<_> = l.into_iter().map(|(u, p, x, y)| (u, p, cut(u), x, y)).collect();
            let w: Vec<(&str, f64)> = if a.par.dari_wireframe { a.padat.iter().map(|w| (w.nama.as_str(), w.volume)).collect() } else { vec![] };
            perbarui::laporan(&catatan, &l, &w)
        })
    }
    pub fn teks_mode(&self) -> &'static str {
        match (self.par.lingkup, self.par.cara) {
            _ if !self.memperbarui() && self.par.lingkup == Lingkup::Boundary => "Di dalam boundary: mulai dari nol",
            _ if !self.memperbarui() => "Seluruh AOI: mulai dari nol",
            (Lingkup::Kosong, _) | (Lingkup::Aoi, Cara::Kosong) => "Blok yang masih kosong",
            (Lingkup::Aoi, _) => "Seluruh AOI: estimasi ulang",
            (_, Cara::Kosong) => "Di dalam boundary: isi yang kosong",
            _ => "Di dalam boundary: estimasi ulang",
        }
    }
}
/// Tanggal komputer, mis. 2026-12-30.
#[cfg(target_arch = "wasm32")]
pub fn hari_ini() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}
#[cfg(windows)]
pub fn hari_ini() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(t: *mut [u16; 8]);
    }
    // SYSTEMTIME: tahun, bulan, hari dalam minggu, tanggal, jam, menit, detik, milidetik
    let mut t = [0u16; 8];
    // SAFETY: `t` seukuran SYSTEMTIME, dan fungsinya hanya mengisi `t`
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t[0], t[1], t[3])
}
#[cfg(not(any(windows, target_arch = "wasm32")))]
pub fn hari_ini() -> String {
    let hari = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // tanggal sipil dari jumlah hari sejak 1970 (UTC)
    let z = hari + 719_468;
    let (era, e) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let t = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
    let h = e - (365 * t + t / 4 - t / 100);
    let m = (5 * h + 2) / 153;
    let bulan = if m < 10 { m + 3 } else { m - 9 };
    format!("{:04}-{:02}-{:02}", t + era * 400 + (bulan <= 2) as i64, bulan, h - (153 * m + 2) / 5 + 1)
}
