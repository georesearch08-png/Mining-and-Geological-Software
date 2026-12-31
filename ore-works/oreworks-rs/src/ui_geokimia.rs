//! Tab "Statistik deskriptif" (HTML: Dashboard geokimia) jendela Analisis (HTML `gdRender` dan panel-panelnya). Grafik digambar dalam
//! koordinat viewBox SVG HTML lalu diskalakan ke lebar panel.
use crate::{App, Kunci};
use crate::tema;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke};
use oreworks::geokimia::{self as gk, gd_f, DataGd, Gd, ParamOx, Rasio};
use oreworks::statistik::{self as sk, Kel};
use std::sync::Arc;

#[derive(Default)]
pub struct StateGd {
    pub g: Gd,
    pub px: ParamOx,
    pub c: Arc<DataGd>,
    sig: u64,
    pub l_oxb: bool,
    pub l_oxs: bool,
    rasio_teks: String,
    pesan: String,
    ox_a: String,
    ox_b: String,
    t: Tampil,
    /// komposit terakhir: (sidik data, panjang, kelompok) → data
    kmp: Option<((u64, u64, String), Arc<DataGd>)>,
}

impl StateGd {
    /// data yang ditampilkan: assay mentah atau kompositnya
    fn data(&mut self) -> Arc<DataGd> {
        if self.t.komp <= 0.0 {
            return self.c.clone();
        }
        self.g.rapikan(&self.c);
        let kunci = (self.sig, self.t.komp.to_bits(), self.g.grp.clone());
        if self.kmp.as_ref().is_none_or(|k| k.0 != kunci) {
            self.kmp = Some((kunci, Arc::new(sk::komposit(&self.c, self.t.komp, &self.g.grp))));
        }
        self.kmp.as_ref().unwrap().1.clone()
    }
}

/// pilihan kartu statistik deskriptif
#[derive(Clone, Default, PartialEq)]
struct Tampil {
    /// kelompok yang diklik di tabel ringkasan (menyaring semua grafik)
    kel: String,
    /// Q-Q plot: "" = lognormal, "nor", "prob"
    qq: String,
    pearson: bool,
    /// kartu korelasi menampilkan bench; None = otomatis (bench bila unsur kurang dari 3)
    bench: Option<bool>,
    /// sumbu Y scatter = RL; None = otomatis (RL bila hanya satu unsur)
    y_rl: Option<bool>,
    /// tabel ringkasan per unsur, bukan per kelompok
    per_unsur: bool,
    /// panjang komposit (m); 0 = assay mentah
    komp: f64,
}

fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// warna data (unsur, kelompok) sebagai garis / isi grafik di atas kartu
fn tanda(c: u32) -> Color32 {
    tema::terbaca(hex(c), tema::kertas(), 3.0)
}
/// warna data sebagai huruf kecil di atas kartu
fn huruf(c: u32) -> Color32 {
    tema::terbaca(hex(c), tema::kertas(), 4.5)
}
fn pudar(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
/// (isi, huruf) sel korelasi: biru = positif, merah = negatif, makin kuat makin pekat
fn sel_korelasi(v: f64, latar: Color32) -> (Color32, Color32) {
    let dasar = if v >= 0.0 { hex(0x1f6feb) } else { hex(0xe34948) };
    let isi = tema::campur_c(latar, dasar, 0.06 + v.abs() * 0.85);
    (isi, tema::hitam_putih(isi))
}

/// kanvas berkoordinat viewBox
struct Vb {
    p: egui::Painter,
    o: Pos2,
    s: f32,
}

impl Vb {
    fn baru(ui: &mut egui::Ui, w: f64, h: f64, maks: f32) -> (Vb, egui::Response) {
        let lebar = ui.available_width().min(maks).max(120.0);
        let s = lebar / w as f32;
        let (r, resp) = ui.allocate_exact_size(egui::vec2(lebar, h as f32 * s), egui::Sense::hover());
        let p = ui.painter_at(r.expand(2.0));
        (Vb { p, o: r.min, s }, resp)
    }
    /// kanvas berukuran piksel (skala 1) selebar kartu
    fn piksel(ui: &mut egui::Ui, h: f64) -> (Vb, egui::Response, f64) {
        let w = ui.available_width().max(120.0) as f64;
        let (v, resp) = Vb::baru(ui, w, h, f32::INFINITY);
        (v, resp, w)
    }
    /// kanvas yang sama, dipotong ke kotak (x, y, w, h)
    fn potong(&self, x: f64, y: f64, w: f64, h: f64) -> Vb {
        Vb { p: self.p.with_clip_rect(Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h)).intersect(self.p.clip_rect())), o: self.o, s: self.s }
    }
    /// sub-kanvas bergeser (dx, dy) satuan viewBox
    fn geser(&self, dx: f64, dy: f64) -> Vb {
        Vb { p: self.p.clone(), o: self.pt(dx, dy), s: self.s }
    }
    fn pt(&self, x: f64, y: f64) -> Pos2 {
        Pos2::new(self.o.x + x as f32 * self.s, self.o.y + y as f32 * self.s)
    }
    fn garis(&self, x1: f64, y1: f64, x2: f64, y2: f64, c: Color32, w: f32) {
        self.p.line_segment([self.pt(x1, y1), self.pt(x2, y2)], Stroke::new(w, c));
    }
    fn kotak(&self, x: f64, y: f64, w: f64, h: f64, isi: Color32, garis: Option<Color32>, rad: f32) {
        let r = Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h));
        self.p.rect_filled(r, rad * self.s, isi);
        if let Some(g) = garis {
            self.p.rect_stroke(r, rad * self.s, Stroke::new(1.0, g), egui::StrokeKind::Inside);
        }
    }
    /// teks gaya SVG (y = garis dasar); jangkar "start" / "middle" / "end"
    fn teks(&self, x: f64, y: f64, t: &str, jangkar: &str, ukuran: f32, c: Color32) {
        let a = match jangkar {
            "middle" => Align2::CENTER_BOTTOM,
            "end" => Align2::RIGHT_BOTTOM,
            _ => Align2::LEFT_BOTTOM,
        };
        let f = (ukuran * self.s).max(8.0);
        self.p.text(self.pt(x, y) + egui::vec2(0.0, f * 0.22), a, t, FontId::proportional(f), c);
    }
    fn teks_tegak(&self, x: f64, y: f64, t: &str, ukuran: f32, c: Color32) {
        let f = (ukuran * self.s).max(8.0);
        let g = self.p.layout_no_wrap(t.to_string(), FontId::proportional(f), c);
        let w = g.size().x;
        let h = g.size().y;
        let q = self.pt(x, y);
        self.p.add(egui::epaint::TextShape::new(Pos2::new(q.x - h / 2.0, q.y + w / 2.0), g, c).with_angle(-std::f32::consts::FRAC_PI_2));
    }
    fn titik(&self, x: f64, y: f64, r: f32, c: Color32) {
        self.p.circle_filled(self.pt(x, y), r * self.s, c);
    }
    fn jalur(&self, v: &[(f64, f64)], c: Color32, w: f32, putus: bool) {
        let pts: Vec<Pos2> = v.iter().map(|q| self.pt(q.0, q.1)).collect();
        if pts.len() < 2 {
            return;
        }
        if putus {
            self.p.extend(egui::Shape::dashed_line(&pts, Stroke::new(w, c), 5.0 * self.s, 3.0 * self.s));
        } else {
            self.p.add(egui::Shape::line(pts, Stroke::new(w, c)));
        }
    }
}

/// tik sumbu; rentang log yang sempit (≤ 2 dekade) memakai 1-2-5 supaya tidak hanya satu dua label
fn tik(lo: f64, hi: f64, log: bool) -> Vec<f64> {
    if log && lo > 0.0 && hi / lo <= 100.0 {
        let t: Vec<f64> = (lo.log10().floor() as i32..=hi.log10().ceil() as i32).flat_map(|k| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(k))).filter(|x| (lo * 0.999..=hi * 1.001).contains(x)).collect();
        if t.len() >= 2 {
            return t;
        }
    }
    gk::tik(lo, hi, log, 4)
}

struct Ax {
    x: Box<dyn Fn(f64) -> f64>,
    y: Box<dyn Fn(f64) -> f64>,
}

/// `gdAxes`; `xtik` = tampilkan label tik X, `ytik` = tampilkan label tik Y
#[allow(clippy::too_many_arguments)]
fn sumbu(v: &Vb, w: f64, h: f64, pd: [f64; 4], xr: (f64, f64), yr: (f64, f64), xl: bool, yl: bool, xlab: &str, ylab: &str, yf: Option<&dyn Fn(f64) -> String>, xtik: bool, ytik: bool) -> Ax {
    let [l, t, r, b] = pd;
    let x = gk::skala(xr.0, xr.1, l, w - r, xl);
    let y = gk::skala(yr.0, yr.1, h - b, t, yl);
    for q in tik(yr.0, yr.1, yl) {
        let yy = y(q);
        v.garis(l, yy, w - r, yy, tema::garis_halus(), 1.0);
        if ytik {
            v.teks(l - 4.0, yy + 3.0, &yf.map(|f| f(q)).unwrap_or_else(|| gd_f(q, None)), "end", 9.5, tema::redup());
        }
    }
    let mut ujung = f64::NEG_INFINITY;
    for q in tik(xr.0, xr.1, xl) {
        let xx = x(q);
        if xtik {
            v.garis(xx, t, xx, h - b, tema::garis_halus(), 1.0);
            // label yang menabrak label sebelumnya dilewati
            let nm = gd_f(q, None);
            let lb = nm.len() as f64 * 2.7;
            if xx - lb > ujung + 3.0 {
                v.teks(xx, h - b + 12.0, &nm, "middle", 9.5, tema::redup());
                ujung = xx + lb;
            }
        }
    }
    v.kotak(l, t, w - l - r, h - t - b, Color32::TRANSPARENT, Some(tema::garis()), 0.0);
    if !xlab.is_empty() {
        v.teks((l + w - r) / 2.0, h - 2.0, xlab, "middle", 10.5, tema::redup());
    }
    if !ylab.is_empty() {
        v.teks_tegak(10.0, (t + h - b) / 2.0, ylab, 10.5, tema::redup());
    }
    Ax { x: Box::new(x), y: Box::new(y) }
}

fn catatan(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(10.5).color(tema::redup()));
}

fn panel<S>(ui: &mut egui::Ui, judul: &str, st: &mut S, ktrl: impl FnOnce(&mut egui::Ui, &mut S), isi: impl FnOnce(&mut egui::Ui, &mut S)) {
    egui::Frame::new().stroke(Stroke::new(1.0, tema::garis())).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 6)).fill(tema::kertas()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if !judul.is_empty() {
                ui.label(RichText::new(judul).strong().color(tema::teks()));
            }
            ktrl(ui, st);
        });
        isi(ui, st);
    });
}

fn seg(ui: &mut egui::Ui, v: &mut String, op: &[(&str, &str)]) {
    for (k, t) in op {
        if ui.selectable_label(v == k, *t).clicked() {
            *v = k.to_string();
        }
    }
}

fn pilih(ui: &mut egui::Ui, id: &str, v: &mut String, op: &[(String, String)]) -> bool {
    pilih_l(ui, id, v, op, 110.0)
}

