//! Tema "GC-Ex native" (abu arang, biru baja), nilai warna sama dengan Block Model dan Ore Works, dan mode terang. Font IBM Plex.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle};
use std::cell::Cell;
use std::sync::Arc;

const fn h(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
thread_local! {
    static TERANG: Cell<bool> = const { Cell::new(false) };
}
/// Mode terang sedang dipakai.
pub fn terang() -> bool {
    TERANG.get()
}
pub fn setel_terang(t: bool) {
    TERANG.set(t);
}
macro_rules! warna {
    ($($(#[$k:meta])* $n:ident = $gelap:literal, $terang:literal;)*) => {
        $($(#[$k])* pub fn $n() -> Color32 { if terang() { h($terang) } else { h($gelap) } })*
    };
}
warna! {
    pri = 0x6E9FD9, 0x2563AE;
    /// tombol utama
    pri_isi = 0x3F74B8, 0x2F6DB5;
    tx = 0xE2E2E2, 0x1B1D21;
    redup = 0xA4A8AD, 0x5D636B;
    panel = 0x25262A, 0xFFFFFF;
    bilah = 0x1C1D21, 0xF2F4F6;
    garis = 0x4A4A4A, 0xBFC4CA;
    bd = 0x3A3A3A, 0xE1E4E8;
    sorot = 0x34506F, 0xCFE0F5;
    latar_3d = 0x1B1C1F, 0xFFFFFF;
    /// isi kotak masukan dan tombol
    kotak = 0x1A1B1E, 0xF7F8FA;
    awas = 0xF2A65A, 0xA85A00;
    oke = 0x7CC48F, 0x1F7A3D;
    merah = 0xE5776B, 0xB83227;
    /// garis sekunder grafik dan batas AOI
    emas = 0xE3A33C, 0xD9711C;
}
/// warna domain, seperti wireframe di GC-Ex Drill Hole
pub const DOMAIN: [Color32; 8] = [h(0xD8568F), h(0x5B93E0), h(0x3FB08A), h(0xE5B73B), h(0x9A7BD6), h(0xE08347), h(0x4FB7C9), h(0xA9B665)];

pub const TEBAL: &str = "plex-600";

/// Berkas huruf: Plex Sans, tebalnya, Plex Mono, dan simbol cadangan.
pub const HURUF: [&[u8]; 4] = [include_bytes!("../fonts/IBMPlexSans-400.ttf"), include_bytes!("../fonts/IBMPlexSans-600.ttf"), include_bytes!("../fonts/IBMPlexMono-400.ttf"), include_bytes!("../fonts/DejaVuSans-simbol.ttf")];

pub fn pasang(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    for (n, d) in ["plex-400", TEBAL, "mono-400", "simbol"].into_iter().zip(HURUF) {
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
    gaya(ctx);
}
/// Gaya widget menurut mode terang atau gelap yang sedang dipakai.
pub fn gaya(ctx: &egui::Context) {
    ctx.set_theme(if terang() { egui::Theme::Light } else { egui::Theme::Dark });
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
        *v = if terang() { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.override_text_color = Some(tx());
        v.panel_fill = panel();
        v.window_fill = if terang() { h(0xFFFFFF) } else { h(0x2E2E32) };
        v.extreme_bg_color = kotak();
        v.faint_bg_color = if terang() { h(0xF4F6F8) } else { h(0x2C2D32) };
        v.window_stroke = Stroke::new(1.0, garis());
        v.window_corner_radius = 6.into();
        v.menu_corner_radius = 5.into();
        v.hyperlink_color = pri();
        v.selection.bg_fill = sorot();
        v.selection.stroke = Stroke::new(1.0, pri());
        let w = &mut v.widgets;
        for st in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            st.corner_radius = 4.into();
            st.fg_stroke = Stroke::new(1.0, tx());
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, bd());
        w.noninteractive.fg_stroke = Stroke::new(1.0, tx());
        w.inactive.bg_fill = kotak();
        w.inactive.weak_bg_fill = kotak();
        w.inactive.bg_stroke = Stroke::new(1.0, garis());
        for st in [&mut w.hovered, &mut w.active] {
            st.bg_fill = sorot();
            st.weak_bg_fill = sorot();
            st.bg_stroke = Stroke::new(1.0, pri());
        }
        w.open.weak_bg_fill = sorot();
    });
}

pub fn tebal(t: impl Into<String>) -> RichText {
    RichText::new(t).family(FontFamily::Name(TEBAL.into()))
}
/// Judul seksi: huruf kapital kecil, tebal, renggang.
pub fn seksi(t: &str) -> RichText {
    let s: String = t.to_uppercase().chars().flat_map(|c| [c, '\u{2009}']).collect();
    tebal(s.trim_end()).size(11.0).color(redup())
}
