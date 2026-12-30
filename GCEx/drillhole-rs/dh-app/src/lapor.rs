//! Reporting block model: setelan di panel kanan, hitungan di latar, hasil di tab Reporting, dan saringan "hanya blok terlapor".
use crate::bahasa::tr;
use crate::panel_model::{a, baris, deret, lebar, lipat, sub};
use crate::pandang::angka;
use crate::pemodelan::MintaModel;
use crate::{App, Kerja, tema};
use dh_core::kelas::{self, Ambang};
use dh_core::model::Model;
use dh_core::reporting::{self as rp, Asal, Atur, Banding, Batas, Domain, Gaya, Hasil, HasilPit, Kelompok, Metode, Progres, SgKosong, Sumber, Tabel};
use dh_core::spasial::Peran;
use dh_core::subblok::{self, SubMin};
use dh_core::{js, waktu};
use eframe::egui::{self, Rect, RichText, vec2};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Bagian {
    #[default]
    Atribut,
    Batas,
    Progres,
    Metode,
}
const BAGIAN: [(Bagian, &str, &str); 4] = [
    (Bagian::Atribut, "Atribut", "Kadar, cut-off, densitas, dan pengelompokan"),
    (Bagian::Batas, "Constraint", "Domain, permukaan, elevasi, poligon, dan filter"),
    (Bagian::Progres, "Pit", "Per desain pit, dan progres dari topografi ke topografi"),
    (Bagian::Metode, "Metode", "Tonase cara Surpac dibandingkan cara GC-Ex"),
];
/// Isian Per desain pit dan Progres topografi.
#[derive(Clone, PartialEq, Debug)]
pub struct AturProgres {
    pub topo_ke_topo: bool,
    pub topo: Option<Asal>,
    pub pit: Vec<Asal>,
    pub atas: Option<Asal>,
    pub bawah: Option<Asal>,
    pub semua: bool,
}
impl Default for AturProgres {
    fn default() -> Self {
        AturProgres { topo_ke_topo: false, topo: None, pit: vec![], atas: None, bawah: None, semua: true }
    }
}
/// Masukan satu hitungan; yang berbeda dari sekarang = hasilnya sudah usang.
#[derive(Clone)]
struct Masukan {
    m: Arc<Model>,
    atur: Atur,
    prog: Option<AturProgres>,
    sub: subblok::Isian,
    tanda: String,
}
impl PartialEq for Masukan {
    fn eq(&self, l: &Self) -> bool {
        Arc::ptr_eq(&self.m, &l.m) && self.atur == l.atur && self.prog == l.prog && self.sub == l.sub && self.tanda == l.tanda
    }
}
struct Jadi<T> {
    h: T,
    dari: Masukan,
    jam: i64,
}
enum Kabar {
    Hasil(Box<Hasil>),
    Metode(Box<Metode>),
    Pit(Box<HasilPit>),
}
pub struct Lapor {
    pub bagian: Bagian,
    /// block model yang setelannya sedang dipakai
    model: String,
    pub atur: Option<Atur>,
    pub prog: AturProgres,
    /// ambang klasifikasi yang sedang diisi
    ambang: Option<Ambang>,
    hasil: Option<Jadi<Hasil>>,
    metode: Option<Jadi<Metode>>,
    pit: Option<Jadi<HasilPit>>,
    /// blok yang masuk laporan terakhir, beserta block model dan nomornya
    topeng: Option<(Arc<Model>, Arc<Vec<bool>>, u64)>,
    /// 3D dan sayatan hanya menampilkan blok terlapor
    pub hanya: bool,
    ci: usize,
    sumber: Option<([u64; 3], Arc<Sumber>)>,
    jalan: Option<Masukan>,
    galat: Option<String>,
    tx: Sender<Result<Kabar, String>>,
    rx: Receiver<Result<Kabar, String>>,
}
impl Default for Lapor {
    fn default() -> Self {
        let (tx, rx) = channel();
        Lapor { bagian: Bagian::Atribut, model: String::new(), atur: None, prog: Default::default(), ambang: None, hasil: None, metode: None, pit: None, topeng: None, hanya: false, ci: 0, sumber: None, jalan: None, galat: None, tx, rx }
    }
}
impl Lapor {
    pub fn ket(&self) -> String {
        self.hasil.as_ref().map_or(String::new(), |h| format!("{} blok", a(h.h.n[0] as f64, 0)))
    }
    pub fn sibuk(&self) -> bool {
        self.jalan.is_some()
    }
    pub fn hasil(&self) -> Option<&Hasil> {
        self.hasil.as_ref().map(|h| &h.h)
    }
    fn topeng_untuk(&self, m: &Arc<Model>) -> Option<&(Arc<Model>, Arc<Vec<bool>>, u64)> {
        self.topeng.as_ref().filter(|t| self.hanya && Arc::ptr_eq(&t.0, m))
    }
    pub fn kunci_topeng(&self, m: &Arc<Model>) -> u64 {
        self.topeng_untuk(m).map_or(0, |t| t.2)
    }
    pub fn saring(&self, m: &Arc<Model>, mut l: Vec<usize>) -> Vec<usize> {
        if let Some(t) = self.topeng_untuk(m) {
            l.retain(|&i| t.1[i]);
        }
        l
    }
    /// Topografi atau desain pit baru diimpor dari panel ini: langsung dipakai sebagai batas.
    pub fn permukaan_masuk(&mut self, p: Peran) {
        if let Some(o) = self.atur.as_mut().filter(|o| o.batas == Batas::Tidak) {
            o.batas = if p == Peran::Topo { Batas::Topo } else { Batas::Pit };
        }
    }
    pub fn poligon_masuk(&mut self, i: usize) {
        if let Some(o) = &mut self.atur {
            o.poligon = format!("st:{i}:*");
        }
    }
    /// Permukaan ke-`i` dihapus dari proyek: pilihan yang memakainya ikut lepas, urutan sesudahnya bergeser.
    pub fn hapus_muka(&mut self, i: usize) {
        if let Some(o) = &mut self.atur {
            o.hapus_muka(i);
        }
        let geser = |a: Asal| match a {
            Asal::Muka(k) if k == i => None,
            Asal::Muka(k) if k > i => Some(Asal::Muka(k - 1)),
            a => Some(a),
        };
        let p = &mut self.prog;
        for a in [&mut p.topo, &mut p.atas, &mut p.bawah] {
            *a = a.take().and_then(geser);
        }
        p.pit = std::mem::take(&mut p.pit).into_iter().filter_map(geser).collect();
    }
}