/// `pilih` dengan lebar tetap (teks panjang dipotong), untuk kepala kartu yang sempit
fn pilih_l(ui: &mut egui::Ui, id: &str, v: &mut String, op: &[(String, String)], lebar: f32) -> bool {
    let t = op.iter().find(|x| &x.0 == v).map(|x| x.1.clone()).unwrap_or_else(|| v.clone());
    let mut ubah = false;
    let mut cb = egui::ComboBox::from_id_salt(id).selected_text(t).width(lebar);
    if lebar < 110.0 {
        cb = cb.truncate();
    }
    cb.show_ui(ui, |ui| {
        for (k, nm) in op {
            if ui.selectable_label(v == k, nm).clicked() && v != k {
                *v = k.clone();
                ubah = true;
            }
        }
    });
    ubah
}

fn op_el(el: &[String]) -> Vec<(String, String)> {
    el.iter().map(|e| (e.clone(), e.clone())).collect()
}

impl App {
    /// `gdData` (di-cache per tanda tangan data Analisis + pengaturan oksidasi)
    pub(crate) fn gd_hitung(&mut self) {
        let Some(p) = self.proj.clone() else { return };
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let sf: Vec<bool> = (0..p.permukaan.len()).map(|i| self.on_(Kunci::Permukaan(i))).collect();
        (self.an.versi, format!("{:?}", self.an.gd.px), sf).hash(&mut h);
        let s = h.finish() | 1;
        if s == self.an.gd.sig {
            return;
        }
        self.an.gd.sig = s;
        let onv: Vec<bool> = (0..p.dataset.len()).map(|i| self.on_(Kunci::Dataset(i))).collect();
        let dson = |i: usize| onv[i];
        let la = oreworks::ekspor::lubang_aktif(&p, &dson);
        let hs: Vec<oreworks::analisis::LubangA> = la.iter().map(|(h, _)| oreworks::analisis::LubangA::dari(h, h.au.clone())).collect();
        let mut fm: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
        for (i, d) in p.dataset.iter().enumerate() {
            if onv[i] {
                for h in &d.lubang {
                    fm.insert(h.id.as_str(), d.pemetaan);
                }
            }
        }
        let lg: Vec<gk::LubangGd> = hs.iter().map(|h| gk::LubangGd { h, fm: fm.get(h.id.as_str()).copied().unwrap_or(false) }).collect();
        let aa = oreworks::ekspor::interval_aktif(&p, &dson, |d| &d.ael);
        let ga = oreworks::ekspor::interval_aktif(&p, &dson, |d| &d.geo);
        let am = aa.into_iter().collect();
        let gm = ga.into_iter().collect();
        let icm = self.an.ic.iter().cloned().collect();
        let mut gcat = Vec::new();
        let mut dlx = Vec::new();
        for (i, d) in p.dataset.iter().enumerate() {
            if onv[i] {
                gcat.extend(d.gcat.iter().cloned());
                dlx.extend(d.dlx.iter().cloned());
            }
        }
        let dr = self.drape_sekarang();
        let tf = |e: f64, n: f64| dr.z_topo_min(e, n);
        let c = gk::data(&lg, &am, &gm, &icm, &gcat, &dlx, p.origin, &tf, &self.an.gd.px);
        let l0 = self.an.lapis.clone();
        self.an.lapis = Arc::new(oreworks::analisis::Lapis {
            oxb: c.ox.iter().map(|o| o.pb).collect(),
            oxs: c.ox.iter().filter_map(|o| o.pt).collect(),
            sig_ox: s,
            ..(*l0).clone()
        });
        self.an.gd.c = Arc::new(c);
    }

    pub(crate) fn gd_tulis(&mut self, ox: bool) {
        let gd = &mut self.an.gd;
        let c = gd.data();
        if ox {
            let t = gk::csv_ox(&c.ox);
            self.gis_tulis("Batas_oksidasi_per_lubang.csv", t.as_bytes(), true);
        } else {
            let r = gk::saring(&c, &gd.g);
            let st: Vec<(String, gk::Stat)> = c.el.iter().filter_map(|&e| gk::stat_v(&gk::nilai(&c, &r, e, &gd.g)).map(|s| (c.nama[e].clone(), s))).collect();
            let t = gk::csv_stat(&st);
            let nm = if gd.t.komp > 0.0 { format!("Statistik_geokimia_komposit_{}m.csv", gd.t.komp) } else { "Statistik_geokimia.csv".into() };
            self.gis_tulis(&nm, t.as_bytes(), true);
        }
    }
}

/// isi tab; mengembalikan permintaan CSV (Some(false) = statistik, Some(true) = oksidasi) dan ubah-data (oksidasi)
pub(crate) fn tab_gd(ui: &mut egui::Ui, a: &mut crate::ui_analisis::StateAnalisis) -> Option<bool> {
    let mut csv = None;
    let az0 = a.az;
    let baru = a.gd.g.sc.is_empty();
    let c = a.gd.data();
    if c.s.is_empty() {
        ui.label(RichText::new("Belum ada sampel assay. Impor dataset bor (Collar, Survey, Assay, Geologi) lewat menu Data bor → Impor tabel, atau kirim channel ke dataset dari Pemetaan → 4 · Ekspor & layout.").color(tema::redup()));
        return None;
    }
    let s = &mut a.gd;
    let gkk = s.g.rapikan(&c);
    if baru {
        // warna Scatter awal = kelompok utama, sama dengan grafik di sebelahnya
        s.g.sc = s.g.grp.clone();
    }
    let el = c.el_nama();
    let rt = gk::rasio(&el, &s.g.cr);
    let r = gk::saring(&c, &s.g);
    let g = &mut s.g;
    // bilah filter
    egui::Frame::new().fill(tema::belang()).stroke(Stroke::new(1.0, tema::garis())).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let srcn: Vec<(String, String)> = [("all", "Semua sumber"), ("GC", "Grade control"), ("EXP", "Eksplorasi"), ("CH", "Channel sampling"), ("GCEXP", "Grade control + eksplorasi")].iter().map(|x| (x.0.to_string(), x.1.to_string())).collect();
            for (k, nm) in [(false, "Assay mentah"), (true, "Komposit")] {
                if ui.selectable_label((s.t.komp > 0.0) == k, nm).clicked() {
                    s.t.komp = if k { 2.0 } else { 0.0 };
                }
            }
            if s.t.komp > 0.0 {
                let mut p = oreworks::bor::js_angka(s.t.komp);
                pilih_l(ui, "gd-komp", &mut p, &["1", "1.5", "2", "3", "5", "10"].map(|x| (x.to_string(), format!("{} m", x.replace('.', ",")))), 60.0);
                s.t.komp = p.parse().unwrap_or(2.0);
            }
            ui.separator();
            ui.label("Sumber");
            pilih(ui, "gd-src", &mut g.src, &srcn);
            ui.label("Kelompok");
            if pilih(ui, "gd-grp", &mut g.grp, &gkk.iter().map(|k| (k.to_string(), gk::grp_nm(k, &c, s.px.fill))).collect::<Vec<_>>()) {
                g.k_grp = g.grp.clone();
                g.sc = g.grp.clone();
                s.t.kel.clear();
            }
            ui.label("Domain");
            let mut od = vec![(String::new(), "Semua".to_string())];
            od.extend(c.doms.iter().map(|d| (d.clone(), d.clone())));
            pilih(ui, "gd-dom", &mut g.dom, &od);
            ui.label("Bench");
            let mut ob = vec![(String::new(), "Semua".to_string())];
            ob.extend(c.benches.iter().map(|b| (b.to_string(), b.to_string())));
            pilih(ui, "gd-bench", &mut g.bench, &ob);
            ui.label("Unsur");
            let e0 = g.x_el.clone();
            if el.len() <= 6 {
                seg(ui, &mut g.x_el, &el.iter().map(|e| (e.as_str(), e.as_str())).collect::<Vec<_>>());
            } else {
                pilih(ui, "gd-el", &mut g.x_el, &op_el(&el));
            }
            if g.x_el != e0 {
                for k in [&mut g.b_el, &mut g.k_el, &mut g.sum_el, &mut g.sx] {
                    *k = g.x_el.clone();
                }
            }
            ui.checkbox(&mut g.log, "Log");
            ui.checkbox(&mut g.w, "Bobot panjang");
            ui.checkbox(&mut g.dl, "DL dihitung");
            if ui.button("⇩ CSV").on_hover_text("Ekspor statistik ke CSV").clicked() {
                csv = Some(false);
            }
        });
    });
    let mut tm = s.t.clone();
    let mut g2 = s.g.clone();
    let og: Vec<(String, String)> = gkk.iter().map(|k| (k.to_string(), gk::grp_nm(k, &c, s.px.fill).split(" (").next().unwrap_or("").to_string())).collect();
    statistik(ui, &c, &r, &mut g2, &mut tm, &rt, &og);
    s.t = tm;
    ui.add_space(6.0);
    let el_st: Vec<(String, gk::Stat)> = c.el.iter().filter_map(|&e| gk::stat_v(&gk::nilai(&c, &r, e, &g2)).map(|x| (c.nama[e].clone(), x))).collect();
    panel(
        ui,
        "Statistik per unsur",
        &mut g2,
        |ui, g2| seg(ui, &mut g2.stat, &[("box", "Box plot"), ("bar", "Batang"), ("his", "Histogram"), ("tab", "Tabel")]),
        |ui, g2| p_stat(ui, &el_st, &c, &r, g2),
    );
    s.g = g2;
    ui.add_space(6.0);
    let mut g2 = s.g.clone();
    let mut tambah = false;
    panel(
        ui,
        "Profil vertikal unsur dan rasio",
        &mut g2,
        |ui, g2: &mut Gd| {
            ui.label(RichText::new("sumbu").size(11.0).color(tema::redup()));
            let mut ax = if g2.pv_dt { "dt".to_string() } else { "rl".to_string() };
            pilih(ui, "gd-pvax", &mut ax, &[("rl".into(), "RL".into()), ("dt".into(), "Kedalaman dari topografi".into())]);
            g2.pv_dt = ax == "dt";
            ui.label(RichText::new("pita").size(11.0).color(tema::redup()));
            let mut b = oreworks::bor::js_angka(g2.pv_b);
            pilih(ui, "gd-pvb", &mut b, &[("2.5".into(), "2,5 m".into()), ("5".into(), "5 m".into()), ("10".into(), "10 m".into()), ("20".into(), "20 m".into())]);
            g2.pv_b = b.parse().unwrap_or(5.0);
            pilih(ui, "gd-pvs", &mut g2.pv_s, &[("mean".into(), "rata2 tertimbang".into()), ("med".into(), "median".into())]);
        },
        |ui, g2: &mut Gd| {
            ui.horizontal_wrapped(|ui| {
                let pe = g2.pv_e.get_or_insert_with(Vec::new);
                for e in &el {
                    let on = pe.contains(e);
                    if ui.selectable_label(on, e).clicked() {
                        if on { pe.retain(|x| x != e) } else { pe.push(e.clone()) }
                    }
                }
                catatan(ui, "rasio");
                let pr = g2.pv_r.get_or_insert_with(Vec::new);
                for x in &rt {
                    let on = pr.contains(&x.k);
                    if ui.selectable_label(on, &x.k).clicked() {
                        if on { pr.retain(|y| y != &x.k) } else { pr.push(x.k.clone()) }
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut s.rasio_teks).hint_text("Ag/Au, (Pb+Zn)/Cu").desired_width(110.0));
                if ui.button("+ rasio sendiri").on_hover_text(format!("Contoh: Ag/Au · (Pb+Zn)/Cu · (Cu+Pb)/(Zn+Au)\nNama unsur: {}", el.join(", "))).clicked() {
                    tambah = true;
                }
                if !s.pesan.is_empty() {
                    ui.label(RichText::new(&s.pesan).color(huruf(0xc0392b)));
                }
            });
            p_pv(ui, &c, &r, g2, &rt);
        },
    );
    if tambah {
        match rasio_sendiri(&s.rasio_teks, &el) {
            Ok(x) => {
                g2.cr.retain(|y| y.k != x.k);
                g2.pv_r.get_or_insert_with(Vec::new).push(x.k.clone());
                g2.cr.push(x);
                s.pesan.clear();
                s.rasio_teks.clear();
            }
            Err(e) => s.pesan = e.into(),
        }
    }
    s.g = g2;
    ui.add_space(6.0);
    let mut g2 = s.g.clone();
    let x = a.og.x.clone();
    panel(
        ui,
        &format!("Ringkasan per {}", match g2.sum_by.as_str() { "dom" => "domain", "lith" => "litologi", _ => "alterasi" }),
        &mut g2,
        |ui, g2: &mut Gd| {
            seg(ui, &mut g2.sum_by, &[("dom", "Domain"), ("lith", "Litologi"), ("alt", "Alterasi")]);
            pilih(ui, "gd-sel", &mut g2.sum_el, &op_el(&el));
            pilih(ui, "gd-sv", &mut g2.sum_v, &[("med".into(), "Median".into()), ("mean".into(), "Rata2 tertimbang".into())]);
        },
        |ui, g2: &mut Gd| p_ringkas(ui, &c, &r, g2, &x),
    );
    let s = &mut a.gd;
    s.g = g2;
    ui.add_space(6.0);
    let mut st9 = (s.px.clone(), s.g.ox_ax.clone());
    let sxn = c.sx.map(|i| c.nama[i].clone());
    panel(
        ui,
        &format!("Batas oksidasi per lubang{}", sxn.as_ref().map(|x| format!(" (dari {x})")).unwrap_or_default()),
        &mut st9,
        |ui, (px, ox_ax)| {
            ui.label(RichText::new("sumber").size(11.0).color(tema::redup()));
            if pilih(ui, "gd-oxsrc", &mut px.src, &[(String::new(), "(pilih)".into()), ("sxs".into(), "SxS".into()), ("ts".into(), "Total Sulphur".into())]) {
                px.a = None;
                px.b = None;
                px.col = if px.src.is_empty() { String::new() } else { el.iter().find(|e| gk::ox_re(&px.src, e)).cloned().unwrap_or_default() };
                s.ox_a.clear();
                s.ox_b.clear();
            }
            if !px.src.is_empty() {
                ui.label(RichText::new("kolom").size(11.0).color(tema::redup()));
                let mut oc = vec![(String::new(), "(pilih)".to_string())];
                oc.extend(op_el(&el));
                pilih(ui, "gd-oxcol", &mut px.col, &oc);
                let (da, db) = (px_def(px, true), px_def(px, false));
                for (lbl, t, v, def) in [("oksida <", &mut s.ox_a, &mut px.a, da), ("sulfida >", &mut s.ox_b, &mut px.b, db)] {
                    ui.label(RichText::new(lbl).size(11.0).color(tema::redup()));
                    if t.is_empty() {
                        *t = gd_f(def, None);
                    }
                    let rr = ui.add(egui::TextEdit::singleline(t).desired_width(42.0));
                    if rr.lost_focus() {
                        let x = oreworks::saring::js_angka(&t.replace(',', "."));
                        *v = x.is_finite().then_some(x);
                        t.clear();
                    }
                    ui.label("%");
                }
            }
            ui.label(RichText::new("sumbu X").size(11.0).color(tema::redup()));
            pilih(ui, "gd-oxax", ox_ax, &[("auto".into(), "Otomatis".into()), ("E".into(), "Easting".into()), ("N".into(), "Northing".into()), ("st".into(), "Azimut Analisis".into())]);
            ui.checkbox(&mut px.fill, format!("isi sampel tanpa {} dari batas lubang", sxn.clone().unwrap_or("data belerang".into()))).on_hover_text("Sampel tanpa SxS memakai zona dari batas lubangnya (untuk kelompok Oksidasi)");
            if ui.small_button("⇩ CSV").clicked() {
                csv = Some(true);
            }
        },
        |ui, (px, ox_ax)| p_ox(ui, &c, &r, px, ox_ax, az0),
    );
    let (px, ox_ax) = st9;
    let s = &mut a.gd;
    s.g.ox_ax = ox_ax;
    s.px = px;
    let g = &a.gd.g;
    let sxn2 = c.sx.map(|i| c.nama[i].clone());
    catatan(
        ui,
        &format!(
            "Sumber: {} · {} · {}{}",
            match g.src.as_str() { "GC" => "Grade control", "EXP" => "Eksplorasi", "CH" => "Channel sampling", "GCEXP" => "Grade control + eksplorasi", _ => "Semua sumber" },
            if g.w { "tertimbang panjang sampel" } else { "per sampel" },
            if g.dl { "nilai DL dihitung" } else { "nilai di batas deteksi dikeluarkan" },
            match &sxn2 {
                Some(x) => format!(" · oksidasi dari {}", ox_txt(x, &a.gd.px)),
                None => " · batas oksidasi: sumber belum dipilih".into(),
            }
        ),
    );
    csv
}

