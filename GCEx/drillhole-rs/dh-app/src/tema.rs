//! Warna dan huruf "GC-Ex native" dari `web-src-dh/native_dh.css` bagian B: abu arang dan biru baja, Inter + JetBrains Mono.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle};
use std::sync::Arc;

const fn h(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
/// Palet HTML (`palet.js`, `native_dh.css`): kunci, nama, lalu panel, kotak, garis, aksen, pilihan, teks redup, dan latar gambar mode terang.
type Palet = (&'static str, &'static str, [u32; 7]);
pub const PALET: [Palet; 11] = [
    ("native", "GC-Ex native (bawaan)", [0xF0F2F5, 0xFFFFFF, 0xCBD1DA, 0x3F70C6, 0xDCE7FA, 0x565D6B, 0xE9ECF1]),
    ("dasar", "Dasar (palet pertama Drill Hole)", [0xEEF1F5, 0xFFFFFF, 0xD9DEE5, 0x233A7E, 0xFFF4C2, 0x5B6B7C, 0xEEF2F8]),
    ("malakit", "Malakit", [0xF3F1EC, 0xFAF8F4, 0xD5D0C6, 0x1E8C6E, 0xD7EDE5, 0x5C6660, 0xEEF1EE]),
    ("oksida", "Oksida", [0xF4F1ED, 0xFBF9F6, 0xD8D1C8, 0xC4571E, 0xF5E1D3, 0x665E57, 0xF1EFEC]),
    ("kuarsa", "Kuarsa-Emas", [0xF2F2F0, 0xFAFAF8, 0xD3D3CF, 0xA88412, 0xF1E7C4, 0x5D6168, 0xEFF0F0]),
    ("azurit", "Azurit", [0xF3F4F9, 0xFAFAFD, 0xD2D5E4, 0x2F4BC4, 0xDCE2FA, 0x5A5F75, 0xEEF0F6]),
    ("garnierit", "Garnierit", [0xF4F3EB, 0xFBFAF4, 0xD6D3C2, 0x4E9A3E, 0xE0EED3, 0x5D6655, 0xF0F2EC]),
    ("garmal", "Garnierit-Malakit", [0xF4F3EC, 0xFBFAF5, 0xD4D2C3, 0x17806B, 0xD5ECE4, 0x5A645B, 0xEFF2EE]),
    ("gcex", "GC-Ex (seperti Drill Hole)", [0xEDEBE6, 0xF7F5F0, 0xD3CDC1, 0x2C3B57, 0xF0E5CF, 0x5C6672, 0xF8F6F1]),
    ("bawaan", "Keluarga GC-Ex, aksen Drill Hole", [0xECEBE6, 0xFBFAF7, 0xD3CDC1, 0x2C3B57, 0xDBE6F6, 0x5B6478, 0xF8F6F1]),
    ("hp", "Hitam-putih", [0xEEEEEE, 0xF8F8F8, 0xCFCFCF, 0x2B2B2B, 0xE1E1E1, 0x5E5E5E, 0xFAFAFA]),
];
thread_local! {
    // hanya thread jendela yang melukis: nomor palet, mode gelap
    static KINI: std::cell::Cell<(usize, bool)> = const { std::cell::Cell::new((0, true)) };
}
pub fn kini() -> (usize, bool) {
    KINI.get()
}
pub fn gelap() -> bool {
    KINI.get().1
}
/// Ganti tema dan gaya jendelanya. Palet yang tidak dikenal = bawaan.
pub fn setel(ctx: &egui::Context, palet: usize, gelap: bool) {
    KINI.set((if palet < PALET.len() { palet } else { 0 }, gelap));
    gaya(ctx);
}
fn terang(c: Color32) -> f64 {
    let f = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}
fn kontras(a: Color32, b: Color32) -> f64 {
    let (x, y) = (terang(a), terang(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// Geser `c` ke arah `ke` sampai terbaca di atas `latar`.
fn terbaca(mut c: Color32, latar: Color32, ke: Color32) -> Color32 {
    for _ in 0..30 {
        if kontras(c, latar) >= 4.6 {
            break;
        }
        c = c.lerp_to_gamma(ke, 0.08);
    }
    c
}
/// Mode gelap memakai abu arang yang sama untuk semua palet, hanya aksennya yang berganti.
fn warna(gelap_native: u32, terang_ke: impl Fn(&[u32; 7]) -> Color32) -> Color32 {
    let (i, g) = KINI.get();
    if g { h(gelap_native) } else { terang_ke(&PALET[i].2) }
}
macro_rules! warna {
    ($($(#[$m:meta])* $n:ident = $g:expr, $t:expr;)*) => {$($(#[$m])* pub fn $n() -> Color32 { warna($g, $t) })*};
}
warna! {
    /// latar jendela, kolom isian
    latar = 0x18191E, |p| h(p[1]);
    panel = 0x232429, |p| h(p[0]);
    panel2 = 0x292B31, |p| h(p[1]);
    garis = 0x373A42, |p| h(p[2]);
    tx = 0xE6E7EA, |_| h(0x1F2430);
    abu = 0xA0A3AB, |p| terbaca(h(p[5]), h(p[0]), Color32::BLACK);
    /// butir yang belum ada isinya
    mati = 0x74777F, |p| h(p[5]).lerp_to_gamma(h(p[0]), 0.35);
    kuning = 0xF0A030, |_| h(0x8A4B00);
    kuning_latar = 0x43341D, |_| h(0xFBE6C4);
    kuning_tx = 0xFFD9A0, |_| h(0x6E3D00);
    merah = 0xEF7F73, |_| h(0xB3261E);
    hijau = 0x58C082, |_| h(0x1A7340);
    /// bilah atas, status, dan kotak di atas gambar
    atas = 0x15161B, |p| h(p[1]);
    log = 0x101114, |p| h(p[1]);
    emas = 0xC9A063, |_| h(0x8A6A2C);
    langit = 0x2A2B30, |p| h(p[6]).lerp_to_gamma(h(p[2]), 0.35);
    dasar = 0x1C1D21, |p| h(p[6]);
    kisi = 0x2A2C33, |p| h(p[2]).lerp_to_gamma(h(p[6]), 0.35);
}
/// Tombol utama; teksnya putih.
pub fn aksen() -> Color32 {
    terbaca(h(PALET[KINI.get().0].2[3]), Color32::WHITE, Color32::BLACK)
}
/// Aksen sebagai teks di atas panel.
pub fn aksen_tx() -> Color32 {
    match KINI.get() {
        (0, true) => h(0x8FB3EE),
        (i, true) => terbaca(h(PALET[i].2[3]), h(0x232429), Color32::WHITE),
        (i, false) => terbaca(h(PALET[i].2[3]), h(PALET[i].2[0]), Color32::BLACK),
    }
}
/// Baris yang dipilih.
pub fn pilih() -> Color32 {
    match KINI.get() {
        (0, true) => h(0x2C3A51),
        (i, true) => h(0x232429).lerp_to_gamma(h(PALET[i].2[3]), 0.35),
        (i, false) => h(PALET[i].2[4]),
    }
}
pub fn tab() -> Color32 {
    match KINI.get() {
        (0, true) => h(0x3A4053),
        (_, true) => pilih(),
        (i, false) => h(PALET[i].2[4]).lerp_to_gamma(h(PALET[i].2[2]), 0.4),
    }
}

const TEBAL: &str = "inter-600";

pub fn pasang(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    for (n, d) in [
        ("inter-400", &include_bytes!("../fonts/Inter-400.ttf")[..]),
        (TEBAL, &include_bytes!("../fonts/Inter-600.ttf")[..]),
        ("mono-400", &include_bytes!("../fonts/JetBrainsMono-400.ttf")[..]),
        ("simbol", &include_bytes!("../fonts/DejaVuSans-simbol.ttf")[..]),
    ] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let cadangan = |awal: &str, k: &FontFamily| [awal.to_string(), "simbol".into()].into_iter().chain(f.families[k].iter().cloned()).collect::<Vec<_>>();
    let (p, b, m) = (cadangan("inter-400", &FontFamily::Proportional), cadangan(TEBAL, &FontFamily::Proportional), cadangan("mono-400", &FontFamily::Monospace));
    f.families.insert(FontFamily::Proportional, p);
    f.families.insert(FontFamily::Name(TEBAL.into()), b);
    f.families.insert(FontFamily::Monospace, m);
    ctx.set_fonts(f);
    gaya(ctx);
}
fn gaya(ctx: &egui::Context) {
    ctx.set_theme(if gelap() { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(15.0, FontFamily::Name(TEBAL.into()))),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        let v = &mut s.visuals;
        *v = if gelap() { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.override_text_color = Some(tx());
        v.panel_fill = panel();
        v.window_fill = panel();
        v.extreme_bg_color = latar();
        v.faint_bg_color = panel2();
        v.window_stroke = Stroke::new(1.0, garis());
        v.window_corner_radius = 6.into();
        v.menu_corner_radius = 6.into();
        v.hyperlink_color = aksen_tx();
        v.selection.bg_fill = pilih();
        v.selection.stroke = Stroke::new(1.0, aksen_tx());
        v.disabled_alpha = 0.55;
        let w = &mut v.widgets;
        for (q, isi, tepi) in [(&mut w.inactive, panel2(), garis()), (&mut w.hovered, if gelap() { h(0x32353D) } else { pilih() }, if gelap() { h(0x4B4F59) } else { aksen_tx() }), (&mut w.active, pilih(), aksen()), (&mut w.open, pilih(), aksen())] {
            q.corner_radius = 5.into();
            q.bg_fill = isi;
            q.weak_bg_fill = isi;
            q.bg_stroke = Stroke::new(1.0, tepi);
            q.fg_stroke = Stroke::new(1.0, tx());
            q.expansion = 0.0;
        }
        if !gelap() {
            w.inactive.bg_fill = garis(); // rel penggeser
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, garis());
        w.noninteractive.fg_stroke = Stroke::new(1.0, tx());
    });
}
pub fn tebal(t: impl Into<String>) -> RichText {
    RichText::new(crate::bahasa::teks(&t.into())).family(FontFamily::Name(TEBAL.into()))
}
pub fn redup(t: impl Into<String>) -> RichText {
    RichText::new(crate::bahasa::teks(&t.into())).color(abu())
}
pub fn mono(t: impl Into<String>) -> RichText {
    RichText::new(crate::bahasa::teks(&t.into())).monospace()
}
pub fn huruf_tebal(ukuran: f32) -> FontId {
    FontId::new(ukuran, FontFamily::Name(TEBAL.into()))
}
/// Tombol biru untuk tindakan utama.
pub fn utama(t: &str) -> egui::Button<'static> {
    egui::Button::new(tebal(t).color(Color32::WHITE)).fill(aksen()).stroke(Stroke::NONE)
}
/// Tombol yang menyala bila `on`.
pub fn sakelar(t: &str, on: bool) -> egui::Button<'static> {
    if on { utama(t) } else { egui::Button::new(crate::bahasa::teks(t)).fill(Color32::TRANSPARENT) }
}
/// Angka gaya Indonesia: titik ribuan, koma desimal.
pub fn angka(v: f64, desimal: usize) -> String {
    let s = format!("{:.*}", desimal, v.abs());
    let (b, d) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let mut o = String::new();
    for (i, c) in b.chars().enumerate() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    if !d.is_empty() {
        o = format!("{o},{d}");
    }
    if v < 0.0 && s.bytes().any(|c| (b'1'..=b'9').contains(&c)) { format!("−{o}") } else { o }
}

#[cfg(test)]
mod uji {
    /// Semua tulisan terbaca di atas panel dan kotaknya pada semua palet, terang dan gelap.
    #[test]
    fn semua_palet_terbaca() {
        use super::*;
        let ctx = egui::Context::default();
        for i in 0..PALET.len() {
            for g in [true, false] {
                setel(&ctx, i, g);
                for (n, c, latar) in [("tx", tx(), panel()), ("tx atas", tx(), atas()), ("tx pilih", tx(), pilih()), ("redup", abu(), panel()), ("aksen", aksen_tx(), panel()), ("tombol", Color32::WHITE, aksen()), ("kuning", kuning(), panel()), ("merah", merah(), panel()), ("hijau", hijau(), panel()), ("log", kuning_tx(), kuning_latar())] {
                    assert!(kontras(c, latar) >= 4.5, "{} {} {n}: {:.2}", PALET[i].0, if g { "gelap" } else { "terang" }, kontras(c, latar));
                }
            }
        }
    }
    #[test]
    fn angka_indonesia() {
        use super::angka;
        assert_eq!([angka(76069.0, 0), angka(-1234.56, 1), angka(0.5, 2), angka(-0.001, 1)], ["76.069", "−1.234,6", "0,50", "0,0"]);
    }
}
