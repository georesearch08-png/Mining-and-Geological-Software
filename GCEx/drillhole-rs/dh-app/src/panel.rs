//! Panel kiri (Project Tree, Lapisan) dan panel kanan (Properti, Data).
use crate::bahasa::tr;
use crate::pandang::warna_kelas;
use crate::simpanan::Asal;
use crate::{App, Jalur, Kerja, tema};
use dh_core::periksa::Tingkat;
use dh_core::spasial::{self, Peran};
use dh_core::statistik::Kelas;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, vec2};

fn judul(ui: &mut egui::Ui, t: &str) {
    ui.add_space(8.0);
    ui.label(tema::tebal(t).size(12.0).color(tema::abu()));
}
/// Satu baris pohon; `Err` di `ket` = belum bisa dipakai, beserta sebabnya.
pub fn node(ui: &mut egui::Ui, t: &str, ket: Result<String, &str>, pilih: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), if ket.is_ok() { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if pilih || (ket.is_ok() && s.hovered()) {
        p.rect_filled(r, 5.0, if pilih { tema::pilih() } else { tema::panel2() });
    }
    p.text(r.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, tr(t), egui::FontId::proportional(13.0), if ket.is_ok() { tema::tx() } else { tema::mati() });
    match &ket {
        Ok(k) => {
            p.text(r.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, tr(k), egui::FontId::monospace(11.0), tema::abu());
        }
        Err(k) => drop(s.clone().on_hover_text(tr(*k))),
    }
    s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ket.is_ok(), t));
    s.clicked()
}
pub fn fakta(ui: &mut egui::Ui, isi: &[(&str, String)]) {
    for (k, v) in isi {
        ui.horizontal(|ui| {
            ui.label(tema::redup(*k));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.add(egui::Label::new(tema::mono(v)).truncate()));
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 3.0, Stroke::new(1.0, tema::panel2()));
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
            let kel = |a: Asal| match a {
                Asal::Lapangan(Peran::Topo) => 0,
                Asal::Lapangan(Peran::Pit) => 1,
                Asal::Model(_) => 2,
            };
            for (i, t, w) in [(0, "Topografi", 0xCDBD9B), (1, "Desain pit", 0x8FA9C4), (2, "Wireframe", 0x4A86DD), (3, "Data bor", 0x45B06A), (4, "Block model", 0xE6C23C), (5, "Solid domain", 0xE8590C), (6, "Ore Geometry", 0x4DB8FF)] {
                let isi: Vec<usize> = (0..k.muka.len()).filter(|&j| kel(k.muka[j].asal) == i).collect();
                let bm = k.bm.as_ref().filter(|_| i == 4).map(|b| b.tampak);
                let m = &k.model;
                let nyala = if i == 3 { k.tampil_bor } else if i == 5 { m.tampil_solid } else if i == 6 { m.og_tampil } else if let Some(b) = bm { b } else { isi.iter().any(|&j| k.muka[j].muka.tampak) };
                let ada = i == 3 || (i == 5 && m.jadi().next().is_some()) || (i == 6 && (m.ore.is_some() || !m.shell.is_empty() || !m.sumbu.is_empty())) || bm.is_some() || !isi.is_empty();
                let tampil = if nyala { "tampil" } else { "sembunyi" }.to_string();
                let y = ui.cursor().top() + 13.0;
                let x = ui.max_rect().left();
                if node(ui, &format!("     {t}"), if ada { Ok(tampil) } else { Err("Belum ada di proyek ini.") }, false) {
                    if i == 3 {
                        k.tampil_bor = !k.tampil_bor;
                    }
                    if i == 5 {
                        k.model.tampil_solid = !nyala;
                        k.versi_muka += 1;
                    }
                    if i == 6 {
                        k.model.og_tampil = !nyala;
                        k.og_berganti(false);
                    }
                    isi.iter().for_each(|&j| k.tampakkan(j, !nyala));
                    if let Some(b) = k.bm.as_mut().filter(|_| i == 4) {
                        b.tampak = !nyala;
                    }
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
                if node(ui, "Database Bor", Ok(format!("{} lubang", bulat(k.bor.lubang.len()))), k.pilih == "db") {
                    k.pilih = "db";
                    self.panel_data = false;
                }
                if node(ui, "Validasi data", Ok(format!("{} temuan", bulat(k.temuan.len()))), k.pilih == "val") {
                    k.pilih = "val";
                    self.panel_data = false;
                }
                let n = |f: fn(&Asal) -> bool| k.muka.iter().filter(|t| f(&t.asal)).count();
                let (lap, model) = (n(|a| matches!(a, Asal::Lapangan(_))), n(|a| matches!(a, Asal::Model(_))));
                if node(ui, "Data Spasial", Ok(format!("{} permukaan", bulat(lap))), k.pilih == "spasial") {
                    k.pilih = "spasial";
                    self.panel_data = false;
                }
                if (k.jalur == Jalur::Lanjut || model > 0) && node(ui, "Import Wireframe Geologi", Ok(bulat(model)), k.pilih == "wf") {
                    k.pilih = "wf";
                    self.panel_data = false;
                }
                for (g, isi) in [("Pemodelan", &["Domain Estimasi", "Ore Geometry"][..]), ("Estimasi", &["Geostatistik", "Block Model", "Model Estimation", "Studio Estimasi"]), ("Keluaran", &["Reporting BM", "Layout & Ekspor"])] {
                    judul(ui, g);
                    for t in isi {
                        let ket = k.bm.as_ref().map_or("0 blok".into(), |b| format!("{} blok", bulat(b.m.n)));
                        if *t == "Block Model" {
                            if node(ui, t, Ok(ket), k.pilih == "bm") {
                                k.pilih = "bm";
                                self.panel_data = false;
                            }
                            continue;
                        }
                        let m = &k.model;
                        let (id, ket) = match *t {
                            "Domain Estimasi" => ("dom", format!("{} domain", m.gm.dom.len())),
                            "Ore Geometry" => ("og", m.ore.as_ref().map_or(String::new(), |o| format!("{} intercept", bulat(o.0.h.iter().map(|h| h.ic.len()).sum())))),
                            "Geostatistik" => ("gs", k.taksir.isi().map_or(String::new(), |i| format!("nugget {}%", tema::angka(100.0 * i.m.c0 / i.m.sill(), 0)))),
                            "Model Estimation" => ("me", k.taksir.toko.as_ref().map_or(String::new(), |t| format!("{} blok", bulat(t.b.len())))),
                            "Studio Estimasi" => ("studio", String::new()),
                            "Reporting BM" => ("rep", k.lapor.ket()),
                            _ => ("out", String::new()),
                        };
                        if node(ui, t, Ok(ket), k.pilih == id || (id == "studio" && k.tab == crate::Tab::Studio)) {
                            if id == "studio" {
                                k.tab = crate::Tab::Studio;
                                k.buka_tahap(k.taksir.tahap);
                                self.panel_data = false;
                                continue;
                            }
                            if id == "gs" && k.tab != crate::Tab::Studio {
                                k.tab = crate::Tab::Geostat;
                            }
                            if id == "rep" {
                                k.tab = crate::Tab::Lapor;
                            }
                            if id == "out" {
                                k.tab = crate::Tab::Lembar;
                            }
                            k.pilih = id;
                            self.panel_data = false;
                        }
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
                if ui.add(egui::Button::new(tr(if on { tema::tebal(t) } else { tema::redup(t) })).fill(if on { tema::tab() } else { Color32::TRANSPARENT }).stroke(Stroke::NONE)).clicked() {
                    self.panel_data = d;
                }
            }
        });
        ui.separator();
        let data = self.panel_data;
        let (mut minta, mut minta_bm, mut minta_model) = (None, false, None);
        let mut simpan = None;
        let Some(k) = &mut self.kerja else { return };
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match (data, k.pilih) {
            (false, "spasial") => minta = k.ui_spasial(ui),
            (false, "wf") => minta = k.ui_wireframe(ui),
            (false, "bm") => minta_bm = k.ui_blok(ui, &mut minta_model),
            (false, "dom") => minta_model = k.ui_domain(ui),
            (false, "og") => minta_model = k.ui_ore(ui),
            (false, "gs") => minta_model = k.ui_geostat(ui),
            (false, "out") => simpan = k.ui_lembar(ui),
            (false, "rep") => minta_model = k.ui_lapor(ui),
            (false, "me") => minta_model = k.ui_estimasi(ui),
            (true, _) => k.ui_data(ui),
            (_, "val") => k.ui_temuan(ui),
            _ => k.ui_bor(ui),
        });
        if let Some(pdf) = simpan {
            self.pilih_lembar(pdf);
        }
        let ctx = ui.ctx().clone();
        if let Some(m) = minta_model {
            self.layani(m, &ctx);
        }
        match minta {
            Some(Asal::Lapangan(p)) => self.pilih_lapangan(p, &ctx),
            Some(Asal::Model(_)) => self.pilih_wireframe(&ctx),
            None if minta_bm => self.pilih_blok(&ctx),
            None => {}
        }
    }
}

