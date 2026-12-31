//! Grafik sederhana dengan painter egui.
use crate::tema;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};

pub struct Garis<'a> {
    pub nama: &'a str,
    pub warna: Color32,
    pub putus: bool,
    pub titik: Vec<[f64; 2]>,
}

/// Langkah bulat (1, 2, 5) supaya ada sekitar `n` tanda.
pub fn langkah(rentang: f64, n: f64) -> f64 {
    let k = 10f64.powf((rentang / n).log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * k).find(|s| rentang / s <= n).unwrap_or(10.0 * k)
}
/// Desimal secukupnya untuk tanda sumbu berjarak `s`.
fn desimal(s: f64) -> usize {
    (-s.log10().floor()).max(0.0) as usize
}
pub fn angka(v: f64) -> String {
    let a = v.abs();
    let d = if a >= 100.0 || a == 0.0 { 0 } else if a >= 10.0 { 1 } else if a >= 1.0 { 2 } else { 3 };
    ribuan(v, d)
}
/// 1.234,5
pub fn ribuan(v: f64, d: usize) -> String {
    if !v.is_finite() {
        return "-".into();
    }
    let t = format!("{:.d$}", v.abs());
    let (a, b) = t.split_once('.').unwrap_or((&t, ""));
    let negatif = v < 0.0 && t.chars().any(|c| ('1'..='9').contains(&c));
    let depan = nw_core::js::ribuan(a.parse().unwrap_or(0));
    format!("{}{depan}{}{b}", if negatif { "-" } else { "" }, if b.is_empty() { "" } else { "," })
}

