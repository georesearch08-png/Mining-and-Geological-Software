//! Grafik Geostatistik dan validasi, serta area tengah Studio Estimasi.
use crate::bahasa::tr;
use crate::pandang::langkah;
use crate::panel_model::kotak_warna;
use crate::panel_taksir::{KOLOM, status};
use crate::taksir::{Dialog, KOMPOSIT, LAPORAN, TAHAP, VALIDASI, VARIOGRAM};
use crate::{App, Kerja, tema};
use dh_core::domain::Domain;
use dh_core::estimasi::{self, Par, Validasi};
use dh_core::reporting::{self, Hasil};
use dh_core::geostat::{self, Analisis, Isi, Lag, Trans};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};

/// Tiga warna deret; sudah diperiksa terbaca oleh yang buta warna di atas `tema::dasar()`.
const BIRU: Color32 = Color32::from_rgb(0x39, 0x87, 0xE5);
const JINGGA: Color32 = Color32::from_rgb(0xD9, 0x59, 0x26);
const HIJAU: Color32 = Color32::from_rgb(0x19, 0x9E, 0x70);

fn a(v: f64, d: usize) -> String {
    tema::angka(v, d)
}
/// Desimal secukupnya untuk angka di sumbu.
fn sumbu(v: f64, l: f64) -> String {
    a(v, (-(l.log10().floor())).clamp(0.0, 4.0) as usize)
}
#[derive(Clone, Copy)]
enum Tanda {
    Titik,
    Garis,
    Putus,
}
/// Bidang gambar satu grafik beserta skalanya.
struct Bidang {
    p: Painter,
    r: Rect,
    x: [f64; 2],
    y: [f64; 2],
}
impl Bidang {
    fn di(&self, x: f64, y: f64) -> Pos2 {
        let f = |v: f64, [lo, hi]: [f64; 2]| ((v - lo) / (hi - lo).max(1e-12)) as f32;
        pos2(self.r.left() + f(x, self.x) * self.r.width(), self.r.bottom() - f(y, self.y) * self.r.height())
    }
    fn garis(&self, l: impl Iterator<Item = (f64, f64)>, s: Stroke) {
        self.p.with_clip_rect(self.r.expand(1.0)).add(Shape::line(l.map(|(x, y)| self.di(x, y)).collect(), s));
    }
    fn putus(&self, l: impl Iterator<Item = (f64, f64)>, s: Stroke) {
        let q: Vec<Pos2> = l.map(|(x, y)| self.di(x, y)).collect();
        self.p.with_clip_rect(self.r.expand(1.0)).extend(Shape::dashed_line(&q, s, 5.0, 4.0));
    }
    fn tulis(&self, di: Pos2, al: Align2, t: String) {
        self.p.text(di, al, tr(t), FontId::proportional(11.0), tema::abu());
    }
    /// Garis bantu mendatar dan angka kedua sumbu.
    fn kisi(&self, nama_x: &str) {
        let g = Stroke::new(1.0, tema::kisi());
        let l = langkah((self.y[1] - self.y[0]) / (self.r.height() as f64 / 44.0).max(1.0));
        for v in crate::pandang::tanda(self.y[0], self.y[1], l) {
            let y = self.di(self.x[0], v).y;
            self.p.hline(self.r.x_range(), y, g);
            self.tulis(pos2(self.r.left() - 6.0, y), Align2::RIGHT_CENTER, sumbu(v, l));
        }
        let l = langkah((self.x[1] - self.x[0]) / (self.r.width() as f64 / 70.0).max(1.0));
        for v in crate::pandang::tanda(self.x[0], self.x[1], l) {
            self.tulis(pos2(self.di(v, 0.0).x, self.r.bottom() + 4.0), Align2::CENTER_TOP, sumbu(v, l));
        }
        self.p.hline(self.r.x_range(), self.r.bottom(), Stroke::new(1.0, tema::garis()));
        self.tulis(pos2(self.r.center().x, self.r.bottom() + 18.0), Align2::CENTER_TOP, nama_x.into());
    }
}
/// Judul dan legenda di atas, lalu bidang gambarnya.
fn bingkai(ui: &egui::Ui, l: Rect, judul: &str, kunci: &[(Color32, Tanda, &str)], x: [f64; 2], y: [f64; 2]) -> Bidang {
    let p = ui.painter_at(l);
    p.rect(l.shrink(3.0), 6.0, tema::dasar(), Stroke::new(1.0, tema::garis()), StrokeKind::Inside);
    p.text(l.left_top() + vec2(14.0, 12.0), Align2::LEFT_TOP, tr(judul), tema::huruf_tebal(12.5), tema::tx());
    let mut q = l.left_top() + vec2(14.0, 39.0);
    for (w, t, n) in kunci {
        match t {
            Tanda::Titik => drop(p.circle_filled(q + vec2(5.0, 0.0), 4.0, *w)),
            Tanda::Garis => drop(p.line_segment([q, q + vec2(12.0, 0.0)], Stroke::new(2.0, *w))),
            Tanda::Putus => drop(p.extend(Shape::dashed_line(&[q, q + vec2(12.0, 0.0)], Stroke::new(1.5, *w), 4.0, 3.0))),
        }
        let g = p.layout_no_wrap(tr(n.to_string()), FontId::proportional(11.0), tema::abu());
        let w = g.size().x;
        p.galley(q + vec2(17.0, -7.0), g, tema::abu());
        q.x += w + 32.0;
    }
    Bidang { p, r: Rect::from_min_max(l.min + vec2(52.0, 54.0), l.max - vec2(18.0, 40.0)), x, y }
}
pub fn kosong(ui: &egui::Ui, l: Rect, t: &str) {
    ui.painter_at(l).text(l.center(), Align2::CENTER_CENTER, tr(t), FontId::proportional(13.0), tema::abu());
}
/// Keterangan titik terdekat dari kursor.
fn sorot(ui: &egui::Ui, l: Rect, id: &str, b: &Bidang, titik: &[(Pos2, String)]) {
    let r = ui.interact(l, ui.scope_id().with(id), Sense::hover());
    let Some(c) = r.hover_pos() else { return };
    let Some((q, t)) = titik.iter().filter(|q| (q.0 - c).length() < 26.0).min_by(|a, b| (a.0 - c).length().total_cmp(&(b.0 - c).length())) else { return };
    b.p.circle_stroke(*q, 7.0, Stroke::new(1.5, Color32::WHITE));
    r.on_hover_ui_at_pointer(|ui| drop(ui.label(tr(t))));
}

