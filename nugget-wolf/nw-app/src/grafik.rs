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
fn langkah(rentang: f64, n: f64) -> f64 {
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

/// Grafik garis dari sumbu y = 0; menunjuk grafik memperlihatkan nilai di titik terdekat.
pub fn garis(ui: &mut egui::Ui, tinggi: f32, judul_x: &str, judul_y: &str, l: &[Garis], tegak: Option<(f64, &str)>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), tinggi), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, tema::PANEL);
    let kecil = FontId::proportional(11.0);
    let g = Rect::from_min_max(r.min + vec2(58.0, 26.0), r.max - vec2(18.0, 42.0));
    let semua = || l.iter().flat_map(|l| &l.titik).filter(|t| t[0].is_finite() && t[1].is_finite());
    let xs = semua().fold((f64::INFINITY, f64::NEG_INFINITY), |a, t| (a.0.min(t[0]), a.1.max(t[0])));
    let ym = semua().map(|t| t[1]).fold(0.0, f64::max) * 1.06;
    p.text(r.min + vec2(10.0, 7.0), Align2::LEFT_TOP, judul_y, kecil.clone(), tema::REDUP);
    p.text(pos2(g.center().x, r.bottom() - 5.0), Align2::CENTER_BOTTOM, judul_x, kecil.clone(), tema::REDUP);
    if !(xs.1 > xs.0 && ym > 0.0) {
        return;
    }
    let ke = |t: [f64; 2]| -> Pos2 { pos2(g.left() + ((t[0] - xs.0) / (xs.1 - xs.0)) as f32 * g.width(), g.bottom() - (t[1] / ym) as f32 * g.height()) };
    let s = langkah(ym, (g.height() / 32.0).max(2.0) as f64);
    for i in 0..=(ym / s) as usize {
        let y = ke([xs.0, i as f64 * s]).y;
        p.hline(g.x_range(), y, Stroke::new(1.0, tema::BD));
        p.text(pos2(g.left() - 6.0, y), Align2::RIGHT_CENTER, ribuan(i as f64 * s, desimal(s)), kecil.clone(), tema::REDUP);
    }
    let s = langkah(xs.1 - xs.0, (g.width() / 60.0).max(2.0) as f64);
    for i in (xs.0 / s).ceil() as i64..=(xs.1 / s).floor() as i64 {
        let x = ke([i as f64 * s, 0.0]).x;
        p.vline(x, egui::Rangef::new(g.bottom(), g.bottom() + 4.0), Stroke::new(1.0, tema::GARIS));
        p.text(pos2(x, g.bottom() + 6.0), Align2::CENTER_TOP, ribuan(i as f64 * s, desimal(s)), kecil.clone(), tema::REDUP);
    }
    if let Some((x, t)) = tegak.filter(|t| t.0 >= xs.0 && t.0 <= xs.1) {
        let x = ke([x, 0.0]).x;
        p.extend(egui::Shape::dashed_line(&[pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.0, tema::REDUP), 4.0, 4.0));
        p.text(pos2(x + 4.0, g.top()), Align2::LEFT_TOP, t, kecil.clone(), tema::REDUP);
    }
    for l in l {
        let t: Vec<Pos2> = l.titik.iter().filter(|t| t[1].is_finite()).map(|t| ke(*t)).collect();
        let st = Stroke::new(2.0, l.warna);
        if l.putus { p.extend(egui::Shape::dashed_line(&t, st, 6.0, 4.0)) } else { p.add(egui::Shape::line(t, st)); }
    }
    let mut x = r.right() - 12.0;
    for l in l.iter().rev() {
        let t = p.text(pos2(x, r.top() + 7.0), Align2::RIGHT_TOP, l.nama, kecil.clone(), tema::TX);
        p.hline(egui::Rangef::new(t.left() - 20.0, t.left() - 5.0), t.center().y, Stroke::new(3.0, l.warna));
        x = t.left() - 32.0;
    }
    let Some(k) = resp.hover_pos().filter(|k| g.expand(6.0).contains(*k)) else { return };
    let Some(d) = l.first().and_then(|l| l.titik.iter().min_by(|a, b| (ke(**a).x - k.x).abs().total_cmp(&(ke(**b).x - k.x).abs()))) else { return };
    p.vline(ke(*d).x, g.y_range(), Stroke::new(1.0, tema::GARIS));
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

/// Satu batang nisbah varians dengan target dan daerah toleransinya.
pub fn batang(ui: &mut egui::Ui, lebar: f32, nilai: f64, target: f64, tol: f64, maks: f64, warna: Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(lebar, 20.0), Sense::hover());
    let p = ui.painter_at(r);
    let x = |v: f64| r.left() + (v / maks).clamp(0.0, 1.0) as f32 * r.width();
    p.rect_filled(r.shrink2(vec2(0.0, 2.0)), 2.0, tema::KOTAK);
    p.rect_filled(Rect::from_x_y_ranges(x(target * (1.0 - tol))..=x(target * (1.0 + tol)), r.shrink2(vec2(0.0, 2.0)).y_range()), 0.0, tema::SOROT);
    if nilai.is_finite() {
        p.rect_filled(Rect::from_x_y_ranges(r.left()..=x(nilai), r.shrink2(vec2(0.0, 6.0)).y_range()), 2.0, warna);
    }
    p.vline(x(target), r.y_range(), Stroke::new(2.0, tema::TX));
    resp.on_hover_text(format!("Nisbah varians {}, target f {}", angka(nilai), angka(target)));
}

#[cfg(test)]
mod uji {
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