/// Pilihan dari daftar (nilai, teks); `true` = berganti.
fn daftar<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, v: &mut T, l: &[(T, String)], kosong: &str, w: f32) -> bool {
    let t = l.iter().find(|x| x.0 == *v).map_or(kosong, |x| &x.1);
    let mut ubah = false;
    egui::ComboBox::from_id_salt(id).selected_text(tr(t)).width(w).truncate().show_ui(ui, |ui| {
        for (x, n) in l {
            ubah |= ui.selectable_value(v, x.clone(), tr(n)).changed();
        }
    });
    ubah
}
/// Laporan ini dikelompokkan menurut klasifikasi.
fn dari_kelas(h: &Hasil) -> bool {
    h.baris.iter().flat_map(|g| g.keys()).any(|g| matches!(g, rp::Grup::Kat(k) if kelas::NAMA[..3].contains(&k.as_str())))
}
fn penuh(ui: &egui::Ui) -> f32 {
    ui.available_width() - 8.0
}
fn nama_nama(l: &[&str]) -> Vec<(String, String)> {
    l.iter().map(|a| (a.to_string(), a.to_string())).collect()
}
/// Angka yang boleh kosong, disimpan sebagai teks seperti di HTML.
fn boleh_kosong(ui: &mut egui::Ui, id: &str, v: &mut String, petunjuk: &str) {
    let id = ui.make_persistent_id(id);
    let rapi = v.replace('.', ",");
    let mut isi: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| rapi.clone());
    let r = ui.add(egui::TextEdit::singleline(&mut isi).id(id.with("isi")).desired_width(84.0).hint_text(tr(petunjuk)));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, isi));
        return;
    }
    ui.data_mut(|d| d.remove_temp::<String>(id));
    if r.lost_focus() && isi != rapi {
        let n = js::number(&isi.trim().replace(',', "."));
        *v = if isi.trim().is_empty() || !n.is_finite() { String::new() } else { js::angka(n) };
    }
}
fn ket(ui: &mut egui::Ui, t: impl Into<String>) {
    ui.label(tema::redup(t).size(12.0));
}
fn awas(ui: &mut egui::Ui, t: impl Into<String>) {
    ui.label(RichText::new(tr(t.into())).size(12.0).color(tema::kuning()));
}
fn tabel(ui: &mut egui::Ui, id: &str, t: &Tabel, kiri: usize) {
    egui::ScrollArea::horizontal().id_salt(id).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([20.0, 4.0]).show(ui, |ui| {
            let sel = |ui: &mut egui::Ui, i: usize, x: RichText| {
                if i < kiri {
                    ui.add(egui::Label::new(tr(x)).extend());
                } else {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.add(egui::Label::new(tr(x)).extend()));
                }
            };
            for (i, k) in t.kepala.iter().enumerate() {
                sel(ui, i, tema::redup(k).size(11.5));
            }
            ui.end_row();
            for (g, b) in &t.isi {
                for (i, x) in b.iter().enumerate() {
                    let x = if x.starts_with('≥') { x.replace('.', ",") } else { x.clone() };
                    let x = if *g == Gaya::Jumlah { tema::tebal(x) } else { RichText::new(tr(x)) }.size(12.0);
                    sel(ui, i, if *g == Gaya::Samar { x.color(tema::abu()) } else { x });
                }
                ui.end_row();
            }
        });
    });
}

