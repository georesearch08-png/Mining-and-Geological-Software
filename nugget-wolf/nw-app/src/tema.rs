//! Tema "GC-Ex native" (abu arang, biru baja), nilai warna sama dengan Block Model dan Ore Works. Font IBM Plex.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle};
use std::sync::Arc;

const fn h(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
pub const PRI: Color32 = h(0x6E9FD9);
/// tombol utama
pub const PRI_ISI: Color32 = h(0x3F74B8);
pub const TX: Color32 = h(0xE2E2E2);
pub const REDUP: Color32 = h(0xA4A8AD);
pub const PANEL: Color32 = h(0x25262A);
pub const BILAH: Color32 = h(0x1C1D21);
pub const GARIS: Color32 = h(0x4A4A4A);
pub const BD: Color32 = h(0x3A3A3A);
pub const SOROT: Color32 = h(0x34506F);
pub const LATAR_3D: Color32 = h(0x1B1C1F);
pub const KOTAK: Color32 = h(0x1A1B1E);
pub const AWAS: Color32 = h(0xF2A65A);
pub const OKE: Color32 = h(0x7CC48F);
pub const MERAH: Color32 = h(0xE5776B);
/// warna domain, seperti wireframe di GC-Ex Drill Hole
pub const DOMAIN: [Color32; 8] = [h(0xD8568F), h(0x5B93E0), h(0x3FB08A), h(0xE5B73B), h(0x9A7BD6), h(0xE08347), h(0x4FB7C9), h(0xA9B665)];
pub const EMAS: Color32 = h(0xE3A33C);

pub const TEBAL: &str = "plex-600";

pub fn pasang(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    for (n, d) in [
        ("plex-400", &include_bytes!("../fonts/IBMPlexSans-400.ttf")[..]),
        (TEBAL, include_bytes!("../fonts/IBMPlexSans-600.ttf")),
        ("mono-400", include_bytes!("../fonts/IBMPlexMono-400.ttf")),
        ("simbol", include_bytes!("../fonts/DejaVuSans-simbol.ttf")),
    ] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let cadangan = |f: &FontDefinitions, utama: &str, k: FontFamily| {
        let mut l = vec![utama.to_string(), "simbol".into()];
        l.extend(f.families[&k].iter().cloned());
        l
    };
    let (p, b, m) = (cadangan(&f, "plex-400", FontFamily::Proportional), cadangan(&f, TEBAL, FontFamily::Proportional), cadangan(&f, "mono-400", FontFamily::Monospace));
    f.families.insert(FontFamily::Proportional, p);
    f.families.insert(FontFamily::Name(TEBAL.into()), b);
    f.families.insert(FontFamily::Monospace, m);
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(14.5, FontFamily::Name(TEBAL.into()))),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.override_text_color = Some(TX);
        v.panel_fill = PANEL;
        v.window_fill = h(0x2E2E32);
        v.extreme_bg_color = KOTAK;
        v.faint_bg_color = h(0x2C2D32);
        v.window_stroke = Stroke::new(1.0, GARIS);
        v.window_corner_radius = 6.into();
        v.menu_corner_radius = 5.into();
        v.hyperlink_color = PRI;
        v.selection.bg_fill = SOROT;
        v.selection.stroke = Stroke::new(1.0, PRI);
        let w = &mut v.widgets;
        for st in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            st.corner_radius = 4.into();
            st.fg_stroke = Stroke::new(1.0, TX);
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, BD);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TX);
        w.inactive.bg_fill = KOTAK;
        w.inactive.weak_bg_fill = KOTAK;
        w.inactive.bg_stroke = Stroke::new(1.0, GARIS);
        for st in [&mut w.hovered, &mut w.active] {
            st.bg_fill = SOROT;
            st.weak_bg_fill = SOROT;
            st.bg_stroke = Stroke::new(1.0, PRI);
        }
        w.open.weak_bg_fill = SOROT;
    });
}

pub fn tebal(t: impl Into<String>) -> RichText {
    RichText::new(t).family(FontFamily::Name(TEBAL.into()))
}
/// Judul seksi: huruf kapital kecil, tebal, renggang.
pub fn seksi(t: &str) -> RichText {
    let s: String = t.to_uppercase().chars().flat_map(|c| [c, '\u{2009}']).collect();
    tebal(s.trim_end()).size(11.0).color(REDUP)
}
