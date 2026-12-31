//! Kartu dan grafik dashboard Statistik. Semua digambar di dalam persegi yang diberikan, supaya satu layar terisi pas.
use crate::grafik::{angka, desimal, langkah, ribuan};
use crate::tema;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, UiBuilder, pos2, vec2};
use nw_core::js::ribuan as bulat;

fn huruf(u: f32) -> FontId {
    FontId::proportional(u)
}
fn huruf_tebal(u: f32) -> FontId {
    FontId::new(u, FontFamily::Name(tema::TEBAL.into()))
}
/// Tulisan yang dipotong "…" bila lebih lebar dari `lebar`.
fn tulis(p: &egui::Painter, pos: Pos2, a: Align2, t: &str, f: FontId, w: Color32, lebar: f32) -> Rect {
    let mut j = egui::text::LayoutJob::simple_singleline(t.into(), f, w);
    j.wrap = egui::text::TextWrapping::truncate_at_width(lebar.max(8.0));
    let g = p.layout_job(j);
    let r = a.anchor_size(pos, g.size());
    p.galley(r.min, g, w);
    r
}
fn latar(ui: &Ui, r: Rect) {
    ui.painter().rect(r, 7.0, tema::panel(), Stroke::new(1.0, tema::bd()), egui::StrokeKind::Inside);
}
/// Angka kunci: judul, nilai besar, satuan, keterangan.
pub fn kunci(ui: &mut Ui, r: Rect, judul: &str, nilai: &str, satuan: &str, ket: &str) {
    latar(ui, r);
    let (p, k) = (ui.painter_at(r), r.shrink2(vec2(12.0, 7.0)));
    tulis(&p, k.left_top(), Align2::LEFT_TOP, judul, huruf(11.5), tema::redup(), k.width());
    let t = tulis(&p, pos2(k.left(), r.center().y), Align2::LEFT_CENTER, nilai, huruf_tebal(23.0), tema::tx(), k.width());
    tulis(&p, pos2(t.right() + 5.0, t.bottom() - 5.0), Align2::LEFT_BOTTOM, satuan, huruf(12.0), tema::redup(), 40.0);
    tulis(&p, k.left_bottom(), Align2::LEFT_BOTTOM, ket, huruf(11.5), tema::redup(), k.width());
}
/// Satu temuan: `awas` = tanda seru, selain itu keterangan biasa.
pub fn temuan(ui: &mut Ui, r: Rect, awas: bool, judul: &str, ket: &str) {
    latar(ui, r);
    let p = ui.painter_at(r);
    let (c, w) = (pos2(r.left() + 23.0, r.center().y), if awas { tema::awas() } else { tema::pri() });
    p.circle_filled(c, 10.0, w.gamma_multiply(0.18));
    p.text(c, Align2::CENTER_CENTER, if awas { "!" } else { "i" }, huruf_tebal(13.0), w);
    let (x, l) = (r.left() + 42.0, r.width() - 50.0);
    tulis(&p, pos2(x, r.top() + 6.0), Align2::LEFT_TOP, judul, huruf_tebal(12.5), tema::tx(), l);
    tulis(&p, pos2(x, r.bottom() - 6.0), Align2::LEFT_BOTTOM, ket, huruf(11.5), tema::redup(), l);
    ui.interact(r, ui.scope_id().with(("temuan", judul)), Sense::hover()).on_hover_text(format!("{judul}\n{ket}"));
}
/// Kartu berjudul; `kanan` mengisi ujung kanan baris judul. Mengembalikan daerah isinya.
pub fn kartu(ui: &mut Ui, r: Rect, judul: &str, kanan: impl FnOnce(&mut Ui)) -> Rect {
    latar(ui, r);
    let k = r.shrink2(vec2(12.0, 7.0));
    let b = Rect::from_min_size(k.min, vec2(k.width(), 24.0));
    let sisa = ui.scope_builder(UiBuilder::new().max_rect(b).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.spacing_mut().button_padding.x = 6.0;
        ui.spacing_mut().interact_size.y = 20.0;
        kanan(ui);
        ui.min_rect().left()
    }).inner;
    tulis(&ui.painter_at(b), b.left_center(), Align2::LEFT_CENTER, judul, huruf_tebal(13.5), tema::tx(), sisa - b.left() - 8.0);
    Rect::from_min_max(pos2(k.left(), b.bottom() + 3.0), k.max)
}
/// Keterangan warna sejajar, mulai dari kiri atas `r`; yang tidak muat diringkas "+n".
pub fn legenda(ui: &Ui, r: Rect, l: &[(String, Color32)]) {
    let p = ui.painter_at(r);
    let mut x = r.left();
    for (i, (n, w)) in l.iter().enumerate() {
        let g = p.layout_no_wrap(n.clone(), huruf(11.0), tema::redup());
        if x + g.size().x + 40.0 > r.right() && i + 1 < l.len() || x + g.size().x + 14.0 > r.right() {
            p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, format!("+{}", l.len() - i), huruf(11.0), tema::redup());
            break;
        }
        p.rect_filled(Rect::from_center_size(pos2(x + 5.0, r.center().y), vec2(9.0, 9.0)), 2.0, *w);
        let l = g.size().x;
        p.galley(pos2(x + 14.0, r.center().y - g.size().y / 2.0), g, tema::redup());
        x += l + 26.0;
    }
}