fn px_def(px: &ParamOx, a: bool) -> f64 {
    if a { px.oa() } else { px.ob() }
}

/// `gdOxTxt`
fn ox_txt(c: &str, px: &ParamOx) -> String {
    let (a, b) = (gd_f(px.oa(), None), gd_f(px.ob(), None));
    format!("{c}: < {a} % Oksida · {}> {b} % Sulfida", if px.oa() < px.ob() { format!("{a}–{b} % Transisi · ") } else { String::new() })
}

/// rasio sendiri: "Ag/Au", "(Pb+Zn)/Cu", "(Cu+Pb)/(Zn+Au)"
fn rasio_sendiri(t: &str, el: &[String]) -> Result<Rasio, &'static str> {
    let re = regex::Regex::new(r"^\s*\(?([^()/]+)\)?\s*/\s*\(?([^()/]+)\)?\s*$").unwrap();
    let Some(m) = re.captures(t) else { return Err("Format tidak dikenali.") };
    let pick = |x: &str| -> Vec<Option<String>> {
        x.split('+')
            .map(|s| s.trim().to_lowercase())
            .map(|s| el.iter().find(|e| e.to_lowercase() == s).or_else(|| el.iter().find(|e| e.to_lowercase().starts_with(&s))).cloned())
            .collect()
    };
    let (nu, de) = (pick(&m[1]), pick(&m[2]));
    if nu.iter().chain(de.iter()).any(|x| x.is_none()) {
        return Err("Unsur tidak ditemukan.");
    }
    let nu: Vec<String> = nu.into_iter().flatten().collect();
    let de: Vec<String> = de.into_iter().flatten().collect();
    let k = format!("{}/{}", if nu.len() > 1 { format!("({})", nu.join("+")) } else { nu[0].clone() }, if de.len() > 1 { format!("({})", de.join("+")) } else { de[0].clone() });
    Ok(if de.len() > 1 { Rasio { k, num: nu, den: None, dens: Some(de) } } else { Rasio { k, num: nu, den: Some(de[0].clone()), dens: None } })
}

/// warna kelompok ke-i (`sisa` = abu-abu), dinaikkan kontrasnya terhadap kartu
fn warna_kel(i: usize, sisa: bool) -> Color32 {
    const W: [u32; 10] = [0x1f6feb, 0xeb6834, 0x1baf7a, 0xe87ba4, 0xeda100, 0x8f7cf0, 0x17becf, 0xb5651d, 0xbcbd22, 0xe34948];
    if sisa { tema::redup() } else { tanda(W[i % W.len()]) }
}

/// Kelompok berwarna untuk kartu yang memilih kelompok atau unsur sendiri; kelompok utama memakai warna yang sama
/// dengan grafik lain.
fn kelompok_kartu(d: &Isi, semua: &[(Kel, Color32)], v: &[sk::V], k: &str, grp: &str) -> Vec<(Kel, Color32)> {
    sk::kelompok(d.c, v, k, 10)
        .into_iter()
        .enumerate()
        .map(|(i, q)| {
            let w = semua.iter().find(|x| k == grp && x.0.nama == q.nama).map(|x| x.1).unwrap_or_else(|| warna_kel(i, q.sisa));
            (q, w)
        })
        .collect()
}

/// sampel yang sudah disaring, dikelompokkan, dan diberi warna
struct Isi<'a> {
    c: &'a DataGd,
    r: &'a [usize],
    xi: usize,
    st: gk::Stat,
    /// kelompok dan warnanya (setelah saringan klik)
    kl: &'a [(Kel, Color32)],
    /// sumbu log dipakai; nilai ≤ 0 digambar di `min_pos`
    lg: bool,
    min_pos: f64,
}

impl Isi<'_> {
    fn x(&self, v: f64) -> f64 {
        if self.lg { v.max(self.min_pos) } else { v }
    }
    fn rentang(&self) -> (f64, f64) {
        let (a, b) = (self.x(self.st.min), self.x(self.st.max));
        if self.lg { (a, (b * 1.15).max(a * 1.5)) } else { gk::rentang(&[a, b], false) }
    }
    fn sumbu_teks(&self) -> String {
        let n = gk::nama_unsur(&self.c.nama[self.xi]);
        if self.lg { format!("{n}, {}", crate::bahasa::t("skala log")) } else { n }
    }
}

/// kartu angka kunci: keterangan kecil, angka besar, penjelas
fn angka_kunci(ui: &mut egui::Ui, judul: &str, angka: &str, sat: &str, ket: &str) {
    egui::Frame::new().fill(tema::belang()).stroke(Stroke::new(1.0, tema::garis())).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(RichText::new(judul).size(11.0).color(tema::redup()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(angka).font(tema::tebal(20.0)).color(tema::teks()));
            ui.label(RichText::new(sat).size(11.0).color(tema::redup()));
        });
        ui.add(egui::Label::new(RichText::new(ket).size(11.0).color(tema::redup())).truncate());
    });
}

