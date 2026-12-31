//! Tab Statistik: dashboard statistik deskriptif assay mentah atau komposit, satu layar tanpa menggulung.
use crate::app::App;
use crate::dasbor;
use crate::grafik::{angka, ribuan};
use crate::panel::{catatan, utama};
use crate::tema::{self, tebal};
use eframe::egui::{self, Color32, Rect, Ui, UiBuilder, pos2, vec2};
use nw_core::js::ribuan as bulat;
use nw_core::statistik::{self, Data, Stat};
use nw_core::topcut;
use std::collections::BTreeSet;

/// titik yang digambar di scatter paling banyak
const MAKS_TITIK: usize = 4000;
/// kelompok yang digambar di Q-Q plot, box and whisker, dan scatter
const MAKS_KELOMPOK: usize = 8;
/// sumbu y scatter selain unsur
const ELEVASI: &str = "Elevasi";

#[derive(Clone, PartialEq)]
struct Pilihan {
    assay: bool,
    /// kelompok menurut litologi, bukan domain
    litologi: bool,
    domain: Option<String>,
    /// saringan litologi
    lit: Option<String>,
    unsur: String,
    /// sumbu y scatter: unsur lain atau `ELEVASI`
    lawan: String,
    log: bool,
    bobot: bool,
    pearson: bool,
    /// tinggi bench; kosong = dipilih supaya semua bench muat
    bench: Option<f64>,
}
#[derive(Clone, Copy, PartialEq)]
enum JenisQq {
    Lognormal,
    Normal,
    Peluang,
}
pub struct StatUi {
    p: Pilihan,
    qq: JenisQq,
    /// kartu ringkasan sedang memperlihatkan bench
    lihat_bench: bool,
    data: Data,
    /// keadaan data saat `data` dibaca
    kunci: Option<(u64, [usize; 6], bool, String)>,
    hasil: Option<(Pilihan, Hasil)>,
}
impl Default for StatUi {
    fn default() -> Self {
        let p = Pilihan { assay: true, litologi: false, domain: None, lit: None, unsur: String::new(), lawan: String::new(), log: true, bobot: true, pearson: false, bench: None };
        StatUi { p, qq: JenisQq::Lognormal, lihat_bench: false, data: Data::default(), kunci: None, hasil: None }
    }
}
/// titik Q-Q yang sudah ditipiskan, rata-rata, simpangan baku
type Qq = (Vec<[f64; 2]>, f64, f64);
struct Grup {
    nama: String,
    stat: Stat,
    /// jumlah per kelas histogram
    kelas: Vec<usize>,
    /// normal, lognormal
    qq: [Qq; 2],
    whisker: [f64; 2],
    luar: Vec<f64>,
    sebar: Vec<[f64; 2]>,
}
struct Temuan {
    awas: bool,
    judul: String,
    ket: String,
}
struct Hasil {
    baris: Vec<usize>,
    lubang: usize,
    semua: Option<Stat>,
    /// urut dari sampel terbanyak, di luar domain paling akhir
    grup: Vec<Grup>,
    /// tepi kelas histogram
    batas: Vec<f64>,
    tinggi_bench: f64,
    bench: Vec<(f64, usize, f64, f64)>,
    korelasi: Vec<Vec<(f64, usize)>>,
    sebar_semua: usize,
    /// sumbu scatter yang memakai skala log
    sebar_log: [bool; 2],
    temuan: Vec<Temuan>,
}
fn nama(n: &str, litologi: bool) -> &str {
    if !n.is_empty() { n } else if litologi { "Tanpa kode" } else { "Di luar domain" }
}
fn satuan(d: &Data, u: usize) -> &'static str {
    if d.unsur[u].1 { "%" } else { "g/t" }
}
/// Titik yang berhimpit di layar dibuang; ujungnya, yang jarang, tetap utuh.
fn tipis((t, m, s): Qq) -> Qq {
    let (Some(a), Some(b)) = (t.first().copied(), t.last().copied()) else { return (t, m, s) };
    let langkah = [0.012, 0.01 * (b[1] - a[1])];
    let mut o = vec![a];
    for t in t {
        let l = o[o.len() - 1];
        if t[0] - l[0] >= langkah[0] || t[1] - l[1] > langkah[1] {
            o.push(t);
        }
    }
    (o, m, s)
}
fn hitung(d: &Data, p: &Pilihan) -> Hasil {
    let baris: Vec<usize> = (0..d.baris.len()).filter(|&i| p.domain.as_ref().is_none_or(|x| *x == d.baris[i].domain) && p.lit.as_ref().is_none_or(|x| *x == d.baris[i].litologi)).collect();
    let x = d.unsur.iter().position(|u| u.0 == p.unsur).unwrap_or(0);
    let y = d.unsur.iter().position(|u| u.0 == p.lawan);
    let nilai = |r: &[usize]| -> Vec<f64> { d.nilai(r, x, false).into_iter().map(|v| v.0).collect() };
    let semua = statistik::stat(&d.nilai(&baris, x, p.bobot));
    // skala log hanya untuk kadar yang memang melebar; elevasi selalu lurus
    let lebar = |u: usize| p.log && statistik::stat(&d.nilai(&baris, u, false)).is_some_and(|s| s.cv() > 1.0);
    let sebar_log = [lebar(x), y.is_some_and(lebar)];
    let titik = |r: &[usize]| -> Vec<[f64; 2]> {
        let f = |v: f64, log: bool| if !log { v } else if v > 0.0 { v.log10() } else { f64::NAN };
        r.iter().map(|&i| &d.baris[i]).map(|b| [f(b.v[x], sebar_log[0]), f(y.map_or(b.z, |y| b.v[y]), sebar_log[1])]).filter(|t| t[0].is_finite() && t[1].is_finite()).collect()
    };
    let h = topcut::histogram(&nilai(&baris), 24, p.log);
    let batas: Vec<f64> = h.iter().map(|h| h.0).chain(h.last().map(|h| h.1)).collect();
    let mut kelompok: Vec<_> = d.kelompok(&baris, p.litologi).into_iter().filter_map(|(n, r)| Some((n, statistik::stat(&d.nilai(&r, x, p.bobot))?, r))).collect();
    kelompok.sort_by_key(|k| (k.0.is_empty(), std::cmp::Reverse(k.1.n)));
    let mut grup: Vec<Grup> = kelompok.iter().enumerate().map(|(i, (n, s, r))| {
        let v = nilai(r);
        let mut kelas = vec![0; h.len()];
        v.iter().filter(|v| !p.log || **v > 0.0).for_each(|v| kelas[batas.partition_point(|b| b <= v).clamp(1, h.len()) - 1] += 1);
        let gambar = i < MAKS_KELOMPOK;
        let (whisker, luar) = if gambar { statistik::whisker(&v, s.p[1], s.p[3], p.log && s.p[1] > 0.0) } else { Default::default() };
        let qq = if gambar { [false, true].map(|log| tipis(statistik::qq(&v, log))) } else { Default::default() };
        Grup { nama: n.clone(), stat: *s, kelas, qq, whisker, luar, sebar: if gambar { titik(r) } else { vec![] } }
    }).collect();
    let sebar_semua: usize = grup.iter().map(|g| g.sebar.len()).sum();
    let tiap = sebar_semua.div_ceil(MAKS_TITIK).max(1);
    grup.iter_mut().for_each(|g| g.sebar = g.sebar.iter().copied().step_by(tiap).collect());
    let z = baris.iter().filter(|&&i| d.baris[i].v[x].is_finite() && d.baris[i].z.is_finite()).map(|&i| d.baris[i].z).fold((f64::INFINITY, f64::NEG_INFINITY), |a, z| (a.0.min(z), a.1.max(z)));
    let tinggi_bench = p.bench.unwrap_or_else(|| [1.0, 2.0, 2.5, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0, 100.0].into_iter().find(|h| (z.1 / h).floor() - (z.0 / h).floor() < 13.0).unwrap_or(200.0));
    Hasil {
        lubang: baris.iter().map(|&i| d.baris[i].lubang.as_str()).collect::<std::collections::HashSet<_>>().len(),
        bench: d.bench(&baris, x, p.bobot, tinggi_bench).into_iter().map(|(z, s)| (z, s.n, s.rata, s.p[2])).collect(),
        korelasi: (0..d.unsur.len()).map(|a| (0..a).map(|b| d.korelasi(&baris, a, b, p.pearson)).collect()).collect(),
        temuan: if semua.is_some() { temuan(d, p, &baris, x, &kelompok) } else { vec![] },
        semua,
        grup,
        batas,
        tinggi_bench,
        sebar_semua,
        sebar_log,
        baris,
    }
}
/// Hal yang perlu dilihat sebelum estimasi, dari yang paling penting.
fn temuan(d: &Data, p: &Pilihan, baris: &[usize], x: usize, kelompok: &[(String, Stat, Vec<usize>)]) -> Vec<Temuan> {
    let (mut o, sat, apa) = (vec![], satuan(d, x), if p.assay { "sampel" } else { "komposit" });
    let mut tambah = |awas: bool, judul: String, ket: String| o.push(Temuan { awas, judul, ket });
    if d.tanpa_collar > 0 && p.assay {
        tambah(true, format!("{} interval tanpa collar", bulat(d.tanpa_collar)), "lubangnya tidak ada di collar, jadi tidak ikut dihitung".into());
    }
    let (dalam, luar): (Vec<usize>, Vec<usize>) = baris.iter().filter(|&&i| d.baris[i].v[x].is_finite()).partition(|&&i| !d.baris[i].domain.is_empty());
    if let Some(m) = statistik::stat(&d.nilai(&dalam, x, p.bobot)).map(|s| s.p[2]) {
        let tinggi: Vec<usize> = luar.into_iter().filter(|&i| d.baris[i].v[x] >= m).collect();
        if let Some(&t) = tinggi.iter().max_by(|a, b| d.baris[**a].v[x].total_cmp(&d.baris[**b].v[x])) {
            tambah(true, format!("{} {apa} ≥ {} {sat} di luar domain", bulat(tinggi.len()), angka(m)), format!("batasnya median di dalam domain; tertinggi {} {sat}, RL {} m", angka(d.baris[t].v[x]), ribuan(d.baris[t].z, 0)));
        }
    }
    if let Some((n, s, r)) = kelompok.iter().filter(|k| (p.litologi || !k.0.is_empty() || kelompok.len() == 1) && k.1.n >= 30 && k.1.cv() > 1.5).max_by(|a, b| a.1.cv().total_cmp(&b.1.cv())) {
        let mut m: Vec<(f64, f64)> = d.nilai(r, x, p.bobot).into_iter().map(|v| (v.0, v.0 * v.1)).collect();
        m.sort_by(|a, b| b.0.total_cmp(&a.0));
        let bagian = 100.0 * m[..5].iter().map(|m| m.1).sum::<f64>() / m.iter().map(|m| m.1).sum::<f64>();
        tambah(true, format!("CV {} {}, dipengaruhi kadar ekstrem", nama(n, p.litologi), angka(s.cv())), format!("5 {apa} tertinggi = {} % metal; periksa top-cut", ribuan(bagian, 0)));
    }
    let jarang: Vec<(&str, usize)> = d.unsur.iter().enumerate().filter(|u| u.0 != x).map(|(u, n)| (n.0.as_str(), baris.iter().filter(|&&i| d.baris[i].v[u].is_finite()).count())).filter(|n| n.1 * 2 < baris.len()).collect();
    let bagian = |n: usize| ribuan(100.0 * n as f64 / baris.len() as f64, 0);
    match jarang[..] {
        [] => {}
        [(n, ada)] => tambah(true, format!("{n} hanya ada di {} % interval", bagian(ada)), format!("{} dari {}", bulat(ada), bulat(baris.len()))),
        _ => tambah(true, format!("{} unsur terisi kurang dari separuh interval", jarang.len()), jarang.iter().map(|(n, ada)| format!("{n} {} %", bagian(*ada))).collect::<Vec<_>>().join(", ")),
    }
    let sedikit: Vec<&str> = kelompok.iter().filter(|k| k.1.n < 30).map(|k| nama(&k.0, p.litologi)).collect();
    if !sedikit.is_empty() {
        tambah(true, format!("Kurang dari 30 {apa}: {}", sedikit.join(", ")), "statistiknya belum bisa diandalkan".into());
    }
    let kosong = baris.iter().filter(|&&i| d.baris[i].v[x].is_nan()).count();
    if kosong > 0 {
        tambah(false, format!("{} interval tanpa {}", bulat(kosong), d.unsur[x].0), "tidak ikut dihitung".into());
    }
    let nol = baris.iter().filter(|&&i| d.baris[i].v[x] <= 0.0).count();
    if nol > 0 && p.log {
        tambah(false, format!("{} {apa} berkadar nol", bulat(nol)), "ikut dihitung, tetapi tidak tergambar di skala log".into());
    }
    let cv: Vec<_> = kelompok.iter().filter(|k| !k.0.is_empty() && k.1.n >= 30).collect();
    if cv.len() > 1 {
        let m = cv.iter().max_by(|a, b| a.1.cv().total_cmp(&b.1.cv())).unwrap();
        tambah(false, format!("CV {}", cv.iter().map(|k| format!("{} {}", k.0, ribuan(k.1.cv(), 2))).collect::<Vec<_>>().join(", ")), format!("variasi terbesar di {}", m.0));
    }
    o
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
        if s.p.lit.as_ref().is_some_and(|x| !d.baris.iter().any(|b| b.litologi == *x)) {
            s.p.lit = None;
        }
        if s.p.lawan == s.p.unsur || s.p.lawan != ELEVASI && !d.unsur.iter().any(|u| u.0 == s.p.lawan) {
            s.p.lawan = d.unsur.iter().find(|u| u.0 != s.p.unsur).map_or(ELEVASI.into(), |u| u.0.clone());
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
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, tema::bilah());
        if !self.ada_statistik() {
            egui::Frame::new().inner_margin(16).show(ui, |ui| {
                ui.label(tebal("Statistik deskriptif").size(17.0));
                catatan(ui, "Buka data bor (collar dan assay) atau komposit dulu.");
            });
            return;
        }
        self.siapkan_statistik();
        let tinggi = ui.available_height() - 24.0;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| egui::Frame::new().inner_margin(12).show(ui, |ui| self.dasbor(ui, tinggi)));
    }
    /// `tinggi` = tinggi layar yang tersedia; dashboard mengisinya pas, dan baru menggulung bila layarnya terlalu kecil.
    fn dasbor(&mut self, ui: &mut Ui, tinggi: f32) {
        const SELA: f32 = 8.0;
        let (assay, komposit) = (self.bor.siap(), !self.k.isi.is_empty());
        let (mut simpan, mut foto) = (false, false);
        // domain berwarna sama dengan di 3D; litologi menurut abjad, tidak berubah saat disaring
        let mut urut = self.tanda.nama.clone();
        urut.extend(self.padat.iter().map(|p| p.nama.clone()).filter(|n| !self.tanda.nama.contains(n)));
        let s = &mut self.stat;
        let (d, h, p) = (&s.data, &s.hasil.as_ref().unwrap().1, &mut s.p);
        let dom: BTreeSet<&str> = d.baris.iter().map(|b| b.domain.as_str()).collect();
        let lit: BTreeSet<&str> = d.baris.iter().map(|b| b.litologi.as_str()).collect();
        let (ada_dom, ada_lit) = (dom.iter().any(|d| !d.is_empty()), lit.iter().any(|l| !l.is_empty()));
        let litologi = p.litologi;
        if litologi {
            urut = lit.iter().filter(|l| !l.is_empty()).map(|l| l.to_string()).collect();
        }
        let warna = |n: &str| urut.iter().position(|x| x == n).and_then(|i| tema::DOMAIN.get(i).copied()).unwrap_or(Color32::from_gray(150));
        let u = d.unsur.iter().position(|u| u.0 == p.unsur).unwrap_or(0);
        let (sat, apa) = (satuan(d, u), if p.assay { "sampel" } else { "komposit" });
        let berbobot = p.assay && p.bobot;
        let atas = ui.cursor().top();
        let lebar = ui.available_width();
        let kolom = if lebar < 620.0 { 1 } else if lebar < 940.0 { 2 } else { 3 };

        ui.horizontal_wrapped(|ui| {
            ui.label(tebal("Statistik deskriptif").size(17.0));
            ui.add_space(6.0);
            ui.add_enabled_ui(assay, |ui| ui.selectable_value(&mut p.assay, true, "Assay mentah")).response.on_disabled_hover_text("Perlu collar dan assay");
            ui.add_enabled_ui(komposit, |ui| ui.selectable_value(&mut p.assay, false, "Komposit")).response.on_disabled_hover_text("Belum ada komposit");
            ui.separator();
            if d.unsur.len() <= 7 {
                d.unsur.iter().for_each(|x| { ui.selectable_value(&mut p.unsur, x.0.clone(), &x.0); });
            } else {
                egui::ComboBox::from_id_salt("stat unsur").width(80.0).selected_text(format!("Unsur {}", p.unsur)).show_ui(ui, |ui| d.unsur.iter().for_each(|x| { ui.selectable_value(&mut p.unsur, x.0.clone(), &x.0); }));
            }
            ui.separator();
            for (ada, id, isi, v, l) in [(ada_dom, "Domain", &dom, &mut p.domain, false), (ada_lit, "Litologi", &lit, &mut p.lit, true)] {
                if ada {
                    let t = v.as_deref().map_or(format!("{id}: semua"), |v| nama(v, l).to_string());
                    egui::ComboBox::from_id_salt(id).width(105.0).selected_text(t).show_ui(ui, |ui| {
                        ui.selectable_value(v, None, "Semua");
                        isi.iter().for_each(|x| { ui.selectable_value(v, Some(x.to_string()), nama(x, l)); });
                    });
                }
            }
            egui::containers::menu::MenuButton::new("Opsi ▾").config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)).ui(ui, |ui| {
                ui.checkbox(&mut p.log, "Skala log");
                if p.assay {
                    ui.checkbox(&mut p.bobot, "Bobot panjang").on_hover_text("Interval yang lebih panjang berbobot lebih besar. Histogram dan Q-Q plot tetap per sampel.");
                }
                let mut sendiri = p.bench.is_none();
                if ui.checkbox(&mut sendiri, "Tinggi bench otomatis").changed() {
                    p.bench = (!sendiri).then_some(h.tinggi_bench);
                }
                if let Some(b) = &mut p.bench {
                    ui.add(egui::DragValue::new(b).range(0.5..=200.0).speed(0.1).max_decimals(1).prefix("Tinggi bench ").suffix(" m"));
                }
            });
            ui.menu_button("Ekspor ▾", |ui| {
                simpan = ui.button("Tabel statistik (CSV)").clicked();
                foto = ui.button("Gambar dashboard (PNG)").clicked();
            });
        });
        let Some(semua) = &h.semua else {
            ui.add_space(12.0);
            crate::panel::awas(ui, format!("Tidak ada kadar {} di pilihan ini.", d.unsur[u].0));
            return;
        };

        // semua kartu ditaruh di kisi: enam angka kunci, temuan, lalu enam grafik
        let mut y = ui.cursor().top() + 3.0;
        let x0 = ui.cursor().left();
        let kisi = |y: f32, n: usize, t: f32, i: usize| {
            let w = (lebar - SELA * (n - 1) as f32) / n as f32;
            Rect::from_min_size(pos2(x0 + (w + SELA) * (i % n) as f32, y + (t + SELA) * (i / n) as f32), vec2(w, t))
        };
        let nk = [2, 3, 6][kolom - 1];
        let cv = semua.cv();
        let kunci = [
            ("Rata-rata", angka(semua.rata), sat, if berbobot { "dibobot panjang" } else { "tanpa bobot" }.to_string()),
            ("Median", angka(semua.p[2]), sat, format!("P25 {} · P75 {}", angka(semua.p[1]), angka(semua.p[3]))),
            ("CV", ribuan(cv, 2), "", if cv < 0.5 { "rendah" } else if cv < 1.0 { "sedang" } else if cv < 2.0 { "tinggi" } else { "sangat tinggi" }.into()),
            ("P97,5", angka(semua.p[4]), sat, format!("2,5 % {apa} di atas ini")),
            ("Maksimum", angka(semua.maks), sat, if semua.rata > 0.0 { format!("{} × rata-rata", ribuan(semua.maks / semua.rata, if semua.maks < 10.0 * semua.rata { 1 } else { 0 })) } else { String::new() }),
            (if p.assay { "Sampel berkadar" } else { "Komposit berkadar" }, bulat(semua.n), "", format!("{} % dari {}", ribuan(100.0 * semua.n as f64 / h.baris.len() as f64, 0), bulat(h.baris.len()))),
        ];
        for (i, (j, n, s, k)) in kunci.iter().enumerate() {
            dasbor::kunci(ui, kisi(y, nk, 74.0, i), j, n, s, k);
        }
        y += (74.0 + SELA) * (6 / nk) as f32;
        let nt = h.temuan.len().min(3);
        if nt > 0 {
            let k = nt.min(kolom);
            for (i, t) in h.temuan.iter().take(nt).enumerate() {
                let r = kisi(y, k, 44.0, i);
                dasbor::temuan(ui, r, t.awas, &t.judul, &t.ket);
            }
            y += (44.0 + SELA) * nt.div_ceil(k) as f32;
        }
        let baris = 6usize.div_ceil(kolom);
        let t = ((atas + tinggi - 18.0 - y) / baris as f32 - SELA).max(if kolom == 1 { 280.0 } else { 215.0 });
        let sumbu = format!("{} ({sat}){}", d.unsur[u].0, if p.log { ", skala log" } else { "" });
        let kel = if litologi { "litologi" } else { "domain" };
        let gambar: Vec<&_> = h.grup.iter().take(MAKS_KELOMPOK).collect();
        let banyak = d.unsur.len() > 1;

        let r = dasbor::kartu(ui, kisi(y, kolom, t, 0), &format!("Histogram {}", d.unsur[u].0), |_| {});
        let l: Vec<_> = h.grup.iter().map(|g| (nama(&g.nama, litologi).to_string(), warna(&g.nama), g.kelas.clone())).collect();
        dasbor::legenda(ui, Rect::from_min_max(pos2(r.left() + 120.0, r.top() - 27.0), pos2(r.right(), r.top() - 3.0)), &l.iter().map(|l| (l.0.clone(), l.1)).collect::<Vec<_>>());
        dasbor::histogram(ui, r, &sumbu, &h.batas, &l, p.log, &[(semua.p[2], "Median"), (semua.rata, "Rata-rata"), (semua.p[4], "P97,5")]);

        let jenis = &mut s.qq;
        let r = dasbor::kartu(ui, kisi(y, kolom, t, 1), "Q-Q plot", |ui| {
            for (j, n) in [(JenisQq::Peluang, "Probability"), (JenisQq::Normal, "Normal"), (JenisQq::Lognormal, "Lognormal")] {
                ui.selectable_value(jenis, j, n);
            }
        });
        let log = match jenis {
            JenisQq::Lognormal => true,
            JenisQq::Normal => false,
            JenisQq::Peluang => p.log,
        };
        let l: Vec<_> = gambar.iter().map(|g| { let q = &g.qq[log as usize]; dasbor::Qq { nama: nama(&g.nama, litologi), warna: warna(&g.nama), titik: &q.0, rata: q.1, sd: q.2 } }).collect();
        dasbor::qq(ui, r, &format!("{} ({sat})", d.unsur[u].0), &l, log, *jenis == JenisQq::Peluang);

        let r = dasbor::kartu(ui, kisi(y, kolom, t, 2), "Box and whisker", |ui| {
            if ada_dom && ada_lit {
                ui.selectable_value(&mut p.litologi, true, "Litologi");
                ui.selectable_value(&mut p.litologi, false, "Domain");
            } else {
                catatan(ui, format!("per {kel}"));
            }
        });
        let l: Vec<_> = gambar.iter().map(|g| dasbor::Kotak { nama: nama(&g.nama, litologi), warna: warna(&g.nama), n: g.stat.n, p: [g.stat.p[1], g.stat.p[2], g.stat.p[3]], rata: g.stat.rata, whisker: g.whisker, luar: &g.luar }).collect();
        dasbor::kotak(ui, r, &format!("{} ({sat})", d.unsur[u].0), &l, p.log);

        if banyak {
            let r = dasbor::kartu(ui, kisi(y, kolom, t, 3), "Matriks korelasi", |ui| {
                ui.selectable_value(&mut p.pearson, true, "Pearson");
                ui.selectable_value(&mut p.pearson, false, "Spearman").on_hover_text("Dari peringkat, tahan terhadap kadar ekstrem");
            });
            let n: Vec<&str> = d.unsur.iter().map(|u| u.0.as_str()).collect();
            let pilih = (u, d.unsur.iter().position(|u| u.0 == p.lawan).unwrap_or(u));
            if let Some((a, b)) = dasbor::matriks(ui, r, &n, &h.korelasi, pilih) {
                (p.unsur, p.lawan) = (d.unsur[a].0.clone(), d.unsur[b].0.clone());
            }
        }
        let bench = |ui: &mut Ui, r: Rect| dasbor::bench(ui, r, &format!("Rata-rata {} ({sat})", d.unsur[u].0), h.tinggi_bench, &h.bench);
        if !banyak {
            let r = dasbor::kartu(ui, kisi(y, kolom, t, 3), &format!("{} per bench", d.unsur[u].0), |ui| catatan(ui, format!("tinggi {} m", ribuan(h.tinggi_bench, if h.tinggi_bench.fract() == 0.0 { 0 } else { 1 }))));
            bench(ui, r);
        }

        let digambar: usize = h.grup.iter().map(|g| g.sebar.len()).sum();
        let lawan = p.lawan.clone();
        let r = dasbor::kartu(ui, kisi(y, kolom, t, 4), &format!("Scatter: {} lawan", d.unsur[u].0), |ui| {
            egui::ComboBox::from_id_salt("stat lawan").width(70.0).selected_text(&lawan).show_ui(ui, |ui| {
                d.unsur.iter().map(|u| u.0.as_str()).filter(|n| *n != p.unsur).chain([ELEVASI]).for_each(|n| { ui.selectable_value(&mut p.lawan, n.to_string(), n); });
            });
            if digambar < h.sebar_semua {
                catatan(ui, format!("{} dari {} titik", bulat(digambar), bulat(h.sebar_semua)));
            }
        });
        let judul = |n: &str, s: &str, log: bool| format!("{n} ({s}){}", if log { ", skala log" } else { "" });
        let y2 = d.unsur.iter().position(|u| u.0 == lawan).map_or("RL (m)".into(), |y| judul(&d.unsur[y].0, satuan(d, y), h.sebar_log[1]));
        dasbor::sebar(ui, r, [&judul(&d.unsur[u].0, sat, h.sebar_log[0]), &y2], &gambar.iter().map(|g| (nama(&g.nama, litologi), warna(&g.nama), g.sebar.as_slice())).collect::<Vec<_>>(), h.sebar_log);

        let lihat = &mut s.lihat_bench;
        let r = dasbor::kartu(ui, kisi(y, kolom, t, 5), &if banyak && *lihat { format!("{} per bench", d.unsur[u].0) } else { format!("Ringkasan {kel}") }, |ui| {
            if banyak {
                ui.selectable_value(lihat, true, "Per bench");
                ui.selectable_value(lihat, false, "Tabel");
            }
        });
        if banyak && *lihat {
            bench(ui, r);
        } else {
            let l: Vec<_> = h.grup.iter().map(|g| (nama(&g.nama, litologi), warna(&g.nama), g.stat.n, [g.stat.rata, g.stat.p[2], g.stat.p[4], g.stat.maks, g.stat.cv()])).collect();
            let saring = if litologi { &mut p.lit } else { &mut p.domain };
            let ket = if saring.is_some() { "Klik lagi untuk kembali ke semua.".to_string() } else { format!("Klik satu {kel} untuk menyaring semua grafik.") };
            if let Some(i) = dasbor::tabel(ui, r, if litologi { "Litologi" } else { "Domain" }, &ket, &l) {
                *saring = if saring.is_some() { None } else { Some(h.grup[i].nama.clone()) };
            }
        }

        let bawah = y + (t + SELA) * baris as f32;
        let mut kaki = format!("{} {} dari {} lubang. {}belum top-cut, belum decluster.", bulat(h.baris.len()), if p.assay { "interval" } else { "komposit" }, bulat(h.lubang), if berbobot { "Dibobot panjang, " } else { "Tanpa bobot, " });
        if h.grup.len() > MAKS_KELOMPOK {
            kaki += &format!(" Q-Q, box, dan scatter: {MAKS_KELOMPOK} dari {} {kel} terbanyak.", h.grup.len());
        }
        if h.temuan.len() > nt {
            kaki += &format!(" Catatan lain: {}.", h.temuan[nt..].iter().map(|t| t.judul.as_str()).collect::<Vec<_>>().join("; "));
        }
        if !banyak {
            kaki += " Matriks korelasi muncul bila datanya lebih dari satu unsur.";
        }
        let q = Rect::from_min_size(pos2(x0, bawah - 2.0), vec2(lebar, 18.0));
        ui.scope_builder(UiBuilder::new().max_rect(q), |ui| ui.add(egui::Label::new(egui::RichText::new(kaki).size(11.5).color(tema::redup())).truncate()));
        ui.expand_to_include_rect(q);
        if simpan {
            let s = self.csv_statistik();
            self.simpan("nugget_wolf_statistik.csv", s);
        }
        if foto {
            self.minta_foto(ui.ctx());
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

#[cfg(test)]
mod uji {
    use super::*;
    use nw_core::statistik::Baris;

    #[test]
    fn hitungan_dashboard() {
        let b = |i: usize| Baris { lubang: format!("L{}", i % 4), panjang: 1.0, z: 100.0 - (i % 50) as f64, domain: if i < 100 { "ORE" } else { "" }.into(), litologi: String::new(), v: vec![if i == 199 { f64::NAN } else if i == 150 { 40.0 } else { (i % 100 + 1) as f64 / 10.0 }, if i < 60 { i as f64 } else { f64::NAN }] };
        let d = Data { unsur: vec![("Au".into(), false), ("Ag".into(), false)], baris: (0..200).map(b).collect(), tanpa_collar: 0 };
        let mut p = StatUi::default().p;
        (p.unsur, p.lawan) = ("Au".into(), "Ag".into());
        let h = hitung(&d, &p);
        assert_eq!(h.grup.iter().map(|g| (g.nama.as_str(), g.stat.n)).collect::<Vec<_>>(), [("ORE", 100), ("", 99)]);
        // tiap sampel masuk tepat satu kelas histogram, juga yang terkecil dan terbesar
        assert!(h.batas.len() == 25 && h.grup.iter().all(|g| g.kelas.iter().sum::<usize>() == g.stat.n));
        assert_eq!((h.sebar_semua, h.lubang, h.korelasi[1][0].1), (60, 4, 60));
        // elevasi 51 sampai 100 = 11 bench 5 m
        assert_eq!((h.tinggi_bench, h.bench.len(), h.bench.iter().map(|b| b.1).sum::<usize>()), (5.0, 11, 199));
        // median ORE 5,0: di luar domain, sampel 149 sampai 198 mencapainya; tertinggi sampel 150
        let j: Vec<&str> = h.temuan.iter().map(|t| t.judul.as_str()).collect();
        assert_eq!(j, ["50 sampel ≥ 5,00 g/t di luar domain", "Ag hanya ada di 30 % interval", "1 interval tanpa Au"]);
        assert!(h.temuan[0].ket.contains("tertinggi 40,0 g/t, RL 100 m"), "{}", h.temuan[0].ket);
        // disaring ke satu domain, lalu scatter terhadap elevasi
        (p.domain, p.lawan) = (Some("ORE".into()), ELEVASI.into());
        let h = hitung(&d, &p);
        assert_eq!((h.grup.len(), h.sebar_semua, h.sebar_log, h.grup[0].sebar[0]), (1, 100, [false; 2], [0.1, 100.0]));
    }
}