/// Grafik garis dari sumbu y = 0; menunjuk grafik memperlihatkan nilai di titik terdekat. `pita` = dua garis yang daerah di antaranya diisi.
pub fn garis(ui: &mut egui::Ui, tinggi: f32, judul_x: &str, judul_y: &str, l: &[Garis], tegak: Option<(f64, &str)>, pita: Option<(usize, usize)>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), tinggi), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, tema::panel());
    let kecil = FontId::proportional(11.0);
    let g = Rect::from_min_max(r.min + vec2(58.0, 26.0), r.max - vec2(18.0, 42.0));
    let semua = || l.iter().flat_map(|l| &l.titik).filter(|t| t[0].is_finite() && t[1].is_finite());
    let xs = semua().fold((f64::INFINITY, f64::NEG_INFINITY), |a, t| (a.0.min(t[0]), a.1.max(t[0])));
    let ym = semua().map(|t| t[1]).fold(0.0, f64::max) * 1.06;
    p.text(r.min + vec2(10.0, 7.0), Align2::LEFT_TOP, judul_y, kecil.clone(), tema::redup());
    p.text(pos2(g.center().x, r.bottom() - 5.0), Align2::CENTER_BOTTOM, judul_x, kecil.clone(), tema::redup());
    if !(xs.1 > xs.0 && ym > 0.0) {
        return;
    }
    let ke = |t: [f64; 2]| -> Pos2 { pos2(g.left() + ((t[0] - xs.0) / (xs.1 - xs.0)) as f32 * g.width(), g.bottom() - (t[1] / ym) as f32 * g.height()) };
    let s = langkah(ym, (g.height() / 32.0).max(2.0) as f64);
    for i in 0..=(ym / s) as usize {
        let y = ke([xs.0, i as f64 * s]).y;
        p.hline(g.x_range(), y, Stroke::new(1.0, tema::bd()));
        p.text(pos2(g.left() - 6.0, y), Align2::RIGHT_CENTER, ribuan(i as f64 * s, desimal(s)), kecil.clone(), tema::redup());
    }
    let s = langkah(xs.1 - xs.0, (g.width() / 60.0).max(2.0) as f64);
    for i in (xs.0 / s).ceil() as i64..=(xs.1 / s).floor() as i64 {
        let x = ke([i as f64 * s, 0.0]).x;
        p.vline(x, egui::Rangef::new(g.bottom(), g.bottom() + 4.0), Stroke::new(1.0, tema::garis()));
        p.text(pos2(x, g.bottom() + 6.0), Align2::CENTER_TOP, ribuan(i as f64 * s, desimal(s)), kecil.clone(), tema::redup());
    }
    if let Some((x, t)) = tegak.filter(|t| t.0 >= xs.0 && t.0 <= xs.1) {
        let x = ke([x, 0.0]).x;
        p.extend(egui::Shape::dashed_line(&[pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.0, tema::redup()), 4.0, 4.0));
        p.text(pos2(x + 4.0, g.top()), Align2::LEFT_TOP, t, kecil.clone(), tema::redup());
    }
    if let Some((a, b)) = pita {
        let (a, b) = (&l[a], &l[b]);
        let t: Vec<[Pos2; 2]> = a.titik.iter().zip(&b.titik).filter(|(a, b)| a[1].is_finite() && b[1].is_finite()).map(|(a, b)| [ke(*a), ke(*b)]).collect();
        for s in t.windows(2) {
            p.add(egui::Shape::convex_polygon(vec![s[0][0], s[1][0], s[1][1], s[0][1]], a.warna.gamma_multiply(0.18), Stroke::NONE));
        }
    }
    for l in l {
        let t: Vec<Pos2> = l.titik.iter().filter(|t| t[1].is_finite()).map(|t| ke(*t)).collect();
        let st = Stroke::new(2.0, l.warna);
        if l.putus { p.extend(egui::Shape::dashed_line(&t, st, 6.0, 4.0)) } else { p.add(egui::Shape::line(t, st)); }
    }
    let mut x = r.right() - 12.0;
    for l in l.iter().rev() {
        let t = p.text(pos2(x, r.top() + 7.0), Align2::RIGHT_TOP, l.nama, kecil.clone(), tema::tx());
        let (a, b, st) = (pos2(t.left() - 21.0, t.center().y), pos2(t.left() - 5.0, t.center().y), Stroke::new(3.0, l.warna));
        if l.putus { p.extend(egui::Shape::dashed_line(&[a, b], st, 4.0, 2.0)) } else { p.line_segment([a, b], st); }
        x = t.left() - 32.0;
    }
    let Some(k) = resp.hover_pos().filter(|k| g.expand(6.0).contains(*k)) else { return };
    let Some(d) = l.first().and_then(|l| l.titik.iter().min_by(|a, b| (ke(**a).x - k.x).abs().total_cmp(&(ke(**b).x - k.x).abs()))) else { return };
    p.vline(ke(*d).x, g.y_range(), Stroke::new(1.0, tema::garis()));
    resp.on_hover_ui_at_pointer(|ui| {
        ui.label(tema::tebal(format!("{judul_x} {}", angka(d[0]))));
        for l in l {
            if let Some(t) = l.titik.iter().find(|t| t[0] == d[0]) {
                ui.horizontal(|ui| {
                    ui.colored_label(l.warna, "■");
                    ui.label(format!("{}: {}", l.nama, angka(t[1])));
                });
            }
        }
    });
}