/// angka kunci, peringatan, enam kartu grafik, dan baris keterangan
fn statistik(ui: &mut egui::Ui, c: &DataGd, r0: &[usize], g: &mut Gd, t: &mut Tampil, rt: &[Rasio], og: &[(String, String)]) {
    let xi = c.idx(&g.x_el).unwrap_or(c.el[0]);
    let v0 = gk::nilai(c, r0, xi, g);
    let semua: Vec<(Kel, Color32)> = sk::kelompok(c, &v0, &g.grp, 10).into_iter().enumerate().map(|(i, k)| { let w = warna_kel(i, k.sisa); (k, w) }).collect();
    if !semua.iter().any(|k| k.0.nama == t.kel) {
        t.kel.clear();
    }
    let kl: Vec<(Kel, Color32)> = semua.iter().filter(|k| t.kel.is_empty() || k.0.nama == t.kel).cloned().collect();
    let r: Vec<usize> = if t.kel.is_empty() { r0.to_vec() } else { r0.iter().copied().filter(|&i| gk::grp_val(&c.s[i], &g.grp, c) == t.kel).collect() };
    let v: Vec<sk::V> = kl.iter().flat_map(|k| k.0.v.iter().copied()).collect();
    let Some(st) = gk::stat_v(&v) else {
        catatan(ui, "Tidak ada nilai.");
        return;
    };
    let min_pos = v.iter().map(|q| q.0).filter(|x| *x > 0.0).fold(f64::INFINITY, f64::min);
    let d = Isi { c, r: &r, xi, st, kl: &kl, lg: g.log && min_pos.is_finite(), min_pos };
    let u = gk::satuan(&g.x_el);
    let f = |x: f64| gd_f(x, None);
    let bulat = |n: usize| oreworks::analisis::ogf(n as f64, 0);
    let lebar = ui.available_width();
    let tampak = ui.clip_rect().height();
    // angka kunci
    let kp: [(&str, String, &str, String); 6] = [
        ("Rata-rata", f(st.mean), u, if g.w { "dibobot panjang" } else { "per sampel" }.into()),
        ("Median", f(st.med), u, format!("P25 {} · P75 {}", f(st.p25), f(st.p75))),
        ("CV", gd_f(st.cv, Some(2)), "", sk::tingkat_cv(st.cv).into()),
        ("P97,5", f(st.p975), u, if g.w { "2,5 % panjang di atas ini" } else { "2,5 % sampel di atas ini" }.into()),
        ("Maksimum", f(st.max), u, format!("{} × rata-rata", f(st.max / st.mean))),
        ("Sampel berkadar", bulat(v.len()), "", format!("{} % dari {} interval", gd_f(v.len() as f64 / r.len().max(1) as f64 * 100.0, Some(0)), bulat(r.len()))),
    ];
    ui.add_space(4.0);
    for baris in kp.chunks(if lebar >= 760.0 { 6 } else { 3 }) {
        ui.columns(baris.len(), |cols| {
            for (ui, k) in cols.iter_mut().zip(baris) {
                angka_kunci(ui, k.0, &k.1, k.2, &k.3);
            }
        });
    }
    // peringatan
    let kel: Vec<Kel> = kl.iter().map(|k| k.0.clone()).collect();
    let pr = sk::peringatan(c, &r, xi, &v, &kel);
    if !pr.is_empty() {
        ui.add_space(3.0);
        ui.columns(pr.len(), |cols| {
            for (ui, p) in cols.iter_mut().zip(&pr) {
                egui::Frame::new().stroke(Stroke::new(1.0, tema::garis())).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let w = if p.awas { huruf(0xeda100) } else { tema::p().aksen_teks };
                        let (q, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        ui.painter().circle_stroke(q.center(), 8.0, Stroke::new(1.4, w));
                        ui.painter().text(q.center(), Align2::CENTER_CENTER, if p.awas { "!" } else { "i" }, tema::tebal(11.0), w);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let j = crate::bahasa::t(&p.judul);
                            ui.add(egui::Label::new(RichText::new(if p.nama.is_empty() { j } else { format!("{}: {j}", p.nama) }).size(12.0).strong().color(tema::teks())).truncate());
                            ui.add(egui::Label::new(RichText::new(&p.ket).size(11.0).color(tema::redup())).truncate());
                        });
                    });
                });
            }
        });
    }
    ui.add_space(4.0);
    // enam kartu: dua baris mengisi sisa tinggi jendela
    let kolom = if lebar >= 900.0 { 3 } else { 2 };
    let h = ((tampak - 190.0) / 2.0 - 58.0).clamp(170.0, 280.0) as f64;
    for awal in (0..6).step_by(kolom) {
        ui.columns(kolom, |cols| {
            for (i, ui) in cols.iter_mut().enumerate() {
                match awal + i {
                    0 => panel(ui, &format!("Histogram {}", g.x_el), &mut (), |ui, _| legenda(ui, d.kl), |ui, _| p_histogram(ui, &d, g.w, h)),
                    1 => panel(ui, "Q-Q plot", t, |ui, t| seg(ui, &mut t.qq, &[("", "Lognormal"), ("nor", "Normal"), ("prob", "Probability")]), |ui, t| p_qq(ui, &d, &t.qq, h)),
                    2 => panel(
                        ui,
                        "Box and whisker",
                        g,
                        |ui, g| {
                            pilih_l(ui, "gd-kel", &mut g.k_el, &op_el(&c.el_nama()), 78.0);
                            pilih_l(ui, "gd-kgrp", &mut g.k_grp, og, 78.0);
                        },
                        |ui, g| p_box(ui, &d, &semua, g, h),
                    ),
                    3 => {
                        let banyak = c.el.len() >= 2;
                        let b = !banyak || t.bench.unwrap_or(c.el.len() < 3);
                        // dua unsur atau lebih: judulnya digantikan pilihan Korelasi / Per bench
                        let judul = if banyak { "" } else { "Per bench" };
                        let mut s = (g.clone(), t.clone());
                        panel(
                            ui,
                            judul,
                            &mut s,
                            |ui, (g, t)| {
                                if banyak {
                                    for (x, nm) in [(false, "Korelasi"), (true, "Per bench")] {
                                        if ui.selectable_label(b == x, nm).clicked() {
                                            t.bench = Some(x);
                                        }
                                    }
                                }
                                if b {
                                    let mut o = op_el(&c.el_nama());
                                    o.extend(rt.iter().map(|x| (x.k.clone(), x.k.clone())));
                                    pilih_l(ui, "gd-bel", &mut g.b_el, &o, 78.0);
                                    pilih_l(ui, "gd-bm", &mut g.bm, &[("id".into(), "dari Hole_ID".into()), ("2.5".into(), "2,5 m".into()), ("5".into(), "5 m".into()), ("10".into(), "10 m".into()), ("20".into(), "20 m".into())], 78.0);
                                } else {
                                    ui.separator();
                                    ui.selectable_value(&mut t.pearson, false, "Spearman");
                                    ui.selectable_value(&mut t.pearson, true, "Pearson");
                                    ui.checkbox(&mut g.cdl, "tanpa DL").on_hover_text("Pasangan yang salah satu nilainya di batas deteksi tidak ikut dihitung");
                                }
                            },
                            |ui, (g, t)| if b { p_bench(ui, c, &r, g, rt, h) } else { p_korelasi(ui, c, &r, g, t, h) },
                        );
                        (*g, *t) = s;
                    }
                    4 => {
                        let mut s = (g.clone(), t.clone());
                        panel(
                            ui,
                            "Scatter",
                            &mut s,
                            |ui, (g, t)| {
                                let o = op_el(&c.el_nama());
                                ui.label("X");
                                pilih_l(ui, "gd-sx", &mut g.sx, &o, 74.0);
                                ui.label("Y");
                                let mut oy = o;
                                oy.push(("\u{1}rl".into(), "RL (m)".into()));
                                let mut y = if t.y_rl.unwrap_or(c.el.len() < 2) { "\u{1}rl".to_string() } else { g.sy.clone() };
                                if pilih_l(ui, "gd-sy", &mut y, &oy, 74.0) {
                                    t.y_rl = Some(y == "\u{1}rl");
                                    if y != "\u{1}rl" {
                                        g.sy = y;
                                    }
                                }
                                ui.label("warna");
                                pilih_l(ui, "gd-sc", &mut g.sc, og, 74.0);
                            },
                            |ui, (g, t)| p_sebar(ui, &d, &semua, g, t.y_rl.unwrap_or(c.el.len() < 2), h),
                        );
                        (*g, *t) = s;
                    }
                    _ => {
                        let mut s = (g.clone(), t.clone());
                        panel(
                            ui,
                            "Ringkasan",
                            &mut s,
                            |ui, (_, t)| {
                                ui.selectable_value(&mut t.per_unsur, false, "Kelompok sampel");
                                ui.selectable_value(&mut t.per_unsur, true, "Semua unsur");
                            },
                            |ui, (g, t)| p_tabel(ui, &d, &semua, g, t, h),
                        );
                        (*g, *t) = s;
                    }
                }
            }
        });
        ui.add_space(4.0);
    }
    let mut ids: Vec<&str> = r.iter().map(|&i| c.s[i].id.as_str()).collect();
    ids.sort();
    ids.dedup();
    let pjg: f64 = r.iter().map(|&i| c.s[i].l).sum();
    let di_dl = v.iter().filter(|q| q.0 <= c.dl[xi]).count() as f64 / v.len() as f64 * 100.0;
    catatan(ui, &format!("{} interval dari {} lubang, {} m; {} % sampel di batas deteksi. Belum top-cut, belum decluster.", bulat(r.len()), bulat(ids.len()), gd_f(pjg, Some(0)), gd_f(di_dl, Some(0))));
    if t.komp > 0.0 {
        catatan(ui, &format!("Komposit {} m dari atas lubang, dipotong di batas kelompok dan domain; sisa kurang dari setengahnya digabung.", gd_f(t.komp, None)));
    }
}

fn legenda(ui: &mut egui::Ui, kl: &[(Kel, Color32)]) {
    for (k, w) in kl {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (q, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
            ui.painter().rect_filled(q, 2.0, *w);
            ui.label(RichText::new(&k.nama).size(11.0).color(tema::redup()));
        });
    }
}

/// tepi grafik kartu: kiri, atas, kanan, bawah
const TEPI: [f64; 4] = [54.0, 8.0, 8.0, 30.0];

fn p_histogram(ui: &mut egui::Ui, d: &Isi, berbobot: bool, h: f64) {
    let (v, resp, w) = Vb::piksel(ui, h);
    let (lo, hi) = d.rentang();
    const NB: usize = 24;
    let sc = gk::skala(lo, hi, 0.0, NB as f64 - 1e-9, d.lg);
    let ix = |x: f64| (sc(d.x(x)).floor().max(0.0) as usize).min(NB - 1);
    let mut n = vec![[(0usize, 0.0); NB]; d.kl.len()];
    for (j, k) in d.kl.iter().enumerate() {
        for q in &k.0.v {
            let s = &mut n[j][ix(q.0)];
            *s = (s.0 + 1, s.1 + q.1);
        }
    }
    let tot = |b: usize| n.iter().map(|x| x[b].1).sum::<f64>();
    let mx = (0..NB).map(tot).fold(1e-9, f64::max);
    // ruang di atas batang untuk label garis acuan
    let total = (0..NB).map(tot).sum::<f64>().max(1e-9);
    let kum = |b: usize| (0..=b).map(tot).sum::<f64>() / total * 100.0;
    let ax = sumbu(&v, w, h, TEPI, (lo, hi), (0.0, mx * 1.25), d.lg, false, &d.sumbu_teks(), if berbobot { "panjang (m)" } else { "n" }, None, true, true);
    let bw = (w - TEPI[0] - TEPI[2]) / NB as f64;
    let mut tip = None;
    for b in 0..NB {
        let x = TEPI[0] + b as f64 * bw;
        let mut dasar = 0.0;
        for (j, k) in d.kl.iter().enumerate() {
            if n[j][b].0 > 0 {
                let (y1, y0) = ((ax.y)(dasar + n[j][b].1), (ax.y)(dasar));
                v.kotak(x + 0.5, y1, bw - 1.0, y0 - y1, k.1, None, 0.0);
                dasar += n[j][b].1;
            }
        }
        if resp.hover_pos().is_some_and(|p| p.x >= v.pt(x, 0.0).x && p.x < v.pt(x + bw, 0.0).x) {
            tip = Some(d.kl.iter().zip(&n).filter(|(_, n)| n[b].0 > 0).map(|(k, n)| format!("{}: n {}", crate::bahasa::t(&k.0.nama), n[b].0)).chain([format!("{}: {} %", crate::bahasa::t("Kumulatif"), gd_f(kum(b), Some(0)))]).collect::<Vec<_>>().join("\n"));
        }
    }
    // kurva kumulatif 0–100 % setinggi grafik
    let kv: Vec<(f64, f64)> = (0..NB).map(|b| (TEPI[0] + (b + 1) as f64 * bw, h - TEPI[3] - kum(b) / 100.0 * (h - TEPI[1] - TEPI[3]))).collect();
    v.jalur(&kv, tema::p().aksen_teks, 1.4, false);
    let mut ujung = [f64::NEG_INFINITY; 3];
    for (nm, x) in [("Median", d.st.med), ("Rata-rata", d.st.mean), ("P97,5", d.st.p975)] {
        let x = (ax.x)(d.x(x));
        v.jalur(&[(x, TEPI[1]), (x, h - TEPI[3])], tema::teks(), 1.0, true);
        // label turun sebaris bila menabrak label sebelumnya, pindah ke kiri garis di tepi kanan
        let lb = nm.len() as f64 * 6.0;
        let kiri = x + lb + 6.0 > w - TEPI[2];
        let (a, b) = if kiri { (x - lb - 4.0, x) } else { (x, x + lb + 4.0) };
        let br = (0..3).find(|&i| ujung[i] < a).unwrap_or(2);
        ujung[br] = b;
        v.teks(if kiri { x - 3.0 } else { x + 3.0 }, TEPI[1] + 11.0 + br as f64 * 12.0, nm, if kiri { "end" } else { "start" }, 10.0, tema::teks());
    }
    if let Some(t) = tip {
        resp.on_hover_text_at_pointer(t);
    }
}

