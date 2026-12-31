//! Tab Statistik: statistik deskriptif assay mentah atau komposit.
use crate::app::App;
use crate::grafik::{self, Seri, Tanda, angka, ribuan};
use crate::panel::{awas, catatan, utama};
use crate::tema::{self, tebal};
use eframe::egui::{self, Color32, RichText, Ui, vec2};
use nw_core::statistik::{self, Data, Stat};
use nw_core::topcut;

/// titik yang digambar di scatter paling banyak
const MAKS_TITIK: usize = 4000;
/// kelompok yang digambar di box plot dan diberi warna di scatter
const MAKS_KELOMPOK: usize = 12;

#[derive(Clone, PartialEq)]
struct Pilihan {
    assay: bool,
    /// kelompok menurut litologi, bukan domain
    litologi: bool,
    domain: Option<String>,
    unsur: String,
    /// sumbu y scatter
    lawan: String,
    log: bool,
    bobot: bool,
    bench: f64,
}
pub struct StatUi {
    p: Pilihan,
    data: Data,
    /// keadaan data saat `data` dibaca
    kunci: Option<(u64, [usize; 6], bool, String)>,
    hasil: Option<(Pilihan, Hasil)>,
}
impl Default for StatUi {
    fn default() -> Self {
        let p = Pilihan { assay: true, litologi: false, domain: None, unsur: String::new(), lawan: String::new(), log: true, bobot: true, bench: 5.0 };
        StatUi { p, data: Data::default(), kunci: None, hasil: None }
    }
}
struct Hasil {
    baris: Vec<usize>,
    lubang: usize,
    unsur: Vec<(usize, Stat)>,
    kelompok: Vec<(String, Stat)>,
    histogram: Vec<(f64, f64, usize)>,
    prob: Vec<[f64; 2]>,
    bench: Vec<(f64, Stat)>,
    korelasi: Vec<Vec<(f64, usize)>>,
    /// per kelompok, sudah di skala sumbu
    sebar: Vec<(String, Vec<[f64; 2]>)>,
    sebar_semua: usize,
}
fn nama(n: &str, litologi: bool) -> &str {
    if !n.is_empty() { n } else if litologi { "Tanpa kode" } else { "Di luar domain" }
}
fn hitung(d: &Data, p: &Pilihan) -> Hasil {
    let baris: Vec<usize> = (0..d.baris.len()).filter(|&i| p.domain.as_ref().is_none_or(|x| *x == d.baris[i].domain)).collect();
    let cari = |n: &str| d.unsur.iter().position(|u| u.0 == n).unwrap_or(0);
    let (x, y) = (cari(&p.unsur), cari(&p.lawan));
    let v: Vec<f64> = d.nilai(&baris, x, false).into_iter().map(|v| v.0).collect();
    let mut kelompok: Vec<_> = d.kelompok(&baris, p.litologi).into_iter().filter_map(|(n, r)| Some((n, statistik::stat(&d.nilai(&r, x, p.bobot))?, r))).collect();
    kelompok.sort_by_key(|k| std::cmp::Reverse(k.1.n));
    let f = |v: f64| if p.log { if v > 0.0 { v.log10() } else { f64::NAN } } else { v };
    let titik = |r: &[usize]| -> Vec<[f64; 2]> { r.iter().map(|&i| [f(d.baris[i].v[x]), f(d.baris[i].v[y])]).filter(|t| t[0].is_finite() && t[1].is_finite()).collect() };
    let mut sebar: Vec<(String, Vec<[f64; 2]>)> = kelompok.iter().take(MAKS_KELOMPOK).map(|k| (k.0.clone(), titik(&k.2))).collect();
    let sebar_semua: usize = sebar.iter().map(|s| s.1.len()).sum();
    let tiap = sebar_semua.div_ceil(MAKS_TITIK).max(1);
    sebar.iter_mut().for_each(|s| s.1 = s.1.iter().copied().step_by(tiap).collect());
    Hasil {
        lubang: baris.iter().map(|&i| d.baris[i].lubang.as_str()).collect::<std::collections::HashSet<_>>().len(),
        unsur: (0..d.unsur.len()).filter_map(|u| Some((u, statistik::stat(&d.nilai(&baris, u, p.bobot))?))).collect(),
        kelompok: kelompok.into_iter().map(|k| (k.0, k.1)).collect(),
        histogram: topcut::histogram(&v, 30, p.log),
        prob: topcut::log_prob(&v),
        bench: d.bench(&baris, x, p.bobot, p.bench),
        korelasi: (0..d.unsur.len()).map(|a| (0..d.unsur.len()).map(|b| if b < a { d.spearman(&baris, a, b) } else { (f64::NAN, 0) }).collect()).collect(),
        sebar,
        sebar_semua,
        baris,
    }
}
/// Tanda sumbu log10: 1, 2, 5 per dekade.
fn dekade() -> Vec<(f64, String)> {
    (-6..=6).flat_map(|k| [1.0, 2.0, 5.0].map(|m| ((m * 10f64.powi(k)).log10(), angka(m * 10f64.powi(k))))).collect()
}