/// Bidang grafik; nilai sudah di skala sumbu (log10 bila sumbunya log).
struct Bidang {
    p: egui::Painter,
    g: Rect,
    x: (f64, f64),
    y: (f64, f64),
}
impl Bidang {
    fn px(&self, v: f64) -> f32 {
        self.g.left() + ((v - self.x.0) / (self.x.1 - self.x.0)) as f32 * self.g.width()
    }
    fn py(&self, v: f64) -> f32 {
        self.g.bottom() - ((v - self.y.0) / (self.y.1 - self.y.0)) as f32 * self.g.height()
    }
    fn sumbu_y(&self, t: &[(f64, String)]) {
        for (v, t) in t {
            self.p.hline(self.g.x_range(), self.py(*v), Stroke::new(1.0, tema::bd()));
            self.p.text(pos2(self.g.left() - 6.0, self.py(*v)), Align2::RIGHT_CENTER, t, huruf(11.0), tema::redup());
        }
    }
    fn sumbu_x(&self, t: &[(f64, String)], garis: bool) {
        for (v, t) in t {
            if garis {
                self.p.vline(self.px(*v), self.g.y_range(), Stroke::new(1.0, tema::bd()));
            }
            self.p.text(pos2(self.px(*v), self.g.bottom() + 4.0), Align2::CENTER_TOP, t, huruf(11.0), tema::redup());
        }
    }
    fn judul_x(&self, t: &str) {
        self.p.text(pos2(self.g.center().x, self.g.bottom() + 19.0), Align2::CENTER_TOP, t, huruf(11.0), tema::redup());
    }
}
/// Tanda sumbu; `log`: rentang di log10, tulisannya nilai asli.
fn tanda(r: (f64, f64), log: bool, piksel: f32, jarak: f32) -> Vec<(f64, String)> {
    let n = (piksel / jarak).max(2.0) as f64;
    if log && r.1 - r.0 > 0.7 {
        let dekade = (r.0.floor() as i32)..=(r.1.ceil() as i32);
        let m: &[f64] = if 2.0 * (r.1 - r.0) <= n { &[1.0, 2.0, 5.0] } else { &[1.0] };
        let tiap = ((r.1 - r.0) / n).ceil().max(1.0) as i32;
        return dekade.filter(|k| k % tiap == 0).flat_map(|k| m.iter().map(move |m| (m * 10f64.powi(k), k))).map(|(v, k)| (v.log10(), ribuan(v, (-k).max(0) as usize))).filter(|t| t.0 >= r.0 - 1e-9 && t.0 <= r.1 + 1e-9).collect();
    }
    let f = |v: f64| if log { 10f64.powf(v) } else { v };
    let (a, b) = (f(r.0), f(r.1));
    let s = langkah(b - a, n);
    ((a / s - 1e-9).ceil() as i64..=(b / s + 1e-9).floor() as i64).map(|i| i as f64 * s).filter(|v| !log || *v > 0.0).map(|v| (if log { v.log10() } else { v }, ribuan(v, desimal(s)))).collect()
}
fn rentang(v: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let r = v.filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)));
    if r.0 > r.1 { None } else if r.0 == r.1 { Some((r.0 - 0.5, r.1 + 0.5)) } else { Some(r) }
}
fn arah(ui: &Ui, r: Rect, id: &str) -> Response {
    ui.interact(r, ui.scope_id().with(id), Sense::hover())
}