pub struct Seri<'a> {
    pub nama: &'a str,
    pub warna: Color32,
    /// false = titik saja
    pub garis: bool,
    pub putus: bool,
    pub titik: Vec<[f64; 2]>,
}
/// Tanda sumbu: otomatis (langkah bulat) atau daftar (nilai, tulisan).
pub enum Tanda {
    Otomatis,
    Daftar(Vec<(f64, String)>),
}
/// Grafik titik dan garis dengan sumbu bebas. `dari_nol` memaksa sumbu y mulai dari nol. `datar` dan `tegak` = garis acuan.
#[allow(clippy::too_many_arguments)]
pub fn sebar(ui: &mut egui::Ui, tinggi: f32, judul_x: &str, judul_y: &str, l: &[Seri], dari_nol: bool, datar: Option<(f64, &str)>, tegak: Option<(f64, &str)>, tx: Tanda, ty: Tanda) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), tinggi), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, tema::panel());
    let kecil = FontId::proportional(11.0);
    let g = Rect::from_min_max(r.min + vec2(58.0, 26.0), r.max - vec2(18.0, 42.0));
    p.text(r.min + vec2(10.0, 7.0), Align2::LEFT_TOP, judul_y, kecil.clone(), tema::redup());
    p.text(pos2(g.center().x, r.bottom() - 5.0), Align2::CENTER_BOTTOM, judul_x, kecil.clone(), tema::redup());
    let semua = || l.iter().flat_map(|l| &l.titik).filter(|t| t[0].is_finite() && t[1].is_finite());
    let rentang = |k: usize, lain: Option<f64>| semua().map(|t| t[k]).chain(lain).fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(v), a.1.max(v)));
    let (xs, mut ys) = (rentang(0, tegak.map(|t| t.0)), rentang(1, datar.map(|t| t.0)));
    if dari_nol {
        ys.0 = 0.0;
    }
    if !(xs.1 > xs.0 && ys.1 > ys.0) {
        return;
    }
    let ys = (ys.0 - if dari_nol { 0.0 } else { 0.04 * (ys.1 - ys.0) }, ys.1 + 0.06 * (ys.1 - ys.0));
    let ke = |t: [f64; 2]| -> Pos2 { pos2(g.left() + ((t[0] - xs.0) / (xs.1 - xs.0)) as f32 * g.width(), g.bottom() - ((t[1] - ys.0) / (ys.1 - ys.0)) as f32 * g.height()) };
    let daftar = |t: Tanda, a: (f64, f64), n: f64| match t {
        Tanda::Daftar(d) => d.into_iter().filter(|d| d.0 >= a.0 && d.0 <= a.1).collect(),
        Tanda::Otomatis => {
            let s = langkah(a.1 - a.0, n);
            ((a.0 / s).ceil() as i64..=(a.1 / s).floor() as i64).map(|i| (i as f64 * s, ribuan(i as f64 * s, desimal(s)))).collect::<Vec<_>>()
        }
    };
    for (v, t) in daftar(ty, ys, (g.height() / 32.0).max(2.0) as f64) {
        let y = ke([xs.0, v]).y;
        p.hline(g.x_range(), y, Stroke::new(1.0, tema::bd()));
        p.text(pos2(g.left() - 6.0, y), Align2::RIGHT_CENTER, t, kecil.clone(), tema::redup());
    }
    for (v, t) in daftar(tx, xs, (g.width() / 60.0).max(2.0) as f64) {
        let x = ke([v, ys.0]).x;
        p.vline(x, egui::Rangef::new(g.bottom(), g.bottom() + 4.0), Stroke::new(1.0, tema::garis()));
        p.text(pos2(x, g.bottom() + 6.0), Align2::CENTER_TOP, t, kecil.clone(), tema::redup());
    }
    if let Some((y, t)) = datar {
        let y = ke([xs.0, y]).y;
        p.extend(egui::Shape::dashed_line(&[pos2(g.left(), y), pos2(g.right(), y)], Stroke::new(1.0, tema::redup()), 4.0, 4.0));
        p.text(pos2(g.right() - 2.0, y - 2.0), Align2::RIGHT_BOTTOM, t, kecil.clone(), tema::redup());
    }
    if let Some((x, t)) = tegak {
        let x = ke([x, ys.0]).x;
        p.extend(egui::Shape::dashed_line(&[pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.0, tema::redup()), 4.0, 4.0));
        p.text(pos2(x + 4.0, g.top()), Align2::LEFT_TOP, t, kecil.clone(), tema::redup());
    }
    for l in l {
        let t: Vec<Pos2> = l.titik.iter().filter(|t| t[0].is_finite() && t[1].is_finite()).map(|t| ke(*t)).collect();
        if l.garis {
            let st = Stroke::new(2.0, l.warna);
            if l.putus { p.extend(egui::Shape::dashed_line(&t, st, 6.0, 4.0)) } else { p.add(egui::Shape::line(t, st)); }
        } else {
            t.iter().for_each(|t| { p.circle_filled(*t, 3.0, l.warna); });
        }
    }
    let mut x = r.right() - 12.0;
    for l in l.iter().rev().filter(|l| !l.nama.is_empty()) {
        let t = p.text(pos2(x, r.top() + 7.0), Align2::RIGHT_TOP, l.nama, kecil.clone(), tema::tx());
        p.circle_filled(pos2(t.left() - 9.0, t.center().y), 3.5, l.warna);
        x = t.left() - 24.0;
    }
}