fn p_qq(ui: &mut egui::Ui, d: &Isi, mode: &str, h: f64) {
    let (v, resp, w) = Vb::piksel(ui, h);
    resp.on_hover_text("patahan kemiringan = batas populasi (dasar cut-off / top-cut)");
    let prob = mode == "prob";
    let lg = d.min_pos.is_finite() && if prob { d.lg } else { mode != "nor" };
    let x = |q: f64| if lg { q.max(d.min_pos) } else { q };
    let yr = if lg { (x(d.st.min), (d.st.max * 1.3).max(d.min_pos * 1.5)) } else { gk::rentang(&[d.st.min, d.st.max], false) };
    let ax = sumbu(&v, w, h, TEPI, (-3.5, 3.5), yr, false, lg, if prob { "% kumulatif" } else { "Kuantil normal teoretis" }, "", None, !prob, true);
    if prob {
        for p in [0.1, 2.5, 16.0, 50.0, 84.0, 97.5, 99.9] {
            let q = (ax.x)(gk::zq(p / 100.0));
            v.garis(q, TEPI[1], q, h - TEPI[3], tema::garis_halus(), 1.0);
            v.teks(q, h - TEPI[3] + 12.0, &gd_f(p, Some(1)), "middle", 9.5, tema::redup());
        }
    }
    let v = v.potong(TEPI[0], TEPI[1], w - TEPI[0] - TEPI[2], h - TEPI[1] - TEPI[3]);
    for (k, c) in d.kl {
        let a: Vec<sk::V> = k.v.iter().map(|q| (x(q.0), q.1, q.2)).collect();
        if a.len() < 3 {
            continue;
        }
        if let Some((m, s)) = sk::garis_qq(&a, lg) {
            let y = |z: f64| if lg { (m + s * z).exp() } else { m + s * z };
            v.jalur(&[(-3.5, y(-3.5)), (3.5, y(3.5))].map(|p| ((ax.x)(p.0), (ax.y)(p.1))), *c, 1.0, true);
        }
        for p in gk::prob(&a) {
            v.titik((ax.x)(p.0.clamp(-3.5, 3.5)), (ax.y)(p.1), 1.8, *c);
        }
    }
}

fn p_box(ui: &mut egui::Ui, d0: &Isi, semua: &[(Kel, Color32)], g: &Gd, h: f64) {
    let c = d0.c;
    let xi = c.idx(&g.k_el).unwrap_or(d0.xi);
    let vs = gk::nilai(c, d0.r, xi, g);
    let Some(st) = gk::stat_v(&vs) else {
        catatan(ui, "Tidak ada data kelompok.");
        return;
    };
    let kl = kelompok_kartu(d0, semua, &vs, &g.k_grp, &g.grp);
    let min_pos = vs.iter().map(|q| q.0).filter(|x| *x > 0.0).fold(f64::INFINITY, f64::min);
    let d = Isi { c, r: d0.r, xi, st, kl: &kl, lg: g.log && min_pos.is_finite(), min_pos };
    let (v, resp, w) = Vb::piksel(ui, h);
    let n = d.kl.len();
    let ax = sumbu(&v, w, h, TEPI, (0.0, n as f64), d.rentang(), false, d.lg, "", "", None, false, true);
    let lb = (w - TEPI[0] - TEPI[2]) / n as f64;
    let mut tip = None;
    for (i, (k, c)) in d.kl.iter().enumerate() {
        let a: Vec<sk::V> = k.v.iter().map(|q| (d.x(q.0), q.1, q.2)).collect();
        let (Some(s), Some(asli)) = (gk::stat_v(&a), gk::stat_v(&k.v)) else { continue };
        let cx = (ax.x)(i as f64 + 0.5);
        let bw = (lb * 0.5).min(64.0);
        let y = |q: f64| (ax.y)(q);
        let (lo, hi, luar) = sk::kumis(&a, &s, d.lg);
        for (j, q) in luar.iter().step_by((luar.len() / 250).max(1)).enumerate() {
            // sebar mendatar tetap (bukan acak) supaya titik tidak bertumpuk dan tidak bergetar
            let dx = ((j * 7919) % 11) as f64 - 5.0;
            v.p.circle_stroke(v.pt(cx + dx, y(*q)), 2.0, Stroke::new(1.0, pudar(*c, 200)));
        }
        for (a, b) in [(hi, s.p75), (s.p25, lo)] {
            v.garis(cx, y(a), cx, y(b), *c, 1.4);
        }
        for q in [hi, lo] {
            v.garis(cx - bw / 4.0, y(q), cx + bw / 4.0, y(q), *c, 1.4);
        }
        let t = (y(s.p25) - y(s.p75)).max(2.0);
        v.kotak(cx - bw / 2.0, y(s.p75), bw, t, tema::campur_c(tema::kertas(), *c, 0.3), Some(*c), 2.0);
        v.garis(cx - bw / 2.0, y(s.med), cx + bw / 2.0, y(s.med), tema::teks(), 2.0);
        v.titik(cx, y(d.x(asli.mean)), 4.2, tema::kertas());
        v.titik(cx, y(d.x(asli.mean)), 3.0, tema::teks());
        let maks = (lb / 6.0) as usize;
        let nm = crate::bahasa::t(&k.nama);
        let nm = if nm.chars().count() > maks { nm.chars().take(maks.saturating_sub(1)).collect::<String>() + "…" } else { nm };
        v.teks(cx, h - TEPI[3] + 13.0, &nm, "middle", 10.5, tema::teks());
        v.teks(cx, h - 4.0, &format!("n {}", oreworks::analisis::ogf(asli.n as f64, 0)), "middle", 9.5, tema::redup());
        if resp.hover_pos().is_some_and(|p| (p.x - v.pt(cx, 0.0).x).abs() < lb as f32 / 2.0) {
            tip = Some((k.nama.clone(), asli));
        }
    }
    match tip {
        Some((nm, s)) => rinci(resp, &nm, &s),
        None => resp,
    };
}

/// keterangan melayang berisi statistik lengkap satu kelompok / unsur
fn rinci(resp: egui::Response, nama: &str, s: &gk::Stat) -> egui::Response {
    resp.on_hover_ui_at_pointer(|ui| {
        ui.label(RichText::new(nama).strong());
        egui::Grid::new("gd-rinci").spacing([14.0, 1.0]).show(ui, |ui| {
            for (t, k) in [("Min", "min"), ("P2,5", "p025"), ("P25", "p25"), ("Median", "med"), ("Rata-rata", "mean"), ("P75", "p75"), ("P97,5", "p975"), ("Maks", "max"), ("SD", "sd"), ("CV", "cv")] {
                ui.label(RichText::new(t).color(tema::redup()));
                ui.label(gd_f(s.ambil(k), None));
                ui.end_row();
            }
        });
        catatan(ui, "Kumis = 1,5 × rentang P25–P75, lingkaran = pencilan, titik = rata-rata.");
    })
}

/// segitiga bawah; klik sel = tampilkan pasangannya di Scatter
fn p_korelasi(ui: &mut egui::Ui, c: &DataGd, r: &[usize], g: &mut Gd, t: &mut Tampil, h: f64) {
    let ce: Vec<usize> = c.el.iter().take(10).copied().collect();
    let n = ce.len() - 1;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h as f32), egui::Sense::click());
    let (kiri, atas, bawah) = (52.0, 18.0, 16.0);
    let cw = (w - kiri) / n as f32;
    let rh = ((h as f32 - atas - bawah) / n as f32).min(38.0);
    let p = ui.painter_at(rect);
    let pendek = |e: &str| if e.chars().count() > 7 { e.chars().take(6).collect::<String>() + "…" } else { e.to_string() };
    let mut tip = None;
    for (j, &b) in ce[..n].iter().enumerate() {
        p.text(Pos2::new(rect.left() + kiri + cw * (j as f32 + 0.5), rect.top() + atas / 2.0), Align2::CENTER_CENTER, pendek(&c.nama[b]), FontId::proportional(10.5), tema::teks());
        for (i, &a) in ce.iter().enumerate().skip(j + 1) {
            let y0 = rect.top() + atas + rh * (i - 1) as f32;
            if j == 0 {
                p.text(Pos2::new(rect.left() + kiri - 6.0, y0 + rh / 2.0), Align2::RIGHT_CENTER, pendek(&c.nama[a]), FontId::proportional(10.5), tema::teks());
            }
            let (rr, np) = if t.pearson { sk::pearson(c, r, a, b, g.cdl) } else { gk::spearman(c, r, a, b, g.cdl) };
            let cell = Rect::from_min_size(Pos2::new(rect.left() + kiri + cw * j as f32 + 1.0, y0 + 1.0), egui::vec2(cw - 2.0, rh - 2.0));
            let (bg, fg) = if rr.is_finite() { sel_korelasi(rr, tema::kertas()) } else { (tema::belang(), tema::redup()) };
            p.rect_filled(cell, 3.0, bg);
            let ada_n = rh >= 26.0;
            p.text(cell.center() - egui::vec2(0.0, if ada_n { 5.0 } else { 0.0 }), Align2::CENTER_CENTER, gd_f(rr, Some(2)), FontId::proportional(11.0), fg);
            if ada_n {
                p.text(cell.center() + egui::vec2(0.0, 7.0), Align2::CENTER_CENTER, format!("n {}", oreworks::analisis::ogf(np as f64, 0)), FontId::proportional(9.0), fg);
            }
            if resp.hover_pos().is_some_and(|q| cell.contains(q)) {
                p.rect_stroke(cell, 3.0, Stroke::new(1.0, tema::teks()), egui::StrokeKind::Inside);
                tip = Some(format!("{} – {} · {} pasang", c.nama[b], c.nama[a], oreworks::analisis::ogf(np as f64, 0)));
                if resp.clicked() {
                    (g.sx, g.sy, t.y_rl) = (c.nama[b].clone(), c.nama[a].clone(), Some(false));
                }
            }
        }
    }
    p.text(Pos2::new(rect.left() + kiri, rect.top() + atas + rh * n as f32 + bawah / 2.0), Align2::LEFT_CENTER, "Biru naik bersama, merah berlawanan. Klik kotak untuk scatter.", FontId::proportional(10.0), tema::redup());
    if let Some(t) = tip {
        resp.on_hover_text_at_pointer(t);
    }
}