fn model(i: &Isi, range: [f64; 2], h: f64) -> f64 {
    let n = i.m.ns();
    geostat::gamma(h, i.m.c0, &i.m.c[..n], &range[..n])
}
#[derive(Clone, Copy, PartialEq)]
enum Grafik {
    Bidang,
    Lubang,
    Kipas,
    Sebaran,
    Peluang,
}
fn variogram(ui: &egui::Ui, l: Rect, i: &Isi, lubang: bool) {
    let j = i.arah_major();
    // deret, warna, titik, range
    let deret: Vec<(&str, Color32, &[Lag], [f64; 2])> = if lubang {
        vec![("Searah lubang", HIJAU, &i.e.bor, i.m.d)]
    } else {
        vec![("Major", BIRU, &i.e.d[j], i.m.a), ("Semi-major", JINGGA, &i.e.d[(j + 18) % 36], i.m.b)]
    };
    let sill = i.m.sill();
    let ada = |e: &&Lag| e.n > 0.0;
    let hx = deret.iter().flat_map(|d| d.2.iter().filter(ada)).map(|e| e.h).fold(0.0, f64::max) * 1.05;
    let hy = deret.iter().flat_map(|d| d.2.iter().filter(ada)).filter(|e| e.n >= i.p.min_pasang).map(|e| e.g).fold(sill, f64::max) * 1.12;
    let mut kunci: Vec<(Color32, Tanda, &str)> = deret.iter().map(|d| (d.1, Tanda::Titik, d.0)).collect();
    kunci.push((tema::abu(), Tanda::Putus, "Sill"));
    let judul = if lubang { "Variogram searah lubang" } else { "Variogram di bidang sayatan" };
    if hx <= 0.0 || hy.is_nan() || hy <= 0.0 {
        bingkai(ui, l, judul, &[], [0.0, 1.0], [0.0, 1.0]);
        return kosong(ui, l, "Belum ada pasangan sampel");
    }
    let b = bingkai(ui, l, judul, &kunci, [0.0, hx], [0.0, hy]);
    b.kisi("Jarak (m)");
    b.putus([0.0, hx].into_iter().map(|x| (x, sill)), Stroke::new(1.2, tema::abu()));
    let mut t = vec![];
    for (n, w, e, r) in &deret {
        b.garis((0..=120).map(|k| (k as f64 / 120.0 * hx).max(1e-6)).map(|h| (h, model(i, *r, h))), Stroke::new(2.0, *w));
        for e in e.iter().filter(ada) {
            let q = b.di(e.h, e.g.min(hy));
            // titik dengan pasangan kurang: bulatan kosong, tidak dipakai mencocokkan model
            if e.n >= i.p.min_pasang { b.p.circle(q, 4.0, *w, Stroke::new(1.5, tema::dasar())) } else { b.p.circle_stroke(q, 3.5, Stroke::new(1.2, *w)) };
            t.push((q, format!("{n}: jarak {} m, gamma {}, {} pasangan", a(e.h, 1), a(e.g, 3), a(e.n, 0))));
        }
    }
    sorot(ui, l, judul, &b, &t);
}
/// Range tiap arah di bidang sayatan; klik = arah major baru.
fn kipas(ui: &egui::Ui, l: Rect, an: &Analisis, i: &Isi) -> Option<f64> {
    let b = bingkai(ui, l, "Range per arah", &[(BIRU, Tanda::Titik, "Range dari data"), (tema::kuning(), Tanda::Garis, "Elips model")], [0.0, 1.0], [0.0, 1.0]);
    let (ra, rb) = (i.m.terjauh(&i.m.a), i.m.terjauh(&i.m.b));
    let maks = i.kipas.iter().flatten().copied().fold(ra.max(rb), f64::max).max(1e-6);
    let c = b.r.center() + vec2(0.0, 6.0);
    let s = (b.r.width().min(b.r.height() + 24.0) / 2.0 - 4.0).max(20.0) as f64 / maks;
    // mendatar: utara di atas; selain itu strike mendatar dan searah dip ke bawah
    let datar = an.r.datar;
    let di = |sudut: f64, r: f64| {
        let (x, y) = (sudut.to_radians().cos() * r * s, sudut.to_radians().sin() * r * s);
        c + if datar { vec2(y as f32, -x as f32) } else { vec2(x as f32, y as f32) }
    };
    let g = Stroke::new(1.0, tema::kisi());
    let st = langkah(maks / 2.5);
    for v in crate::pandang::tanda(st, maks, st) {
        b.p.circle_stroke(c, (v * s) as f32, g);
        b.tulis(c + vec2(3.0, -(v * s) as f32), Align2::LEFT_BOTTOM, format!("{} m", a(v, 0)));
    }
    for (u, t) in if datar { [(0.0, "U"), (90.0, "T")] } else { [(0.0, "strike"), (90.0, "dip")] } {
        b.p.line_segment([di(u, maks), di(u, -maks)], g);
        b.tulis(di(u, maks) + vec2(2.0, 2.0), Align2::LEFT_TOP, t.into());
    }
    let (p, q) = (i.m.pitch, i.m.pitch + 90.0);
    let e: Vec<Pos2> = (0..72).map(|k| (k as f64 * 5.0).to_radians()).map(|t| di(p, ra * t.cos()) + (di(q, rb * t.sin()) - c)).collect();
    b.p.add(Shape::closed_line(e, Stroke::new(2.0, tema::kuning())));
    b.p.line_segment([di(p, ra), di(p, -ra)], Stroke::new(1.2, tema::kuning()));
    let mut t = vec![];
    for (j, r) in i.kipas.iter().enumerate() {
        let Some(r) = r else { continue };
        for x in [j as f64 * 5.0, j as f64 * 5.0 + 180.0] {
            let q = di(x, *r);
            b.p.circle_filled(q, 3.0, BIRU);
            let v = geostat::az_plunge(geostat::arah(&an.r, j as f64 * 5.0));
            t.push((q, format!("Pitch {}°, azimuth {}° menunjam {}°: range {} m\nKlik untuk menjadikannya arah major", j * 5, a(v[0], 0), a(v[1], 0), a(*r, 1))));
        }
    }
    let r = ui.interact(l, ui.scope_id().with("kipas-klik"), Sense::click());
    let klik = r.interact_pointer_pos().filter(|_| r.clicked()).map(|k| k - c).filter(|d| d.length() > 6.0);
    sorot(ui, l, "kipas", &b, &t);
    klik.map(|d| {
        let (x, y) = if datar { (-d.y, d.x) } else { (d.x, d.y) };
        ((y as f64).atan2(x as f64).to_degrees() / 5.0).round() * 5.0
    })
}
/// Skala kadar: logaritma bila semuanya positif dan sebarannya lebar.
fn skala(i: &Isi) -> (bool, [f64; 2]) {
    let k = &i.st.kuantil;
    let log = i.st.cv > 0.8 && k[9] > 0.0;
    if !log {
        return (false, [k[0].min(0.0), k[9] * 1.02]);
    }
    let lo = i.st.urut.iter().copied().find(|v| *v > 0.0).unwrap_or(0.001).max(k[9] * 1e-5);
    (true, [lo.log10().floor(), (k[9] * 1.05).log10()])
}
fn sebaran(ui: &egui::Ui, l: Rect, an: &Analisis, i: &Isi) {
    let (log, x) = skala(i);
    let f = |v: f64| if log { v.max(1e-12).log10().max(x[0]) } else { v };
    const N: usize = 24;
    let mut h = [0usize; N];
    for v in &i.st.urut {
        h[(((f(*v) - x[0]) / (x[1] - x[0]) * N as f64) as usize).min(N - 1)] += 1;
    }
    let maks = *h.iter().max().unwrap() as f64;
    let judul = format!("Sebaran {} komposit {}", a(i.st.n as f64, 0), an.el);
    let mut kunci = vec![(tema::kuning(), Tanda::Garis, "Rata-rata")];
    if an.tc.is_some() {
        kunci.push((tema::merah(), Tanda::Garis, "Top-cut"));
    }
    let b = bingkai(ui, l, &judul, &kunci, x, [0.0, maks * 1.08]);
    kisi_kadar(&b, log, &format!("Kadar {}", an.el));
    let w = (x[1] - x[0]) / N as f64;
    let mut t = vec![];
    for (k, n) in h.iter().enumerate().filter(|h| *h.1 > 0) {
        let (p, q) = (x[0] + w * k as f64, x[0] + w * (k + 1) as f64);
        let r = Rect::from_min_max(b.di(p, *n as f64) + vec2(1.0, 0.0), b.di(q, 0.0) - vec2(1.0, 0.0));
        b.p.rect_filled(r, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, BIRU);
        let k = |v: f64| a(if log { 10f64.powf(v) } else { v }, 2);
        t.push((r.center(), format!("{} sampai {}: {n} komposit", k(p), k(q))));
    }
    for (v, w) in [(Some(i.stat().mean), tema::kuning()), (an.tc, tema::merah())] {
        if let Some(v) = v.filter(|v| *v > 0.0) {
            b.garis([(f(v), 0.0), (f(v), maks * 1.08)].into_iter(), Stroke::new(1.6, w));
        }
    }
    sorot(ui, l, "sebaran", &b, &t);
}
/// Sumbu kadar: pangkat sepuluh bila skalanya logaritma.
fn kisi_kadar(b: &Bidang, log: bool, nama: &str) {
    if !log {
        return b.kisi(nama);
    }
    let g = Stroke::new(1.0, tema::kisi());
    let l = langkah((b.y[1] - b.y[0]) / (b.r.height() as f64 / 44.0).max(1.0));
    // grafik peluang menulis sumbu tegaknya sendiri
    for v in crate::pandang::tanda(b.y[0], b.y[1], l).filter(|_| b.y[1] > b.y[0]) {
        let y = b.di(b.x[0], v).y;
        b.p.hline(b.r.x_range(), y, g);
        b.tulis(pos2(b.r.left() - 6.0, y), Align2::RIGHT_CENTER, sumbu(v, l));
    }
    for v in b.x[0].ceil() as i32..=b.x[1].floor() as i32 {
        let x = b.di(v as f64, 0.0).x;
        b.p.vline(x, b.r.y_range(), g);
        b.tulis(pos2(x, b.r.bottom() + 4.0), Align2::CENTER_TOP, a(10f64.powi(v), (-v).max(0) as usize));
    }
    b.p.hline(b.r.x_range(), b.r.bottom(), Stroke::new(1.0, tema::garis()));
    b.tulis(pos2(b.r.center().x, b.r.bottom() + 18.0), Align2::CENTER_TOP, format!("{nama}, skala logaritma"));
}
/// Peluang kumulatif: patahan di ekor atas menunjukkan letak top-cut.
fn peluang(ui: &egui::Ui, l: Rect, an: &Analisis, i: &Isi) {
    let (log, x) = skala(i);
    let n = i.st.urut.len();
    let z = |k: usize| geostat::norm_inv((k as f64 + 0.5) / n as f64);
    let y = [z(0).min(-2.0), z(n - 1).max(2.0)];
    let mut kunci = vec![(BIRU, Tanda::Titik, "Komposit")];
    if an.tc.is_some() {
        kunci.push((tema::merah(), Tanda::Garis, "Top-cut"));
    }
    let mut b = bingkai(ui, l, "Peluang kumulatif", &kunci, x, y);
    b.r.min.x += 6.0;
    let g = Stroke::new(1.0, tema::kisi());
    for q in [0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 0.999] {
        let v = geostat::norm_inv(q);
        if (y[0]..=y[1]).contains(&v) {
            let h = b.di(x[0], v).y;
            b.p.hline(b.r.x_range(), h, g);
            b.tulis(pos2(b.r.left() - 6.0, h), Align2::RIGHT_CENTER, format!("{}%", a(q * 100.0, (q > 0.99) as usize)));
        }
    }
    let kepala = Bidang { p: b.p.clone(), r: b.r, x, y: [1.0, 1.0] };
    kisi_kadar(&kepala, log, &format!("Kadar {}", an.el));
    let st = n.div_ceil(500);
    let mut t = vec![];
    // ekor atas digambar lengkap
    for k in (0..n).filter(|k| k % st == 0 || k + 40 > n) {
        let v = i.st.urut[k];
        let q = b.di(if log { v.max(1e-12).log10().max(x[0]) } else { v }, z(k));
        b.p.circle_filled(q, 2.6, BIRU);
        t.push((q, format!("Kadar {}, {}% komposit di bawahnya", a(v, 3), a(100.0 * k as f64 / n as f64, 1))));
    }
    if let Some(v) = an.tc {
        let v = if log { v.log10() } else { v };
        b.garis(y.into_iter().map(|y| (v, y)), Stroke::new(1.6, tema::merah()));
    }
    sorot(ui, l, "peluang", &b, &t);
}
/// Rata-rata komposit, estimasi, dan kadar asli tiap 10 m di sepanjang strike.
fn swath(ui: &egui::Ui, l: Rect, nama: &str, v: &Validasi) {
    let ada = |f: fn(&estimasi::Swath) -> Option<f64>| v.swath.iter().filter_map(move |s| Some((s.s, f(s)?))).collect::<Vec<_>>();
    let deret = [("Komposit", JINGGA, ada(|s| s.komposit)), ("Estimasi", BIRU, ada(|s| s.estimasi)), ("Kadar asli", tema::abu(), ada(|s| s.asal))];
    let hy = deret.iter().flat_map(|d| &d.2).map(|x| x.1).fold(0.0, f64::max) * 1.1;
    let x = [v.swath.first().map_or(0.0, |s| s.s - 5.0), v.swath.last().map_or(1.0, |s| s.s + 5.0)];
    let kunci: Vec<_> = deret.iter().enumerate().filter(|d| !d.1.2.is_empty()).map(|(i, d)| (d.1, [Tanda::Titik, Tanda::Garis, Tanda::Putus][i], d.0)).collect();
    let b = bingkai(ui, l, &format!("{nama}: kadar sepanjang strike"), &kunci, x, [0.0, hy.max(1e-6)]);
    b.kisi("Jarak sepanjang strike (m), rata-rata tiap 10 m");
    let mut t = vec![];
    for (i, (n, w, d)) in deret.iter().enumerate().rev() {
        // celah tanpa data tidak disambung
        for r in d.chunk_by(|p, q| q.0 - p.0 < 10.5) {
            if i == 2 { b.putus(r.iter().copied(), Stroke::new(1.5, *w)) } else { b.garis(r.iter().copied(), Stroke::new(2.0, *w)) }
            for q in r {
                let p = b.di(q.0, q.1);
                if i == 0 || r.len() == 1 {
                    b.p.circle(p, 4.0, *w, Stroke::new(1.5, tema::dasar()));
                }
                t.push((p, format!("{n} {} pada {} m", a(q.1, 3), a(q.0, 0))));
            }
        }
    }
    sorot(ui, l, nama, &b, &t);
}