/// Histogram dengan batang sama lebar; `kelas` = (batas bawah, batas atas, jumlah). `tegak` = nilai yang ditandai (mis. top-cut).
pub fn histogram(ui: &mut egui::Ui, tinggi: f32, judul_x: &str, judul_y: &str, kelas: &[(f64, f64, usize)], log: bool, tegak: Option<f64>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), tinggi), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, tema::panel());
    let kecil = FontId::proportional(11.0);
    let g = Rect::from_min_max(r.min + vec2(58.0, 26.0), r.max - vec2(18.0, 42.0));
    p.text(r.min + vec2(10.0, 7.0), Align2::LEFT_TOP, judul_y, kecil.clone(), tema::redup());
    p.text(pos2(g.center().x, r.bottom() - 5.0), Align2::CENTER_BOTTOM, judul_x, kecil.clone(), tema::redup());
    let maks = kelas.iter().map(|k| k.2).max().unwrap_or(0) as f64;
    if maks <= 0.0 {
        return;
    }
    let s = langkah(maks, (g.height() / 32.0).max(2.0) as f64).max(1.0);
    for i in 0..=(maks / s) as usize {
        let y = g.bottom() - (i as f64 * s / (maks * 1.06)) as f32 * g.height();
        p.hline(g.x_range(), y, Stroke::new(1.0, tema::bd()));
        p.text(pos2(g.left() - 6.0, y), Align2::RIGHT_CENTER, ribuan(i as f64 * s, 0), kecil.clone(), tema::redup());
    }
    let w = g.width() / kelas.len() as f32;
    let tiap = (kelas.len() as f32 / (g.width() / 70.0).max(1.0)).ceil().max(1.0) as usize;
    for (i, k) in kelas.iter().enumerate() {
        let x = g.left() + i as f32 * w;
        let t = (k.2 as f64 / (maks * 1.06)) as f32 * g.height();
        p.rect_filled(Rect::from_min_max(pos2(x + 1.0, g.bottom() - t), pos2(x + w - 1.0, g.bottom())), 0.0, tema::pri());
        if i % tiap == 0 {
            p.vline(x, egui::Rangef::new(g.bottom(), g.bottom() + 4.0), Stroke::new(1.0, tema::garis()));
            p.text(pos2(x, g.bottom() + 6.0), Align2::CENTER_TOP, angka(k.0), kecil.clone(), tema::redup());
        }
    }
    let (a, b) = (kelas[0].0, kelas[kelas.len() - 1].1);
    let f = |v: f64| if log { v.max(1e-300).log10() } else { v };
    if let Some(c) = tegak.filter(|c| *c >= a && *c <= b && b > a) {
        let x = g.left() + ((f(c) - f(a)) / (f(b) - f(a))) as f32 * g.width();
        p.extend(egui::Shape::dashed_line(&[pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.5, tema::awas()), 4.0, 4.0));
        p.text(pos2(x + 4.0, g.top()), Align2::LEFT_TOP, "top-cut", kecil, tema::awas());
    }
}

