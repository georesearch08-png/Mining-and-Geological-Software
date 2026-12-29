//! Panel kiri (Project Tree, Lapisan) dan panel kanan (Properti, Data).
use crate::pandang::warna_kelas;
use crate::{App, Jalur, Kerja, tema};
use dh_core::periksa::Tingkat;
use dh_core::statistik::Kelas;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, vec2};

const TAHAP: &str = "Menyusul di tahap berikutnya. Untuk sekarang pakai GC-Ex Drill Hole yang biasa.";

fn judul(ui: &mut egui::Ui, t: &str) {
    ui.add_space(8.0);
    ui.label(tema::tebal(t).size(12.0).color(tema::REDUP));
}
/// Satu baris pohon; `None` di `ket` = belum tersedia.
fn node(ui: &mut egui::Ui, t: &str, ket: Option<String>, pilih: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), if ket.is_some() { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if pilih || (ket.is_some() && s.hovered()) {
        p.rect_filled(r, 5.0, if pilih { tema::PILIH } else { tema::PANEL2 });
    }
    p.text(r.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, t, egui::FontId::proportional(13.0), if ket.is_some() { tema::TX } else { tema::MATI });
    match &ket {
        Some(k) => {
            p.text(r.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, k, egui::FontId::monospace(11.0), tema::REDUP);
        }
        None => drop(s.clone().on_hover_text(TAHAP)),
    }
    s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ket.is_some(), t));
    s.clicked()
}
fn fakta(ui: &mut egui::Ui, isi: &[(&str, String)]) {
    for (k, v) in isi {
        ui.horizontal(|ui| {
            ui.label(tema::redup(*k));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.add(egui::Label::new(tema::mono(v)).truncate()));
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 3.0, Stroke::new(1.0, tema::PANEL2));
    }
}
fn bulat(n: usize) -> String {
    tema::angka(n as f64, 0)
}

impl App {
    pub fn ui_pohon(&mut self, ui: &mut egui::Ui) {
        let Some(k) = &mut self.kerja else { return };
        egui::Panel::bottom("lapisan").frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6))).show(ui, |ui| {
            judul(ui, "Lapisan");
            for (t, w, ada) in [("Topografi", 0xCDBD9B, false), ("Wireframe", 0x4A86DD, false), ("Data bor", 0x45B06A, true), ("Block model", 0xE6C23C, false)] {
                let ket = ada.then(|| if k.tampil_bor { "tampil" } else { "sembunyi" }.to_string());
                let y = ui.cursor().top() + 13.0;
                let x = ui.max_rect().left();
                let nyala = ada && k.tampil_bor;
                if node(ui, &format!("     {t}"), ket, false) {
                    k.tampil_bor = !k.tampil_bor;
                }
                let c = Color32::from_rgb((w >> 16) as u8, (w >> 8) as u8, w as u8);
                ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(x + 13.0, y), vec2(10.0, 10.0)), 2.0, if nyala { c } else { c.gamma_multiply(0.35) });
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(4.0);
                ui.label(tema::tebal("Project Tree"));
                judul(ui, "Data");
                if node(ui, "Database Bor", Some(format!("{} lubang", bulat(k.bor.lubang.len()))), k.pilih == "db") {
                    k.pilih = "db";
                    self.panel_data = false;
                }
                if node(ui, "Validasi data", Some(format!("{} temuan", bulat(k.temuan.len()))), k.pilih == "val") {
                    k.pilih = "val";
                    self.panel_data = false;
                }
                node(ui, "Data Spasial", None, false);
                if k.jalur == Jalur::Lanjut {
                    node(ui, "Import Wireframe Geologi", None, false);
                }
                for (g, isi) in [("Pemodelan", &["Domain Estimasi", "Ore Geometry"][..]), ("Estimasi", &["Geostatistik", "Block Model", "Model Estimation", "Studio Estimasi"]), ("Keluaran", &["Reporting BM", "Layout & Ekspor"])] {
                    judul(ui, g);
                    for t in isi {
                        node(ui, t, None, false);
                    }
                }
            });
        });
    }

    pub fn ui_properti(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (t, d) in [("Properti", false), ("Data", true)] {
                let on = self.panel_data == d;
                if ui.add(egui::Button::new(if on { tema::tebal(t) } else { tema::redup(t) }).fill(if on { tema::TAB } else { Color32::TRANSPARENT }).stroke(Stroke::NONE)).clicked() {
                    self.panel_data = d;
                }
            }
        });
        ui.separator();
        let data = self.panel_data;
        let Some(k) = &mut self.kerja else { return };
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match (data, k.pilih) {
            (true, _) => k.ui_data(ui),
            (_, "val") => k.ui_temuan(ui),
            _ => k.ui_bor(ui),
        });
    }
}