impl App {
    fn data_statistik(&self, assay: bool) -> Data {
        if assay {
            return Data::assay(&self.bor, if self.par.dari_wireframe { &self.padat } else { &[] }, (&self.par.unsur, self.par.persen));
        }
        let mut l = vec![(self.par.unsur.as_str(), self.par.persen, self.k.isi.as_slice(), &self.tanda)];
        l.extend(self.lembar.iter().filter(|l| !l.k.is_empty()).map(|l| (l.unsur.as_str(), l.persen, l.k.as_slice(), &l.tanda)));
        Data::komposit(&l)
    }
    /// Data dan hasil untuk pilihan yang sedang dipakai; dihitung ulang hanya bila ada yang berubah.
    fn siapkan_statistik(&mut self) {
        let mut s = std::mem::take(&mut self.stat);
        if s.p.assay && !self.bor.siap() {
            s.p.assay = false;
        } else if !s.p.assay && self.k.isi.is_empty() {
            s.p.assay = true;
        }
        let kunci = (self.adegan.versi, [self.bor.collar.len(), self.bor.survey.len(), self.bor.assay.len(), self.bor.geo.len(), self.k.isi.len(), self.padat.len()], s.p.assay, self.par.unsur.clone());
        if s.kunci.as_ref() != Some(&kunci) {
            s.data = self.data_statistik(s.p.assay);
            if !s.data.unsur.iter().any(|u| u.0 == s.p.unsur) {
                s.p.unsur = s.data.unsur[0].0.clone();
            }
            (s.kunci, s.hasil) = (Some(kunci), None);
        }
        let d = &s.data;
        let (dom, lit) = (d.baris.iter().any(|b| !b.domain.is_empty()), d.baris.iter().any(|b| !b.litologi.is_empty()));
        s.p.litologi = lit && (s.p.litologi || !dom);
        if s.p.domain.as_ref().is_some_and(|x| !d.baris.iter().any(|b| b.domain == *x)) {
            s.p.domain = None;
        }
        if s.p.lawan == s.p.unsur || !d.unsur.iter().any(|u| u.0 == s.p.lawan) {
            s.p.lawan = d.unsur.iter().find(|u| u.0 != s.p.unsur).map_or(s.p.unsur.clone(), |u| u.0.clone());
        }
        if s.hasil.as_ref().is_none_or(|h| h.0 != s.p) {
            s.hasil = Some((s.p.clone(), hitung(d, &s.p)));
        }
        self.stat = s;
    }
    pub(crate) fn csv_statistik(&mut self) -> String {
        self.siapkan_statistik();
        let s = &self.stat;
        statistik::csv(&s.data, &s.hasil.as_ref().unwrap().1.baris, s.p.assay && s.p.bobot, s.p.litologi)
    }
    pub(crate) fn ada_statistik(&self) -> bool {
        self.bor.siap() || !self.k.isi.is_empty()
    }