impl Kerja {
    fn isian_sub(&self) -> subblok::Isian {
        subblok::isian(&self.proyek.work["bxui"])
    }
    /// Permukaan, domain, dan poligon proyek; disusun ulang bila salah satunya berubah.
    fn sumber_lapor(&mut self) -> Arc<Sumber> {
        let k = [self.ubah, self.versi_muka, self.model.versi];
        if let Some(s) = self.lapor.sumber.as_ref().filter(|s| s.0 == k) {
            return s.1.clone();
        }
        let s = Arc::new(Sumber::baru(self.proyek.data.clone(), &self.proyek.work, &self.bor, &self.model.gm, &self.solid_jadi()));
        self.lapor.sumber = Some((k, s.clone()));
        s
    }
    /// Setelan milik satu block model; berganti nama = kembali ke bawaan.
    fn siapkan_lapor(&mut self) -> Option<(Arc<Model>, Arc<Sumber>)> {
        let m = self.bm.as_ref()?.m.clone();
        let s = self.sumber_lapor();
        if self.lapor.model != m.nama || self.lapor.atur.is_none() {
            let t = self.taksir.toko.as_ref();
            let hasil = t.map_or(Default::default(), |t| [t.final_(), t.est()]);
            let atur = Atur::bawaan(&m, &self.bor.unsur, hasil.each_ref().map(String::as_str), t.map(|t| t.sg), s.ada(Peran::Topo));
            let l = &mut self.lapor;
            (l.model, l.atur) = (m.nama.clone(), Some(atur));
            (l.hasil, l.metode, l.pit, l.topeng, l.jalan, l.galat) = Default::default();
            (l.prog, l.hanya, l.ci, l.ambang) = Default::default();
        }
        let l = &mut self.lapor;
        // atribut yang sudah tidak ada, misalnya hasil estimasi yang dihapus
        let o = l.atur.as_mut().unwrap();
        o.atribut.retain(|a| m.num.contains_key(a));
        if !m.num.contains_key(&o.kadar) {
            o.kadar = m.num.keys().next().cloned().unwrap_or_default();
        }
        if !s.poligon.iter().any(|p| p.id == o.poligon) {
            o.poligon.clear();
        }
        let p = &mut l.prog;
        let ada = s.daftar(Peran::Topo, false);
        for a in [&mut p.topo, &mut p.atas, &mut p.bawah] {
            *a = a.take().filter(|a| ada.contains(a));
        }
        p.pit.retain(|a| ada.contains(a));
        let topo: Vec<_> = ada.iter().filter(|a| matches!(a, Asal::Versi(Peran::Topo, _))).cloned().collect();
        p.topo = p.topo.take().or(topo.first().cloned());
        p.atas = p.atas.take().or(topo.first().cloned());
        p.bawah = p.bawah.take().or(topo.get(1).cloned());
        Some((m, s))
    }
    fn masukan(&self, m: &Arc<Model>, s: &Sumber, prog: bool) -> Masukan {
        let atur = self.lapor.atur.clone().unwrap();
        let mut tanda: String = s.daftar(Peran::Topo, false).iter().map(|a| s.label(a) + "|").collect();
        s.muka.iter().for_each(|w| tanda += &format!("{}|", w.1.m.t.len()));
        if matches!(atur.domain, Domain::Solid(_)) || atur.grup == Kelompok::Domain {
            s.domain.iter().for_each(|d| tanda += &format!("{}{:?}|", d.nama, d.mesh.iter().map(Arc::as_ptr).collect::<Vec<_>>()));
        }
        Masukan { m: m.clone(), atur, prog: prog.then(|| self.lapor.prog.clone()), sub: self.isian_sub(), tanda }
    }
    /// Hitung bagian yang sedang dibuka: laporan, per pit / progres, atau kedua metode.
    pub fn hitung_lapor(&mut self, ctx: &egui::Context) {
        let Some((m, s)) = self.siapkan_lapor() else { return };
        if self.lapor.sibuk() {
            return;
        }
        let b = self.lapor.bagian;
        let x = self.masukan(&m, &s, b == Bagian::Progres);
        self.lapor.jalan = Some(x.clone());
        self.lapor.galat = None;
        self.tab = crate::Tab::Lapor;
        let (tx, ctx) = (self.lapor.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match (b, x.prog) {
                (Bagian::Metode, _) => rp::metode(&m, x.sub, &x.atur, &s).map(|h| Kabar::Metode(Box::new(h))),
                (_, Some(p)) => {
                    let g = if p.topo_ke_topo { Progres::Topo { atas: p.atas, bawah: p.bawah, semua: p.semua } } else { Progres::Pit { topo: p.topo, pit: p.pit } };
                    rp::progres(&m, x.sub, &x.atur, &s, &g).map(|h| Kabar::Pit(Box::new(h)))
                }
                _ => rp::hitung(&m, x.sub, &x.atur, &s, None).map(|h| Kabar::Hasil(Box::new(h))),
            }));
            let _ = tx.send(r.unwrap_or(Err("Tidak bisa dihitung karena galat di aplikasi.".into())));
            ctx.request_repaint();
        });
    }
    pub fn detak_lapor(&mut self) -> Option<String> {
        let r = self.lapor.rx.try_recv().ok()?;
        // project atau block model berganti selama menghitung: balasannya dibuang
        let dari = self.lapor.jalan.take()?;
        let jam = waktu::sekarang();
        let l = &mut self.lapor;
        let t = match r {
            Err(e) => {
                l.galat = Some(e);
                return None;
            }
            Ok(Kabar::Hasil(mut h)) => {
                l.ci = l.ci.min(h.cut.len().saturating_sub(1));
                let v = l.topeng.as_ref().map_or(1, |t| t.2 + 1);
                l.topeng = Some((dari.m.clone(), Arc::new(std::mem::take(&mut h.topeng)), v));
                let t = format!("Reporting selesai: {} dari {} blok memenuhi constraint", a(h.n[0] as f64, 0), a(h.n[1] as f64, 0));
                l.hasil = Some(Jadi { h: *h, dari, jam });
                t
            }
            Ok(Kabar::Metode(h)) => {
                l.metode = Some(Jadi { h: *h, dari, jam });
                "Tonase kedua metode selesai dihitung".into()
            }
            Ok(Kabar::Pit(h)) => {
                l.ci = l.ci.min(h.baris[0].1.cut.len().saturating_sub(1));
                let t = if h.topo.is_some() { format!("Reporting per pit selesai: {} pit", h.baris.len()) } else { "Progres topografi selesai dihitung".into() };
                l.pit = Some(Jadi { h: *h, dari, jam });
                t
            }
        };
        Some(t)
    }
    pub fn berkas_lapor(&self, j: u8) -> Vec<(String, String)> {
        let (l, tgl) = (&self.lapor, waktu::tanggal(waktu::sekarang()));
        match j {
            0 => l.hasil.as_ref().map(|h| h.h.csv(&waktu::id(h.jam), &tgl)),
            1 => l.metode.as_ref().map(|h| h.h.csv(&waktu::id(h.jam))),
            _ => l.pit.as_ref().map(|h| h.h.csv(l.ci, &waktu::id(h.jam), &tgl)),
        }.into_iter().collect()
    }

    // ---------- panel kanan ----------
    pub fn ui_lapor(&mut self, ui: &mut egui::Ui) -> Option<MintaModel> {
        ui.label(tema::tebal("Reporting block model").size(15.0));
        let Some((m, s)) = self.siapkan_lapor() else {
            ui.label(tema::redup("Belum ada block model. Import di node Block Model, atau buat dari Model Estimation."));
            return None;
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.spacing_mut().button_padding.x = 8.0;
            for (b, t, k) in BAGIAN {
                if ui.add(tema::sakelar(t, self.lapor.bagian == b)).on_hover_text(tr(k)).clicked() {
                    self.lapor.bagian = b;
                }
            }
        });
        let mut minta = None;
        match self.lapor.bagian {
            Bagian::Atribut => self.ui_lapor_atribut(ui, &m),
            Bagian::Batas => self.ui_lapor_batas(ui, &m, &s, &mut minta),
            Bagian::Progres => self.ui_lapor_progres(ui, &s, &mut minta),
            Bagian::Metode => self.ui_lapor_metode(ui, &m),
        }
        ui.add_space(8.0);
        let t = match self.lapor.bagian {
            Bagian::Progres if self.lapor.prog.topo_ke_topo => "Hitung progres",
            Bagian::Progres => "Hitung per pit",
            Bagian::Metode => "Hitung kedua metode",
            _ => "Hitung reporting",
        };
        if ui.add_enabled_ui(!self.lapor.sibuk(), |ui| lebar(ui, tema::utama(t)).clicked()).inner {
            self.hitung_lapor(&ui.ctx().clone());
        }
        if self.lapor.bagian == Bagian::Batas || self.lapor.bagian == Bagian::Atribut {
            self.ui_hanya(ui);
        }
        if self.lapor.bagian == Bagian::Atribut {
            self.ui_kelas(ui, &m);
        }
        minta
    }
    fn ui_kelas(&mut self, ui: &mut egui::Ui, m: &Model) {
        ui.add_space(6.0);
        ui.separator();
        let mut hitung = false;
        lipat(ui, "Klasifikasi keyakinan", self.taksir.kelas.is_some(), |ui| {
            if !m.num.contains_key("est_pass") {
                ket(ui, "Block model ini belum punya hasil estimasi. Jalankan Model Estimation dulu.");
                return;
            }
            let o = self.lapor.ambang.get_or_insert_with(|| self.taksir.kelas.unwrap_or_default());
            ket(ui, "Usulan kelas dari hasil estimasi. Blok di luar semua solid tidak diberi kelas.");
            baris(ui, "Ukuran keyakinan", |ui| { daftar(ui, "lp-kls", &mut o.ke, &[(false, "Slope of regression".into()), (true, "Kriging efficiency".into())], "", 150.0); });
            for (s, n) in o.s.iter_mut().zip(kelas::NAMA) {
                sub(ui, n);
                baris(ui, "Pass maksimum", |ui| { angka(ui, &mut s.pass, 1.0..=5.0, 0, "", "", "Pass pencarian terjauh yang masih diterima"); });
                baris(ui, "Komposit minimum", |ui| { angka(ui, &mut s.komposit, 0.0..=99.0, 0, "", "", "Komposit yang dipakai mengestimasi satu blok"); });
                baris(ui, if o.ke { "KE minimum" } else { "SOR minimum" }, |ui| { angka(ui, &mut s.ukuran, -1.0..=1.0, 2, "", "", "Ukuran keyakinan yang dipilih di atas"); });
                baris(ui, "Lubang bor minimum", |ui| { angka(ui, &mut s.lubang, 0.0..=50.0, 0, "", "", "Lubang berbeda yang kompositnya dipakai blok itu"); });
                baris(ui, "Spasi bor maksimum", |ui| { angka(ui, &mut s.spasi, 1.0..=1000.0, 0, "", " m", "Jarak rata-rata tiap lubang ke lubang terdekat di sekitar blok"); });
            }
            ket(ui, "Inferred: blok terestimasi lainnya.");
            let k = kelas::kurang(m, o.ke);
            if !k.is_empty() {
                awas(ui, format!("Atribut {} tidak ada, jadi syaratnya diabaikan.", k.join(" ")));
            }
            hitung = lebar(ui, tema::utama("Hitung klasifikasi")).on_hover_text(tr("Hasilnya menjadi atribut kategori klasifikasi, dan dipakai sebagai pengelompokan laporan")).clicked();
            if let Some(k) = self.taksir.kelas.and(m.kat.get(kelas::ATRIBUT)) {
                k.kamus.iter().zip(&k.jumlah).filter(|x| *x.1 > 0).for_each(|(n, j)| baris(ui, n, |ui| { ui.label(tema::mono(format!("{} blok", a(*j as f64, 0)))); }));
            }
            awas(ui, "Ini usulan geostatistik, bukan keputusan klasifikasi. Penetapan kelas tetap wewenang Competent Person (KCMI, JORC), yang juga menimbang kemenerusan geologi, QA/QC, densitas, dan kelayakan tambang.");
        });
        if hitung && let Some(o) = self.lapor.ambang {
            self.pasang_kelas(o);
            let r = self.lapor.atur.as_mut().unwrap();
            (r.grup, r.kat_attr) = (Kelompok::Kategori, kelas::ATRIBUT.into());
            self.hitung_lapor(&ui.ctx().clone());
        }
    }
    fn ui_hanya(&mut self, ui: &mut egui::Ui) {
        let ada = self.lapor.topeng.as_ref().is_some_and(|t| self.bm.as_ref().is_some_and(|b| Arc::ptr_eq(&t.0, &b.m)));
        if !ada {
            self.lapor.hanya = false;
        }
        let r = ui.add_enabled(ada, egui::Checkbox::new(&mut self.lapor.hanya, tr("Tampilkan hanya blok terlapor")));
        if r.on_hover_text(tr("Di 3D, Level plan, dan Penampang")).on_disabled_hover_text(tr("Hitung reporting dulu")).changed() && self.lapor.hanya {
            self.taksir.lihat_uji = false;
            if let Some(b) = &mut self.bm {
                (b.tampak, b.mulai) = (true, 0);
            }
        }
    }
    fn ui_lapor_atribut(&mut self, ui: &mut egui::Ui, m: &Model) {
        let o = self.lapor.atur.as_mut().unwrap();
        sub(ui, "Atribut yang dilaporkan");
        for k in m.num.keys() {
            let mut on = o.atribut.contains(k);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, tr(k)).changed() {
                    o.centang(k, on);
                }
                if on {
                    let mut u = o.satuan_dari(k).to_string();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if daftar(ui, &format!("sat-{k}"), &mut u, &nama_nama(&["g/t", "ppm", "%"]), "", 60.0) {
                            o.satuan.insert(k.clone(), u);
                        }
                    });
                }
            });
        }
        ket(ui, "Logam: g/t dan ppm menjadi gram, % menjadi ton.");
        let num: Vec<_> = m.num.keys().map(|k| (k.clone(), k.clone())).collect();
        sub(ui, "Cut-off");
        baris(ui, "Atribut", |ui| { daftar(ui, "lp-kadar", &mut o.kadar, &num, "", 150.0); });
        crate::panel_model::baris(ui, "Batas", |ui| {
            let id = ui.make_persistent_id("lp-cut");
            let rapi = dh_core::oregeo::daftar_angka(&o.cutoff).iter().map(|v| js::angka(*v).replace('.', ",")).collect::<Vec<_>>().join("; ");
            let mut isi: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| rapi.clone());
            let r = ui.add(egui::TextEdit::singleline(&mut isi).desired_width(158.0)).on_hover_text(tr("Dipisah titik koma, contoh: 0; 0,5; 1"));
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, isi));
            } else {
                ui.data_mut(|d| d.remove_temp::<String>(id));
                if r.lost_focus() && isi != rapi {
                    o.cutoff = dh_core::oregeo::daftar_angka(&(isi + ";")).iter().map(|v| js::angka(*v)).collect::<Vec<_>>().join(", ");
                }
            }
        });
        sub(ui, "Densitas");
        baris(ui, "Sumber", |ui| { daftar(ui, "lp-sg", &mut o.sg_atribut, &[(false, "SG tetap".into()), (true, "Dari atribut".into())], "", 150.0); });
        let mut tetap = !o.sg_atribut;
        if o.sg_atribut {
            baris(ui, "Atribut", |ui| { daftar(ui, "lp-sga", &mut o.sg_attr, &num, "", 150.0); });
            let d = o.sg_mdl(m).map_or(String::new(), |d| format!(" = {}", js::angka(d).replace('.', ",")));
            baris(ui, "Blok tanpa SG", |ui| { daftar(ui, "lp-sgk", &mut o.sg_kos, &[(SgKosong::Mdl, format!("Nilai bawaan di .mdl{d}")), (SgKosong::Nol, "Anggap 0".into()), (SgKosong::Tetap, "SG tetap".into())], "", 150.0); });
            tetap = o.sg_kos == SgKosong::Tetap;
            if o.sg_kos == SgKosong::Mdl {
                ket(ui, "Sama dengan Surpac. Tanpa nilai bawaan di .mdl, tonasenya 0.");
            }
        }
        if tetap {
            baris(ui, "SG", |ui| { angka(ui, &mut o.sg, 0.1..=10.0, 2, "", " t/m³", "Berat jenis"); });
        }
        sub(ui, "Pengelompokan");
        let mut l = vec![(Kelompok::Tanpa, "Tanpa grup".to_string()), (Kelompok::Bench, "Per bench".into()), (Kelompok::Domain, "Per domain estimasi".into())];
        if !m.kat.is_empty() {
            l.push((Kelompok::Kategori, "Per atribut kategori".into()));
        }
        let w = penuh(ui);
        daftar(ui, "lp-grup", &mut o.grup, &l, "", w);
        match o.grup {
            Kelompok::Bench => baris(ui, "Tinggi bench", |ui| { angka(ui, &mut o.tinggi, 0.5..=1000.0, 1, "", " m", "Batas bench adalah kelipatan tinggi ini"); }),
            Kelompok::Kategori => baris(ui, "Kategori", |ui| {
                let l: Vec<_> = m.kat.keys().map(|k| (k.clone(), k.clone())).collect();
                daftar(ui, "lp-kat", &mut o.kat_attr, &l, "", 150.0);
            }),
            _ => {}
        }
    }
    fn ui_lapor_batas(&mut self, ui: &mut egui::Ui, m: &Model, s: &Sumber, minta: &mut Option<MintaModel>) {
        let o = self.lapor.atur.as_mut().unwrap();
        sub(ui, "Domain");
        let mut l = vec![(Domain::Semua, "Semua blok".to_string())];
        l.extend(s.domain.iter().filter(|d| !d.mesh.is_empty()).map(|d| (Domain::Solid(d.id.clone()), format!("Di dalam solid {}", d.nama))));
        l.extend(m.kat.keys().map(|k| (Domain::Kategori(k.clone()), format!("Menurut {k}"))));
        l.extend(s.muka.iter().filter(|w| !w.1.permukaan).map(|(i, w)| (Domain::Wireframe(*i), format!("Di dalam {}", w.m.nama))));
        let w = penuh(ui);
        if daftar(ui, "lp-dom", &mut o.domain, &l, "(tidak ada lagi)", w) {
            o.kat_mati.clear();
        }
        if let Domain::Kategori(k) = &o.domain
            && let Some(c) = m.kat.get(k)
        {
            let mut n = vec![0usize; c.kamus.len()];
            c.kode.iter().for_each(|&k| if let Some(n) = n.get_mut(k as usize) { *n += 1 });
            egui::ScrollArea::vertical().id_salt("lp-kode").max_height(170.0).show_rows(ui, 22.0, c.kamus.len(), |ui, r| {
                for i in r {
                    let d = &c.kamus[i];
                    let mut on = !o.kat_mati.contains(d);
                    if ui.checkbox(&mut on, tr(format!("{} ({})", if d.is_empty() { "(kosong)" } else { d }, a(n[i] as f64, 0)))).changed() {
                        if on { o.kat_mati.retain(|x| x != d) } else { o.kat_mati.push(d.clone()) }
                    }
                }
            });
        }
        sub(ui, "Permukaan");
        daftar(ui, "lp-muka", &mut o.batas, &[(Batas::Tidak, "Tanpa batas permukaan".into()), (Batas::Topo, "Di bawah topografi (sisa)".into()), (Batas::Pit, "Di antara topografi dan desain pit".into())], "", w);
        let mut garis = vec![];
        for (p, n, pakai) in [(Peran::Topo, "topografi", o.batas != Batas::Tidak), (Peran::Pit, "desain pit", o.batas == Batas::Pit)] {
            if !pakai {
                continue;
            }
            if !s.ada(p) {
                awas(ui, format!("Belum ada {n}. Import dulu di bawah ini."));
            } else {
                ket(ui, format!("Dipakai: {}", s.nama(&Asal::Aktif(p))));
                if s.bukan_dtm(p) {
                    garis.push(n);
                }
            }
        }
        if !garis.is_empty() {
            awas(ui, format!("{} berupa garis atau titik, jadi segitiganya disusun di sini. Untuk angka yang sama persis dengan Surpac, import DTM-nya.", garis.join(" dan ").replacen(['t', 'd'], if garis[0].starts_with('t') { "T" } else { "D" }, 1)));
        }
        if let Some(i) = deret(ui, &[("Import topografi…", "Menjadi versi yang dipakai di Data Spasial"), ("Import desain pit…", "Menjadi versi yang dipakai di Data Spasial")]) {
            *minta = Some(MintaModel::ImporLapangan([Peran::Topo, Peran::Pit][i]));
        }
        sub(ui, "Batas DTM tambahan");
        let dtm: Vec<_> = s.daftar(Peran::Topo, true).into_iter().map(|a| { let n = s.label(&a); (a, n) }).collect();
        let mut hapus = None;
        for (i, (k, atas)) in o.dtm.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                daftar(ui, &format!("lp-dx{i}"), k, &dtm, "(tidak ada lagi)", w - 118.0);
                daftar(ui, &format!("lp-dy{i}"), atas, &[(false, "di bawah".into()), (true, "di atas".into())], "", 66.0);
                if ui.small_button("×").on_hover_text(tr("Hapus batas ini")).clicked() {
                    hapus = Some(i);
                }
            });
        }
        if let Some(i) = hapus {
            o.dtm.remove(i);
        }
        if ui.add_enabled(!dtm.is_empty(), egui::Button::new(tr("Tambah batas DTM"))).on_hover_text(tr("Misalnya di bawah batas oksidasi, atau di atas survei akhir bulan")).on_disabled_hover_text(tr("Belum ada DTM atau wireframe di proyek")).clicked() {
            o.dtm.push((dtm[0].0.clone(), false));
        }
        if o.batas != Batas::Tidak || !o.dtm.is_empty() {
            sub(ui, "Blok yang terpotong permukaan");
            daftar(ui, "lp-prop", &mut o.proporsi, &[(false, "Menurut titik pusat, cara Surpac".into()), (true, "Menurut proporsi volume, cara GC-Ex".into())], "", w);
            if o.proporsi {
                baris(ui, "Ketelitian", |ui| { daftar(ui, "lp-kol", &mut o.kolom, &[2, 4, 6, 8].map(|n| (n, format!("{n} × {n} kolom"))), "", 120.0); });
                awas(ui, "Angkanya tidak sama dengan laporan Surpac. Untuk audit, pakai cara Surpac.");
            }
        }
        sub(ui, "Elevasi");
        ui.horizontal(|ui| {
            ui.label(tr("RL"));
            boleh_kosong(ui, "lp-z0", &mut o.z0, "terbawah");
            ui.label(tr("sampai"));
            boleh_kosong(ui, "lp-z1", &mut o.z1, "teratas");
        });
        sub(ui, "Poligon area");
        let mut l = vec![(String::new(), "Tanpa poligon".to_string())];
        l.extend(s.poligon.iter().map(|p| (p.id.clone(), p.label.clone())));
        daftar(ui, "lp-poli", &mut o.poligon, &l, "", w);
        if !o.poligon.is_empty() {
            daftar(ui, "lp-pl", &mut o.poli_luar, &[(false, "Blok di dalamnya".into()), (true, "Blok di luarnya".into())], "", w);
        }
        let tali = o.poligon.strip_prefix("st:").and_then(|p| p.split(':').next()?.parse::<usize>().ok());
        ui.horizontal(|ui| {
            if ui.button(tr("Import string…")).on_hover_text(tr("STR atau DXF. Tiap garis dianggap tertutup.")).clicked() {
                *minta = Some(MintaModel::ImporTali);
            }
            if let Some(i) = tali
                && ui.button(tr("Hapus string")).on_hover_text(tr("Hapus berkas string ini dari proyek")).clicked()
            {
                dh_core::rujukan::hapus_tali(Arc::make_mut(&mut self.proyek.work), i);
                o.poligon.clear();
                self.ubah += 1;
            }
        });
        sub(ui, "Filter atribut");
        ui.horizontal(|ui| {
            let mut l = vec![(String::new(), "Tanpa filter".to_string())];
            l.extend(m.num.keys().map(|k| (k.clone(), k.clone())));
            daftar(ui, "lp-fa", &mut o.f_attr, &l, "", 110.0);
            if !o.f_attr.is_empty() {
                daftar(ui, "lp-fo", &mut o.f_op, &[(Banding::Ge, "≥".into()), (Banding::Le, "≤".into()), (Banding::Eq, "=".into())], "", 36.0);
                boleh_kosong(ui, "lp-fv", &mut o.f_nilai, "nilai");
            }
        });
    }
    fn ui_lapor_progres(&mut self, ui: &mut egui::Ui, s: &Sumber, minta: &mut Option<MintaModel>) {
        let p = &mut self.lapor.prog;
        let w = penuh(ui);
        let nama = |d: Peran| s.daftar(d, false).into_iter().map(|a| { let n = s.label(&a); (Some(a), n) }).collect::<Vec<_>>();
        ui.add_space(4.0);
        ui.radio_value(&mut p.topo_ke_topo, false, tr("Per desain pit"));
        ui.radio_value(&mut p.topo_ke_topo, true, tr("Progres topografi ke topografi"));
        if p.topo_ke_topo {
            for (id, t, v) in [("lp-ta", "Topografi awal", &mut p.atas), ("lp-tb", "Topografi akhir", &mut p.bawah)] {
                sub(ui, t);
                daftar(ui, id, v, &nama(Peran::Topo), "(belum ada)", w);
            }
            ket(ui, "Yang dilaporkan: blok di bawah topografi awal dan di atas topografi akhir, yaitu material yang sudah tergali.");
            ui.checkbox(&mut p.semua, tr("Laporkan semua atribut kadar"));
        } else {
            sub(ui, "Topografi");
            daftar(ui, "lp-tp", &mut p.topo, &nama(Peran::Topo), "(belum ada)", w);
            sub(ui, "Desain pit");
            for (k, n) in nama(Peran::Pit) {
                let k = k.unwrap();
                let urut = p.pit.iter().position(|x| *x == k);
                let mut on = urut.is_some();
                if ui.checkbox(&mut on, tr(format!("{}{n}", urut.map_or(String::new(), |i| format!("{}. ", i + 1))))).changed() {
                    if on { p.pit.push(k) } else { p.pit.retain(|x| *x != k) }
                }
            }
            ket(ui, "Centang dari pit terkecil ke terbesar. Baris tambahan hanya bermakna untuk pit yang bersarang.");
        }
        if let Some(i) = deret(ui, &[("Import topografi…", "Tersimpan sebagai versi baru di Data Spasial"), ("Import desain pit…", "Tersimpan sebagai versi baru di Data Spasial")]) {
            *minta = Some(MintaModel::ImporLapangan([Peran::Topo, Peran::Pit][i]));
        }
        ket(ui, "Atribut, cut-off, domain, poligon, dan densitas mengikuti bagian Atribut dan Constraint.");
    }
    fn ui_lapor_metode(&mut self, ui: &mut egui::Ui, m: &Model) {
        let o = self.lapor.atur.as_ref().unwrap();
        ui.add_space(4.0);
        ket(ui, "Laporan yang sama dihitung dua kali. Cara Surpac menghitung blok utuh menurut titik pusatnya. Cara GC-Ex menimbang blok di perbatasan dengan bagian volumenya yang di dalam.");
        let permukaan = o.batas != Batas::Tidak || !o.dtm.is_empty();
        if let Some(a) = rp::attr_frac(m) {
            ket(ui, format!("Perbatasan solid memakai atribut {a}."));
        } else if !permukaan {
            awas(ui, "Block model ini tidak punya atribut proporsi dan tidak ada batas permukaan di Constraint, jadi kedua angkanya akan sama.");
        }
    }
    /// Isian sub-blok minimum di panel Block Model (`rpSubUi`).
    pub fn ui_sub_blok(&mut self, ui: &mut egui::Ui) {
        let Some(m) = self.bm.as_ref().map(|b| b.m.clone()) else { return };
        let mut i = self.isian_sub();
        let s = SubMin::dari(&m, i);
        let mut ubah = false;
        lipat(ui, "Sub-blok minimum untuk Reporting", false, |ui| {
            for (k, n) in ["X", "Y", "Z"].into_iter().enumerate() {
                baris(ui, n, |ui| {
                    let mut v = i[k].unwrap_or(s.oto[k]);
                    if angka(ui, &mut v, 0.01..=1000.0, 2, "", " m", "Blok induk dipecah ke ukuran ini sebelum dinilai terhadap batas") {
                        i[k] = Some(v).filter(|v| (v - s.oto[k]).abs() > 1e-9);
                        ubah = true;
                    }
                });
            }
            ket(ui, s.teks());
            if let Some(t) = s.awas() {
                awas(ui, t);
            }
            if let Some(b) = s.berkas
                && ui.button(tr("Pakai blok terkecil di berkas")).clicked()
            {
                (i, ubah) = (b.map(Some), true);
            }
            if i.iter().any(Option::is_some) && ui.button(tr("Kembali ke ukuran otomatis")).clicked() {
                (i, ubah) = ([None; 3], true);
            }
        });
        if ubah {
            subblok::setel(Arc::make_mut(&mut self.proyek.work), &m, i);
            self.ubah += 1;
        }
    }
}