impl App {
    /// Kisi grafik: dua kolom bila cukup lebar, selain itu satu kolom yang bisa digulir.
    fn kisi_grafik(&mut self, ui: &mut egui::Ui, l: Rect, g: &[Grafik]) {
        let Some(k) = &mut self.kerja else { return };
        let an = k.taksir.a.clone();
        let Some((an, i)) = an.as_ref().and_then(|an| Some((an, an.isi.as_ref()?))) else {
            let t = if k.bor.unsur.is_empty() {
                "Geostatistik memerlukan data assay."
            } else if k.taksir.sibuk_analisis() || an.is_none() {
                "Menghitung variogram…"
            } else {
                "Tidak ada sampel di sayatan ini. Pertebal atau geser sayatannya di panel kanan."
            };
            return kosong(ui, l, t);
        };
        let kolom = if l.width() >= 620.0 { 2 } else { 1 };
        let n = g.len().div_ceil(kolom);
        let t = (l.height() / n as f32).max(220.0);
        let mut pitch = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(l), |ui| {
            egui::ScrollArea::vertical().id_salt("grafik").auto_shrink(false).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(l.width(), t * n as f32), Sense::hover());
                let w = r.width() / kolom as f32;
                for (q, g) in g.iter().enumerate() {
                    let c = Rect::from_min_size(r.min + vec2(w * (q % kolom) as f32, t * (q / kolom) as f32), vec2(w, t));
                    match g {
                        Grafik::Bidang => variogram(ui, c, i, false),
                        Grafik::Lubang => variogram(ui, c, i, true),
                        Grafik::Kipas => pitch = kipas(ui, c, an, i),
                        Grafik::Sebaran => sebaran(ui, c, an, i),
                        Grafik::Peluang => peluang(ui, c, an, i),
                    }
                }
            });
        });
        if let Some(p) = pitch {
            k.ubah_model(|i| i.putar(p));
        }
    }
    /// Sayatan dan sampel yang sedang dianalisis.
    fn kepala_gs(&self, ui: &egui::Ui, l: Rect) -> Rect {
        let Some(k) = &self.kerja else { return l };
        let Some(an) = &k.taksir.a else { return l };
        let mut t = format!("{}, tebal {} m, {} komposit dari {} lubang", an.label.replace("offset", "geser").replace("Horizontal Z", "Mendatar RL").replace('.', ","), a(an.tebal, 1), a(an.c.len() as f64, 0), an.nh);
        if let Some(d) = k.domain_gs() {
            t = format!("{}: {t}", d.nama);
        }
        if let Some(i) = &an.isi {
            t += &format!(", rata-rata {}, CV {}", a(i.stat().mean, 3), a(i.stat().cv, 2));
            if i.p.trans != Trans::Raw {
                t += &format!(", {}", i.p.trans.nama().to_lowercase());
            }
        }
        let g = ui.painter().layout(tr(t), FontId::proportional(12.0), tema::abu(), l.width() - 28.0);
        let h = g.size().y + 10.0;
        ui.painter_at(l).galley(l.left_top() + vec2(14.0, 7.0), g, tema::abu());
        Rect::from_min_max(l.min + vec2(0.0, h), l.max)
    }
    pub fn ui_geostat_tab(&mut self, ui: &mut egui::Ui, l: Rect) {
        ui.painter_at(l).rect_filled(l, 0.0, tema::latar());
        let l = self.kepala_gs(ui, l);
        self.kisi_grafik(ui, l, &[Grafik::Bidang, Grafik::Lubang, Grafik::Kipas, Grafik::Peluang]);
    }

    /// Bilah tahap dan status domain; hasilnya sisa area untuk gambar 3D, atau `None` bila tahapnya sudah digambar di sini.
    pub fn ui_studio(&mut self, ui: &mut egui::Ui, l: Rect) -> Option<Rect> {
        ui.painter_at(l).rect_filled(l, 0.0, tema::latar());
        let ctx = ui.ctx().clone();
        let k = self.kerja.as_mut()?;
        // panel lain dibuka dari Project Tree: tahapnya ikut pindah
        if TAHAP[k.taksir.tahap].1 != k.pilih
            && let Some(i) = TAHAP.iter().position(|t| t.1 == k.pilih)
        {
            k.taksir.tahap = i;
        }
        let atas = ui.scope_builder(egui::UiBuilder::new().max_rect(l.shrink2(vec2(10.0, 6.0))), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for (i, (n, _)) in TAHAP.iter().enumerate() {
                    let on = k.taksir.tahap == i;
                    let t = format!("{}. {n}", i + 1);
                    let b = egui::Button::new(if on { tema::tebal(t) } else { tr(t).into() }).fill(if on { tema::tab() } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, if on { tema::aksen() } else { tema::garis() }));
                    if ui.add(b).clicked() {
                        k.buka_tahap(i);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let d = k.domain_utama().cloned();
                let berparameter = d.as_ref().is_some_and(|d| Par::domain(d).is_some());
                if ui.add(egui::Button::new(tr(if k.taksir.tabel { "Status ▾" } else { "Status ▸" }))).on_hover_text(tr("Tampilkan atau lipat status tiap domain")).clicked() {
                    k.taksir.tabel = !k.taksir.tabel;
                }
                if ui.add_enabled(d.as_ref().is_some_and(|d| estimasi::mandiri(&k.model.gm).any(|x| x.id != d.id && Par::domain(x).is_some())), egui::Button::new(tr("Salin parameter…"))).on_hover_text(tr("Dari domain lain ke domain aktif")).clicked() {
                    k.taksir.dialog = Some(Dialog::Salin(None, estimasi::Salin { variogram: true, orientasi: false, pencarian: true, topcut: true, batas: true }));
                }
                if ui.add_enabled(berparameter, egui::Button::new(tr("Skenario…"))).on_hover_text(tr("Simpan, uji, dan bandingkan parameter domain aktif; block model tidak berubah")).clicked() {
                    k.buka_skenario();
                }
                let siap = d.as_ref().is_some_and(|d| k.siap(d)) && k.taksir.berat.is_none();
                let r = ui.add_enabled(siap, tema::utama("Jalankan domain aktif")).on_disabled_hover_text(tr("Domain aktif belum siap: perlu solid, block model, dan parameter"));
                if r.clicked() {
                    k.jalankan(vec![d.unwrap().id], &ctx);
                    k.buka_tahap(crate::taksir::JALANKAN);
                }
            });
            if k.taksir.tabel {
                k.ui_status(ui, (l.height() * 0.28).clamp(90.0, 170.0));
            }
        }).response.rect;
        let sisa = Rect::from_min_max(pos2(l.left(), atas.bottom() + 6.0), l.max);
        ui.painter_at(l).hline(l.x_range(), sisa.top(), Stroke::new(1.0, tema::garis()));
        if sisa.height() < 60.0 {
            return None;
        }
        match k.taksir.tahap {
            KOMPOSIT => {
                let s = self.kepala_gs(ui, sisa);
                self.kisi_grafik(ui, s, &[Grafik::Sebaran, Grafik::Peluang]);
            }
            VARIOGRAM => {
                let s = self.kepala_gs(ui, sisa);
                self.kisi_grafik(ui, s, &[Grafik::Bidang, Grafik::Lubang, Grafik::Kipas]);
            }
            VALIDASI => k.ui_validasi(ui, sisa),
            LAPORAN => k.ui_laporan(ui, sisa),
            _ => return Some(sisa),
        }
        None
    }
}
impl Kerja {
    fn ui_status(&mut self, ui: &mut egui::Ui, tinggi: f32) {
        let l: Vec<Domain> = estimasi::mandiri(&self.model.gm).cloned().collect();
        if l.is_empty() {
            ui.horizontal(|ui| {
                ui.label(tema::redup("Belum ada domain."));
                if ui.button(tr("Buat domain")).clicked() {
                    self.buka_tahap(1);
                }
            });
            return;
        }
        let aktif = self.domain_utama().map(|d| d.id.clone());
        let mut buka = None;
        egui::ScrollArea::both().id_salt("status").max_height(tinggi).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("status-domain").num_columns(1 + KOLOM.len()).striped(true).spacing([16.0, 2.0]).show(ui, |ui| {
                ui.label(tema::redup("Domain").size(11.5));
                KOLOM.iter().for_each(|k| drop(ui.label(tema::redup(k.0).size(11.5))));
                ui.end_row();
                for d in &l {
                    let on = aktif.as_ref() == Some(&d.id);
                    ui.horizontal(|ui| {
                        kotak_warna(ui, &d.warna);
                        if ui.selectable_label(on, tema::tebal(&d.nama)).clicked() {
                            buka = Some((d.id.clone(), None));
                        }
                    });
                    for ((_, t), s) in KOLOM.iter().zip(status(self, d)) {
                        let r = match s {
                            Some(s) => egui::RichText::new(tr(s)).size(12.0),
                            None => egui::RichText::new(tr("belum")).size(12.0).color(tema::kuning()),
                        };
                        if ui.add(egui::Button::new(tr(r)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).wrap_mode(egui::TextWrapMode::Extend)).clicked() {
                            buka = Some((d.id.clone(), Some(*t)));
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if let Some((id, t)) = buka {
            self.model.gm.aktif = Some(id);
            if let Some(t) = t {
                self.buka_tahap(t);
            }
        }
    }
    fn ui_validasi(&mut self, ui: &mut egui::Ui, l: Rect) {
        let v: Vec<(String, &Validasi)> = self.model.gm.dom.iter().filter_map(|d| Some((d.nama.clone(), self.taksir.validasi.get(&d.id).filter(|v| !v.swath.is_empty())?))).collect();
        if v.is_empty() {
            return kosong(ui, l, "Belum ada hasil untuk divalidasi. Jalankan estimasi dulu.");
        }
        let kolom = if l.width() >= 620.0 && v.len() > 1 { 2 } else { 1 };
        let n = v.len().div_ceil(kolom);
        let t = (l.height() / n as f32).max(250.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(l), |ui| {
            egui::ScrollArea::vertical().id_salt("validasi").auto_shrink(false).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(l.width(), t * n as f32), Sense::hover());
                let w = r.width() / kolom as f32;
                for (q, (nama, v)) in v.iter().enumerate() {
                    swath(ui, Rect::from_min_size(r.min + vec2(w * (q % kolom) as f32, t * (q / kolom) as f32), vec2(w, t)), nama, v);
                }
            });
        });
    }
    /// Riwayat run, terbaru di atas.
    fn ui_laporan(&mut self, ui: &mut egui::Ui, l: Rect) {
        let Some(t) = self.taksir.toko.clone().filter(|t| !t.run.is_empty()) else { return kosong(ui, l, "Belum ada run. Jalankan estimasi dulu.") };
        ui.scope_builder(egui::UiBuilder::new().max_rect(l.shrink(12.0)), |ui| {
            ui.label(tema::tebal("Riwayat run"));
            egui::ScrollArea::both().id_salt("laporan").auto_shrink(false).show(ui, |ui| {
                egui::Grid::new("riwayat").num_columns(10).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for t in ["Run", "Tanggal (UTC)", "Domain", "Unsur", "Cakupan", "Terestimasi", "Tanpa sampel cukup", "Blok tambahan", "Rata-rata estimasi", "Rata-rata komposit", "Tonase", "Sumber parameter"] {
                        ui.label(tema::redup(t).size(11.5));
                    }
                    ui.end_row();
                    for r in t.run.iter().rev() {
                        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
                        let n = |k: &str| a(r[k].as_f64().unwrap_or(0.0), 0);
                        let v = |k: &str, d: usize| r["v"][k].as_f64().map_or("-".into(), |v| a(v, d));
                        let cakupan = if r["first"] == true { "run pertama".into() } else if r["force"] == true { "semua blok".into() } else { format!("{} lubang berubah", n("nHole")) };
                        for t in [r["id"].to_string(), s("date"), s("dom"), s("el"), cakupan, n("nEst"), n("nFail"), n("nAddC"), v("mean", 3), v("comp", 3), format!("{} t", v("ton", 0)), s("par")] {
                            ui.add(egui::Label::new(egui::RichText::new(tr(t)).size(12.0)).extend());
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
}

/// Tonase (batang) dan kadar (garis) per cut-off, berdampingan karena satuannya berbeda. `kelas`: bertumpuk per kelas keyakinan.
pub fn grade_tonase(ui: &mut egui::Ui, h: &Hasil, kelas: bool) {
    let k = h.atribut.iter().position(|a| *a == h.kadar).unwrap_or(0);
    let nilai = |t: &reporting::Isi| [t.ton / 1000.0, if t.s.is_empty() { f64::NAN } else { t.kadar(k) }];
    // waste bukan sumber daya, jadi tidak ikut
    let deret: Vec<(&str, Color32, Vec<[f64; 2]>)> = if kelas {
        let isi = |n: &str| h.baris.iter().map(|g| g.get(&reporting::Grup::Kat(n.into())).map_or([0.0, f64::NAN], nilai)).collect::<Vec<_>>();
        dh_core::kelas::NAMA.into_iter().zip([HIJAU, BIRU, JINGGA, tema::abu()]).map(|(n, w)| (n, w, isi(n))).filter(|d| d.2.iter().any(|q| q[0] > 0.0)).collect()
    } else {
        vec![("", BIRU, h.baris.iter().map(|g| nilai(&reporting::total(g))).collect())]
    };
    let n = h.baris.len();
    let dua = ui.available_width() >= 620.0;
    let w = if dua { ui.available_width() / 2.0 } else { ui.available_width() };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if dua { 230.0 } else { 460.0 }), Sense::hover());
    let u = h.satuan.get(k).map_or("", String::as_str);
    for (i, judul) in [(0, "Tonase (kt)".to_string()), (1, format!("Kadar {} ({u})", h.kadar))] {
        let l = Rect::from_min_size(r.min + if dua { vec2(w * i as f32, 0.0) } else { vec2(0.0, 230.0 * i as f32) }, vec2(w, 230.0));
        let hy = if i == 0 { (0..n).map(|j| deret.iter().map(|d| d.2[j][0]).sum()).fold(0.0, f64::max) } else { deret.iter().flat_map(|d| &d.2).map(|q| q[1]).filter(|v| v.is_finite()).fold(0.0, f64::max) } * 1.1;
        let kunci: Vec<_> = deret.iter().filter(|_| kelas).map(|d| (d.1, if i == 0 { Tanda::Titik } else { Tanda::Garis }, d.0)).collect();
        let b = bingkai(ui, l, &judul, &kunci, [-0.5, n as f64 - 0.5], [0.0, hy.max(1e-6)]);
        let b = Bidang { r: Rect::from_min_max(b.r.min - vec2(0.0, if kelas { 0.0 } else { 14.0 }), b.r.max), ..b };
        let g = langkah((b.y[1] - b.y[0]) / (b.r.height() as f64 / 44.0).max(1.0));
        for v in crate::pandang::tanda(b.y[0], b.y[1], g) {
            let y = b.di(0.0, v).y;
            b.p.hline(b.r.x_range(), y, Stroke::new(1.0, tema::kisi()));
            b.tulis(pos2(b.r.left() - 6.0, y), Align2::RIGHT_CENTER, sumbu(v, g));
        }
        let kolom = b.r.width() / n as f32;
        let tiap = (42.0 / kolom).ceil().max(1.0) as usize;
        let cut = |j: usize| dh_core::js::angka(h.cut[j]).replace('.', ",");
        (0..n).step_by(tiap).for_each(|j| b.tulis(pos2(b.di(j as f64, 0.0).x, b.r.bottom() + 4.0), Align2::CENTER_TOP, format!("≥ {}", cut(j))));
        let mut t = vec![];
        let mut dasar = vec![0.0; n];
        for (e, (nama, warna, d)) in deret.iter().enumerate() {
            let warna = if i == 1 && !kelas { JINGGA } else { *warna };
            let awal = if kelas { format!("{nama}, ") } else { String::new() };
            if i == 1 {
                for r in (0..n).collect::<Vec<_>>().split(|&j| !d[j][1].is_finite()) {
                    b.garis(r.iter().map(|&j| (j as f64, d[j][1])), Stroke::new(2.0, warna));
                }
            }
            for (j, q) in d.iter().enumerate().filter(|(_, q)| q[i].is_finite()) {
                if i == 0 {
                    let (p, bawah) = (b.di(j as f64, dasar[j] + q[0]), b.di(j as f64, dasar[j]).y);
                    dasar[j] += q[0];
                    if q[0] <= 0.0 && kelas {
                        continue;
                    }
                    let s = (kolom * 0.6).min(44.0) / 2.0;
                    let ujung = if deret[e + 1..].iter().all(|d| d.2[j][0] <= 0.0) { 4 } else { 0 };
                    // sela antar tumpukan
                    let sela = if dasar[j] > q[0] && bawah - p.y > 4.0 { 2.0 } else { 0.0 };
                    b.p.rect_filled(Rect::from_min_max(pos2(p.x - s, p.y), pos2(p.x + s, bawah - sela)), egui::CornerRadius { nw: ujung, ne: ujung, sw: 0, se: 0 }, warna);
                    t.push((p, format!("{awal}≥ {}: {} kt", cut(j), a(q[0], 1))));
                } else {
                    let p = b.di(j as f64, q[1]);
                    b.p.circle(p, 4.0, warna, Stroke::new(1.5, tema::dasar()));
                    t.push((p, format!("{awal}≥ {}: {} {u}", cut(j), a(q[1], 3))));
                }
            }
        }
        b.p.hline(b.r.x_range(), b.r.bottom(), Stroke::new(1.0, tema::garis()));
        b.tulis(pos2(b.r.center().x, b.r.bottom() + 18.0), Align2::CENTER_TOP, format!("Cut-off {}", h.kadar));
        sorot(ui, l, &format!("{judul}{kelas}"), &b, &t);
    }
}