fn p_bench(ui: &mut egui::Ui, c: &DataGd, r: &[usize], g: &Gd, rt: &[Rasio], h: f64) {
    let (mut rows, auto, mut bs) = gk::bench(c, r, g, rt);
    // terlalu banyak baris untuk tinggi kartu: bench interval digabung supaya label tetap terbaca
    let maks = ((h - 34.0) / 12.0) as usize;
    let mut q = g.clone();
    for b in ["10", "20", "50", "100"] {
        if rows.len() > maks && bs > 0.0 && b.parse::<f64>().is_ok_and(|x| x > bs) {
            q.bm = b.into();
            (rows, _, bs) = gk::bench(c, r, &q, rt);
        }
    }
    if rows.is_empty() {
        catatan(ui, "Bench tidak terbaca dari Hole_ID (pola _RL_). Pilih \"1 bench\" = interval meter.");
        return;
    }
    let (v, resp, w) = Vb::piksel(ui, h);
    let rh = ((h - 34.0) / rows.len() as f64).min(22.0);
    let mx = rows.iter().map(|r| r.1).filter(|x| x.is_finite()).fold(1e-9, f64::max);
    let (kiri, kanan) = (74.0, 48.0);
    v.teks(kiri - 6.0, 11.0, "RL (m)", "end", 10.0, tema::redup());
    v.teks(kiri, 11.0, if g.w { "Rata-rata dibobot panjang" } else { "Rata-rata per sampel" }, "start", 10.0, tema::redup());
    v.teks(w - 4.0, 11.0, "n sampel", "end", 10.0, tema::redup());
    let mut tip = None;
    let lompat = (11.0 / rh).ceil().max(1.0) as usize;
    for (i, rw) in rows.iter().enumerate() {
        let y = 17.0 + i as f64 * rh;
        let yt = y + rh / 2.0 + 3.5;
        let l = if rw.1.is_finite() { rw.1.max(0.0) / mx * (w - kiri - kanan - 40.0) } else { 0.0 };
        let isi = if rw.2 < 30 { tema::campur_c(tema::kertas(), tema::p().aksen_teks, 0.4) } else { tema::p().aksen_teks };
        v.kotak(kiri, y + 1.0, l.max(1.0), (rh - 2.0).max(1.0), isi, None, 2.0);
        if i % lompat == 0 {
            let nm = if bs > 0.0 { format!("{}–{}", gd_f(rw.0, None), gd_f(rw.0 + bs, None)) } else { gd_f(rw.0, Some(0)) };
            v.teks(kiri - 6.0, yt, &nm, "end", 9.5, tema::redup());
            v.teks(kiri + l + 4.0, yt, &gd_f(rw.1, None), "start", 10.0, tema::teks());
            v.teks(w - 4.0, yt, &oreworks::analisis::ogf(rw.2 as f64, 0), "end", 9.5, tema::redup());
        }
        if resp.hover_pos().is_some_and(|p| p.y >= v.pt(0.0, y).y && p.y < v.pt(0.0, y + rh).y) {
            tip = Some(format!("bench {} · {} · n {}", gd_f(rw.0, None), gd_f(rw.1, None), rw.2));
        }
    }
    v.teks(kiri, h - 4.0, "Batang pudar: kurang dari 30 sampel", "start", 10.0, tema::redup());
    if let Some(t) = tip {
        resp.on_hover_text_at_pointer(t);
    } else if auto {
        resp.on_hover_text("Hole_ID tidak memuat RL bench (pola _RL_) → dipakai 1 bench = 5 m dari elevasi sampel.");
    }
}

fn p_sebar(ui: &mut egui::Ui, d: &Isi, semua: &[(Kel, Color32)], g: &Gd, y_rl: bool, h: f64) {
    let c = d.c;
    let (Some(a), Some(b)) = (c.idx(&g.sx), c.idx(&g.sy)) else { return };
    // nilai kelompok tidak dipakai: `v` hanya membawa indeks sampel
    let ada: Vec<sk::V> = d.r.iter().copied().filter(|&i| c.s[i].v[a].is_finite() && (if y_rl { c.s[i].z } else { c.s[i].v[b] }).is_finite()).map(|i| (0.0, 1.0, i)).collect();
    let kl = kelompok_kartu(d, semua, &ada, &g.sc, &g.grp);
    let pts: Vec<(f64, f64, usize)> = kl.iter().enumerate().flat_map(|(j, k)| k.0.v.iter().map(move |q| (c.s[q.2].v[a], if y_rl { c.s[q.2].z } else { c.s[q.2].v[b] }, j))).collect();
    if pts.len() < 3 {
        catatan(ui, "Pasangan terlalu sedikit.");
        return;
    }
    let sb = |f: &dyn Fn(&(f64, f64, usize)) -> f64, log: bool| {
        let m = pts.iter().map(f).filter(|x| *x > 0.0).fold(f64::INFINITY, f64::min);
        let lg = log && m.is_finite();
        let v: Vec<f64> = pts.iter().map(|p| if lg { f(p).max(m) } else { f(p) }).collect();
        let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |q, x| (q.0.min(*x), q.1.max(*x)));
        let r = if lg { (lo * 0.9, (hi * 1.15).max(lo * 1.5)) } else { gk::rentang(&v, false) };
        (v, r, lg)
    };
    let (xs, xr, xl) = sb(&|p| p.0, g.log);
    let (ys, yr, yl) = sb(&|p| p.1, g.log && !y_rl);
    let (v, _, w) = Vb::piksel(ui, h - 17.0);
    let h = h - 17.0;
    let ax = sumbu(&v, w, h, [54.0, 8.0, 8.0, 30.0], xr, yr, xl, yl, &gk::nama_unsur(&g.sx), &if y_rl { "RL (m)".to_string() } else { gk::nama_unsur(&g.sy) }, None, true, true);
    let langkah = (pts.len() / 1500).max(1);
    for i in (0..pts.len()).step_by(langkah) {
        let k = pts[i].2;
        let col = pudar(kl[k].1, 170);
        let (px, py) = ((ax.x)(xs[i]), (ax.y)(ys[i]));
        match k % 3 {
            0 => v.titik(px, py, 2.2, col),
            1 => v.kotak(px - 2.0, py - 2.0, 4.0, 4.0, col, None, 0.0),
            _ => {
                v.p.add(egui::Shape::convex_polygon(vec![v.pt(px, py - 2.6), v.pt(px + 2.4, py + 1.7), v.pt(px - 2.4, py + 1.7)], col, Stroke::NONE));
            }
        }
    }
    let bulat = |n: usize| oreworks::analisis::ogf(n as f64, 0);
    let mut t = format!("{} dari {} titik", bulat(pts.len().div_ceil(langkah)), bulat(pts.len()));
    if !y_rl {
        t += &format!(" · r Spearman = {}", gd_f(gk::spearman(c, d.r, a, b, false).0, Some(2)));
    }
    ui.horizontal(|ui| {
        catatan(ui, &t);
        if g.sc != g.grp {
            legenda(ui, &kl);
        }
    });
}

/// tabel ringkasan; klik baris = saring semua grafik (kelompok) atau ganti unsur
fn p_tabel(ui: &mut egui::Ui, d: &Isi, semua: &[(Kel, Color32)], g: &mut Gd, t: &mut Tampil, h: f64) {
    let baris: Vec<(String, Color32, gk::Stat, bool)> = if t.per_unsur {
        d.c.el.iter().filter_map(|&e| gk::stat_v(&gk::nilai(d.c, d.r, e, g)).map(|s| (d.c.nama[e].clone(), tanda(gk::warna_unsur(&d.c.nama[e])), s, d.c.nama[e] == g.x_el))).collect()
    } else {
        semua.iter().filter_map(|(k, w)| gk::stat_v(&k.v).map(|s| (k.nama.clone(), *w, s, k.nama == t.kel))).collect()
    };
    let ket = if t.per_unsur { "Klik satu unsur untuk menampilkannya di semua grafik." } else { "Klik satu baris untuk menyaring semua grafik; klik lagi untuk melepas." };
    let mut klik = None;
    let id = if t.per_unsur { "gd-tb-u" } else { "gd-tb-k" };
    let (kpl, w) = (["n", "Rata-rata", "Median", "P97,5", "Maks", "CV"], ui.available_width());
    // kolom angka rata kanan; sisa lebar untuk nama
    let lk = [0.115, 0.15, 0.125, 0.115, 0.11, 0.095].map(|f| f * w);
    let kanan = |rect: Rect, i: usize| rect.right() - 6.0 - lk[i + 1..].iter().sum::<f32>();
    let (hd, _) = ui.allocate_exact_size(egui::vec2(w, 20.0), egui::Sense::hover());
    for (i, k) in kpl.iter().enumerate() {
        ui.painter().text(Pos2::new(kanan(hd, i), hd.center().y), Align2::RIGHT_CENTER, *k, FontId::proportional(10.5), tema::redup());
    }
    egui::ScrollArea::vertical().id_salt(id).max_height(h as f32 - 40.0).min_scrolled_height(h as f32 - 40.0).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let tb = ((h as f32 - 40.0) / baris.len().max(1) as f32).clamp(22.0, 30.0);
        for (nm, c, s, pilih) in &baris {
            let (q, resp) = ui.allocate_exact_size(egui::vec2(w, tb), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nm.as_str()));
            let p = ui.painter();
            if *pilih || resp.hovered() {
                p.rect_filled(q, 3.0, if *pilih { tema::aksen_muda() } else { tema::belang() });
            }
            p.line_segment([q.left_top(), q.right_top()], Stroke::new(1.0, tema::garis_halus()));
            p.rect_filled(Rect::from_center_size(Pos2::new(q.left() + 9.0, q.center().y), egui::vec2(9.0, 9.0)), 2.0, *c);
            let pn = p.with_clip_rect(Rect::from_min_max(q.min, Pos2::new(kanan(q, 0) - lk[0] * 0.7, q.bottom())).intersect(p.clip_rect()));
            pn.text(Pos2::new(q.left() + 19.0, q.center().y), Align2::LEFT_CENTER, nm, FontId::proportional(12.0), tema::teks());
            for (i, x) in [oreworks::analisis::ogf(s.n as f64, 0), gd_f(s.mean, None), gd_f(s.med, None), gd_f(s.p975, None), gd_f(s.max, None), gd_f(s.cv, Some(2))].iter().enumerate() {
                p.text(Pos2::new(kanan(q, i), q.center().y), Align2::RIGHT_CENTER, x, if i == 1 { tema::tebal(12.0) } else { FontId::proportional(12.0) }, tema::teks());
            }
            if rinci(resp, nm, s).clicked() {
                klik = Some(nm.clone());
            }
        }
    });
    catatan(ui, ket);
    if let Some(k) = klik {
        if t.per_unsur {
            for q in [&mut g.b_el, &mut g.k_el, &mut g.sum_el, &mut g.sx, &mut g.x_el] {
                *q = k.clone();
            }
        } else if t.kel == k || k == sk::LAINNYA {
            t.kel.clear();
        } else {
            t.kel = k;
        }
    }
}