/// Box plot mendatar: satu baris per kelompok, kotak P25 – P75, ujung P2,5 – P97,5, garis median, titik rata-rata.
pub fn kotak(ui: &mut egui::Ui, judul_x: &str, l: &[(&str, Color32, &nw_core::statistik::Stat)], log: bool) {
    const BARIS: f32 = 26.0;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), 58.0 + BARIS * l.len() as f32), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, tema::panel());
    let kecil = FontId::proportional(11.0);
    let g = Rect::from_min_max(r.min + vec2(132.0, 12.0), r.max - vec2(24.0, 42.0));
    p.text(pos2(g.center().x, r.bottom() - 5.0), Align2::CENTER_BOTTOM, judul_x, kecil.clone(), tema::redup());
    // skala log butuh nilai positif; batas bawahnya nilai positif terkecil yang digambar
    let isi = || l.iter().flat_map(|x| x.2.p.into_iter().chain([x.2.rata])).filter(|v| v.is_finite() && (!log || *v > 0.0));
    let f = |v: f64| if log { v.log10() } else { v };
    let (a, b) = isi().fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(f(v)), a.1.max(f(v))));
    if !(a <= b) {
        return;
    }
    let (a, b) = if b > a { (a, b) } else { (a - 0.5, b + 0.5) };
    let x = |v: f64| if log && v <= 0.0 { g.left() } else { g.left() + ((f(v) - a) / (b - a)) as f32 * g.width() };
    let tanda: Vec<f64> = if log {
        let semua: Vec<f64> = (-6..=6).flat_map(|k| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(k))).filter(|v| f(*v) >= a && f(*v) <= b).collect();
        if semua.len() > 9 { semua.into_iter().step_by(3).collect() } else { semua }
    } else {
        let s = langkah(b - a, (g.width() / 60.0).max(2.0) as f64);
        ((a / s).ceil() as i64..=(b / s).floor() as i64).map(|i| i as f64 * s).collect()
    };
    for v in tanda {
        p.vline(x(v), g.y_range(), Stroke::new(1.0, tema::bd()));
        p.text(pos2(x(v), g.bottom() + 6.0), Align2::CENTER_TOP, angka(v), kecil.clone(), tema::redup());
    }
    for (i, (n, w, s)) in l.iter().enumerate() {
        let y = g.top() + BARIS * (i as f32 + 0.5);
        let mut t = egui::text::LayoutJob::simple_singleline(n.to_string(), kecil.clone(), tema::tx());
        t.wrap = egui::text::TextWrapping::truncate_at_width(114.0);
        let t = p.layout_job(t);
        p.galley(pos2(g.left() - 8.0 - t.size().x, y - t.size().y / 2.0), t, tema::tx());
        p.hline(x(s.p[0])..=x(s.p[4]), y, Stroke::new(1.5, *w));
        [s.p[0], s.p[4]].iter().for_each(|v| { p.vline(x(*v), y - 4.0..=y + 4.0, Stroke::new(1.5, *w)); });
        let k = Rect::from_x_y_ranges(x(s.p[1])..=x(s.p[3]).max(x(s.p[1]) + 1.0), y - 8.0..=y + 8.0);
        p.rect_filled(k, 2.0, tema::panel());
        p.rect(k, 2.0, w.gamma_multiply(0.35), Stroke::new(1.0, *w), egui::StrokeKind::Inside);
        p.vline(x(s.p[2]), k.y_range(), Stroke::new(2.0, tema::tx()));
        p.circle(pos2(x(s.rata), y), 3.5, tema::tx(), Stroke::new(1.0, tema::panel()));
    }
}

/// Satu batang nisbah varians dengan target dan daerah toleransinya.
pub fn batang(ui: &mut egui::Ui, lebar: f32, nilai: f64, target: f64, tol: f64, maks: f64, warna: Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(lebar, 20.0), Sense::hover());
    let p = ui.painter_at(r);
    let x = |v: f64| r.left() + (v / maks).clamp(0.0, 1.0) as f32 * r.width();
    p.rect_filled(r.shrink2(vec2(0.0, 2.0)), 2.0, tema::kotak());
    p.rect_filled(Rect::from_x_y_ranges(x(target * (1.0 - tol))..=x(target * (1.0 + tol)), r.shrink2(vec2(0.0, 2.0)).y_range()), 0.0, tema::sorot());
    if nilai.is_finite() {
        p.rect_filled(Rect::from_x_y_ranges(r.left()..=x(nilai), r.shrink2(vec2(0.0, 6.0)).y_range()), 2.0, warna);
    }
    p.vline(x(target), r.y_range(), Stroke::new(2.0, tema::tx()));
    resp.on_hover_text(format!("Nisbah varians {}, target f {}", angka(nilai), angka(target)));
}

