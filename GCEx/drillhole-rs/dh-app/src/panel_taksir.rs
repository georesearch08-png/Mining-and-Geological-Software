//! Panel kanan Geostatistik dan Model Estimation, isian kerangka blok, dan jendela salin parameter serta skenario.
use crate::bahasa::tr;
use crate::pandang::angka;
use crate::panel::{fakta, node};
use crate::panel_model::{a, baris, deret, kotak_warna, lebar, lipat, sub};
use crate::pemodelan::{MintaModel, num};
use crate::taksir::{Dialog, KOMPOSIT, LAPORAN, PARAMETER, TAHAP, VALIDASI, VARIOGRAM};
use crate::{App, Kerja, Tab, tema};
use dh_core::domain::Domain;
use dh_core::estimasi::{self, Aoi, Par, Salin};
use dh_core::geostat::{self, Saran, Trans};
use dh_core::krige::{PASS_BAWAAN, Pass};
use dh_core::spasial::{self, Peran};
use dh_core::{js, waktu};
use eframe::egui;
use serde_json::{Value, json};
use std::ops::RangeInclusive;

/// Isian yang punya nilai otomatis; `pakai` = yang sedang berlaku.
#[allow(clippy::too_many_arguments)]
fn oto(ui: &mut egui::Ui, t: &str, v: &mut Option<f64>, pakai: f64, r: RangeInclusive<f64>, d: usize, akhir: &str, ket: &str) {
    let mut x = v.unwrap_or(pakai);
    baris(ui, t, |ui| {
        if angka(ui, &mut x, r, d, "", akhir, ket) {
            *v = Some(x);
        }
        if v.is_none() {
            ui.label(tema::redup("otomatis").size(11.5));
        } else if ui.small_button(tr("Otomatis")).on_hover_text(tr("Kembali ke nilai otomatis")).clicked() {
            *v = None;
        }
    });
}
fn pilih<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, t: &str, v: &mut T, l: &[(T, &str)]) {
    baris(ui, t, |ui| {
        let kini = l.iter().find(|x| x.0 == *v).map_or("", |x| x.1);
        egui::ComboBox::from_id_salt(id).width(150.0).selected_text(tr(kini)).show_ui(ui, |ui| l.iter().for_each(|x| drop(ui.selectable_value(v, x.0, tr(x.1)))));
    });
}
/// Angka bulat sebagai isian seret.
fn cacah(ui: &mut egui::Ui, v: &mut usize, r: RangeInclusive<f64>, awal: &str, ket: &str) -> bool {
    let mut x = *v as f64;
    let g = angka(ui, &mut x, r, 0, awal, "", ket);
    *v = x as usize;
    g
}
/// Tabel pass: pengali radius, minimum, maksimum, paling banyak per lubang. `true` = ada yang diubah.
fn tabel_pass(ui: &mut egui::Ui, id: &str, l: &mut Vec<Pass>) -> Option<(usize, &'static str, f64)> {
    let mut o = None;
    egui::Grid::new(id).num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
        for t in ["Pass", "Radius", "Min", "Maks", "Per lubang"] {
            ui.label(tema::redup(t).size(11.5));
        }
        ui.end_row();
        for (i, p) in l.iter_mut().enumerate() {
            ui.label(tr((i + 1).to_string()));
            if angka(ui, &mut p.faktor, 0.1..=20.0, 2, "", "×", "Pengali elipsoid pencarian") {
                o = Some((i, "mult", p.faktor));
            }
            if cacah(ui, &mut p.min, 1.0..=100.0, "", "Sampel paling sedikit supaya blok diestimasi") {
                o = Some((i, "min", p.min as f64));
            }
            if cacah(ui, &mut p.maks, 1.0..=200.0, "", "Sampel paling banyak") {
                o = Some((i, "max", p.maks as f64));
            }
            if cacah(ui, &mut p.mph, 0.0..=100.0, "", "Sampel paling banyak dari satu lubang; 0 = bebas") {
                o = Some((i, "mph", p.mph as f64));
            }
            ui.end_row();
        }
    });
    o
}
fn arah(v: [f64; 2]) -> String {
    format!("{}° → {:03}°", a(v[1], 0), v[0].round() as i64 % 360)
}
fn tingkat(lv: usize) -> (&'static str, egui::Color32) {
    [("baik", tema::hijau()), ("perlu perhatian", tema::kuning()), ("belum layak", tema::merah())][lv]
}