/// `gdBox`
fn kotak_box(v: &Vb, st: &gk::Stat, cx: f64, w: f64, col: u32, y: &dyn Fn(f64) -> f64) {
    v.garis(cx, y(st.p975), cx, y(st.p025), tema::redup(), 1.0);
    let h = (y(st.p25) - y(st.p75)).max(2.0);
    v.kotak(cx - w / 2.0, y(st.p75), w, h, pudar(tanda(col), 0x33), Some(tanda(col)), 3.0);
    v.garis(cx - w / 2.0, y(st.med), cx + w / 2.0, y(st.med), tanda(col), 2.5);
    v.titik(cx, y(st.mean), 3.2, tema::teks());
}

fn p_stat(ui: &mut egui::Ui, st: &[(String, gk::Stat)], c: &DataGd, r: &[usize], g: &Gd) {
    if st.is_empty() {
        catatan(ui, "Tidak ada nilai.");
        return;
    }
    if g.stat == "tab" {
        egui::Grid::new("gdtb").striped(true).spacing([12.0, 3.0]).min_col_width(((ui.available_width() - 11.0 * 12.0) / 12.0).max(30.0)).show(ui, |ui| {
            for h in ["Unsur", "n", "Panjang (m)", "Min", "P25", "Median", "Rata2", "P75", "P97,5", "Maks", "SD", "CV"] {
                ui.label(RichText::new(h).strong().size(11.0));
            }
            ui.end_row();
            for (e, s) in st {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("■").color(tanda(gk::warna_unsur(e))));
                    ui.label(gk::nama_unsur(e));
                });
                ui.label(oreworks::analisis::ogf(s.n as f64, 0));
                ui.label(gd_f(s.l, Some(0)));
                for k in ["min", "p25", "med", "mean", "p75", "p975", "max", "sd"] {
                    ui.label(gd_f(s.ambil(k), None));
                }
                ui.label(gd_f(s.cv, Some(2)));
                ui.end_row();
            }
        });
        return;
    }
    let n = st.len().min(8);
    // selebar kartu: tidak ada ruang kosong di kanan
    let w = ((ui.available_width() as f64 - 8.0) / n as f64).max(80.0);
    let cells = &st[..n];
    let tw = n as f64 * w + 8.0;
    if g.stat == "box" {
        let (v, _) = Vb::baru(ui, tw, 152.0, f32::INFINITY);
        for (i, (e, s)) in cells.iter().enumerate() {
            let x0 = 4.0 + i as f64 * w;
            let ww = w - 8.0;
            let lg = g.log && s.min > 0.0;
            let lo = if lg { s.p025.max(1e-6) } else { s.min };
            let hi = if s.p975 > lo { s.p975 } else { s.max };
            let y = gk::skala(lo, hi, 120.0, 16.0, lg);
            let cx = x0 + ww / 2.0;
            let col = gk::warna_unsur(e);
            v.kotak(x0, 6.0, ww, 124.0, pudar(tanda(col), 0x0d), Some(pudar(tanda(col), 0x40)), 6.0);
            kotak_box(&v, s, cx, 32f64.min(ww * 0.3), col, &y);
            v.teks(cx + 18.0, y(s.mean) + 3.0, &gd_f(s.mean, None), "start", 9.5, tema::redup());
            v.teks(x0 + 4.0, 17.0, &gd_f(hi, None), "start", 9.5, tema::redup());
            v.teks(x0 + 4.0, 126.0, &gd_f(lo, None), "start", 9.5, tema::redup());
            v.teks(cx, 146.0, &format!("{} · n {}", gk::nama_unsur(e), oreworks::analisis::ogf(s.n as f64, 0)), "middle", 10.5, tema::redup());
        }
        catatan(ui, &format!("box P25–P75 · garis = median · ujung P2,5–P97,5 · titik = rata-rata{}{}", if g.w { " tertimbang" } else { "" }, if st.len() > 8 { format!(" · {} unsur lain ada di Tabel", st.len() - 8) } else { String::new() }));
        return;
    }
    if g.stat == "bar" {
        let (v, _) = Vb::baru(ui, tw, 152.0, f32::INFINITY);
        for (i, (e, s)) in cells.iter().enumerate() {
            let x0 = 4.0 + i as f64 * w;
            let ww = w - 8.0;
            let col = gk::warna_unsur(e);
            let vv = [s.med, s.mean, s.p975];
            let lg = g.log && s.min > 0.0;
            let mx = vv.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let lo = if lg { (vv.iter().cloned().fold(f64::INFINITY, f64::min) / 3.0).max(1e-6) } else { 0.0 };
            let y = gk::skala(lo, mx * 1.15, 120.0, 16.0, lg);
            let bw = (ww - 24.0) / 3.0;
            v.kotak(x0, 6.0, ww, 124.0, pudar(tanda(col), 0x0d), Some(pudar(tanda(col), 0x40)), 6.0);
            for (j, x) in vv.iter().enumerate() {
                let xx = x0 + 12.0 + j as f64 * bw;
                let yy = y(*x);
                v.kotak(xx + 2.0, yy, bw - 4.0, (120.0 - yy).max(1.0), pudar(tanda(col), [89, 166, 255][j]), None, 3.0);
                v.teks(xx + bw / 2.0, yy - 3.0, &gd_f(*x, None), "middle", 9.5, tema::redup());
            }
            v.teks(x0 + ww / 2.0, 146.0, &gk::nama_unsur(e), "middle", 10.5, tema::redup());
        }
        catatan(ui, "batang: median · rata-rata · P97,5 (pudar → pekat)");
        return;
    }
    let (v, _) = Vb::baru(ui, tw, 156.0, f32::INFINITY);
    for (i, (e, s)) in cells.iter().enumerate() {
        let x0 = 4.0 + i as f64 * w;
        let ww = w - 8.0;
        let col = gk::warna_unsur(e);
        let ei = c.idx(e).unwrap();
        let vs = gk::nilai(c, r, ei, g);
        let lg = g.log && s.min > 0.0;
        let (lo, hi) = (s.min, s.max);
        let nb = 12usize;
        let mut bins = vec![0.0; nb];
        let sc = gk::skala(lo, hi, 0.0, nb as f64 - 1e-9, lg);
        for q in &vs {
            let b = (sc(q.0).floor().max(0.0) as usize).min(nb - 1);
            bins[b] += q.1;
        }
        let mx = bins.iter().cloned().fold(0.0, f64::max);
        let mx = if mx > 0.0 { mx } else { 1.0 };
        let bw = (ww - 12.0) / nb as f64;
        v.kotak(x0, 6.0, ww, 124.0, pudar(tanda(col), 0x0d), Some(pudar(tanda(col), 0x40)), 6.0);
        for (j, b) in bins.iter().enumerate() {
            let hh = b / mx * 100.0;
            v.kotak(x0 + 6.0 + j as f64 * bw + 0.5, 120.0 - hh, bw - 1.0, hh, tanda(col), None, 1.0);
        }
        v.teks(x0 + 4.0, 140.0, &gd_f(lo, None), "start", 9.5, tema::redup());
        v.teks(x0 + ww - 4.0, 140.0, &gd_f(hi, None), "end", 9.5, tema::redup());
        v.teks(x0 + ww / 2.0, 152.0, &format!("{e}{}", if lg { " (log)" } else { "" }), "middle", 10.5, tema::redup());
    }
}

fn p_pv(ui: &mut egui::Ui, c: &DataGd, r: &[usize], g: &Gd, rt: &[Rasio]) {
    let (bands, ser) = gk::pv(c, r, g, rt);
    if ser.is_empty() {
        catatan(ui, "Pilih unsur atau rasio.");
        return;
    }
    if bands.is_empty() {
        return;
    }
    let bw = if g.pv_b > 0.0 { g.pv_b } else { 5.0 };
    let yr = (bands[0], bands[bands.len() - 1] + bw);
    let n = ser.len();
    let cols = n.min(6);
    let nb = n.div_ceil(cols);
    let (wc, h, th) = ((ui.available_width() as f64 / cols as f64).max(100.0), 230.0, 18.0);
    let (vb, resp) = Vb::baru(ui, cols as f64 * wc, nb as f64 * (h + th + 6.0), f32::INFINITY);
    let mut tip = None;
    for (i, sp) in ser.iter().enumerate() {
        let v = vb.geser((i % cols) as f64 * wc, (i / cols) as f64 * (h + th + 6.0));
        let col = if sp.rasio { 0xe87ba4 } else { gk::warna_unsur(&sp.k) };
        v.kotak(2.0, 0.0, wc - 4.0, h + th, pudar(tanda(col), 0x0d), None, 6.0);
        v.teks(wc / 2.0, 13.0, &if sp.rasio { sp.k.clone() } else { gk::nama_unsur(&sp.k) }, "middle", 11.0, tema::teks());
        let v = v.geser(0.0, th);
        let lg = g.log && sp.pts.iter().all(|p| p.0 > 0.0);
        let (lo, hi) = gk::rentang(&sp.pts.iter().map(|p| p.0).collect::<Vec<_>>(), lg);
        let pertama = i % cols == 0;
        let yf = |q: f64| if g.pv_dt { gd_f(-q, None) } else { gd_f(q, None) };
        let ax = sumbu(&v, wc, h, [if pertama { 36.0 } else { 14.0 }, 6.0, 14.0, 26.0], (lo, hi), yr, lg, false, "", if pertama { if g.pv_dt { "Kedalaman (m)" } else { "RL (m)" } } else { "" }, Some(&yf), true, pertama);
        let pl: Vec<(f64, f64)> = sp.pts.iter().map(|p| ((ax.x)(p.0), (ax.y)(p.1))).collect();
        v.jalur(&pl, tanda(col), 2.0, sp.rasio);
        for (q, p) in pl.iter().zip(&sp.pts) {
            v.titik(q.0, q.1, 2.6, tanda(col));
            if resp.hover_pos().is_some_and(|hp| hp.distance(v.pt(q.0, q.1)) < 6.0) {
                tip = Some(format!("{} · {} · {} · n {}", sp.k, if g.pv_dt { format!("Kedalaman {}", gd_f(-p.1, Some(1))) } else { format!("RL {}", gd_f(p.1, Some(1))) }, gd_f(p.0, None), p.2));
            }
        }
    }
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
    if g.pv_dt {
        catatan(ui, "Kedalaman vertikal di bawah topografi aktif; di luar topografi (atau tanpa topografi) dipakai RL collar.");
    }
}