/// Histogram bertumpuk per kelompok. `batas` = tepi kelas (n + 1), `tegak` = (nilai, nama) yang ditandai garis.
pub fn histogram(ui: &mut Ui, r: Rect, judul: &str, batas: &[f64], l: &[(String, Color32, Vec<usize>)], log: bool, tegak: &[(f64, &str)]) {
    let n = batas.len().saturating_sub(1);
    let total = |i: usize| l.iter().map(|l| l.2[i]).sum::<usize>();
    let maks = (0..n).map(total).max().unwrap_or(0);
    if maks == 0 {
        return;
    }
    let f = |v: f64| if log { v.log10() } else { v };
    let b = Bidang { p: ui.painter_at(r), g: Rect::from_min_max(r.min + vec2(38.0, 34.0), r.max - vec2(8.0, 34.0)), x: (f(batas[0]), f(batas[n])), y: (0.0, maks as f64 * 1.02) };
    b.sumbu_y(&tanda(b.y, false, b.g.height(), 34.0).into_iter().filter(|t| t.0.fract() == 0.0).collect::<Vec<_>>());
    b.sumbu_x(&tanda(b.x, log, b.g.width(), 45.0), false);
    b.judul_x(judul);
    for i in 0..n {
        let (x0, x1) = (b.px(f(batas[i])), b.px(f(batas[i + 1])));
        let mut j = 0;
        for (_, w, h) in l.iter().filter(|l| l.2[i] > 0) {
            let k = Rect::from_min_max(pos2(x0 + 0.5, b.py((j + h[i]) as f64)), pos2(x1 - 0.5, b.py(j as f64)));
            b.p.rect_filled(k, 0.0, *w);
            if j > 0 {
                b.p.hline(k.x_range(), k.bottom(), Stroke::new(1.0, tema::panel()));
            }
            j += h[i];
        }
    }
    // nama yang bertumpuk turun satu baris; garisnya mulai dari baris namanya, dan nama digambar di atas semua garis
    let mut ujung = [f32::NEG_INFINITY; 3];
    let nama: Vec<_> = tegak.iter().filter(|t| f(t.0) >= b.x.0 && f(t.0) <= b.x.1).map(|(v, t)| {
        let (x, g) = (b.px(f(*v)), b.p.layout_no_wrap(t.to_string(), huruf_tebal(11.0), tema::tx()));
        let kiri = if x + 4.0 + g.size().x > r.right() { x - 4.0 - g.size().x } else { x + 4.0 };
        let k = ujung.iter().position(|u| kiri > u + 4.0).unwrap_or(2);
        ujung[k] = kiri + g.size().x;
        let y = r.top() + 1.0 + 15.0 * k as f32;
        b.p.extend(Shape::dashed_line(&[pos2(x, y), pos2(x, b.g.bottom())], Stroke::new(1.0, tema::tx()), 4.0, 3.0));
        (pos2(kiri, y), g)
    }).collect();
    for (q, g) in nama {
        b.p.rect_filled(Rect::from_min_size(q, g.size()), 0.0, tema::panel());
        b.p.galley(q, g, tema::tx());
    }
    let a = arah(ui, b.g, "histogram");
    if let Some(i) = a.hover_pos().map(|k| ((k.x - b.g.left()) / b.g.width() * n as f32) as usize).filter(|i| *i < n && total(*i) > 0) {
        a.on_hover_ui_at_pointer(|ui| {
            ui.label(tema::tebal(format!("{} – {}: {}", angka(batas[i]), angka(batas[i + 1]), bulat(total(i)))));
            l.iter().filter(|l| l.2[i] > 0).for_each(|l| { ui.label(format!("{}: {}", l.0, bulat(l.2[i]))); });
        });
    }
}

