//! Warna dan huruf "GC-Ex native" dari `web-src-dh/native_dh.css` bagian B: abu arang dan biru baja, Inter + JetBrains Mono.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle};
use std::sync::Arc;

const fn h(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
pub const LATAR: Color32 = h(0x18191E);
pub const PANEL: Color32 = h(0x232429);
pub const PANEL2: Color32 = h(0x292B31);
pub const GARIS: Color32 = h(0x373A42);
pub const TX: Color32 = h(0xE6E7EA);
pub const REDUP: Color32 = h(0xA0A3AB);
/// butir yang belum bisa dipakai
pub const MATI: Color32 = h(0x74777F);
pub const AKSEN: Color32 = h(0x3F70C6);
pub const AKSEN_TX: Color32 = h(0x8FB3EE);
pub const KUNING: Color32 = h(0xF0A030);
pub const KUNING_LATAR: Color32 = h(0x43341D);
pub const MERAH: Color32 = h(0xEF7F73);
pub const ATAS: Color32 = h(0x15161B);
pub const PILIH: Color32 = h(0x2C3A51);
pub const TAB: Color32 = h(0x3A4053);
pub const LOG: Color32 = h(0x101114);
pub const EMAS: Color32 = h(0xC9A063);
pub const LANGIT: Color32 = h(0x2A2B30);
pub const DASAR: Color32 = h(0x1C1D21);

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
    ctx.set_theme(egui::Theme::Dark);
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
        *v = egui::Visuals::dark();
        v.override_text_color = Some(TX);
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = LATAR;
        v.faint_bg_color = PANEL2;
        v.window_stroke = Stroke::new(1.0, GARIS);
        v.window_corner_radius = 6.into();
        v.menu_corner_radius = 6.into();
        v.hyperlink_color = AKSEN_TX;
        v.selection.bg_fill = PILIH;
        v.selection.stroke = Stroke::new(1.0, AKSEN_TX);
        v.disabled_alpha = 0.55;
        let w = &mut v.widgets;
        for (q, isi, tepi) in [(&mut w.inactive, PANEL2, GARIS), (&mut w.hovered, h(0x32353D), h(0x4B4F59)), (&mut w.active, PILIH, AKSEN), (&mut w.open, PILIH, AKSEN)] {
            q.corner_radius = 5.into();
            q.bg_fill = isi;
            q.weak_bg_fill = isi;
            q.bg_stroke = Stroke::new(1.0, tepi);
            q.fg_stroke = Stroke::new(1.0, TX);
            q.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, GARIS);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TX);
    });
}
pub fn tebal(t: impl Into<String>) -> RichText {
    RichText::new(t).family(FontFamily::Name(TEBAL.into()))
}
pub fn redup(t: impl Into<String>) -> RichText {
    RichText::new(t).color(REDUP)
}
pub fn mono(t: impl Into<String>) -> RichText {
    RichText::new(t).monospace()
}
pub fn huruf_tebal(ukuran: f32) -> FontId {
    FontId::new(ukuran, FontFamily::Name(TEBAL.into()))
}
/// Tombol biru untuk tindakan utama.
pub fn utama(t: &str) -> egui::Button<'static> {
    egui::Button::new(tebal(t).color(Color32::WHITE)).fill(AKSEN).stroke(Stroke::NONE)
}
/// Tombol yang menyala bila `on`.
pub fn sakelar(t: &str, on: bool) -> egui::Button<'static> {
    if on { utama(t) } else { egui::Button::new(t.to_string()).fill(Color32::TRANSPARENT) }
}
/// Angka gaya Indonesia: titik ribuan, koma desimal.
pub fn angka(v: f64, desimal: usize) -> String {
    let s = format!("{:.*}", desimal, v.abs());
    let (b, d) = s.split_once('.').map_or((s.as_str(), ""), |p| p);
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
    #[test]
    fn angka_indonesia() {
        use super::angka;
        assert_eq!([angka(76069.0, 0), angka(-1234.56, 1), angka(0.5, 2), angka(-0.001, 1)], ["76.069", "−1.234,6", "0,50", "0,0"]);
    }
}