impl Kerja {
    /// Buka satu tahap Studio beserta panel kanannya.
    pub fn buka_tahap(&mut self, i: usize) {
        self.taksir.tahap = i;
        self.pilih = TAHAP[i].1;
    }
    /// Baris kemajuan pekerjaan panjang dan tombol batalnya; `true` = ada yang berjalan.
    pub fn ui_maju(&self, ui: &mut egui::Ui) -> bool {
        let Some((n, m)) = &self.taksir.berat else { return false };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr(format!("{n}…")));
        });
        if m.total.load(std::sync::atomic::Ordering::Relaxed) > 0 {
            ui.add(egui::ProgressBar::new(m.bagian()).show_percentage());
            if lebar(ui, egui::Button::new(tr("Batalkan"))).clicked() {
                self.taksir.batal();
            }
        }
        true
    }
    pub fn ui_geostat(&mut self, ui: &mut egui::Ui) -> Option<MintaModel> {
        let mut minta = None;
        ui.label(tema::tebal("Geostatistik").size(15.0));
        if self.bor.unsur.is_empty() {
            ui.label(tema::redup("Geostatistik memerlukan data assay."));
            return None;
        }
        let ctx = ui.ctx().clone();
        self.ui_sumber_gs(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tema::tebal("Panduan"));
            if self.taksir.sibuk_analisis() {
                ui.spinner();
            }
        });
        if let Some(e) = &self.taksir.galat_gs {
            ui.colored_label(tema::kuning(), tr(e));
        }
        let mut terap: Option<Saran> = None;
        for (i, l) in self.taksir.langkah.iter().enumerate() {
            let (n, w) = tingkat(l.lv.min(2) as usize);
            ui.horizontal_wrapped(|ui| {
                ui.label(tema::tebal(format!("{}. {}", i + 1, l.judul)));
                ui.label(tema::redup(n).size(11.5).color(w));
            });
            for t in &l.isi {
                ui.label(tema::redup(t));
            }
            for (s, t) in &l.saran {
                let b = if *s == Saran::CariTerbaik && l.lv > 0 { tema::utama(t) } else { egui::Button::new(tr(t)) };
                if ui.add_enabled_ui(self.taksir.berat.is_none(), |ui| lebar(ui, b.wrap())).inner.clicked() {
                    terap = Some(s.clone());
                }
            }
            ui.add_space(4.0);
        }
        if let Some([x, y]) = self.taksir.terbaik {
            ui.label(tema::redup(format!("Pencarian terakhir: skor {x} menjadi {y} dari 100.")));
        }
        if let Some(s) = terap {
            self.terapkan(&s, &ctx);
        }
        self.ui_maju(ui);
        ui.separator();
        self.ui_atur_gs(ui);
        if self.taksir.isi().is_some() {
            self.ui_model_gs(ui);
            self.ui_sayatan_gs(ui, &mut minta);
            self.ui_uji_gs(ui, &mut minta);
            ui.separator();
            self.ui_simpan_gs(ui);
            sub(ui, "Ekspor");
            if let Some(i) = deret(ui, &[("Parameter…", "Teks parameter variogram, elipsoid, dan pencarian"), ("Komposit…", "CSV komposit di sayatan ini"), ("Variogram…", "CSV titik variogram semua arah")]) {
                minta = Some([MintaModel::GsTeks, MintaModel::GsKomposit, MintaModel::GsVariogram][i]);
            }
        }
        minta
    }
    fn ui_sumber_gs(&mut self, ui: &mut egui::Ui) {
        let b = self.bor.clone();
        let u: Vec<(usize, &str)> = b.unsur.iter().enumerate().map(|(i, u)| (i, u.as_str())).collect();
        pilih(ui, "gs-unsur", "Unsur", &mut self.taksir.atur.unsur, &u);
        let l: Vec<(String, String)> = estimasi::mandiri(&self.model.gm).map(|d| (d.id.clone(), d.nama.clone())).collect();
        if l.is_empty() {
            ui.label(tema::redup("Belum ada domain, jadi semua sampel di sayatan ikut dipakai."));
        } else {
            let kini = self.domain_gs().map(|d| (d.id.clone(), d.nama.clone()));
            baris(ui, "Sampel", |ui| {
                egui::ComboBox::from_id_salt("gs-domain").width(150.0).selected_text(tr(kini.as_ref().map_or("Semua sampel", |d| &d.1))).show_ui(ui, |ui| {
                    if ui.selectable_label(kini.is_none(), tr("Semua sampel")).clicked() {
                        self.taksir.dalam_domain = false;
                    }
                    for (id, n) in &l {
                        if ui.selectable_label(kini.as_ref().is_some_and(|k| k.0 == *id), tr(n)).clicked() {
                            self.model.gm.aktif = Some(id.clone());
                            self.taksir.dalam_domain = true;
                        }
                    }
                });
            });
        }
        let (bid, mut p) = self.sayatan();
        let (mut d, mut z) = (bid.dip, bid.dip_az);
        sub(ui, "Sayatan");
        ui.horizontal(|ui| {
            let x = angka(ui, &mut d, 0.0..=90.0, 0, "Dip ", "°", "Kemiringan bidang sayatan; 0 = mendatar");
            let y = angka(ui, &mut z, 0.0..=360.0, 0, "ke ", "°", "Arah kemiringan (dip direction)");
            if x || y {
                self.setel_arah(d, z);
            }
        });
        ui.horizontal(|ui| {
            let [lo, hi] = bid.rentang(&b.batas);
            if angka(ui, &mut p, lo..=hi, 1, if bid.datar() { "RL " } else { "Geser " }, " m", "Letak sayatan") {
                self.setel_pos(p);
            }
            angka(ui, &mut self.tebal, 0.1..=10000.0, 1, "Tebal ", " m", "Sampel setebal ini ikut dihitung");
        });
        match deret(ui, &[("Sejajar vein", "Bidang vein domain aktif, lewat pusat sampelnya"), ("Mendatar", "Sayatan mendatar pada elevasi sekarang"), ("Tegak lurus", "Putar 90° terhadap sayatan sekarang, untuk mencari range minor")]) {
            Some(0) => {
                let r = self.sejajar_vein();
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("tanpa-vein"), !r));
            }
            Some(1) => self.setel_arah(0.0, bid.dip_az),
            Some(_) => self.setel_arah(90.0, if bid.datar() { bid.dip_az } else { (bid.dip_az + 90.0) % 360.0 }),
            None => {}
        }
        if ui.data(|d| d.get_temp::<bool>(egui::Id::unique("tanpa-vein"))) == Some(true) {
            ui.colored_label(tema::kuning(), tr("Bidang vein belum diketahui. Bangun solid domainnya dulu, atau isi dip sendiri."));
        }
    }
    fn ui_atur_gs(&mut self, ui: &mut egui::Ui) {
        lipat(ui, "Komposit dan variogram", false, |ui| {
            let (l, p) = (self.taksir.a.as_ref().map_or(1.0, |a| a.l), self.taksir.isi().map(|i| i.p.clone()));
            let o = &mut self.taksir.atur;
            oto(ui, "Panjang komposit", &mut o.komposit, l, 0.0..=50.0, 2, " m", "Otomatis = panjang sampel yang paling umum; 0 = sampel asli");
            let mut tc = o.topcut.unwrap_or(0.0);
            baris(ui, "Top-cut", |ui| {
                if angka(ui, &mut tc, 0.0..=1e6, 2, "", "", "Kadar di atas ini dipotong; 0 = tanpa top-cut") {
                    o.topcut = (tc > 0.0).then_some(tc);
                }
            });
            pilih(ui, "gs-trans", "Nilai", &mut o.trans, &Trans::SEMUA.map(|t| (t, t.nama())));
            let Some(p) = p else { return };
            oto(ui, "Lag", &mut o.lag, p.lag, 0.1..=1000.0, 1, " m", "Jarak antar titik variogram");
            let mut nl = o.nl.map(|n| n as f64);
            oto(ui, "Jumlah lag", &mut nl, p.nl as f64, 3.0..=60.0, 0, "", "Banyaknya titik variogram");
            o.nl = nl.map(|n| n as usize);
            baris(ui, "Toleransi sudut", |ui| {
                angka(ui, &mut o.tol_sudut, 1.0..=90.0, 1, "", "°", "Pasangan sampel yang arahnya menyimpang sampai sudut ini ikut dihitung");
            });
            oto(ui, "Lebar pita", &mut o.lebar, p.lebar, 0.1..=1000.0, 1, " m", "Batas menyamping dari arah variogram");
            baris(ui, "Pasangan minimum", |ui| {
                angka(ui, &mut o.min_pasang, 1.0..=1000.0, 0, "", "", "Titik dengan pasangan lebih sedikit tidak dipakai mencocokkan model");
            });
            pilih(ui, "gs-struktur", "Struktur model", &mut o.struktur, &[(0, "Otomatis"), (1, "Satu"), (2, "Dua")]);
            if deret(ui, &[("Kembali ke otomatis", "Semua pengaturan di atas")]).is_some() {
                *o = geostat::Atur { unsur: o.unsur, ..Default::default() };
            }
        });
    }
    fn ui_model_gs(&mut self, ui: &mut egui::Ui) {
        let Some((i, r)) = self.taksir.isi().cloned().zip(self.taksir.a.as_ref().map(|a| a.r)) else { return };
        let (mut m, lama) = (i.m.clone(), i.m.clone());
        let mut putar = None;
        lipat(ui, "Model variogram", true, |ui| {
            let s = geostat::sumbu(&r, m.pitch);
            fakta(ui, &[("Major", arah(s.major)), ("Semi-major", arah(s.semi)), ("Minor", arah(s.minor))]);
            let mut p = m.pitch;
            baris(ui, "Pitch sumbu major", |ui| {
                if angka(ui, &mut p, 0.0..=175.0, 0, "", "°", "Kelipatan 5° dari strike di bidang sayatan. Bisa juga diklik di grafik range per arah.") {
                    putar = Some(p);
                }
            });
            let sill = m.sill();
            let mut n = 100.0 * m.c0 / sill;
            baris(ui, "Nugget", |ui| {
                if angka(ui, &mut n, 0.0..=99.0, 0, "", "%", "Keacakan pada jarak sangat dekat, persen dari sill. Sill totalnya tetap.") {
                    let (c0, sisa) = (sill * n / 100.0, sill - m.c0);
                    let k = if sisa > 0.0 { (sill - c0) / sisa } else { 1.0 };
                    (m.c0, m.c) = (c0, m.c.map(|c| c * k));
                }
            });
            egui::Grid::new("gs-model").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
                for t in ["", "Sill", "Major", "Semi", "Lubang"] {
                    ui.label(tema::redup(t).size(11.5));
                }
                ui.end_row();
                for q in 0..m.ns() {
                    ui.label(tr(format!("S{}", q + 1)));
                    angka(ui, &mut m.c[q], 0.0..=1e9, 3, "", "", "Sill struktur ini");
                    angka(ui, &mut m.a[q], 0.1..=1e5, 1, "", "", "Range searah sumbu major, meter");
                    angka(ui, &mut m.b[q], 0.1..=1e5, 1, "", "", "Range searah semi-major, meter");
                    m.d_diisi |= angka(ui, &mut m.d[q], 0.1..=1e5, 1, "", "", "Range searah lubang bor, meter. Bila diubah, dipakai sebagai range minor.");
                    ui.end_row();
                }
            });
            let pakai = m.minor.unwrap_or(m.terjauh(&if m.d_diisi { m.d } else { m.b }));
            oto(ui, "Range minor", &mut m.minor, pakai, 0.1..=1e5, 1, " m", "Tegak lurus bidang sayatan. Otomatis = sama dengan semi-major; lebih baik diambil dari sayatan tegak lurus.");
            if let Some(v) = self.taksir.minor_gabungan().filter(|v| m.minor != Some(*v))
                && lebar(ui, egui::Button::new(tr(format!("Pakai range minor {} m dari sayatan tegak lurus", a(v, 1)))).wrap()).clicked()
            {
                m.minor = Some(v);
            }
        });
        if let Some(p) = putar {
            self.ubah_model(|i| i.putar(p));
        } else if m != lama {
            self.taksir.atur.minor = m.minor;
            self.ubah_model(|i| i.m = m);
        }
    }
    fn ui_sayatan_gs(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        lipat(ui, "Bandingkan sayatan", false, |ui| {
            ui.label(tema::redup("Simpan sayatan sejajar vein, lalu sayatan tegak lurusnya. Range minor elipsoid diambil dari sayatan tegak lurus itu."));
            if lebar(ui, egui::Button::new(tr("Simpan sayatan ini"))).clicked()
                && let Some(t) = self.taksir.a.as_ref().and_then(|a| a.simpan(self.sayatan().1))
            {
                self.taksir.tersimpan.push(t);
            }
            let g = geostat::gabung(&self.taksir.tersimpan);
            let (mut hapus, mut buka) = (None, None);
            for (i, s) in self.taksir.tersimpan.iter().enumerate() {
                let tanda = match g {
                    Some((x, _)) if x == i => " (acuan)",
                    Some((_, Some((x, _)))) if x == i => " (tegak lurus)",
                    _ => "",
                };
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(tema::tebal(format!("{}{tanda}", s.label)).size(12.0)).wrap_mode(egui::TextWrapMode::Truncate));
                });
                ui.label(tema::redup(format!("{} · {} komposit · nugget {}% · range {} × {} m · skor {}", s.el, s.n, a(s.nugget, 0), a(s.r[0], 0), a(s.r[1], 0), s.rapi)).size(11.5));
                match deret(ui, &[("Buka", "Kembali ke sayatan ini"), ("Hapus", "Hapus dari daftar")]) {
                    Some(0) => buka = Some((s.bidang, s.pos, s.tebal)),
                    Some(_) => hapus = Some(i),
                    None => {}
                }
            }
            if let Some((b, p, t)) = buka {
                self.setel_arah(b.dip, b.dip_az);
                self.setel_pos(p);
                self.tebal = t;
            }
            if let Some(i) = hapus {
                self.taksir.tersimpan.remove(i);
            }
            if !self.taksir.tersimpan.is_empty() && lebar(ui, egui::Button::new(tr("Ekspor perbandingan (CSV)…"))).clicked() {
                *minta = Some(MintaModel::GsSayatan);
            }
        });
    }
    fn ui_uji_gs(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        let ctx = ui.ctx().clone();
        let topo = !spasial::versi(&self.proyek.data, Peran::Topo).is_empty();
        lipat(ui, "Uji estimasi dan KNA", false, |ui| {
            ui.label(tema::redup("Ordinary Kriging sementara di sekitar data, untuk menilai parameter. Block model proyek tidak berubah."));
            let o = &mut self.taksir.atur_uji;
            baris(ui, "Ukuran blok (m)", |ui| {
                for i in [2, 1, 0] {
                    angka(ui, &mut o.bs[i], 0.1..=500.0, 1, "", "", ["Timur-barat", "Utara-selatan", "Tinggi"][i]);
                }
            });
            baris(ui, "Diskretisasi", |ui| {
                for i in [2, 1, 0] {
                    cacah(ui, &mut o.nd[i], 1.0..=10.0, "", "Titik hitung di dalam satu blok");
                }
            });
            if tabel_pass(ui, "uji-pass", &mut o.pass).is_some_and(|x| x.1 == "mult") {
                o.pass.sort_by(|a, b| a.faktor.total_cmp(&b.faktor));
            }
            match deret(ui, &[("Tambah pass", "Paling banyak lima"), ("Kurangi", "Hapus pass terakhir"), ("Bawaan", "Kembali ke tiga pass bawaan")]) {
                Some(0) if o.pass.len() < 5 => {
                    let p = *o.pass.last().unwrap();
                    o.pass.push(Pass { faktor: p.faktor + 1.0, ..p });
                }
                Some(1) if o.pass.len() > 1 => drop(o.pass.pop()),
                Some(2) => o.pass = PASS_BAWAAN.to_vec(),
                _ => {}
            }
            ui.checkbox(&mut o.slab, tr("Hanya blok di dalam sayatan"));
            if topo {
                ui.checkbox(&mut o.topo, tr("Potong di topografi"));
            } else {
                o.topo = false;
            }
            match ui.add_enabled_ui(self.taksir.berat.is_none(), |ui| deret(ui, &[("Uji estimasi", "Estimasi blok sementara dengan parameter ini"), ("Hitung KNA", "Cari jumlah sampel dan radius yang paling efisien")])).inner {
                Some(0) => self.uji_estimasi(&ctx),
                Some(_) => self.hitung_kna(&ctx),
                None => {}
            }
            if let Some(u) = self.taksir.uji.clone() {
                let n = u.p.len() as f64;
                fakta(ui, &[
                    ("Blok terestimasi", format!("{} dari {}", a(n, 0), a(u.kandidat as f64, 0))),
                    ("Per pass", u.cnt.iter().map(|c| a(*c as f64, 0)).collect::<Vec<_>>().join(" / ")),
                    ("Rata-rata estimasi", a(u.rata(|h| h.est), 3)),
                    ("Rata-rata komposit", a(u.mean_komposit, 3)),
                    ("Slope of regression", a(u.rata(|h| h.sor), 2)),
                    ("Kriging efficiency", a(u.rata(|h| h.ke), 2)),
                    ("Bobot negatif", format!("{}%", a(100.0 * u.rata(|h| h.neg), 1))),
                ]);
                if ui.checkbox(&mut self.taksir.lihat_uji, tr("Tampilkan blok uji di 3D")).changed() && self.taksir.lihat_uji && self.tab == Tab::Geostat {
                    self.tab = Tab::TigaD;
                }
                if lebar(ui, egui::Button::new(tr("Ekspor blok uji (CSV)…"))).clicked() {
                    *minta = Some(MintaModel::UjiBlok);
                }
            }
            let mut pakai = None;
            if let Some(k) = &self.taksir.kna {
                sub(ui, "KNA");
                ui.label(tema::redup(format!("Rata-rata di {} blok contoh. SOR mendekati 1 paling baik.", k.blok.len())));
                egui::Grid::new("kna").num_columns(5).striped(true).spacing([10.0, 2.0]).show(ui, |ui| {
                    for t in ["Radius", "Maks", "SOR", "KE", "Negatif"] {
                        ui.label(tema::redup(t).size(11.5));
                    }
                    ui.end_row();
                    for (i, h) in k.hasil.iter().enumerate().filter(|h| h.1.blok > 0) {
                        let t = |s: String| if k.usul == Some(i) { tema::tebal(s).color(tema::aksen_tx()) } else { tema::mono(s) };
                        for s in [format!("{}×", a(h.radius, 2)), h.maks.to_string(), a(h.sor, 3), a(h.ke, 3), format!("{}%", a(100.0 * h.neg, 1))] {
                            ui.label(tr(t(s)));
                        }
                        ui.end_row();
                    }
                });
                if let Some(h) = k.usul.map(|i| k.hasil[i]) {
                    ui.label(tr(format!("Usulan: maksimum {} sampel, radius {}×.", h.maks, a(h.radius, 2))));
                    for (f, b, s) in &k.ukuran {
                        ui.label(tema::redup(format!("Blok {} m ({}×): SOR {}, KE {}", b.map(|v| a(v, 1)).join(" × "), a(*f, 1), a(s.sor, 3), a(s.ke, 3))).size(11.5));
                    }
                    if lebar(ui, egui::Button::new(tr("Pakai usulan di pass 1"))).clicked() {
                        pakai = Some(h);
                    }
                }
            }
            if let Some(h) = pakai {
                let p = &mut self.taksir.atur_uji.pass[0];
                (p.maks, p.faktor) = (h.maks, h.radius);
                p.min = p.min.min(h.maks);
            }
        });
    }
    fn ui_simpan_gs(&mut self, ui: &mut egui::Ui) {
        ui.label(tema::tebal("Simpan ke parameter domain"));
        let Some((id, n)) = self.domain_utama().map(|d| (d.id.clone(), d.nama.clone())) else {
            ui.label(tema::redup("Buat domain dulu di Domain Estimasi."));
            return;
        };
        ui.label(tema::redup("Variogram, elipsoid, pass, top-cut, dan panjang komposit dipakai Model Estimation."));
        if !self.taksir.dalam_domain {
            ui.colored_label(tema::kuning(), tr("Variogram ini memakai semua sampel, bukan hanya sampel domainnya."));
        }
        if lebar(ui, tema::utama(&format!("Simpan parameter ke {n}"))).clicked() {
            self.taksir.pesan = Some(match self.simpan_parameter(&id) {
                Ok(t) => (false, t),
                Err(e) => (true, e),
            });
        }
        self.ui_pesan(ui);
    }
    pub fn ui_pesan(&self, ui: &mut egui::Ui) {
        if let Some((awas, t)) = &self.taksir.pesan {
            ui.label(tr(if *awas { egui::RichText::new(tr(t)).color(tema::kuning()) } else { tema::redup(t) }));
        }
    }

    pub fn ui_estimasi(&mut self, ui: &mut egui::Ui) -> Option<MintaModel> {
        let mut minta = None;
        ui.label(tema::tebal("Model Estimation").size(15.0));
        if self.bor.unsur.is_empty() {
            ui.label(tema::redup("Estimasi memerlukan data assay."));
            return None;
        }
        let studio = (self.tab == Tab::Studio).then_some(self.taksir.tahap);
        let tampil = |t: usize| studio.is_none_or(|s| s == t);
        if studio.is_none_or(|s| s < VALIDASI) {
            self.ui_dasar(ui);
            ui.separator();
            self.ui_domain_est(ui);
            ui.separator();
        }
        if tampil(PARAMETER)
            && let Some(d) = self.domain_utama().cloned()
        {
            lipat(ui, &format!("Parameter {}", d.nama), Par::domain(&d).is_none() || studio.is_some(), |ui| self.ui_parameter(ui, &d));
            ui.separator();
        }
        if studio.is_none_or(|s| s < VALIDASI) {
            self.ui_jalankan(ui);
        }
        if studio.is_none_or(|s| s >= VALIDASI) && self.taksir.toko.as_ref().is_some_and(|t| !t.run.is_empty()) {
            ui.separator();
            self.ui_hasil(ui, &mut minta);
        } else if studio.is_some_and(|s| s >= VALIDASI) {
            ui.label(tema::redup("Belum ada hasil. Jalankan estimasi dulu."));
        }
        minta
    }
    fn ui_dasar(&mut self, ui: &mut egui::Ui) {
        sub(ui, "Block model");
        let Some(m) = self.taksir.dasar.clone() else {
            ui.label(tema::redup("Belum ada block model. Buat kerangka blok baru, atau import yang sudah ada."));
            if lebar(ui, tema::utama("Buat kerangka blok")).clicked() {
                self.buka_aoi();
            }
            return;
        };
        let t = self.taksir.toko.clone();
        let tambah = self.taksir.pas.as_ref().map_or(0, |p| p.m.n - p.n_dasar);
        fakta(ui, &[("Nama", m.nama.clone()), ("Blok", format!("{}{}", a(m.n as f64, 0), if tambah > 0 { format!(" + {}", a(tambah as f64, 0)) } else { String::new() })), ("Ukuran", m.ukuran.replace('.', ","))]);
        let hilang = self.taksir.pas.as_ref().map_or(0, |p| p.letak.iter().filter(|l| l.is_none()).count());
        if hilang > 0 {
            ui.colored_label(tema::kuning(), tr(format!("{} blok hasil tersimpan tidak ada di block model ini. Jalankan lagi dengan semua blok.", a(hilang as f64, 0))));
        }
        let asal = estimasi::atribut_asal(&m, t.as_deref());
        if let Some(asal) = &asal {
            baris(ui, "Kadar asli", |ui| {
                egui::ComboBox::from_id_salt("me-gc").width(150.0).selected_text(tr(asal)).show_ui(ui, |ui| {
                    for k in m.num.keys() {
                        if ui.selectable_label(k == asal, tr(k)).clicked() && k != asal {
                            self.ubah_toko(|t| t.gc = k.clone());
                        }
                    }
                }).response.on_hover_text(tr("Pembanding, dan nilai akhir blok yang tidak terestimasi"));
            });
        }
        let mut sg = t.as_ref().map_or(2.6, |t| t.sg);
        baris(ui, "SG untuk tonase", |ui| {
            if angka(ui, &mut sg, 0.1..=10.0, 2, "", " t/m³", "Berat jenis") {
                self.ubah_toko(|t| t.sg = js::r_fixed(sg, 3));
            }
        });
    }
    fn ui_domain_est(&mut self, ui: &mut egui::Ui) {
        sub(ui, "Domain");
        let l: Vec<Domain> = estimasi::mandiri(&self.model.gm).cloned().collect();
        if l.is_empty() {
            ui.label(tema::redup("Belum ada domain. Buat di Domain Estimasi."));
            if lebar(ui, egui::Button::new(tr("Buka Domain Estimasi"))).clicked() {
                self.pilih = "dom";
            }
        }
        let aktif = self.domain_utama().map(|d| d.id.clone());
        for d in &l {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let siap = self.siap(d);
                let mut on = siap && !self.taksir.lewat.contains(&d.id);
                if ui.add_enabled(siap, egui::Checkbox::without_text(&mut on)).on_hover_text(tr("Ikut run")).changed() {
                    if on { self.taksir.lewat.remove(&d.id) } else { self.taksir.lewat.insert(d.id.clone()) };
                }
                kotak_warna(ui, &d.warna);
                if node(ui, &d.nama, Ok(self.kurang(d).map_or("siap".into(), |k| format!("perlu {k}"))), aktif.as_ref() == Some(&d.id)) {
                    self.model.gm.aktif = Some(d.id.clone());
                }
            });
        }
    }
    /// Yang belum ada supaya domain bisa dijalankan.
    pub fn kurang(&self, d: &Domain) -> Option<String> {
        let solid = self.model.solid.get(&d.id).is_some_and(|s| s.1.is_ok());
        let l: Vec<&str> = [(self.taksir.dasar.is_none(), "block model"), (!solid, "solid"), (Par::domain(d).is_none(), "parameter")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        (!l.is_empty()).then(|| l.join(", "))
    }
    fn ui_parameter(&mut self, ui: &mut egui::Ui, d: &Domain) {
        let e = d.lain("est").clone();
        let id = d.id.clone();
        let Some(p) = Par::dari(&e) else {
            ui.label(tema::redup("Belum ada parameter. Analisis variogram domain ini di Geostatistik lalu simpan ke domain, atau salin dari domain lain."));
            if lebar(ui, tema::utama("Buka Geostatistik")).clicked() {
                self.ke_geostat();
            }
            return;
        };
        ui.label(tema::redup(format!("Sumber: {}, {}", e["src"].as_str().unwrap_or("-"), e["date"].as_str().unwrap_or(""))));
        let mut u: Vec<(String, Value)> = vec![];
        let n = |v: f64, d: usize| js::nilai(js::r_fixed(v, d));
        let m = &p.m;
        sub(ui, "Variogram (sill relatif = 1)");
        let mut c0 = m.c0;
        baris(ui, "Nugget", |ui| {
            if angka(ui, &mut c0, 0.0..=1.0, 3, "", "", "Keacakan pada jarak sangat dekat") {
                u.push(("/m/c0".into(), n(c0, 4)));
            }
        });
        egui::Grid::new("me-model").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
            for t in ["", "Sill", "Major", "Semi", "Minor"] {
                ui.label(tema::redup(t).size(11.5));
            }
            ui.end_row();
            for q in 0..m.cs.len() {
                ui.label(tr(format!("S{}", q + 1)));
                for (k, l, d, t) in [("cs", &m.cs, 3, "Sill struktur"), ("A", &m.a, 1, "Range major, meter"), ("B", &m.b, 1, "Range semi-major, meter"), ("Cn", &m.c, 1, "Range minor, meter")] {
                    let mut v = l[q];
                    if angka(ui, &mut v, if d == 3 { 0.0..=1.0 } else { 0.1..=1e5 }, d, "", "", t) {
                        u.push((format!("/m/{k}/{q}"), n(v, 4)));
                    }
                }
                ui.end_row();
            }
        });
        let ap = m.v.map(|v| arah(geostat::az_plunge(v)));
        fakta(ui, &[("Major", ap[0].clone()), ("Semi-major", ap[1].clone()), ("Minor", ap[2].clone())]);
        sub(ui, "Pencarian sampel");
        let mut l = p.pass.clone();
        if let Some((i, k, v)) = tabel_pass(ui, "me-pass", &mut l) {
            u.push((format!("/P/{i}/{k}"), n(v, 4)));
        }
        let mut sr = m.r;
        baris(ui, "Elipsoid pass 1 (m)", |ui| {
            for i in [2, 1, 0] {
                if angka(ui, &mut sr[i], 0.1..=1e5, 0, "", "", ["Major", "Semi-major", "Minor"][i]) {
                    u.push(("/sr".into(), js::larik(&sr.map(|v| js::r_fixed(v, 2))).into()));
                }
            }
        });
        if e["sr"].is_array() && ui.small_button(tr("Samakan dengan range variogram")).clicked() {
            u.push(("/sr".into(), Value::Null));
        }
        let mut b = num(&e["lim"]["d"], 0.0);
        let mut pre = e["lim"]["pre"].as_str().unwrap_or("").to_string();
        let kunci = ui.make_persistent_id(("lim-pre", &id));
        let mut lim = false;
        baris(ui, "Jarak pengaruh maksimum", |ui| lim |= angka(ui, &mut b, 0.0..=1e5, 0, "", " m", "Sampel yang lebih jauh dari pusat blok tidak dipakai; 0 = tanpa batas"));
        if b > 0.0 {
            baris(ui, "Hanya lubang berawalan", |ui| {
                pre = ui.data(|x| x.get_temp(kunci)).unwrap_or(pre.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut pre).desired_width(110.0).hint_text(tr("semua lubang"))).on_hover_text(tr("Awalan Hole ID, dipisah koma"));
                if r.has_focus() {
                    ui.data_mut(|x| x.insert_temp(kunci, pre.clone()));
                } else {
                    ui.data_mut(|x| x.remove_temp::<String>(kunci));
                }
                lim |= r.lost_focus();
            });
        }
        if lim && (b != num(&e["lim"]["d"], 0.0) || pre != e["lim"]["pre"].as_str().unwrap_or("")) {
            u.push(("/lim".into(), if b > 0.0 { json!({"d": n(b, 1), "pre": pre}) } else { Value::Null }));
        }
        let mut h = p.hard;
        pilih(ui, "me-hard", "Batas domain", &mut h, &[(false, "Soft: semua sampel"), (true, "Hard: sampel domain")]);
        if h != p.hard {
            u.push(("/hard".into(), h.into()));
        }
        ui.label(tema::redup(if h { "Hanya sampel di dalam domain ini yang dipakai." } else { "Sampel di luar domain ikut dipakai, seperti Surpac." }).size(11.5));
        let mut va = p.ikut_vein;
        pilih(ui, "me-va", "Arah elipsoid", &mut va, &[(false, "Tetap"), (true, "Ikut lekuk vein")]);
        if va != p.ikut_vein {
            u.push(("/va".into(), if va { "vein" } else { "fix" }.into()));
        }
        sub(ui, "Sampel");
        for (k, t, v, d, akhir, ket) in [("/tc", "Top-cut", p.tc, 2, "", "0 = tanpa top-cut"), ("/L", "Panjang komposit", p.l, 2, " m", "0 = sampel asli")] {
            let mut v = v;
            baris(ui, t, |ui| {
                if angka(ui, &mut v, 0.0..=1e6, d, "", akhir, ket) {
                    u.push((k.into(), n(v, 4)));
                }
            });
        }
        let mut nd = p.nd;
        baris(ui, "Diskretisasi", |ui| {
            for i in [2, 1, 0] {
                if cacah(ui, &mut nd[i], 1.0..=10.0, "", "Titik hitung di dalam satu blok") {
                    u.push(("/nd".into(), json!(nd)));
                }
            }
        });
        if !u.is_empty() {
            let seret = u.iter().all(|x| !x.1.is_null() && !x.1.is_boolean());
            self.ubah_gm(seret, |g| u.into_iter().for_each(|(k, v)| estimasi::ubah(g.cari_mut(&id).unwrap(), &k, v)));
        }
        if let Some(i) = deret(ui, &[("Ke Geostatistik", "Cari parameter baru untuk domain ini"), ("Salin dari…", "Ambil parameter domain lain"), ("Skenario…", "Simpan, uji, dan bandingkan beberapa parameter")]) {
            match i {
                0 => self.ke_geostat(),
                1 => self.taksir.dialog = Some(Dialog::Salin(None, SALIN)),
                _ => self.buka_skenario(),
            }
        }
    }
    fn ke_geostat(&mut self) {
        self.taksir.dalam_domain = true;
        if self.tab == Tab::Studio {
            self.buka_tahap(VARIOGRAM);
        } else {
            (self.pilih, self.tab) = ("gs", Tab::Geostat);
        }
    }
    pub fn buka_skenario(&mut self) {
        let Some(d) = self.domain_utama() else { return };
        let l = estimasi::skenario(d);
        let nama = (0..26u8).map(|i| format!("Skenario {}", (b'A' + i) as char)).find(|n| !l.iter().any(|s| s.nama == *n)).unwrap_or_default();
        self.taksir.dialog = Some(Dialog::Skenario(nama));
    }
    fn ui_jalankan(&mut self, ui: &mut egui::Ui) {
        sub(ui, "Jalankan");
        let ctx = ui.ctx().clone();
        let ikut = self.ikut();
        let utama = ikut.first().and_then(|i| Par::domain(self.model.gm.cari(i)?)).map(|p| p.el);
        let lain: Vec<String> = self.bor.unsur.iter().filter(|u| Some(*u) != utama.as_ref()).cloned().collect();
        if !lain.is_empty() && utama.is_some() {
            lipat(ui, "Unsur tambahan", false, |ui| {
                ui.label(tema::redup("Memakai bobot kriging unsur utama. Mengubah pilihan ini mengestimasi ulang semua blok."));
                for u in &lain {
                    let mut on = self.taksir.opsi.ex.contains_key(u);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut on, tr(u)).changed() {
                            if on { self.taksir.opsi.ex.insert(u.clone(), 0.0); } else { self.taksir.opsi.ex.shift_remove(u); }
                        }
                        if let Some(t) = self.taksir.opsi.ex.get_mut(u) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| angka(ui, t, 0.0..=1e6, 2, "top-cut ", "", "0 = tanpa top-cut"));
                        }
                    });
                }
            });
        }
        let o = &mut self.taksir.opsi;
        ui.checkbox(&mut o.tambah, tr("Tambah blok di solid yang belum ada bloknya"));
        ui.checkbox(&mut o.paksa, tr("Estimasi ulang semua blok")).on_hover_text(tr("Tanpa ini hanya blok di sekitar lubang baru atau berubah yang dihitung ulang"));
        let mut awas = false;
        for (id, r) in &self.taksir.status {
            let Some(d) = self.model.gm.cari(id).filter(|_| ikut.contains(id)) else { continue };
            let t = match r {
                Err(e) => e.clone(),
                Ok(k) if k.pertama => "run pertama, semua blok di dalam solid".into(),
                Ok(k) if k.lubang.is_empty() => "tidak ada lubang yang berubah".into(),
                Ok(k) => format!("{} lubang baru atau berubah: {}{}", k.lubang.len(), k.lubang.iter().take(4).cloned().collect::<Vec<_>>().join(", "), if k.lubang.len() > 4 { ", …" } else { "" }),
            };
            awas |= matches!(r, Ok(k) if k.parameter && !k.pertama);
            ui.label(tema::redup(format!("{}: {t}", d.nama)));
        }
        if awas && !self.taksir.opsi.paksa {
            ui.colored_label(tema::kuning(), tr("Parameter berubah sejak run terakhir. Centang estimasi ulang semua blok supaya hasilnya seragam."));
        }
        if ikut.is_empty() {
            ui.label(tema::redup("Belum ada domain yang siap. Setiap domain perlu solid dan parameter."));
        }
        if !self.ui_maju(ui) {
            let t = match &ikut[..] {
                [i] => format!("Jalankan estimasi {}", self.model.gm.cari(i).map_or("", |d| &d.nama)),
                l => format!("Jalankan estimasi {} domain", l.len()),
            };
            if ui.add_enabled_ui(!ikut.is_empty(), |ui| lebar(ui, tema::utama(&t))).inner.clicked() {
                self.jalankan(ikut, &ctx);
            }
        }
        self.ui_pesan(ui);
        if self.taksir.urung.is_some() && self.taksir.berat.is_none() && lebar(ui, egui::Button::new(tr("Batalkan run terakhir"))).on_hover_text(tr("Kembali ke hasil sebelum run itu")).clicked() {
            self.urungkan_run();
        }
    }
    fn ui_hasil(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        let Some(t) = self.taksir.toko.clone() else { return };
        sub(ui, "Hasil");
        let mut hapus = None;
        for d in self.model.gm.dom.clone() {
            let (Some(v), Some(r)) = (self.taksir.validasi.get(&d.id), t.terakhir(&d.id)) else { continue };
            lipat(ui, &format!("{}, run {}", d.nama, r["id"]), true, |ui| {
                let mut l = vec![
                    ("Blok terestimasi", format!("{} dari {}", a(v.terestimasi as f64, 0), a(v.n as f64, 0))),
                    ("Pass 1 / 2 / 3", v.pass[1..].iter().map(|n| a(*n as f64, 0)).collect::<Vec<_>>().join(" / ")),
                    ("Rata-rata estimasi", a(v.mean, 3)),
                    ("Rata-rata komposit", a(v.komposit, 3)),
                ];
                if let Some(g) = v.asal {
                    l.push(("Rata-rata kadar asli", a(g, 3)));
                }
                l.extend([("Volume", format!("{} m³", a(v.volume, 0))), ("Tonase", format!("{} t", a(v.ton, 0)))]);
                fakta(ui, &l);
                if v.komposit > 0.0 {
                    let s = 100.0 * (v.mean - v.komposit) / v.komposit;
                    if s.abs() > 10.0 {
                        ui.colored_label(tema::kuning(), tr(format!("Estimasi {}% {} dari rata-rata komposit. Periksa batas domain, top-cut, dan sebaran lubangnya.", a(s.abs(), 0), if s > 0.0 { "lebih tinggi" } else { "lebih rendah" })));
                    }
                }
                if ui.small_button(tr("Hapus hasil domain ini")).on_hover_text(tr("Blok kembali ke kadar asli dan blok tambahan dihapus. Bisa dibatalkan.")).clicked() {
                    hapus = Some(d.id.clone());
                }
            });
        }
        if let Some(id) = hapus {
            self.hapus_hasil(&id);
        }
        if lebar(ui, tema::utama("Tampilkan hasil di 3D")).clicked() {
            self.lihat_hasil();
            self.tab = Tab::TigaD;
        }
        if let Some(i) = deret(ui, &[("Blok (CSV)…", "Semua blok domain beserta kadar, pass, dan kualitas kriging"), ("Riwayat run (CSV)…", "Catatan semua run")]) {
            *minta = Some([MintaModel::MeBlok, MintaModel::MeRun][i]);
        }
        if lebar(ui, egui::Button::new(tr("Block model (.mdl)…"))).on_hover_text(tr("Untuk Surpac: semua blok beserta atribut aslinya dan hasil estimasi")).clicked() {
            *minta = Some(MintaModel::Mdl);
        }
        if self.taksir.urung.is_some() && self.taksir.berat.is_none() && lebar(ui, egui::Button::new(tr("Batalkan run terakhir"))).clicked() {
            self.urungkan_run();
        }
        if self.tab != Tab::Studio && lebar(ui, egui::Button::new(tr("Buka validasi di Studio Estimasi"))).clicked() {
            self.tab = Tab::Studio;
            self.buka_tahap(VALIDASI);
        }
    }

    pub fn buka_aoi(&mut self) {
        self.pilih = "bm";
        if self.taksir.aoi.is_none() {
            let topo = !spasial::versi(&self.proyek.data, Peran::Topo).is_empty();
            self.taksir.aoi = Some(Aoi::bawaan(&self.bor, self.taksir.dasar.as_deref(), topo));
        }
    }
    /// Kerangka blok baru di area kerja.
    pub fn ui_aoi(&mut self, ui: &mut egui::Ui) {
        if self.taksir.aoi.is_none() {
            let t = if self.taksir.dasar.is_some() { "Kerangka blok baru…" } else { "Buat kerangka blok…" };
            if lebar(ui, if self.taksir.dasar.is_none() && self.jalur == crate::Jalur::Nol { tema::utama(t) } else { egui::Button::new(tr(t)) }).on_hover_text(tr("Blok kosong di area kerja, siap diestimasi")).clicked() {
                self.buka_aoi();
            }
            return;
        }
        let ctx = ui.ctx().clone();
        let (ada, topo) = (self.taksir.dasar.is_some(), !spasial::versi(&self.proyek.data, Peran::Topo).is_empty());
        let Some(o) = &mut self.taksir.aoi else { return };
        sub(ui, "Kerangka blok baru");
        for (i, t) in ["Timur (E)", "Utara (N)", "Elevasi (RL)"].into_iter().enumerate() {
            baris(ui, t, |ui| {
                angka(ui, &mut o.batas[2 * i + 1], -1e8..=1e8, 0, "", "", "Batas atas, meter");
                angka(ui, &mut o.batas[2 * i], -1e8..=1e8, 0, "", "", "Batas bawah, meter");
            });
        }
        baris(ui, "Ukuran blok (m)", |ui| {
            for i in [2, 1, 0] {
                angka(ui, &mut o.blok[i], 0.1..=500.0, 2, "", "", ["Timur-barat", "Utara-selatan", "Tinggi"][i]);
            }
        });
        ui.checkbox(&mut o.snap, tr("Rapikan ke kelipatan ukuran blok")).on_hover_text(tr("Batas bawah digeser supaya blok sejajar dengan origin"));
        if topo {
            ui.checkbox(&mut o.topo, tr("Potong di topografi"));
        }
        if ada {
            ui.checkbox(&mut o.isi, tr("Pertahankan blok yang ada, isi kekosongannya"));
            if !o.isi {
                ui.colored_label(tema::kuning(), tr("Block model yang ada diganti seluruhnya."));
            } else if self.taksir.dasar.as_ref().is_some_and(|m| m.rot.is_some()) {
                ui.label(tema::redup("Model aktif berotasi: blok baru mengikuti sumbu dan kisi model itu. Samakan ukuran blok dengan ukuran blok induknya."));
            }
        }
        baris(ui, "Nama", |ui| drop(ui.add(egui::TextEdit::singleline(&mut o.nama).desired_width(150.0).hint_text(tr("otomatis")))));
        let mut siap = false;
        match &self.taksir.hitung_aoi {
            Some(Ok(h)) => {
                siap = h.n > 0;
                ui.label(tr(format!("{} blok baru, grid {} × {} × {}", a(h.n as f64, 0), h.grid[0], h.grid[1], h.grid[2])));
                if h.topo > 0 {
                    ui.label(tema::redup(format!("{} di atas topografi dilewati", a(h.topo as f64, 0))));
                }
                if h.tercakup > 0 {
                    ui.label(tema::redup(format!("{} sudah ada bloknya", a(h.tercakup as f64, 0))));
                }
            }
            Some(Err(e)) => drop(ui.colored_label(tema::kuning(), tr(e))),
            None => drop(ui.label(tema::redup("Menghitung jumlah blok…"))),
        }
        if self.ui_maju(ui) {
            return;
        }
        if ui.add_enabled_ui(siap, |ui| lebar(ui, tema::utama("Buat kerangka"))).inner.clicked() {
            self.bangun_aoi(&ctx);
        }
        if lebar(ui, egui::Button::new(tr("Batal"))).clicked() {
            self.taksir.aoi = None;
        }
    }
}
/// Titik desimal di dalam kalimat menjadi koma.
fn koma(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let digit = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(char::is_ascii_digit);
    c.iter().enumerate().map(|(i, x)| if *x == '.' && digit(i.checked_sub(1)) && digit(Some(i + 1)) { ',' } else { *x }).collect()
}
const SALIN: Salin = Salin { variogram: true, orientasi: false, pencarian: true, topcut: true, batas: true };