impl Kerja {
    /// Topografi dan desain pit; hasilnya import yang diminta.
    fn ui_spasial(&mut self, ui: &mut egui::Ui) -> Option<Asal> {
        let mut minta = None;
        for p in [Peran::Topo, Peran::Pit] {
            ui.label(tema::tebal(p.nama()).size(15.0));
            let v = spasial::versi(&self.proyek.data, p);
            if v.is_empty() {
                ui.label(tema::redup("Belum ada. Berkas STR, DTM, DXF, CSV, atau XYZ."));
            }
            for q in &v {
                if ui.add(egui::RadioButton::new(q.aktif, tr(&q.nama))).on_hover_text(tr(if q.aktif { "Versi yang dipakai" } else { "Pakai versi ini" })).clicked() && !q.aktif {
                    self.aktifkan(p, &q.id);
                }
                ui.label(tema::redup(&q.info).size(11.5));
            }
            if let Some(i) = self.muka.iter().position(|t| t.asal == Asal::Lapangan(p)) {
                let mut on = self.muka[i].muka.tampak;
                if ui.checkbox(&mut on, tr("Tampilkan")).changed() {
                    self.tampakkan(i, on);
                }
            }
            if ui.add(egui::Button::new(tr(format!("Import {}…", p.nama().to_lowercase()))).min_size(vec2(ui.available_width(), 30.0))).on_hover_text(tr("Menjadi versi yang dipakai; versi sebelumnya tetap tersimpan di proyek")).clicked() {
                minta = Some(Asal::Lapangan(p));
            }
            ui.separator();
        }
        minta
    }
    fn ui_wireframe(&mut self, ui: &mut egui::Ui) -> Option<Asal> {
        ui.label(tema::tebal("Wireframe geologi").size(15.0));
        let r = ui.add(egui::Button::new(tr("Import wireframe geologi…")).min_size(vec2(ui.available_width(), 30.0)));
        let minta = r.clicked().then_some(Asal::Model(0));
        ui.label(tema::redup("DXF 3DFACE, DTM beserta STR-nya, OBJ, atau MSH Leapfrog."));
        ui.separator();
        let (mut hapus, mut domain) = (None, None);
        for i in 0..self.muka.len() {
            let t = &self.muka[i];
            if !matches!(t.asal, Asal::Model(_)) {
                continue;
            }
            let ([r, g, b], n, mut on) = (t.muka.warna, t.muka.m.t.len(), t.muka.tampak);
            let nama = t.muka.m.nama.clone();
            ui.horizontal(|ui| {
                let (k, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().rect_filled(k, 2.0, Color32::from_rgb(r, g, b));
                if ui.checkbox(&mut on, tr(&nama)).changed() {
                    self.tampakkan(i, on);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text(tr(format!("Hapus {nama} dari proyek; berkas aslinya tidak berubah"))).clicked() {
                        hapus = Some(i);
                    }
                });
            });
            ui.label(tema::redup(format!("{} segitiga", bulat(n))).size(11.5));
            if !self.model.gm.dom.iter().any(|d| d.wfx.as_ref() == Some(&nama)) && ui.button(tr("Jadikan domain")).on_hover_text(tr("Batas domain persis wireframe ini, dan interval bor di dalamnya diberi flag")).clicked() {
                domain = Some(i);
            }
        }
        if let Some(i) = domain {
            self.domain_dari_wireframe(i);
        }
        if let Some(i) = hapus {
            self.hapus_model(i);
        }
        minta
    }
    fn ui_bor(&mut self, ui: &mut egui::Ui) {
        let b = self.bor.clone();
        ui.label(tema::tebal("Warna data bor").size(15.0));
        if b.unsur.is_empty() {
            ui.label(tema::redup("Tidak ada data assay. Hanya garis jejak lubang yang digambar."));
        } else {
            ui.horizontal(|ui| {
                ui.label(tr("Unsur"));
                egui::ComboBox::from_id_salt("unsur").width(ui.available_width() - 8.0).selected_text(tr(&b.unsur[self.unsur])).show_ui(ui, |ui| {
                    for (i, u) in b.unsur.iter().enumerate() {
                        ui.selectable_value(&mut self.unsur, i, tr(u));
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(tr("Batas kelas"));
                let r = ui.add(egui::TextEdit::singleline(&mut self.teks_kelas).desired_width(f32::INFINITY));
                if r.on_hover_text(tr("Paling banyak enam batas, dipisah titik koma. Contoh: 0,5; 1; 3")).changed() {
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
                    if ui.button(tr("Batal pilih")).clicked() {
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
            if ui.add(egui::Button::new(tr("Buka di tab Log")).min_size(vec2(ui.available_width(), 30.0))).clicked() {
                self.tab = crate::Tab::Log;
            }
            ui.separator();
        }
        ui.label(tema::tebal("Daftar lubang").size(15.0));
        ui.add(egui::TextEdit::singleline(&mut self.cari).hint_text(tr("Cari Hole ID")).desired_width(f32::INFINITY));
        let c = self.cari.trim().to_lowercase();
        let cocok: Vec<usize> = (0..b.lubang.len()).filter(|&i| c.is_empty() || b.lubang[i].id.to_lowercase().contains(&c)).collect();
        if cocok.is_empty() {
            ui.label(tema::redup("Tidak ada lubang dengan nama itu."));
        }
        let tinggi = (ui.clip_rect().bottom() - ui.cursor().top() - 8.0).max(180.0);
        egui::ScrollArea::vertical().id_salt("lubang").max_height(tinggi).auto_shrink([false, true]).show_rows(ui, 26.0, cocok.len(), |ui, r| {
            for &i in &cocok[r] {
                let h = &b.lubang[i];
                if node(ui, &h.id, Ok(format!("{} m", tema::angka(h.dasar, 1))), self.lubang == Some(i)) {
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
            let w = if t.tingkat == Tingkat::Dibuang { tema::merah() } else { tema::kuning() };
            egui::Frame::new().fill(tema::panel2()).corner_radius(6).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(tema::tebal(&t.jenis));
                    ui.label(RichText::new(tr(t.tingkat.nama().to_lowercase())).size(11.5).color(w));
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
                    ui.painter().rect_filled(q, 1.0, tema::aksen());
                }
                ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, tema::garis()));
                ui.horizontal(|ui| {
                    ui.label(tema::redup(tema::angka(a, 2)).size(11.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::redup(tema::angka(z, 2)).size(11.0)));
                });
            }
            for (i, j) in s.kelas.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, warna_kelas(i));
                    ui.label(tr(self.kelas.nama(i).replace('.', ",")));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::mono(format!("{} m, rerata {}", tema::angka(j.panjang, 1), o(j.rerata())))));
                });
            }
        }
    }
}