impl Kerja {
    fn ui_bor(&mut self, ui: &mut egui::Ui) {
        let b = self.bor.clone();
        ui.label(tema::tebal("Warna data bor").size(15.0));
        if b.unsur.is_empty() {
            ui.label(tema::redup("Tidak ada data assay. Hanya garis jejak lubang yang digambar."));
        } else {
            ui.horizontal(|ui| {
                ui.label("Unsur");
                egui::ComboBox::from_id_salt("unsur").width(ui.available_width() - 8.0).selected_text(&b.unsur[self.unsur]).show_ui(ui, |ui| {
                    for (i, u) in b.unsur.iter().enumerate() {
                        ui.selectable_value(&mut self.unsur, i, u);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Batas kelas");
                let r = ui.add(egui::TextEdit::singleline(&mut self.teks_kelas).desired_width(f32::INFINITY));
                if r.on_hover_text("Paling banyak enam batas, dipisah titik koma. Contoh: 0,5; 1; 3").changed() {
                    self.kelas = Kelas::baca(&self.teks_kelas);
                }
            });
        }
        ui.add_space(8.0);
        ui.separator();
        if let Some(i) = self.lubang {
            let h = &b.lubang[i];
            ui.horizontal(|ui| {
                ui.label(tema::tebal(&h.id).size(15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Batal pilih").clicked() {
                        self.lubang = None;
                    }
                });
            });
            let a = |v: f64| tema::angka(v, 2);
            fakta(ui, &[
                ("Collar E", a(h.collar[0] + b.offset[0])),
                ("Collar N", a(h.collar[1] + b.offset[1])),
                ("Collar RL", a(h.collar[2])),
                ("Kedalaman", format!("{} m", a(h.dasar))),
                ("Survey", h.survei.first().map_or("tidak ada, dianggap tegak".into(), |s| format!("{} titik, dip {}°, az {}°", h.survei.len(), tema::angka(s.dip, 1), tema::angka(s.az, 1)))),
                ("Interval assay", bulat(h.assay.len())),
                ("Interval geologi", bulat(h.geo.len())),
            ]);
            if ui.add(egui::Button::new("Buka di tab Log").min_size(vec2(ui.available_width(), 30.0))).clicked() {
                self.tab = crate::Tab::Log;
            }
            ui.separator();
        }
        ui.label(tema::tebal("Daftar lubang").size(15.0));
        ui.add(egui::TextEdit::singleline(&mut self.cari).hint_text("Cari Hole ID").desired_width(f32::INFINITY));
        let c = self.cari.trim().to_lowercase();
        let cocok: Vec<usize> = (0..b.lubang.len()).filter(|&i| c.is_empty() || b.lubang[i].id.to_lowercase().contains(&c)).collect();
        if cocok.is_empty() {
            ui.label(tema::redup("Tidak ada lubang dengan nama itu."));
        }
        let tinggi = (ui.clip_rect().bottom() - ui.cursor().top() - 8.0).max(180.0);
        egui::ScrollArea::vertical().id_salt("lubang").max_height(tinggi).auto_shrink([false, true]).show_rows(ui, 26.0, cocok.len(), |ui, r| {
            for &i in &cocok[r] {
                let h = &b.lubang[i];
                if node(ui, &h.id, Some(format!("{} m", tema::angka(h.dasar, 1))), self.lubang == Some(i)) {
                    self.lubang = Some(i);
                }
            }
        });
    }

    fn ui_temuan(&mut self, ui: &mut egui::Ui) {
        ui.label(tema::tebal("Validasi data").size(15.0));
        if self.temuan.is_empty() {
            ui.label(tema::redup("Tidak ada masalah yang ditemukan di berkas data bor."));
            return;
        }
        ui.label(tema::redup("Periksa di berkas sumbernya, lalu import lagi. Berkas Anda tidak diubah."));
        for t in &self.temuan {
            let w = if t.tingkat == Tingkat::Dibuang { tema::MERAH } else { tema::KUNING };
            egui::Frame::new().fill(tema::PANEL2).corner_radius(6).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(tema::tebal(&t.jenis));
                    ui.label(RichText::new(t.tingkat.nama().to_lowercase()).size(11.5).color(w));
                });
                if !t.lubang.is_empty() {
                    ui.label(tema::mono(&t.lubang));
                }
                ui.label(tema::redup(&t.ket));
            });
        }
    }

    fn ui_data(&mut self, ui: &mut egui::Ui) {
        let b = self.bor.clone();
        ui.label(tema::tebal("Ringkasan").size(15.0));
        let jml = |f: fn(&dh_core::bor::Lubang) -> usize| bulat(b.lubang.iter().map(f).sum());
        fakta(ui, &[("Lubang", bulat(b.lubang.len())), ("Survey", jml(|l| l.survei.len())), ("Interval assay", bulat(b.n_assay())), ("Interval geologi", jml(|l| l.geo.len())), ("Unsur", b.unsur.join(", "))]);
        let iris = self.potong || matches!(self.tab, crate::Tab::Denah | crate::Tab::Penampang | crate::Tab::Split);
        for (slab, t) in [(false, "semua data"), (true, "di dalam sayatan")] {
            if slab && !iris {
                continue;
            }
            let s = self.statistik(slab);
            let Some(s) = &*s else { continue };
            ui.add_space(8.0);
            ui.label(tema::tebal(format!("{}, {t}", b.unsur[self.unsur])).size(15.0));
            let Some([lo, hi]) = s.min_maks() else {
                ui.label(tema::redup("Tidak ada nilai."));
                continue;
            };
            let o = |v: Option<f64>| v.map_or("—".into(), |v| tema::angka(v, 3));
            fakta(ui, &[
                ("Jumlah nilai", bulat(s.semua.n)),
                ("Tanpa nilai", bulat(s.kosong)),
                ("Panjang", format!("{} m", tema::angka(s.semua.panjang, 1))),
                ("Minimum", o(Some(lo))),
                ("Maksimum", o(Some(hi))),
                ("Rata-rata", o(s.rata())),
                ("Rata-rata berbobot panjang", o(s.semua.rerata())),
            ]);
            if let Some((h, a, z)) = s.histogram().filter(|_| !slab) {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::hover());
                let maks = *h.iter().max().unwrap_or(&1) as f32;
                let w = r.width() / 20.0;
                for (i, n) in h.iter().enumerate() {
                    let t = if *n > 0 { (*n as f32 / maks * r.height()).max(1.5) } else { 0.0 };
                    let q = egui::Rect::from_min_max(egui::pos2(r.left() + w * i as f32 + 1.0, r.bottom() - t), egui::pos2(r.left() + w * (i + 1) as f32 - 1.0, r.bottom()));
                    ui.painter().rect_filled(q, 1.0, tema::AKSEN);
                }
                ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, tema::GARIS));
                ui.horizontal(|ui| {
                    ui.label(tema::redup(tema::angka(a, 2)).size(11.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::redup(tema::angka(z, 2)).size(11.0)));
                });
            }
            for (i, j) in s.kelas.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, warna_kelas(i));
                    ui.label(self.kelas.nama(i).replace('.', ","));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::mono(format!("{} m, rerata {}", tema::angka(j.panjang, 1), o(j.rerata())))));
                });
            }
        }
    }
}