impl App {
    /// Jendela salin parameter dan skenario.
    pub fn ui_dialog(&mut self, ctx: &egui::Context) {
        let Some(k) = &mut self.kerja else { return };
        let Some(mut dl) = k.taksir.dialog.clone() else { return };
        let Some(d) = k.domain_utama().cloned() else { return k.taksir.dialog = None };
        let lama = dl.clone();
        let mut buka = true;
        let mut catat = None;
        let jam = waktu::sekarang();
        match &mut dl {
            Dialog::Salin(dari, o) => {
                let l: Vec<(String, String)> = estimasi::mandiri(&k.model.gm).filter(|x| x.id != d.id && Par::domain(x).is_some()).map(|x| (x.id.clone(), x.nama.clone())).collect();
                egui::Window::new(tr(format!("Salin parameter ke {}", d.nama))).id(egui::Id::unique("salin")).open(&mut buka).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).max_width(360.0).show(ctx, |ui| {
                    if l.is_empty() {
                        ui.label(tr("Belum ada domain lain yang berparameter."));
                        return;
                    }
                    let s = dari.get_or_insert_with(|| l[0].0.clone());
                    baris(ui, "Sumber", |ui| {
                        egui::ComboBox::from_id_salt("salin-dari").width(180.0).selected_text(tr(l.iter().find(|x| x.0 == *s).map_or("", |x| &x.1))).show_ui(ui, |ui| l.iter().for_each(|x| drop(ui.selectable_value(s, x.0.clone(), tr(&x.1)))));
                    });
                    if Par::domain(&d).is_none() {
                        ui.label(tema::redup(format!("{} belum berparameter, jadi seluruhnya disalin, termasuk orientasi.", d.nama)));
                    } else {
                        ui.checkbox(&mut o.variogram, tr("Variogram (nugget, sill, range)"));
                        ui.checkbox(&mut o.pencarian, tr("Pencarian dan jumlah sampel"));
                        ui.checkbox(&mut o.topcut, tr("Top-cut"));
                        ui.checkbox(&mut o.batas, tr("Batas domain (soft atau hard)"));
                        ui.checkbox(&mut o.orientasi, tr("Orientasi variogram")).on_hover_text(tr("Arah vein antar domain biasanya berbeda"));
                    }
                    ui.add_space(6.0);
                    if ui.add(tema::utama("Salin parameter")).clicked() {
                        catat = k.ubah_gm(false, |g| estimasi::salin(g, &d.id, s, *o, jam)).map(|t| format!("Parameter {} disalin: {t}", d.nama));
                        k.taksir.dialog = None;
                    }
                });
            }
            Dialog::Skenario(nama) => {
                let l = estimasi::skenario(&d);
                let opini = estimasi::opini(&d);
                egui::Window::new(tr(format!("Skenario parameter {}", d.nama))).id(egui::Id::unique("skenario")).open(&mut buka).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).max_width(760.0).show(ctx, |ui| {
                    ui.label(tema::redup("Skenario adalah salinan parameter yang bisa diuji tanpa mengubah block model. Uji = setiap komposit diduga dari tetangganya, lalu grade dan tonase di dalam solid."));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(nama).desired_width(160.0));
                        let ada = l.iter().any(|s| s.nama == nama.trim());
                        if ui.add_enabled(Par::domain(&d).is_some() && !nama.trim().is_empty(), tema::utama(if ada { "Timpa skenario ini" } else { "Simpan parameter sekarang" })).on_hover_text(tr("Parameter domain yang sekarang disimpan dengan nama ini")).clicked() {
                            k.ubah_gm(false, |g| estimasi::simpan_skenario(g.cari_mut(&d.id).unwrap(), nama.trim(), jam));
                        }
                        if ui.add_enabled(!l.is_empty() && k.taksir.berat.is_none(), egui::Button::new(tr("Uji semua"))).clicked() {
                            k.uji_skenario(None, ctx);
                        }
                    });
                    k.ui_maju(ui);
                    if let Some((_, t)) = &opini {
                        ui.label(tr(koma(t)));
                    }
                    let mut aksi = None;
                    egui::Grid::new("skenario").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        if !l.is_empty() {
                            for t in ["Skenario", "Parameter", "Selisih mean", "Regresi", "Terestimasi", ""] {
                                ui.label(tema::redup(t).size(11.5));
                            }
                            ui.end_row();
                        }
                        for s in &l {
                            let pakai = d.lain("skA") == s.nama.as_str();
                            let t = if pakai { format!("{}, terpakai", s.nama) } else if opini.as_ref().is_some_and(|o| o.0 == s.nama) { format!("{}, disarankan", s.nama) } else { s.nama.clone() };
                            ui.label(tr(if pakai { tema::tebal(t) } else { t.into() }));
                            let p = Par::dari(&s.est);
                            ui.label(tr(p.map_or("-".into(), |p| format!("nugget {}, {} pass, {}{}", a(p.m.c0, 2), p.pass.len(), if p.hard { "hard" } else { "soft" }, if p.tc > 0.0 { format!(", top-cut {}", a(p.tc, 2)) } else { String::new() }))));
                            for t in s.cv.map_or(["-".into(), "-".into(), "-".into()], |c| [format!("{}%", a(c.selisih, 1)), a(c.regresi, 2), format!("{}%", a(c.persen, 0))]) {
                                ui.label(tema::mono(t));
                            }
                            ui.horizontal(|ui| {
                                for (i, t) in ["Uji", "Pakai", "Hapus"].into_iter().enumerate() {
                                    if ui.add_enabled(k.taksir.berat.is_none(), egui::Button::new(tr(t)).small()).clicked() {
                                        aksi = Some((i, s.nama.clone()));
                                    }
                                }
                            });
                            ui.end_row();
                        }
                    });
                    match aksi {
                        Some((0, n)) => k.uji_skenario(Some(&n), ctx),
                        Some((1, n)) => k.ubah_gm(false, |g| estimasi::pakai_skenario(g.cari_mut(&d.id).unwrap(), &n, jam)),
                        Some((_, n)) => k.ubah_gm(false, |g| estimasi::hapus_skenario(g.cari_mut(&d.id).unwrap(), &n)),
                        None => {}
                    }
                    if let Some(g) = l.iter().find(|s| !s.gt.is_empty()) {
                        sub(ui, "Tonase dan kadar di dalam solid, menurut cut-off");
                        egui::Grid::new("skenario-gt").num_columns(1 + g.gt.len()).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            ui.label("");
                            g.gt.iter().for_each(|x| drop(ui.label(tema::redup(format!("≥ {}", a(x[0], 2))).size(11.5))));
                            ui.end_row();
                            for s in l.iter().filter(|s| !s.gt.is_empty()) {
                                ui.label(tr(&s.nama));
                                s.gt.iter().for_each(|x| drop(ui.label(tema::mono(format!("{} t @ {}", a(x[3], 0), a(x[4], 2))))));
                                ui.end_row();
                            }
                        });
                    }
                    k.ui_pesan(ui);
                });
            }
        }
        if !buka {
            k.taksir.dialog = None;
        } else if k.taksir.dialog.is_some() && dl != lama {
            k.taksir.dialog = Some(dl);
        }
        if let Some(t) = catat {
            self.catat(true, t);
        }
    }
}
/// Nama dan nilai kolom tabel status Studio; `None` = belum ada.
pub fn status(k: &Kerja, d: &Domain) -> [Option<String>; 7] {
    let p = Par::domain(d);
    let e = d.lain("est");
    let solid = match &d.wfx {
        Some(w) => Some(w.clone()),
        None => k.model.solid.get(&d.id).is_some_and(|s| s.1.is_ok()).then(|| "solid domain".into()),
    };
    let r = k.taksir.toko.as_ref().and_then(|t| t.terakhir(&d.id).cloned());
    let salin = e["src"].as_str().and_then(|s| s.split_once("(disalin dari ")).map_or(String::new(), |x| format!(", dari {}", x.1.trim_end_matches(')')));
    [
        k.kurang(d).is_none().then(|| "siap".into()),
        solid,
        p.as_ref().map(|p| if p.l > 0.0 { format!("{} m", a(p.l, 2)) } else { "sampel asli".into() }),
        p.as_ref().map(|p| if p.tc > 0.0 { format!("{} {}", a(p.tc, 2), p.el) } else { "tanpa".into() }),
        p.as_ref().map(|p| format!("nugget {}, {} m", a(p.m.c0, 2), a(p.m.a.iter().copied().fold(0.0, f64::max), 0))),
        p.as_ref().map(|p| format!("{} pass, {}{salin}", p.pass.len(), if p.hard { "hard" } else { "soft" })),
        r.map(|r| format!("run {}, {} blok", r["id"], a(r["nEst"].as_f64().unwrap_or(0.0), 0))),
    ]
}
/// Judul kolom status dan tahap yang dibuka bila selnya diklik.
pub const KOLOM: [(&str, usize); 7] = [("Status", crate::taksir::JALANKAN), ("Batas", 1), ("Komposit", KOMPOSIT), ("Top-cut", KOMPOSIT), ("Variogram", VARIOGRAM), ("Parameter", PARAMETER), ("Run terakhir", LAPORAN)];
