//! Tab Long section: GT terinterpolasi, titik tembus lubang, dan sumbu ore shoot.
use crate::bahasa::tr;
use crate::pandang::{bayang, gulir, kepala, kotak, langkah, tanda, tunjam};
use crate::pemodelan::{Pemodelan, WARNA_SHOOT};
use crate::{App, Kerja, tema};
use dh_core::oregeo::{Long, Sumbu, indeks_gt, warna_gt};
use eframe::egui::{self, Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Stroke, TextureOptions, pos2, vec2};
use std::sync::Arc;

/// Warna kelas ke-`i` dari `n` batas: satu warna rata per kelas.
fn warna_kelas_gt(i: usize, n: usize) -> Color32 {
    let [r, g, b] = warna_gt((i.min(n) as f64 + 0.5) / (n as f64 + 1.0));
    Color32::from_rgb(r, g, b)
}
/// Gambar kontur GT; baris pertama = paling atas. Batas kelas digambar lebih gelap.
pub fn gambar_gt(l: &Long, b: &[f64]) -> ColorImage {
    let [nx, ny] = l.n;
    let f = (1400 / nx.max(ny)).clamp(1, 8);
    let (w, h) = (((nx - 1) * f).max(1), ((ny - 1) * f).max(1));
    let kelas: Vec<Option<usize>> = (0..w * h).map(|q| {
        let (x, y) = ((q % w) as f64 / f as f64, (h - 1 - q / w) as f64 / f as f64);
        let (i, j) = ((x as usize).min(nx - 2), (y as usize).min(ny - 2));
        let (s, t) = (x - i as f64, y - j as f64);
        let v = |a: usize, c: usize| l.z[i + a + (j + c) * nx];
        let z = v(0, 0) * (1.0 - s) * (1.0 - t) + v(1, 0) * s * (1.0 - t) + v(0, 1) * (1.0 - s) * t + v(1, 1) * s * t;
        (!z.is_nan()).then(|| indeks_gt(z, b) as usize)
    }).collect();
    let isi = (0..w * h).map(|q| {
        let Some(k) = kelas[q] else { return Color32::TRANSPARENT };
        let beda = |o: Option<Option<usize>>| matches!(o, Some(Some(x)) if x != k);
        let tepi = ((q + 1) % w != 0 && beda(kelas.get(q + 1).copied())) || beda(kelas.get(q + w).copied());
        let c = warna_kelas_gt(k, b.len());
        if tepi { c.lerp_to_gamma(Color32::BLACK, 0.5) } else { c }
    }).collect();
    ColorImage::new([w, h], isi)
}