    pub(crate) fn isi_statistik(&mut self, ui: &mut Ui) {
        ui.label(tebal("Statistik deskriptif").size(17.0));
        if !self.ada_statistik() {
            return catatan(ui, "Buka data bor (collar dan assay) atau komposit dulu.");
        }
        self.siapkan_statistik();
        let (assay, komposit) = (self.bor.siap(), !self.k.isi.is_empty());
        let mut simpan = false;
        // domain berwarna sama dengan di 3D; litologi menurut urutan
        let mut urut = self.tanda.nama.clone();
        urut.extend(self.padat.iter().map(|p| p.nama.clone()).filter(|n| !self.tanda.nama.contains(n)));
        let s = &mut self.stat;
        let d = &s.data;
        let h = &s.hasil.as_ref().unwrap().1;
        let p = &mut s.p;
        let litologi = p.litologi;
        let warna = |i: usize, n: &str| match if litologi { Some(i) } else { urut.iter().position(|x| x == n) } {
            Some(i) if i < tema::DOMAIN.len() => tema::DOMAIN[i],
            _ => tema::redup(),
        };
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(assay, |ui| ui.selectable_value(&mut p.assay, true, "Assay mentah")).response.on_disabled_hover_text("Perlu collar dan assay");
            ui.add_enabled_ui(komposit, |ui| ui.selectable_value(&mut p.assay, false, "Komposit")).response.on_disabled_hover_text("Belum ada komposit");
            ui.separator();
            let kombo = |ui: &mut Ui, id: &str, t: &str, v: &mut String| {
                ui.label(t);
                egui::ComboBox::from_id_salt(id).width(80.0).selected_text(v.clone()).show_ui(ui, |ui| d.unsur.iter().for_each(|u| { ui.selectable_value(v, u.0.clone(), &u.0); }));
            };
            kombo(ui, "stat unsur", "Unsur", &mut p.unsur);
            let dom: std::collections::BTreeSet<&str> = d.baris.iter().map(|b| b.domain.as_str()).collect();
            if dom.iter().any(|d| !d.is_empty()) {
                ui.label("Domain");
                egui::ComboBox::from_id_salt("stat domain").width(110.0).selected_text(p.domain.as_deref().map_or("Semua", |d| if d.is_empty() { "Di luar domain" } else { d })).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.domain, None, "Semua");
                    for x in dom {
                        ui.selectable_value(&mut p.domain, Some(x.into()), if x.is_empty() { "Di luar domain" } else { x });
                    }
                });
                if d.baris.iter().any(|b| !b.litologi.is_empty()) {
                    ui.label("Kelompok");
                    ui.selectable_value(&mut p.litologi, false, "Domain");
                    ui.selectable_value(&mut p.litologi, true, "Litologi");
                }
            }
            ui.checkbox(&mut p.log, "Skala log");
            if p.assay {
                ui.checkbox(&mut p.bobot, "Bobot panjang").on_hover_text("Interval yang lebih panjang berbobot lebih besar. Histogram dan probability plot tetap per sampel.");
            }
            simpan = ui.button("Simpan CSV").clicked();
        });
        let sat = |u: usize| if d.unsur[u].1 { "%" } else { "g/t" };
        let u = d.unsur.iter().position(|u| u.0 == p.unsur).unwrap_or(0);
        let satuan = format!("{} ({})", d.unsur[u].0, sat(u));
        let berbobot = p.assay && p.bobot;
        let apa = if p.assay { "sampel" } else { "komposit" };
        let m = if p.assay { format!(", {} m", ribuan(h.baris.iter().map(|&i| d.baris[i].panjang).sum(), 0)) } else { String::new() };
        ui.label(format!("{} {apa} dari {} lubang{m}.", nw_core::js::ribuan(h.baris.len()), nw_core::js::ribuan(h.lubang)));
        if d.tanpa_collar > 0 && p.assay {
            awas(ui, format!("{} interval dilewati karena lubangnya tidak ada di collar.", nw_core::js::ribuan(d.tanpa_collar)));
        }
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        let tabel = |ui: &mut Ui, id: &str, awal: &str, l: &mut dyn Iterator<Item = (String, Option<Color32>, &Stat)>| {
            egui::Grid::new(id).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                for t in [awal, "n", if berbobot { "Panjang (m)" } else { "" }, "Min", "P25", "Median", "Rata-rata", "P75", "P97,5", "Maks", "SD", "CV"].into_iter().filter(|t| !t.is_empty()) {
                    ui.label(tebal(t));
                }
                ui.end_row();
                for (n, w, s) in l {
                    ui.horizontal(|ui| {
                        if let Some(w) = w {
                            ui.colored_label(w, "■");
                        }
                        ui.label(n);
                    });
                    ui.monospace(nw_core::js::ribuan(s.n));
                    if berbobot {
                        ui.monospace(ribuan(s.bobot, 0));
                    }
                    for x in [s.min, s.p[1], s.p[2], s.rata, s.p[3], s.p[4], s.maks, s.sd, s.cv()] {
                        ui.monospace(angka(x));
                    }
                    ui.end_row();
                }
            });
        };
        ui.add_space(8.0);
        ui.label(tebal("Per unsur"));
        tabel(ui, "stat unsur", "Unsur", &mut h.unsur.iter().map(|(u, s)| (format!("{} ({})", d.unsur[*u].0, sat(*u)), None, s)));
        if h.unsur.iter().all(|x| x.0 != u) {
            awas(ui, format!("Tidak ada kadar {} di pilihan ini.", d.unsur[u].0));
        } else {
            ui.add_space(12.0);
            ui.label(tebal(format!("Sebaran {}", d.unsur[u].0)));
            ui.allocate_ui(vec2(lebar, 0.0), |ui| {
                grafik::histogram(ui, 230.0, &satuan, &format!("Jumlah {apa}"), &h.histogram, p.log, None);
                ui.add_space(6.0);
                let persen = [0.1, 1.0, 10.0, 50.0, 90.0, 99.0, 99.9].map(|q: f64| (nw_core::dukungan::kuantil(q / 100.0), ribuan(q, if q < 1.0 || q > 99.0 { 1 } else { 0 }))).to_vec();
                grafik::sebar(ui, 250.0, "Peluang kumulatif (%)", &format!("{satuan}, skala log"), &[Seri { nama: "", warna: tema::pri(), garis: false, putus: false, titik: h.prob.clone() }], false, None, None, Tanda::Daftar(persen), Tanda::Daftar(dekade()));
            });
            ui.add_space(12.0);
            let kel = if p.litologi { "litologi" } else { "domain" };
            ui.label(tebal(format!("{} per {kel}", d.unsur[u].0)));
            let l: Vec<(&str, Color32, &Stat)> = h.kelompok.iter().take(MAKS_KELOMPOK).enumerate().map(|(i, (n, s))| (nama(n, p.litologi), warna(i, n), s)).collect();
            ui.allocate_ui(vec2(lebar, 0.0), |ui| grafik::kotak(ui, &satuan, &l, p.log));
            catatan(ui, "Kotak = P25 – P75, garis tengah = median, ujung = P2,5 – P97,5, titik = rata-rata.");
            ui.add_space(4.0);
            tabel(ui, "stat kelompok", if p.litologi { "Litologi" } else { "Domain" }, &mut h.kelompok.iter().enumerate().map(|(i, (n, s))| (nama(n, p.litologi).to_string(), Some(warna(i, n)), s)));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(tebal(format!("Rata-rata {} per bench", d.unsur[u].0)));
                ui.add(egui::DragValue::new(&mut p.bench).range(0.5..=100.0).speed(0.1).max_decimals(1).prefix("tinggi ").suffix(" m"));
            });
            ui.allocate_ui(vec2(lebar, 0.0), |ui| {
                let t = |f: &dyn Fn(&Stat) -> f64| h.bench.iter().map(|(z, s)| [f(s), z + p.bench / 2.0]).collect::<Vec<_>>();
                grafik::sebar(ui, 300.0, &satuan, "Elevasi (m)", &[Seri { nama: "Median", warna: tema::emas(), garis: true, putus: true, titik: t(&|s| s.p[2]) }, Seri { nama: "Rata-rata", warna: tema::pri(), garis: true, putus: false, titik: t(&|s| s.rata) }], false, None, None, Tanda::Otomatis, Tanda::Otomatis);
            });
        }
        if d.unsur.len() > 1 {
            ui.add_space(12.0);
            ui.label(tebal("Korelasi antar unsur (Spearman)"));
            egui::Grid::new("stat kor").spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("");
                d.unsur[..d.unsur.len() - 1].iter().for_each(|u| { ui.label(tebal(&u.0)); });
                ui.end_row();
                for a in 1..d.unsur.len() {
                    ui.label(tebal(&d.unsur[a].0));
                    for b in 0..a {
                        let (r, n) = h.korelasi[a][b];
                        let c = if r.is_nan() { Color32::TRANSPARENT } else { if r < 0.0 { tema::merah() } else { tema::pri() }.gamma_multiply(0.6 * r.abs() as f32) };
                        let t = if r.is_nan() { "-".into() } else { ribuan(r, 2) };
                        let kotak = ui.add_sized(vec2(58.0, 24.0), egui::Label::new(RichText::new(t).monospace().color(tema::tx()).background_color(c)));
                        if kotak.on_hover_text(format!("{} pasang. Klik untuk melihat scatter.", nw_core::js::ribuan(n))).interact(egui::Sense::click()).clicked() {
                            (p.unsur, p.lawan) = (d.unsur[b].0.clone(), d.unsur[a].0.clone());
                        }
                    }
                    ui.end_row();
                }
            });
            catatan(ui, "1 = naik bersama, -1 = berlawanan. Perlu paling sedikit 8 pasang nilai.");
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(tebal(format!("{} lawan", d.unsur[u].0)));
                egui::ComboBox::from_id_salt("stat lawan").width(80.0).selected_text(p.lawan.clone()).show_ui(ui, |ui| d.unsur.iter().filter(|u| u.0 != p.unsur).for_each(|u| { ui.selectable_value(&mut p.lawan, u.0.clone(), &u.0); }));
            });
            let y = d.unsur.iter().position(|u| u.0 == p.lawan).unwrap_or(0);
            let l: Vec<Seri> = h.sebar.iter().enumerate().map(|(i, (n, t))| Seri { nama: if h.sebar.len() > 1 { nama(n, p.litologi) } else { "" }, warna: warna(i, n), garis: false, putus: false, titik: t.clone() }).collect();
            let sumbu = || if p.log { Tanda::Daftar(dekade()) } else { Tanda::Otomatis };
            ui.allocate_ui(vec2(lebar, 0.0), |ui| grafik::sebar(ui, 320.0, &satuan, &format!("{} ({})", d.unsur[y].0, sat(y)), &l, false, None, None, sumbu(), sumbu()));
            let n: usize = h.sebar.iter().map(|s| s.1.len()).sum();
            if n < h.sebar_semua {
                catatan(ui, format!("Digambar {} dari {} titik.", nw_core::js::ribuan(n), nw_core::js::ribuan(h.sebar_semua)));
            }
        }
        if simpan {
            let s = self.csv_statistik();
            self.simpan("nugget_wolf_statistik.csv", s);
        }
    }

    pub(crate) fn prop_statistik(&mut self, ui: &mut Ui) {
        ui.heading("Statistik deskriptif");
        catatan(ui, "Ringkasan kadar sebelum estimasi: per unsur, per domain atau litologi, dan per bench, dari assay mentah atau komposit.");
        catatan(ui, "Assay dibobot panjang intervalnya; komposit dianggap sama panjang. Persentil memakai bobot yang sama.");
        catatan(ui, "Nilai di bawah batas deteksi sudah dipakai separuhnya sejak impor. Interval tanpa assay tidak dihitung.");
        catatan(ui, "Kadar di sini belum dipotong top-cut dan belum di-decluster, jadi rata-ratanya bukan kadar endapan.");
        ui.add_space(4.0);
        if ui.add_enabled(!self.k.isi.is_empty(), utama("Lanjut ke Top-cut")).on_disabled_hover_text("Perlu komposit").clicked() {
            self.tab = crate::app::Tab::TopCut;
        }
    }
}