pub struct Qq<'a> {
    pub nama: &'a str,
    pub warna: Color32,
    pub titik: &'a [[f64; 2]],
    pub rata: f64,
    pub sd: f64,
}
/// Q-Q plot; `peluang`: sumbu x ditulis sebagai peluang kumulatif (probability plot). Garis putus = distribusi teoretis dengan rata-rata
/// dan simpangan baku yang sama.
pub fn qq(ui: &mut Ui, r: Rect, judul_y: &str, l: &[Qq], log: bool, peluang: bool) {
    let isi = || l.iter().flat_map(|l| l.titik);
    let (Some(x), Some(y)) = (rentang(isi().map(|t| t[0])), rentang(isi().map(|t| t[1]))) else { return };
    let b = Bidang { p: ui.painter_at(r), g: Rect::from_min_max(r.min + vec2(40.0, 18.0), r.max - vec2(8.0, 34.0)), x: (x.0 - 0.1, x.1 + 0.1), y: (y.0 - 0.02 * (y.1 - y.0), y.1 + 0.03 * (y.1 - y.0)) };
    b.p.text(r.min, Align2::LEFT_TOP, judul_y, huruf(11.0), tema::redup());
    b.sumbu_y(&tanda(b.y, log, b.g.height(), 34.0));
    if peluang {
        let t = [0.1, 1.0, 10.0, 50.0, 90.0, 99.0, 99.9].map(|q: f64| (nw_core::dukungan::kuantil(q / 100.0), ribuan(q, if q < 1.0 || q > 99.0 { 1 } else { 0 })));
        b.sumbu_x(&t.into_iter().filter(|t| t.0 >= b.x.0 && t.0 <= b.x.1).collect::<Vec<_>>(), true);
        b.judul_x("Peluang kumulatif (%)");
    } else {
        b.sumbu_x(&tanda(b.x, false, b.g.width(), 45.0), true);
        b.judul_x("Kuantil normal teoretis");
    }
    let dalam = b.p.with_clip_rect(b.g.expand(3.0));
    for l in l {
        if l.sd > 0.0 {
            let u = [b.x.0, b.x.1].map(|z| pos2(b.px(z), b.py(l.rata + l.sd * z)));
            dalam.extend(Shape::dashed_line(&u, Stroke::new(1.2, l.warna), 5.0, 4.0));
        }
        l.titik.iter().for_each(|t| { dalam.circle_filled(pos2(b.px(t[0]), b.py(t[1])), 1.9, l.warna); });
    }
    dekat(ui, &b, "qq", l.iter().flat_map(|l| l.titik.iter().map(move |t| (l.nama, *t))), |t| {
        format!("{}\npeluang {} %", angka(if log { 10f64.powf(t[1]) } else { t[1] }), ribuan(100.0 * nw_core::dukungan::cdf(t[0]), 1))
    });
}
/// Keterangan titik terdekat dari kursor.
fn dekat<'a>(ui: &Ui, b: &Bidang, id: &str, l: impl Iterator<Item = (&'a str, [f64; 2])>, teks: impl Fn([f64; 2]) -> String) {
    let a = arah(ui, b.g, id);
    let Some(k) = a.hover_pos() else { return };
    let jarak = |t: &[f64; 2]| pos2(b.px(t[0]), b.py(t[1])).distance(k);
    if let Some((n, t)) = l.min_by(|a, b| jarak(&a.1).total_cmp(&jarak(&b.1))).filter(|t| jarak(&t.1) < 12.0) {
        b.p.circle_stroke(pos2(b.px(t[0]), b.py(t[1])), 4.5, Stroke::new(1.5, tema::tx()));
        a.on_hover_text_at_pointer(format!("{n}\n{}", teks(t)));
    }
}