impl App {
    /// Hasil bagian yang sedang dibuka di panel kanan.
    pub fn ui_lapor_tab(&mut self, ui: &mut egui::Ui, l: Rect) {
        ui.painter_at(l).rect_filled(l, 0.0, tema::dasar());
        let Some(k) = &mut self.kerja else { return };
        let mut csv = None;
        let Some((m, s)) = k.siapkan_lapor() else {
            return crate::grafik::kosong(ui, l, "Belum ada block model. Import di node Block Model, atau buat dari Model Estimation.");
        };
        let b = k.lapor.bagian;
        let kini = k.masukan(&m, &s, b == Bagian::Progres);
        let lp = &mut k.lapor;
        let jalan = lp.sibuk();
        ui.scope_builder(egui::UiBuilder::new().max_rect(l.shrink2(vec2(16.0, 10.0))), |ui| {
            if jalan {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Menghitung…"));
                });
            }
            if let Some(e) = &lp.galat {
                ui.colored_label(tema::kuning(), tr(e));
            }
            let mut ci = lp.ci;
            let kepala = |ui: &mut egui::Ui, judul: String, jam: i64, dari: &Masukan, csv: &mut Option<u8>, j: u8| {
                ui.horizontal(|ui| {
                    ui.label(tema::tebal(judul).size(15.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Export CSV…")).clicked() {
                            *csv = Some(j);
                        }
                        ui.label(tema::redup(waktu::id(jam)).size(11.5));
                    });
                });
                if *dari != kini {
                    awas(ui, "Setelan atau datanya sudah berubah sejak hasil ini. Hitung lagi untuk memperbaruinya.");
                }
            };
            let pilih_ci = |ui: &mut egui::Ui, h: &Hasil, ci: &mut usize| {
                if h.cut.len() > 1 {
                    ui.horizontal(|ui| {
                        ui.label(tr(format!("Cut-off {}", h.kadar)));
                        let l: Vec<_> = h.cut.iter().enumerate().map(|(i, c)| (i, format!("≥ {}", js::angka(*c).replace('.', ",")))).collect();
                        daftar(ui, "lp-ci", ci, &l, "", 80.0);
                    });
                }
            };
            egui::ScrollArea::vertical().id_salt("lp-hasil").auto_shrink(false).show(ui, |ui| match b {
                Bagian::Atribut | Bagian::Batas => {
                    let Some(Jadi { h, dari, jam }) = &lp.hasil else {
                        if !jalan {
                            ui.label(tema::redup("Belum ada hasil. Pilih atribut dan constraint di panel kanan, lalu klik Hitung reporting."));
                        }
                        return;
                    };
                    kepala(ui, format!("{} dari {} blok memenuhi constraint", a(h.n[0] as f64, 0), a(h.n[1] as f64, 0)), *jam, dari, &mut csv, 0);
                    ket(ui, h.deskripsi());
                    if h.keluar.iter().any(|n| *n > 0) {
                        ket(ui, format!("Dikeluarkan: {}", h.dikeluarkan()));
                    }
                    if let Some(t) = h.cara() {
                        ket(ui, t);
                    }
                    if let Some(t) = h.sub.and_then(|s| s.awas()) {
                        awas(ui, t);
                    }
                    sub(ui, "Tonase dan kadar per cut-off");
                    tabel(ui, "lp-t", &h.tabel_cutoff(), 1);
                    if h.cut.len() > 1 {
                        ui.add_space(6.0);
                        crate::grafik::grade_tonase(ui, h, false);
                    }
                    if h.grup != Kelompok::Tanpa {
                        sub(ui, match h.grup { Kelompok::Bench => "Per bench", Kelompok::Domain => "Per domain", _ => "Per kategori" });
                        pilih_ci(ui, h, &mut ci);
                        tabel(ui, "lp-g", &h.tabel_grup(ci), 1);
                        if h.cut.len() > 1 && h.grup == Kelompok::Kategori && dari_kelas(h) {
                            sub(ui, "Tonase dan kadar per kelas keyakinan");
                            crate::grafik::grade_tonase(ui, h, true);
                        }
                    }
                }
                Bagian::Progres => {
                    let Some(Jadi { h, dari, jam }) = &lp.pit else {
                        if !jalan {
                            ui.label(tema::redup("Belum ada hasil. Pilih permukaannya di panel kanan, lalu klik tombol Hitung."));
                        }
                        return;
                    };
                    let r = &h.baris[0].1;
                    kepala(ui, if h.topo.is_some() { "Tonase dan kadar per desain pit".into() } else { "Progres topografi ke topografi".into() }, *jam, dari, &mut csv, 2);
                    ket(ui, h.keterangan());
                    ket(ui, r.deskripsi());
                    pilih_ci(ui, r, &mut ci);
                    tabel(ui, "lp-p", &h.tabel(ci), 1);
                    if let Some(t) = h.tabel_grup(ci) {
                        sub(ui, if r.grup == Kelompok::Bench { "Per bench" } else { "Per kelompok" });
                        tabel(ui, "lp-pg", &t, 1);
                    }
                }
                Bagian::Metode => {
                    let Some(Jadi { h, dari, jam }) = &lp.metode else {
                        if !jalan {
                            ui.label(tema::redup("Belum ada hasil. Klik Hitung kedua metode di panel kanan."));
                        }
                        return;
                    };
                    kepala(ui, "Tonase cara Surpac dan cara GC-Ex".into(), *jam, dari, &mut csv, 1);
                    ket(ui, h.surpac.deskripsi());
                    if let Some(p) = h.gcex.as_ref().filter(|_| h.ada_batas) {
                        ket(ui, format!("{} blok di batas permukaan dihitung sebagian. Blok yang pusatnya di luar batas tetapi sebagian volumenya di dalam ikut terhitung, jadi jumlah bloknya bisa bertambah.", a(p.sebagian as f64, 0)));
                    }
                    if let Some(r) = &h.rinci {
                        let n = |v: usize| a(v as f64, 0);
                        ket(ui, format!("Menurut {}: {} blok seluruhnya di dalam solid, {} di perbatasan, {} di luar.", r.attr, n(r.penuh), n(r.tepi), n(r.nol)));
                    }
                    tabel(ui, "lp-m", &h.tabel(), 2);
                }
            });
            lp.ci = ci;
        });
        if let Some(j) = csv {
            self.layani(MintaModel::Lapor(j), &ui.ctx().clone());
        }
    }
}