fn p_ringkas(ui: &mut egui::Ui, c: &DataGd, r: &[usize], g: &Gd, x: &[oreworks::analisis::Intercept]) {
    let Some((cats, ser, _)) = gk::ringkas(c, r, g, x) else {
        catatan(ui, "Belum ada intercept domain. Atur sumber domain di tab Domain (wireframe / kolom geologi), lalu klik Hitung ulang sekarang.");
        return;
    };
    let (w, h, th) = ((ui.available_width() as f64 / ser.len() as f64).max(100.0), 180.0, 18.0);
    let (vb, resp) = Vb::baru(ui, w * ser.len() as f64, h + th, f32::INFINITY);
    let mut tip = None;
    for (si, (t, col, vals)) in ser.iter().enumerate() {
        let v = vb.geser(si as f64 * w, 0.0);
        v.teks(w / 2.0, 13.0, t, "middle", 11.0, tema::teks());
        let v = v.geser(0.0, th);
        let mx = vals.iter().cloned().filter(|v| v.is_finite()).fold(1e-9, f64::max);
        let ax = sumbu(&v, w, h, [40.0, 8.0, 6.0, 46.0], (0.0, cats.len() as f64), (0.0, mx * 1.12), false, false, "", "", None, false, true);
        let bw = (w - 46.0) / cats.len() as f64;
        for (i, val) in vals.iter().enumerate() {
            let x0 = (ax.x)(i as f64);
            if val.is_finite() {
                let y = (ax.y)(*val);
                v.kotak(x0 + bw * 0.15, y, bw * 0.7, h - 46.0 - y, tanda(*col), None, 3.0);
                if cats.len() <= 8 {
                    v.teks(x0 + bw / 2.0, y - 3.0, &gd_f(*val, None), "middle", 9.5, tema::redup());
                }
                if resp.hover_pos().is_some_and(|hp| Rect::from_min_max(v.pt(x0, 8.0), v.pt(x0 + bw, h - 46.0)).contains(hp)) {
                    tip = Some(format!("{} · {}", cats[i], gd_f(*val, None)));
                }
            }
            let lbl: String = cats[i].chars().take(12).collect();
            let gl = v.p.layout_no_wrap(lbl, FontId::proportional((9.5 * v.s).max(8.0)), tema::redup());
            let ww = gl.size().x;
            let a = -35f32.to_radians();
            let q = v.pt(x0 + bw / 2.0, h - 40.0);
            v.p.add(egui::epaint::TextShape::new(Pos2::new(q.x - ww * a.cos(), q.y - ww * a.sin()), gl, tema::redup()).with_angle(a));
        }
    }
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
    catatan(ui, &if g.sum_by == "dom" { "Domain: dari intercept di dalam wireframe / domain (tab Domain). Kadar = unsur aktif Analisis (Au).".to_string() } else { format!("Dari kolom geologi: panjang sampel, kadar, % sampel ≥ cut-off ({}), jumlah lubang.", if gk::kolom_au(&g.sum_el) { "cut-off unsur aktif" } else { "P75 unsur" }) });
}

fn p_ox(ui: &mut egui::Ui, c: &DataGd, r: &[usize], px: &ParamOx, ox_ax: &str, az_deg: f64) {
    if px.src.is_empty() {
        catatan(ui, "Pilih sumber batas oksidasi (SxS atau Total Sulphur) di atas.");
        return;
    }
    let Some(sx) = c.sx else {
        catatan(ui, &format!("Pilih kolom {} dari data assay di atas.", if px.src == "ts" { "Total Sulphur" } else { "SxS" }));
        return;
    };
    let sxn = &c.nama[sx];
    let ids: std::collections::HashSet<&str> = r.iter().map(|&i| c.s[i].id.as_str()).collect();
    let ox: Vec<&gk::OxLubang> = c.ox.iter().filter(|o| ids.contains(o.id.as_str())).collect();
    if ox.is_empty() {
        catatan(ui, "Belum ada lubang dengan minimal 2 sampel ber-SxS.");
        return;
    }
    let mm = |f: &dyn Fn(&gk::OxLubang) -> f64| ox.iter().map(|o| f(o)).fold([f64::INFINITY, f64::NEG_INFINITY], |m, x| [m[0].min(x), m[1].max(x)]);
    let (ee, en) = (mm(&|o| o.e), mm(&|o| o.nn));
    let ax = if ox_ax != "auto" { ox_ax } else if ee[1] - ee[0] >= en[1] - en[0] { "E" } else { "N" };
    let az = az_deg.to_radians();
    let xv = |o: &gk::OxLubang| match ax {
        "E" => o.e,
        "N" => o.nn,
        _ => o.e * az.sin() + o.nn * az.cos(),
    };
    let xl = match ax {
        "E" => "Easting (m)",
        "N" => "Northing (m)",
        _ => "Jarak sepanjang azimut Analisis (m)",
    };
    let nb = ox.iter().filter(|o| !o.no_ox).count();
    let ns = ox.iter().filter(|o| o.pt.is_some()).count();
    ui.horizontal_wrapped(|ui| {
        let chip = |ui: &mut egui::Ui, t: &str, v: String| {
            egui::Frame::new().stroke(Stroke::new(1.0, tema::garis())).corner_radius(10.0).inner_margin(egui::Margin::symmetric(8, 1)).show(ui, |ui| {
                ui.label(RichText::new(format!("{t} ")).size(11.0).color(tema::redup()));
                ui.label(RichText::new(v).size(11.0).strong());
            });
        };
        chip(ui, &format!("Lubang ber-{sxn}"), ox.len().to_string());
        chip(ui, "Dasar oksida · median kedalaman", format!("{} m ({nb} lubang)", gd_f(gk::median(&ox.iter().filter(|o| !o.no_ox).map(|o| o.dbo).collect::<Vec<_>>()), Some(1))));
        chip(ui, "Puncak sulfida · median kedalaman", format!("{} m ({ns} lubang)", gd_f(gk::median(&ox.iter().filter_map(|o| o.dts).collect::<Vec<_>>()), Some(1))));
        chip(ui, "Tebal transisi · median", format!("{} m", gd_f(gk::median(&ox.iter().filter_map(|o| o.ts.map(|t| t - o.bo)).collect::<Vec<_>>()), Some(1))));
    });
    ui.horizontal_wrapped(|ui| {
        for (t, c) in [("● dasar oksida", 0xe67700), ("○ tanpa oksida (batas di atas sampel pertama)", 0xe67700), ("■ puncak sulfida", 0x1c7ed6), ("- - permukaan (topografi / collar)", 0), ("| rentang sampel ber-SxS", 0)] {
            ui.label(RichText::new(t).size(11.0).color(if c == 0 { tema::redup() } else { huruf(c) }));
        }
    });
    let (w, h) = ((ui.available_width() as f64).max(120.0), 250.0);
    let xr = gk::rentang(&ox.iter().map(|o| xv(o)).collect::<Vec<_>>(), false);
    let mut ys = Vec::new();
    for o in &ox {
        ys.extend([o.surf, o.pb[2], o.pe[2]]);
        if let Some(p) = o.pt {
            ys.push(p[2]);
        }
    }
    let yr = gk::rentang(&ys, false);
    let (v, resp) = Vb::baru(ui, w, h, f32::INFINITY);
    let a = sumbu(&v, w, h, [52.0, 10.0, 12.0, 34.0], xr, yr, false, false, xl, "RL (m)", None, true, true);
    let mut so = ox.clone();
    so.sort_by(|a, b| xv(a).partial_cmp(&xv(b)).unwrap());
    v.jalur(&so.iter().map(|o| ((a.x)(xv(o)), (a.y)(o.surf))).collect::<Vec<_>>(), tema::redup(), 1.2, true);
    let mut tip = None;
    let cek = |x: f64, y: f64| resp.hover_pos().is_some_and(|hp| hp.distance(v.pt(x, y)) < 6.0);
    for o in &ox {
        let x = (a.x)(xv(o));
        v.garis(x, (a.y)(o.surf), x, (a.y)(o.pe[2]), tema::garis(), 1.0);
        let yb = (a.y)(o.pb[2]);
        v.titik(x, yb, 4.0, tanda(0xe67700));
        if o.no_ox {
            v.titik(x, yb, 2.4, tema::kertas());
        }
        if cek(x, yb) {
            tip = Some(format!("{} · dasar oksida {} m (RL {}){}", o.id, gd_f(o.bo, Some(1)), gd_f(o.pb[2], Some(1)), if o.no_ox { " · tanpa oksida di sampel SxS" } else { "" }));
        }
        if let (Some(pt), Some(ts)) = (o.pt, o.ts) {
            let yt = (a.y)(pt[2]);
            v.kotak(x - 3.6, yt - 3.6, 7.2, 7.2, tanda(0x1c7ed6), None, 0.0);
            if cek(x, yt) {
                tip = Some(format!("{} · puncak sulfida {} m (RL {})", o.id, gd_f(ts, Some(1)), gd_f(pt[2], Some(1))));
            }
        }
    }
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
    catatan(
        ui,
        &format!(
            "Dasar oksida = akhir zona {sxn} < {} % dari atas (zona berakhir bila 2 sampel berurutan bukan oksida). Puncak sulfida = awal 2 sampel berurutan {sxn} > {} %. Kedalaman = vertikal di bawah topografi aktif (tanpa topografi: RL collar). Permukaan 3D: centang Dasar oksida / Puncak sulfida di baris Lapisan 3D.",
            gd_f(px.oa(), None),
            gd_f(px.ob(), None)
        ),
    );
}

#[cfg(test)]
mod uji {
    use super::*;
    use tema::{kontras, Palet, AKSEN_PIL, TEMA};
    fn h(c: Color32) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }
    /// Teks, tanda grafik, dan sel korelasi terbaca di setiap tema dan aksen.
    #[test]
    fn dashboard_kontras_di_semua_tema() {
        for (t, k, _) in TEMA {
            for (ak, _, a) in AKSEN_PIL {
                let p = Palet::buat(t, a);
                for (nama, f, l) in [("redup di kartu", p.redup, p.kertas), ("redup di angka ringkas", p.redup, p.belang), ("teks di angka ringkas", p.teks, p.belang), ("nomor panel", p.teks, p.aksen_muda)] {
                    assert!(kontras(h(f), h(l)) >= 4.5, "{k}/{ak} {nama}: {:.2}", kontras(h(f), h(l)));
                }
                assert!(kontras(h(p.aksen_teks), h(p.belang)) >= 3.0, "{k}/{ak} ikon");
                for u in ["Au_ppm", "Ag_ppm", "Cu", "Pb", "Zn", "SxS", "As", "S", "Mo"].map(gk::warna_unsur).into_iter().chain(gk::GDP.iter().copied()).chain([0xe67700, 0x1c7ed6, 0xc0392b]) {
                    for min in [3.0, 4.5] {
                        let x = tema::terbaca(hex(u), p.kertas, min);
                        assert!(kontras(h(x), h(p.kertas)) >= min, "{k} {u:06x}: {:.2}", kontras(h(x), h(p.kertas)));
                    }
                }
                for i in -20..=20 {
                    let (isi, f) = sel_korelasi(i as f64 / 20.0, p.kertas);
                    assert!(kontras(h(isi), h(f)) >= 4.5, "{k} korelasi {i}: {:.2}", kontras(h(isi), h(f)));
                }
            }
        }
    }
    /// Kartu dashboard mengikuti tema: tidak ada lagi putih / tinta tetap di berkas ini.
    #[test]
    fn dashboard_tanpa_warna_tetap() {
        let kode = include_str!("ui_geokimia.rs").split("#[cfg(test)]").next().unwrap();
        for x in ["Color32::WHITE", "Color32::BLACK", "from_rgb(0x", "from_gray(", "mode_kertas"] {
            assert!(!kode.contains(x), "{x} dipakai langsung; ambil dari tema");
        }
    }
}