pub struct Kotak<'a> {
    pub nama: &'a str,
    pub warna: Color32,
    pub n: usize,
    /// P25, median, P75
    pub p: [f64; 3],
    pub rata: f64,
    pub whisker: [f64; 2],
    pub luar: &'a [f64],
}
/// Box and whisker tegak, satu kotak per kelompok, dengan data luar sebagai lingkaran.
pub fn kotak(ui: &mut Ui, r: Rect, judul_y: &str, l: &[Kotak], log: bool) {
    let f = |v: f64| if log { v.log10() } else { v };
    let Some(y) = rentang(l.iter().flat_map(|k| k.whisker.iter().chain(k.luar).chain([&k.rata])).filter(|v| !log || **v > 0.0).map(|v| f(*v))) else { return };
    let b = Bidang { p: ui.painter_at(r), g: Rect::from_min_max(r.min + vec2(40.0, 18.0), r.max - vec2(8.0, 34.0)), x: (0.0, l.len() as f64), y: (y.0 - 0.02 * (y.1 - y.0), y.1 + 0.03 * (y.1 - y.0)) };
    b.p.text(r.min, Align2::LEFT_TOP, judul_y, huruf(11.0), tema::redup());
    b.sumbu_y(&tanda(b.y, log, b.g.height(), 34.0));
    // kadar nol tidak punya tempat di skala log: ditaruh di dasar
    let py = |v: f64| if log && v <= 0.0 { b.g.bottom() } else { b.py(f(v)) };
    let u = b.g.width() / l.len() as f32;
    for (i, k) in l.iter().enumerate() {
        let (x, w, st) = (b.g.left() + u * (i as f32 + 0.5), (u * 0.24).min(38.0), Stroke::new(1.3, k.warna));
        for (a, z) in [(k.p[0], k.whisker[0]), (k.p[2], k.whisker[1])] {
            b.p.vline(x, py(z).min(py(a))..=py(z).max(py(a)), st);
            b.p.hline(x - w * 0.5..=x + w * 0.5, py(z), st);
        }
        let q = Rect::from_x_y_ranges(x - w..=x + w, py(k.p[2])..=py(k.p[0]).max(py(k.p[2]) + 1.0));
        b.p.rect_filled(q, 2.0, tema::panel());
        b.p.rect(q, 2.0, k.warna.gamma_multiply(0.3), st, egui::StrokeKind::Inside);
        b.p.hline(q.x_range(), py(k.p[1]), Stroke::new(2.0, tema::tx()));
        for (j, v) in k.luar.iter().enumerate() {
            let geser = ((j * 7919) % 11) as f32 - 5.0;
            b.p.circle_stroke(pos2(x + geser * (w / 38.0).min(1.0), py(*v)), 2.0, Stroke::new(0.9, k.warna));
        }
        b.p.circle(pos2(x, py(k.rata)), 3.8, tema::tx(), Stroke::new(1.2, tema::panel()));
        tulis(&b.p, pos2(x, b.g.bottom() + 4.0), Align2::CENTER_TOP, k.nama, huruf_tebal(11.0), tema::tx(), u - 4.0);
        tulis(&b.p, pos2(x, b.g.bottom() + 19.0), Align2::CENTER_TOP, &format!("n {}", bulat(k.n)), huruf(11.0), tema::redup(), u - 4.0);
        let daerah = Rect::from_x_y_ranges(x - u / 2.0..=x + u / 2.0, r.y_range());
        arah(ui, daerah, &format!("kotak {i}")).on_hover_text_at_pointer(format!("{}\nP75 {}\nmedian {}\nP25 {}\nrata-rata {}\nwhisker {} sampai {}\n{} nilai di luar whisker", k.nama, angka(k.p[2]), angka(k.p[1]), angka(k.p[0]), angka(k.rata), angka(k.whisker[0]), angka(k.whisker[1]), bulat(k.luar.len())));
    }
}