/// Kadar ilustrasi di sel (i, j): urat yang sama, makin ke kanan makin halus (`t` 0..1).
fn kadar_vein(i: i32, j: i32, t: f64) -> f64 {
    let acak = |i: i32, j: i32| {
        let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77);
        (0..3).for_each(|_| h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D));
        (h ^ (h >> 16)) as f64 / u32::MAX as f64 * 2.0 - 1.0
    };
    let s = 0.35 + 2.8 * t * t;
    let (mut a, mut b) = (0.0, 0.0);
    for di in -6..=6 {
        for dj in -4..=4 {
            let w = (-((di * di) as f64 / 2.0 + (dj * dj) as f64) / (2.0 * s * s)).exp();
            a += w * acak(i + di, j + dj);
            b += w;
        }
    }
    // ore shoot menunjam, ikut pudar bila terlalu halus
    let shoot = ((i as f64 - 1.4 * j as f64) * 0.24).sin();
    (0.3 + 0.75 * (1.0 - 0.9 * t) * shoot + 1.9 * a / b).exp()
}
/// Penampang memanjang satu urat: terlalu beragam, sesuai, terlalu halus. Ilustrasi, bukan data.
pub fn vein(ui: &mut egui::Ui, lebar: f32) {
    const BARIS: i32 = 13;
    let kolom = if lebar < 600.0 { 48 } else { 96 };
    let sel = lebar / kolom as f32;
    let (r, resp) = ui.allocate_exact_size(vec2(lebar, sel * BARIS as f32 + 50.0), Sense::hover());
    let p = ui.painter_at(r);
    for i in 0..kolom {
        let t = i as f64 / (kolom - 1) as f64;
        // tepi urat bergelombang, menipis di kedua ujung
        let tebal = 6.6 * (std::f64::consts::PI * (0.08 + 0.84 * t)).sin().powf(0.45) + 0.5 * (t * 23.0).sin();
        let tengah = 6.0 + 0.7 * (t * 9.0).sin();
        for j in 0..BARIS {
            if (j as f64 - tengah).abs() <= tebal {
                let k = Rect::from_min_size(r.min + vec2(i as f32 * sel, j as f32 * sel), vec2(sel - 1.0, sel - 1.0));
                p.rect_filled(k, 0.0, crate::app::warna_kadar(kadar_vein(i, j, t)));
            }
        }
    }
    let y = r.top() + sel * BARIS as f32 + 10.0;
    let kecil = lebar < 600.0;
    for (x, a, warna, n, ket) in [
        (r.left(), Align2::LEFT_TOP, tema::merah(), "Terlalu beragam", "seperti nearest neighbour"),
        (r.center().x, Align2::CENTER_TOP, tema::oke(), "Sesuai", "varians pada ukuran SMU"),
        (r.right(), Align2::RIGHT_TOP, tema::awas(), "Terlalu halus", "komposit terlalu banyak"),
    ] {
        p.text(pos2(x, y), a, n, FontId::new(if kecil { 13.0 } else { 15.0 }, egui::FontFamily::Name(tema::TEBAL.into())), warna);
        if !kecil {
            p.text(pos2(x, y + 20.0), a, ket, FontId::proportional(12.0), tema::redup());
        }
    }
    resp.on_hover_text("Ilustrasi: urat yang sama dengan tiga tingkat kehalusan");
}

#[cfg(test)]
mod uji {
    /// Ilustrasi layar mulai harus benar arahnya: ragam kadar turun dari kiri ke kanan.
    #[test]
    fn vein_makin_halus() {
        let v = |t: f64| nw_core::dukungan::rata_var((0..60).flat_map(|i| (0..13).map(move |j| (super::kadar_vein(i, j, t).ln(), 1.0)))).1;
        assert!(v(0.0) > 1.5 * v(0.5) && v(0.5) > 1.2 * v(1.0), "{} {} {}", v(0.0), v(0.5), v(1.0));
    }
    #[test]
    fn format_angka() {
        assert_eq!(super::ribuan(1234567.891, 1), "1.234.567,9");
        assert_eq!(super::ribuan(-0.04, 1), "0,0");
        assert_eq!(super::ribuan(-12.5, 1), "-12,5");
        assert_eq!(super::angka(f64::NAN), "-");
        assert_eq!(super::langkah(5.0, 6.0), 1.0);
        assert_eq!([0.05, 0.5, 1.0, 20.0].map(super::desimal), [2, 1, 0, 0]);
        assert_eq!(super::langkah(730.0, 5.0), 200.0);
    }
}