impl Pemodelan {
    pub fn ket_long(&self) -> String {
        let Some((h, l)) = &self.ore else { return "Long section belum dihitung".into() };
        let b = l.as_ref().map(|l| l.b);
        let arah = match b {
            Some(b) if b.dip >= 89.999 => format!("vertikal, azimuth {}°", tema::angka(b.az, 0)),
            Some(b) => format!("miring {}° ke {}°", tema::angka(b.dip, 0), tema::angka((b.az + 90.0) % 360.0, 0)),
            None => "kurang dari tiga lubang".into(),
        };
        format!("Long section {arah}, cut-off {}, {} lubang ber-intercept", tema::angka(h.a.cut, 2), h.kena())
    }
}
impl App {
    pub fn ui_long(&mut self, ui: &mut egui::Ui) {
        let l = ui.available_rect_before_wrap();
        let r = ui.interact(l, ui.scope_id().with("long"), Sense::click_and_drag());
        let p = ui.painter_at(l);
        p.rect_filled(l, 0.0, tema::dasar());
        let Some(k) = &mut self.kerja else { return };
        let Some((h, Some(ls))) = k.model.ore.clone() else {
            let t = if k.model.sibuk[1] {
                "Menghitung intercept dan long section…"
            } else if k.model.ore.is_some() {
                "Lubang yang menembus vein kurang dari tiga. Turunkan cut-off atau panjang minimum di panel Ore Geometry."
            } else if k.bor.unsur.is_empty() {
                "Long section memerlukan data assay."
            } else {
                "Belum ada long section. Hitung intercept dulu."
            };
            p.text(l.center(), Align2::CENTER_CENTER, tr(t), FontId::proportional(13.0), tema::abu());
            if k.model.ore.is_none() && !k.model.sibuk[1] && !k.bor.unsur.is_empty() {
                let q = Rect::from_center_size(l.center() + vec2(0.0, 34.0), vec2(180.0, 30.0));
                if ui.put(q, tema::utama("Hitung intercept")).clicked() {
                    k.pilih = "og";
                    k.hitung_ore();
                    self.panel_data = false;
                }
            }
            return;
        };
        let batas = k.model.kelas_gt();
        let ujung = [0, 1].map(|i| ls.asal[i] + (ls.n[i] - 1) as f64 * ls.res);
        if std::mem::take(&mut k.model.paskan) || (r.double_clicked() && k.model.gambar.is_none()) {
            k.model.p2.muat([ls.asal[0], ujung[0], ls.asal[1], ujung[1]], l, 1.0);
        }
        if r.dragged() {
            k.model.p2.geser(r.drag_delta(), 1.0);
        }
        if let (Some(f), Some(c)) = (gulir(ui, &r), r.hover_pos()) {
            k.model.p2.dekat(f, c, l, 1.0);
        }
        let v = k.model.p2.clone();
        let di = |q: [f64; 2]| v.ke_layar(q, l, 1.0);
        let kunci = Arc::as_ptr(&ls) as usize;
        if k.model.gt.as_ref().is_none_or(|g| g.0 != kunci || g.1 != batas) {
            let t = ui.ctx().load_texture("gt", gambar_gt(&ls, &batas), TextureOptions::LINEAR);
            k.model.gt = Some((kunci, batas.clone(), t));
        }
        // kisi
        let [a, c] = [v.dari_layar(l.left_bottom(), l, 1.0), v.dari_layar(l.right_top(), l, 1.0)];
        let kisi = Stroke::new(1.0, tema::kisi());
        let tulis = |q: Pos2, al: Align2, t: String| {
            p.text(q, al, tr(t), FontId::proportional(11.0), tema::abu());
        };
        for t in tanda(a[0], c[0], langkah(v.mpp * 90.0)) {
            let x = di([t, 0.0]).x;
            p.vline(x, l.y_range(), kisi);
            tulis(pos2(x + 3.0, l.top() + 4.0), Align2::LEFT_TOP, format!("Jarak {}", tema::angka(t, 0)));
        }
        for t in tanda(a[1], c[1], langkah(v.mpp * 60.0)) {
            let y = di([0.0, t]).y;
            p.hline(l.x_range(), y, kisi);
            if y > l.top() + 32.0 {
                tulis(pos2(l.left() + 4.0, y - 1.0), Align2::LEFT_BOTTOM, format!("{} {}", if ls.b.tegak { "RL" } else { "Naik-dip" }, tema::angka(t, 0)));
            }
        }
        if let Some((_, _, t)) = &k.model.gt {
            let q = Rect::from_two_pos(di(ls.asal), di(ujung));
            p.image(t.id(), q, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        for (x, al, d) in [(l.left() + 10.0, Align2::LEFT_CENTER, ls.b.az + 180.0), (l.right() - 10.0, Align2::RIGHT_CENTER, ls.b.az)] {
            p.text(pos2(x, l.center().y), al, tr(crate::pandang::mata_angin(d)), tema::huruf_tebal(15.0), tema::kuning());
        }
        let kursor = r.hover_pos();
        let mut dekat: Option<(f32, usize)> = None;
        for (i, q) in ls.p.iter().enumerate() {
            let q = di(*q);
            let t = &h.h[i];
            if t.ic.is_empty() {
                p.circle_stroke(q, 3.0, Stroke::new(1.0, tema::tx()));
            } else {
                p.circle(q, 5.0, warna_kelas_gt(indeks_gt(t.gt, &batas) as usize, batas.len()), Stroke::new(1.5, tema::dasar()));
            }
            if k.lubang == Some(t.lubang) {
                p.circle_stroke(q, 8.0, Stroke::new(2.0, Color32::WHITE));
            }
            if let Some(d) = kursor.map(|c| (c - q).length()).filter(|d| *d < 9.0 && dekat.is_none_or(|x| *d < x.0)) {
                dekat = Some((d, i));
            }
        }
        for x in k.model.shoot() {
            let q = x.s.p.map(|p| di(ls.b.ke(p)));
            let w = Color32::from_rgb(WARNA_SHOOT[0], WARNA_SHOOT[1], WARNA_SHOOT[2]);
            p.line_segment(q, Stroke::new(5.0, tema::dasar()));
            p.line_segment(q, Stroke::new(2.5, w));
            p.circle_filled(q[1], 4.5, w);
            bayang(&p, q[1] + vec2(8.0, 2.0), p.layout_no_wrap(tr(format!("{}: pitch {}°, {}", x.nama, tema::angka(x.s.pitch, 0), tunjam(&x.s))), FontId::proportional(11.5), tema::tx()));
        }
        let mut catat = None;
        if let Some(awal) = k.model.gambar {
            if let (Some(a), Some(c)) = (awal, kursor) {
                p.line_segment([di(a), c], Stroke::new(2.0, tema::kuning()));
            }
            let t = if awal.is_none() { "Klik titik atas sumbu shoot. Esc untuk batal." } else { "Klik titik kedua, ke arah shoot menunjam. Esc untuk batal." };
            bayang(&p, l.center_top() + vec2(-150.0, 28.0), p.layout_no_wrap(tr(t), tema::huruf_tebal(13.0), tema::tx()));
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                k.model.gambar = None;
            } else if let Some(c) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                let q = v.dari_layar(c, l, 1.0);
                match awal {
                    None => k.model.gambar = Some(Some(q)),
                    Some(a) if a != q => {
                        k.model.gambar = None;
                        catat = Some(k.tambah_sumbu(Sumbu::gambar(&ls.b, &h.v, [a, q]), false, None));
                    }
                    _ => {}
                }
            }
        } else if let Some((_, i)) = dekat {
            let (t, b) = (&h.h[i], k.bor.clone());
            if r.clicked() {
                k.lubang = Some(t.lubang);
            }
            r.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(tema::tebal(&b.lubang[t.lubang].id));
                ui.label(tr(format!("GT {} m (semu {})", tema::angka(t.gt, 2), tema::angka(t.gt_semu, 2))));
                if t.ic.is_empty() {
                    ui.label(tema::redup("Tidak ada intercept"));
                } else {
                    ui.label(tema::redup(format!("{} intercept, {} m semu, {} m tebal sebenarnya", t.ic.len(), tema::angka(t.panjang, 1), tema::angka(t.tebal, 1))));
                    ui.label(tema::redup(format!("Kadar rata-rata {}", tema::angka(t.gt_semu / t.panjang, 2))));
                }
            });
        }
        let unsur = k.bor.unsur[h.a.unsur].clone();
        let buka = &mut self.kotak.legenda;
        kotak(ui, "legenda", l.right_top() + vec2(-12.0, 12.0), Align2::RIGHT_TOP, |ui| {
            if !kepala(ui, "Legenda", buka) {
                return;
            }
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(tema::redup(format!("GT {unsur} × m")).size(12.0));
            for i in 0..=batas.len() {
                let a = |v: f64| tema::angka(v, if v.fract() == 0.0 { 0 } else { 2 });
                let t = if i == 0 { format!("< {}", a(batas[0])) } else if i == batas.len() { format!("≥ {}", a(batas[i - 1])) } else { format!("{} – {}", a(batas[i - 1]), a(batas[i])) };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, warna_kelas_gt(i, batas.len()));
                    ui.label(tr(t));
                });
            }
            ui.label(tema::redup("Bulatan kosong: lubang tanpa intercept").size(11.0));
        });
        if let Some(t) = catat {
            self.catat(true, t);
        }
    }
}
impl Kerja {
    /// Domain dan grade shell yang sedang tampak: warna dan namanya.
    pub fn isi_legenda(&self) -> [(&'static str, Vec<([u8; 3], String)>); 2] {
        let m = &self.model;
        let ada = |id: &str| m.gm.flag.values().flatten().any(|f| f.2 == id);
        let dom: Vec<([u8; 3], String)> = m.gm.dom.iter().filter(|d| d.tampak && ((m.tampil_solid && d.solid()) || (self.tampil_bor && ada(&d.id)))).map(|d| (dh_core::rujukan::rgb(&d.warna), d.nama.clone())).collect();
        let shell = m.shell.iter().filter(|s| s.1.tampak && m.og_tampil && m.og["gs"]["show"] != false).map(|s| (s.1.warna, format!("≥ {}", dh_core::js::angka(s.0.cut).replace('.', ",")))).collect();
        [("Domain", dom), ("Grade shell", shell)]
    }
    pub fn legenda_model(&self, ui: &mut egui::Ui) {
        for (judul, baris) in self.isi_legenda() {
            if baris.is_empty() {
                continue;
            }
            ui.label(tema::redup(judul).size(12.0));
            for ([r, g, b], t) in baris.iter().take(10) {
                ui.horizontal(|ui| {
                    let (k, _) = ui.allocate_exact_size(vec2(14.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(Rect::from_center_size(k.center(), vec2(10.0, 10.0)), 2.0, Color32::from_rgb(*r, *g, *b));
                    ui.add(egui::Label::new(tr(t)).extend());
                });
            }
            if baris.len() > 10 {
                ui.label(tema::redup(format!("dan {} lagi", baris.len() - 10)).size(11.0));
            }
        }
    }
}