/// Scatter plot; titik di skala sumbunya (log10 bila `log`).
pub fn sebar(ui: &mut Ui, r: Rect, judul: [&str; 2], l: &[(&str, Color32, &[[f64; 2]])], log: [bool; 2]) {
    let isi = || l.iter().flat_map(|l| l.2);
    let (Some(x), Some(y)) = (rentang(isi().map(|t| t[0])), rentang(isi().map(|t| t[1]))) else {
        ui.painter_at(r).text(r.center(), Align2::CENTER_CENTER, "Tidak ada pasangan nilai", huruf(12.0), tema::redup());
        return;
    };
    let lebih = |r: (f64, f64)| (r.0 - 0.02 * (r.1 - r.0), r.1 + 0.03 * (r.1 - r.0));
    let b = Bidang { p: ui.painter_at(r), g: Rect::from_min_max(r.min + vec2(40.0, 18.0), r.max - vec2(8.0, 34.0)), x: lebih(x), y: lebih(y) };
    b.p.text(r.min, Align2::LEFT_TOP, judul[1], huruf(11.0), tema::redup());
    b.sumbu_y(&tanda(b.y, log[1], b.g.height(), 34.0));
    b.sumbu_x(&tanda(b.x, log[0], b.g.width(), 50.0), false);
    b.judul_x(judul[0]);
    // yang di luar domain (paling akhir) digambar dulu supaya tidak menutupi domain
    for l in l.iter().rev() {
        l.2.iter().for_each(|t| { b.p.circle_filled(pos2(b.px(t[0]), b.py(t[1])), 2.0, l.1.gamma_multiply(0.7)); });
    }
    let asli = |v: f64, log: bool| angka(if log { 10f64.powf(v) } else { v });
    dekat(ui, &b, "sebar", l.iter().flat_map(|l| l.2.iter().map(move |t| (l.0, *t))), |t| format!("{}: {}\n{}: {}", judul[0], asli(t[0], log[0]), judul[1], asli(t[1], log[1])));
}

/// Rata-rata per bench sebagai batang mendatar: (dasar, jumlah, rata-rata, median). Pucat bila kurang dari 30 sampel.
pub fn bench(ui: &mut Ui, r: Rect, judul: &str, tinggi: f64, l: &[(f64, usize, f64, f64)]) {
    let kepala = Rect::from_min_size(r.min, vec2(r.width(), 17.0));
    let (kiri, kanan) = (r.left() + 66.0, r.right() - 48.0);
    let p = ui.painter_at(r);
    p.text(pos2(kiri - 6.0, r.top()), Align2::RIGHT_TOP, "RL (m)", huruf(11.0), tema::redup());
    p.text(pos2(kiri, r.top()), Align2::LEFT_TOP, judul, huruf(11.0), tema::redup());
    p.text(pos2(r.right() - 6.0, r.top()), Align2::RIGHT_TOP, "n", huruf(11.0), tema::redup());
    p.text(pos2(kiri, r.bottom()), Align2::LEFT_BOTTOM, "Batang pucat: kurang dari 30 sampel", huruf(11.0), tema::redup());
    let maks = l.iter().map(|l| l.2).fold(0.0, f64::max).max(1e-12);
    let d = desimal(tinggi).max(if tinggi.fract() == 0.0 { 0 } else { 1 });
    let isi = Rect::from_min_max(pos2(r.left(), kepala.bottom()), pos2(r.right(), r.bottom() - 17.0));
    let h = (isi.height() / l.len().max(1) as f32).clamp(14.0, 24.0);
    ui.scope_builder(UiBuilder::new().max_rect(isi), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("bench").auto_shrink(false).show_rows(ui, h, l.len(), |ui, baris| {
            for (z, n, rata, med) in &l[baris] {
                let (q, a) = ui.allocate_exact_size(vec2(isi.width(), h), Sense::hover());
                let (p, y) = (ui.painter(), q.center().y);
                p.text(pos2(kiri - 6.0, y), Align2::RIGHT_CENTER, format!("{}–{}", ribuan(*z, d), ribuan(z + tinggi, d)), huruf(11.0), tema::redup());
                let w = (rata / maks) as f32 * (kanan - 46.0 - kiri);
                p.rect_filled(Rect::from_x_y_ranges(kiri..=kiri + w.max(1.0), y - h / 2.0 + 1.0..=y + h / 2.0 - 1.0), 2.0, if *n < 30 { tema::pri().gamma_multiply(0.35) } else { tema::pri() });
                p.text(pos2(kiri + w.max(1.0) + 5.0, y), Align2::LEFT_CENTER, angka(*rata), huruf_tebal(11.0), tema::tx());
                p.text(pos2(q.right() - 6.0, y), Align2::RIGHT_CENTER, bulat(*n), huruf(11.0), tema::redup());
                a.on_hover_text(format!("RL {} sampai {} m\nrata-rata {}\nmedian {}\n{} sampel", ribuan(*z, d), ribuan(z + tinggi, d), angka(*rata), angka(*med), bulat(*n)));
            }
        });
    });
}

/// Matriks korelasi segitiga bawah. Mengembalikan (kolom, baris) yang diklik.
pub fn matriks(ui: &mut Ui, r: Rect, nama: &[&str], k: &[Vec<(f64, usize)>], pilih: (usize, usize)) -> Option<(usize, usize)> {
    let n = nama.len() - 1;
    let p = ui.painter_at(r);
    p.text(r.left_bottom(), Align2::LEFT_BOTTOM, "Biru naik bersama, merah berlawanan. Klik kotak untuk scatter.", huruf(11.0), tema::redup());
    let g = Rect::from_min_max(r.min + vec2(52.0, 20.0), r.max - vec2(0.0, 20.0));
    let u = vec2(g.width() / n as f32, (g.height() / n as f32).min(44.0));
    let mut o = None;
    for i in 0..n {
        tulis(&p, pos2(g.left() + u.x * (i as f32 + 0.5), g.top() - 4.0), Align2::CENTER_BOTTOM, nama[i], huruf_tebal(11.5), tema::tx(), u.x - 2.0);
        tulis(&p, pos2(g.left() - 7.0, g.top() + u.y * (i as f32 + 0.5)), Align2::RIGHT_CENTER, nama[i + 1], huruf_tebal(11.5), tema::tx(), 46.0);
        for j in 0..=i {
            let (v, pasang) = k[i + 1][j];
            let q = Rect::from_min_size(g.min + vec2(u.x * j as f32, u.y * i as f32), u).shrink(1.5);
            let a = ui.interact(q, ui.scope_id().with(("korelasi", i, j)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let w = if v.is_nan() { tema::kotak() } else { tema::panel().lerp_to_gamma(if v < 0.0 { tema::merah() } else { tema::pri() }, 0.08 + 0.77 * v.abs() as f32) };
            p.rect_filled(q, 4.0, w);
            if a.hovered() || pilih == (j, i + 1) || pilih == (i + 1, j) {
                p.rect_stroke(q, 4.0, Stroke::new(1.5, tema::tx()), egui::StrokeKind::Inside);
            }
            if u.x > 30.0 {
                p.text(q.center(), Align2::CENTER_CENTER, if v.is_nan() { "-".into() } else { ribuan(v, 2) }, huruf_tebal(11.5), if tema::terang() && v.abs() > 0.65 { Color32::WHITE } else { tema::tx() });
            }
            if a.on_hover_text(format!("{} dan {}: {}\n{} pasang", nama[j], nama[i + 1], if v.is_nan() { "perlu paling sedikit 8 pasang".into() } else { ribuan(v, 2) }, bulat(pasang))).clicked() {
                o = Some((j, i + 1));
            }
        }
    }
    o
}

/// Tabel ringkasan kelompok: (nama, warna, n, [rata-rata, median, P97,5, maks, CV]). Mengembalikan baris yang diklik.
pub fn tabel(ui: &mut Ui, r: Rect, judul: &str, catatan: &str, l: &[(&str, Color32, usize, [f64; 5])]) -> Option<usize> {
    const KOLOM: [(&str, f32); 6] = [("n", 46.0), ("Rata-rata", 64.0), ("Median", 52.0), ("P97,5", 46.0), ("Maks", 46.0), ("CV", 40.0)];
    // kolom angka merapat bila nama kelompok butuh tempat
    let butuh = l.iter().map(|l| ui.painter().layout_no_wrap(l.0.into(), huruf(12.5), tema::tx()).size().x + 26.0).fold(100.0, f32::max);
    let k = ((r.width() - butuh) / KOLOM.iter().map(|k| k.1).sum::<f32>()).min(1.15).max(((r.width() - 108.0) / KOLOM.iter().map(|k| k.1).sum::<f32>()).min(0.82));
    let kolom = |i: usize| r.right() - 4.0 - KOLOM[i + 1..].iter().map(|x| x.1 * k).sum::<f32>();
    let nama = kolom(0) - KOLOM[0].1 * k.min(1.0) - r.left();
    let p = ui.painter_at(r);
    tulis(&p, r.min + vec2(4.0, 2.0), Align2::LEFT_TOP, judul, huruf(11.0), tema::redup(), nama);
    KOLOM.iter().enumerate().for_each(|(i, t)| { p.text(pos2(kolom(i), r.top() + 2.0), Align2::RIGHT_TOP, t.0, huruf(11.0), tema::redup()); });
    p.hline(r.x_range(), r.top() + 21.0, Stroke::new(1.0, tema::bd()));
    tulis(&p, r.left_bottom(), Align2::LEFT_BOTTOM, catatan, huruf(11.0), tema::redup(), r.width());
    let isi = Rect::from_min_max(pos2(r.left(), r.top() + 22.0), pos2(r.right(), r.bottom() - 17.0));
    let h = (isi.height() / l.len().max(1) as f32).clamp(24.0, 34.0);
    let mut o = None;
    ui.scope_builder(UiBuilder::new().max_rect(isi), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("ringkasan").auto_shrink(false).show_rows(ui, h, l.len(), |ui, baris| {
            for i in baris {
                let (n, w, jumlah, v) = &l[i];
                let (q, a) = ui.allocate_exact_size(vec2(isi.width(), h), Sense::click());
                let (p, y) = (ui.painter(), q.center().y);
                if a.hovered() {
                    p.rect_filled(q, 3.0, tema::sorot().gamma_multiply(0.5));
                }
                p.rect_filled(Rect::from_center_size(pos2(q.left() + 9.0, y), vec2(10.0, 10.0)), 2.5, *w);
                tulis(p, pos2(q.left() + 20.0, y), Align2::LEFT_CENTER, n, huruf(12.5), tema::tx(), nama - 22.0);
                p.text(pos2(kolom(0), y), Align2::RIGHT_CENTER, bulat(*jumlah), huruf(12.5), tema::tx());
                for (j, v) in v.iter().enumerate() {
                    p.text(pos2(kolom(j + 1), y), Align2::RIGHT_CENTER, if j == 4 { ribuan(*v, 2) } else { angka(*v) }, if j == 0 { huruf_tebal(12.5) } else { huruf(12.5) }, tema::tx());
                }
                p.hline(q.x_range(), q.bottom(), Stroke::new(1.0, tema::bd()));
                if a.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*n).clicked() {
                    o = Some(i);
                }
            }
        });
    });
    o
}
