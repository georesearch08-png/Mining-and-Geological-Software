//! Tata letak: menu, bilah pandang, Project Tree dan Layers, isi tengah, Properties.
use crate::app::{Kelompok, App, KELAS, Simpul, Tab, Warna};
use crate::berkas_io;
use crate::grafik::{self, Garis, angka, ribuan};
use crate::tema::{self, seksi, tebal};
use crate::tiga::Gambar;
use eframe::egui::{self, Align, Align2, Color32, FontId, Frame, Key, Layout, Panel, PointerButton, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use eframe::egui_wgpu;
use nw_core::bor::JenisBor;
use nw_core::hitung::{Kurva, Lingkup, MIN_BLOK, MIN_KOMPOSIT, Par, Putusan};
use nw_core::kriging::{MAKS, Pas, Tipe};
use nw_core::lapor;
use nw_core::simulasi::{CaraSim, MAKS_REALISASI, MIN_REALISASI};
use nw_core::vario::{Jenis, Struktur};

/// gram per seribu troy ounce
const JENIS_BOR: [JenisBor; 5] = [JenisBor::Collar, JenisBor::Survey, JenisBor::Assay, JenisBor::Geologi, JenisBor::Density];
const NN: Color32 = Color32::from_rgb(0xA9, 0xAE, 0xB6);

fn nama_kelas(b: &[f64; 4]) -> [String; 5] {
    let b = b.map(|b| b.to_string().replace('.', ","));
    [format!("< {}", b[0]), format!("{} – {}", b[0], b[1]), format!("{} – {}", b[1], b[2]), format!("{} – {}", b[2], b[3]), format!("≥ {}", b[3])]
}
fn bingkai(c: Color32) -> Frame {
    Frame::new().fill(c).inner_margin(egui::Margin::symmetric(12, 7))
}
pub(crate) fn utama(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).color(Color32::WHITE)).fill(tema::pri_isi())
}
/// Baris "nama ........ nilai".
pub(crate) fn baris(ui: &mut Ui, n: &str, v: impl Into<String>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(n).color(tema::redup()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(v).monospace()).truncate()));
    });
    ui.separator();
}
pub(crate) fn catatan(ui: &mut Ui, t: impl Into<String>) {
    ui.label(RichText::new(t).size(12.0).color(tema::redup()));
}
/// Isi pemberitahuan untuk berkas parameter yang ditulis sebelum 0.11.0.
pub(crate) const PAR_LAMA: &str = "Berkas parameter ini dibuat sebelum versi 0.11.0. Hasilnya bisa sedikit berbeda dari laporan lama: posisi komposit di lubang yang membelok kini mengikuti busur minimum curvature, dan kriging variance (KV) serta galat baku² kini benar juga untuk variogram bersill 1. Jangan bandingkan KV lama dengan KV baru.";
pub(crate) fn awas(ui: &mut Ui, t: impl Into<String>) {
    ui.label(RichText::new(t).size(12.5).color(tema::awas()));
}
/// Selisih dengan tanda: "+2,8 %"; nol tanpa tanda.
pub(crate) fn persen(v: f64, d: usize) -> String {
    let t = ribuan(v, d);
    let naik = v > 0.0 && t.chars().any(|c| ('1'..='9').contains(&c));
    if v.is_finite() { format!("{}{t} %", if naik { "+" } else { "" }) } else { t }
}
fn warna_putusan(p: Putusan) -> Color32 {
    match p {
        Putusan::Sesuai => tema::oke(),
        Putusan::TerlaluHalus => tema::awas(),
        Putusan::TerlaluBeragam => tema::merah(),
        Putusan::DataKurang => tema::redup(),
    }
}
/// Isian angka dengan nama di kiri; benar bila berubah.
pub(crate) fn isian<N: egui::emath::Numeric>(ui: &mut Ui, n: &str, v: &mut N, cepat: f64, r: std::ops::RangeInclusive<N>, satuan: &str) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(n).color(tema::redup()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(egui::DragValue::new(v).speed(cepat).range(r).suffix(satuan)).changed()).inner
    })
    .inner
}

impl App {
    pub fn lukis(&mut self, ui: &mut Ui) {
        let sempit = ui.available_width() < 820.0;
        if self.sempit != Some(sempit) {
            self.sempit = Some(sempit);
            (self.kiri, self.kanan) = (!sempit, !sempit);
        }
        // simpul atau tab yang dipindah dari mana pun membuka kelompoknya
        if self.simpul_lalu != (self.simpul, self.tab) {
            if self.simpul_lalu.0 != self.simpul {
                self.kelompok = Some(self.simpul.kelompok());
            }
            let punya = |k: Kelompok| k.tab().iter().any(|t| t.0 == self.tab);
            if self.tab != Tab::Tiga && !self.kelompok.is_some_and(punya) {
                self.kelompok = Kelompok::SEMUA.into_iter().find(|k| punya(*k));
            }
            self.simpul_lalu = (self.simpul, self.tab);
        }
        Panel::top("menu").frame(bingkai(tema::bilah())).show(ui, |ui| self.bilah_menu(ui, sempit));
        Panel::bottom("status").frame(bingkai(tema::bilah())).show(ui, |ui| self.bilah_status(ui));
        let ada = !self.kosong();
        if ada {
            Panel::top("pandang").frame(bingkai(tema::panel())).show(ui, |ui| self.bilah_pandang(ui, sempit));
        }
        if ada && self.kiri {
            Panel::left("pohon").frame(Frame::new().fill(tema::panel()).inner_margin(12)).default_size(250.0).size_range(200.0..=360.0).show(ui, |ui| self.panel_kiri(ui));
        }
        // dashboard Statistik memakai seluruh lebar layar
        if ada && self.kanan && !(sempit && self.kiri) && self.tab != Tab::Statistik {
            Panel::right("properti").frame(Frame::new().fill(tema::panel()).inner_margin(14)).default_size(330.0).size_range(260.0..=480.0).show(ui, |ui| {
                ui.spacing_mut().scroll.floating_allocated_width = 8.0;
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| ui.add_enabled_ui(self.kerja.is_none(), |ui| self.panel_kanan(ui)));
            });
        }
        egui::CentralPanel::default().frame(Frame::new().fill(tema::latar_3d())).show(ui, |ui| if ada { self.tengah(ui) } else { self.awal(ui) });
        self.jendela_impor(ui);
        self.jendela_tentang(ui);
    }

    fn pilih_berkas(&self, ui: &Ui) {
        berkas_io::pilih(self.tx.clone(), ui.ctx().clone());
    }

    fn bilah_menu(&mut self, ui: &mut Ui, sempit: bool) {
        ui.horizontal_wrapped(|ui| {
            let ikon = self.ikon.get_or_insert_with(|| {
                let g = egui::ColorImage::from_rgba_unmultiplied([48, 48], include_bytes!("../ikon_kecil.rgba"));
                ui.ctx().load_texture("ikon", g, egui::TextureOptions::LINEAR)
            });
            ui.add(egui::Image::new((ikon.id(), vec2(24.0, 24.0))));
            ui.label(tebal("Nugget Wolf").size(16.0));
            ui.add_space(8.0);
            if ui.add(utama("+ Buka data")).clicked() {
                self.pilih_berkas(ui);
            }
            if ui.add_enabled(self.siap() && self.kerja.is_none(), egui::Button::new("Hitung")).on_disabled_hover_text("Perlu komposit dan block model. Tanpa block model, mulai dari Kriging.").clicked() {
                self.hitung();
            }
            if sempit {
                for (n, i) in [("Pohon", 0), ("Properties", 1)] {
                    let aktif = [self.kiri, self.kanan][i];
                    if ui.add_enabled(!self.kosong(), egui::Button::selectable(aktif, n)).clicked() {
                        (self.kiri, self.kanan) = (i == 0 && !aktif, i == 1 && !aktif);
                    }
                }
            }
            ui.menu_button("Berkas ▾", |ui| {
                if ui.button("Buka data...").clicked() {
                    self.pilih_berkas(ui);
                }
                if ui.button("Buka data contoh").clicked() {
                    self.buka_contoh();
                }
                ui.separator();
                if ui.button("Simpan parameter...").clicked() {
                    let s = serde_json::to_string_pretty(&self.par).expect("parameter bisa ditulis");
                    self.simpan("parameter.nwolf.json", s);
                }
                if ui.button("Kosongkan").clicked() {
                    let (l, r, s) = (self.kiri, self.kanan, self.sempit);
                    *self = App::baru(self.gpu);
                    (self.kiri, self.kanan, self.sempit) = (l, r, s);
                }
            });
            ui.menu_button("Laporan ▾", |ui| {
                let ada = self.hasil.is_some() && !self.basi;
                if ui.add_enabled(ada, egui::Button::new("Kalibrasi dan grade-tonase (CSV)...")).clicked() {
                    let s = lapor::ringkasan(self.hasil.as_ref().unwrap(), &self.par);
                    self.simpan("nugget_wolf_ringkasan.csv", s);
                }
                if ui.add_enabled(ada, egui::Button::new("Block model semua unsur (CSV)...")).clicked() {
                    let s = self.csv_blok();
                    self.simpan("nugget_wolf_blok.csv", s);
                }
                if ui.add_enabled(ada && self.sim.is_some(), egui::Button::new("Simulasi P10/P50/P90 (CSV)...")).clicked() {
                    let s = lapor::simulasi(self.sim.as_ref().unwrap(), self.hasil.as_ref().unwrap(), &self.par);
                    self.simpan("nugget_wolf_simulasi.csv", s);
                }
                if ui.add_enabled(ada, egui::Button::new("Block model Surpac (.mdl)...")).on_hover_text("Kisi octree seperti ekspor GC-Ex Drill Hole, paling sedikit 10 tingkat.").clicked() {
                    let nama = "nugget_wolf_blok.mdl";
                    match self.mdl_blok(nama) {
                        Ok(o) => self.simpan_biner(nama, &o),
                        Err(e) => self.gagal(e),
                    }
                }
                if ui.add_enabled(ada, egui::Button::new("Validasi: rata-rata, swath, silang (CSV)...")).clicked() {
                    if let Some(s) = self.csv_validasi() {
                        self.simpan("nugget_wolf_validasi.csv", s);
                    }
                }
                if ui.add_enabled(ada && self.golongan.iter().any(|k| k.is_some()), egui::Button::new("Tonase per kelas (CSV)...")).on_disabled_hover_text("Perlu kriging dari aplikasi ini").clicked() {
                    let s = self.csv_sumber_daya();
                    self.simpan("nugget_wolf_tonase_kelas.csv", s);
                }
                if ui.add_enabled(self.ada_banding(), egui::Button::new("Sebelum dan sesudah pembaruan (CSV)...")).on_disabled_hover_text("Perlu block model yang dibuka lalu diestimasi ulang").clicked() {
                    let s = self.csv_banding();
                    self.simpan("nugget_wolf_sebelum_sesudah.csv", s);
                }
                if !ada {
                    catatan(ui, "Tekan Hitung lebih dulu.");
                }
                ui.separator();
                if ui.add_enabled(!self.b.isi.is_empty() || !self.mesh.is_empty(), egui::Button::new("Laporan PDF: section, tebal, validasi...")).clicked() {
                    self.simpan_laporan();
                }
                if ui.add_enabled(self.ada_statistik(), egui::Button::new("Statistik deskriptif (CSV)...")).clicked() {
                    let s = self.csv_statistik();
                    self.simpan("nugget_wolf_statistik.csv", s);
                }
                if ui.add_enabled(ada && self.luc.is_some(), egui::Button::new("UC dan LUC per panel (CSV)...")).clicked() {
                    let s = lapor::luc(self.luc.as_ref().unwrap(), self.hasil.as_ref().unwrap(), &self.par);
                    self.simpan("nugget_wolf_uc_luc.csv", s);
                }
            });
            ui.menu_button("Validasi ▾", |ui| {
                for (i, n) in crate::panel_blok::VALIDASI.iter().enumerate() {
                    if ui.add_enabled(if i == 3 { self.ada_banding() } else { self.siap() }, egui::Button::new(*n)).clicked() {
                        self.val = i;
                        self.ke(Simpul::Validasi, Tab::Validasi);
                    }
                }
                if ui.add_enabled(self.siap(), egui::Button::new("Kalibrasi pass")).clicked() {
                    self.ke(Simpul::Kalibrasi, Tab::Kalibrasi);
                }
            });
            if ui.add(egui::Button::new("Bantuan").frame(false)).clicked() {
                self.tentang = true;
            }
            let terang = tema::terang();
            if ui.add(egui::Button::new(if terang { "Mode gelap" } else { "Mode terang" }).frame(false)).clicked() {
                self.ganti_mode(!terang, ui.ctx());
            }
        });
    }

    fn bilah_pandang(&mut self, ui: &mut Ui, sempit: bool) {
        ui.horizontal_wrapped(|ui| {
            if !self.lembar.is_empty() {
                let mut u = self.par.unsur.clone();
                ui.add_enabled_ui(self.kerja.is_none(), |ui| {
                    egui::ComboBox::from_id_salt("unsur").width(70.0).selected_text(format!("Unsur {u}")).show_ui(ui, |ui| {
                        let mut l = self.daftar_unsur();
                        l.sort();
                        for n in l {
                            ui.selectable_value(&mut u, n.clone(), n);
                        }
                    }).response.on_hover_text("Unsur yang dikerjakan. Tiap unsur punya variogram, top-cut, dan pencarian sendiri.");
                });
                if u != self.par.unsur {
                    self.ganti_unsur(&u);
                }
            }
            for (n, az, m) in [("Top", 180.0, 90.0), ("Front", 180.0, 0.0), ("Side", 90.0, 0.0), ("Iso", 145.0, 28.0)] {
                if ui.button(n).clicked() {
                    (self.kamera.az, self.kamera.miring) = (az, m);
                    self.tab = Tab::Tiga;
                    self.muat = true;
                }
            }
            if ui.add(egui::Button::selectable(self.kamera.orto, "Ortho")).clicked() {
                self.kamera.orto = !self.kamera.orto;
            }
            if ui.add(egui::Button::selectable(self.iris.aktif, "Slicer")).clicked() {
                self.iris.aktif = !self.iris.aktif;
                self.tengah_iris();
                self.tab = Tab::Tiga;
                self.kotor = true;
            }
            if self.iris.aktif {
                if let Some(g) = self.batas() {
                    let lama = (self.iris.sumbu, self.iris.posisi, self.iris.tebal);
                    egui::ComboBox::from_id_salt("sumbu").width(80.0).selected_text(["Timur", "Utara", "Elevasi"][self.iris.sumbu]).show_ui(ui, |ui| {
                        for (i, n) in ["Timur", "Utara", "Elevasi"].iter().enumerate() {
                            ui.selectable_value(&mut self.iris.sumbu, i, *n);
                        }
                    });
                    if self.iris.sumbu != lama.0 {
                        self.tengah_iris();
                    }
                    let s = self.iris.sumbu;
                    ui.spacing_mut().slider_width = if sempit { 110.0 } else { 220.0 };
                    ui.add(egui::Slider::new(&mut self.iris.posisi, g[2 * s]..=g[2 * s + 1]).fixed_decimals(1));
                    ui.add(egui::DragValue::new(&mut self.iris.tebal).range(1.0..=1000.0).prefix("Tebal ").suffix(" m"));
                    self.kotor |= lama != (self.iris.sumbu, self.iris.posisi, self.iris.tebal);
                }
            }
            if self.tab != Tab::Section && ui.button("Simpan gambar").on_hover_text("Isi tengah layar sebagai PNG, persis seperti yang terlihat").clicked() {
                self.minta_foto(ui.ctx());
            }
            self.tombol_saring(ui);
        });
    }
    fn tengah_iris(&mut self) {
        if let Some(g) = self.batas() {
            self.iris.posisi = (g[2 * self.iris.sumbu] + g[2 * self.iris.sumbu + 1]) / 2.0;
        }
    }

    fn bilah_status(&mut self, ui: &mut Ui) {
        if let Some(k) = &self.kerja {
            let batal = ui.horizontal(|ui| {
                ui.label(RichText::new(if self.lembar.is_empty() { format!("{} berjalan", k.nama()) } else { format!("{} {} berjalan", k.nama(), self.par.unsur) }).size(12.0));
                ui.add(egui::ProgressBar::new(k.kemajuan() as f32).desired_width((ui.available_width() - 90.0).clamp(60.0, 420.0)).desired_height(14.0).show_percentage());
                ui.button("Batalkan").clicked()
            });
            if batal.inner {
                self.pesan = Some((false, format!("{} dibatalkan", k.nama())));
                (self.kerja, self.antrean) = (None, None);
            }
            return;
        }
        ui.horizontal(|ui| {
            let (c, t) = match &self.pesan {
                Some((true, t)) => (tema::oke(), t.clone()),
                Some((false, t)) => (tema::awas(), t.clone()),
                None if self.siap() && self.basi => (tema::awas(), "Data atau parameter berubah: tekan Hitung".into()),
                None if self.kosong() => (tema::redup(), "Belum ada data".into()),
                None if !self.siap() => (tema::redup(), if self.k.isi.is_empty() { "Belum ada komposit" } else { "Belum ada block model: buka .mdl atau CSV, atau mulai dari Kriging" }.into()),
                None => (tema::redup(), "Siap".into()),
            };
            let lebar = (ui.available_width() - 230.0).max(120.0);
            ui.allocate_ui_with_layout(vec2(lebar, 18.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(lebar);
                ui.add(egui::Label::new(RichText::new(&t).size(12.0).color(c)).truncate()).on_hover_text(t);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new("© Habil Abdillah 2026").size(12.0).color(tema::redup())));
        });
    }

    fn awal(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let penuh = ui.available_width();
            let lebar = (penuh - 32.0).min(880.0);
            let atas = ((ui.available_height() - 520.0) / 2.0).max(20.0);
            ui.add_space(atas);
            ui.horizontal(|ui| {
                ui.add_space((penuh - lebar) / 2.0);
                ui.vertical(|ui| {
                    ui.set_width(lebar);
                    ui.label(tebal("Seberapa jauh kriging Anda terlalu halus?").size(if lebar < 600.0 { 25.0 } else { 34.0 }));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Buka komposit dan block model. Setiap pass dinilai terhadap varians yang semestinya pada ukuran SMU.").size(15.0).color(tema::redup()));
                    ui.add_space(22.0);
                    grafik::vein(ui, lebar);
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        if ui.add(utama("+ Buka data").min_size(vec2(130.0, 36.0))).clicked() {
                            self.pilih_berkas(ui);
                        }
                        if ui.add(egui::Button::new("Coba data contoh").min_size(vec2(145.0, 36.0))).clicked() {
                            self.buka_contoh();
                        }
                    });
                    ui.add_space(26.0);
                    let berkas = [
                        ("Komposit atau data bor (CSV)", "Komposit dengan X, Y, Z, dan kadar; atau collar, survey, assay, dan density. Boleh banyak unsur."),
                        ("Block model (CSV)", "Pusat blok dan kadar kriging. Belum punya? Kriging bisa dijalankan di sini."),
                        ("Wireframe domain dan topografi", ".dtm + .str Surpac, .dxf, .obj, atau .msh Leapfrog. Garis .str atau .dxf menjadi batas AOI."),
                    ];
                    let isi = |ui: &mut Ui, (a, b): (&str, &str)| {
                        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                            ui.label(tebal(a));
                            catatan(ui, b);
                        });
                    };
                    if lebar < 600.0 {
                        for b in berkas {
                            isi(ui, b);
                            ui.add_space(6.0);
                        }
                    } else {
                        ui.spacing_mut().item_spacing.x = 28.0;
                        ui.columns(3, |k| k.iter_mut().zip(berkas).for_each(|(ui, b)| isi(ui, b)));
                    }
                    ui.add_space(12.0);
                    catatan(ui, "Data dibaca di perangkat ini saja, tidak dikirim ke mana pun.");
                });
            });
        });
    }

    fn panel_kiri(&mut self, ui: &mut Ui) {
        Panel::bottom("lapis").frame(Frame::new().inner_margin(egui::Margin { top: 8, ..Default::default() })).show(ui, |ui| {
            ui.label(seksi("Layers"));
            for (i, (n, c)) in [("Wireframe", tema::DOMAIN[1]), ("Komposit", tema::DOMAIN[2]), ("Block model", tema::DOMAIN[3]), ("Topografi", crate::app::WARNA_TOPO)].into_iter().enumerate().filter(|x| x.0 < 3 || self.topo.is_some()).collect::<Vec<_>>() {
                let r = ui.horizontal(|ui| {
                    let (k, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                    let nyala = self.lapis[i];
                    ui.painter().rect(k, 2.0, if nyala { c } else { Color32::TRANSPARENT }, Stroke::new(1.0, c), egui::StrokeKind::Inside);
                    ui.label(RichText::new(n).color(if nyala { tema::tx() } else { tema::redup() }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(if nyala { "on" } else { "off" }).monospace().color(tema::redup())));
                });
                if ui.interact(r.response.rect, ui.scope_id().with(("lapis", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.lapis[i] = !self.lapis[i];
                    self.kotor = true;
                }
            }
            ui.add_space(6.0);
            ui.label(seksi("Warna blok"));
            let lama = self.warna;
            egui::ComboBox::from_id_salt("warna").width(ui.available_width() - 8.0).height(300.0).selected_text(Warna::SEMUA.iter().find(|w| w.0 == self.warna).unwrap().1).show_ui(ui, |ui| {
                for (w, n) in Warna::SEMUA {
                    ui.selectable_value(&mut self.warna, w, n);
                }
            });
            self.kotor |= lama != self.warna;
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.label(seksi("Project tree"));
            ui.add_space(6.0);
            for k in Kelompok::SEMUA {
                let buka = self.kelompok == Some(k);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, tema::bd());
                }
                ui.painter().text(r.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, if buka { "▾" } else { "▸" }, FontId::proportional(12.0), tema::redup());
                ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, k.nama(), FontId::proportional(13.0), if buka { tema::tx() } else { tema::redup() });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, k.nama()));
                if resp.clicked() {
                    self.kelompok = if buka { None } else { Some(k) };
                    if !buka && self.simpul.kelompok() != k {
                        self.pilih_simpul(k.simpul()[0].0);
                    }
                }
                if buka {
                    for (s, n) in k.simpul() {
                        let (ket, siap) = self.keterangan(*s);
                        self.simpul_ui(ui, *s, n, ket, siap);
                    }
                    ui.add_space(6.0);
                }
            }
        });
    }
    /// Keterangan di kanan nama simpul; `false` = belum bisa dipakai dan keterangannya menyebut syaratnya.
    fn keterangan(&self, s: Simpul) -> (String, bool) {
        let jumlah = |n: usize| (if n == 0 { "belum ada".to_string() } else { nw_core::js::ribuan(n) }, true);
        let selesai = |x: bool| (if x { "selesai" } else { "" }.to_string(), true);
        let perlu = if self.k.isi.is_empty() {
            Some("perlu komposit")
        } else if self.b.isi.is_empty() {
            Some("perlu kriging")
        } else {
            None
        };
        let tolak = |t: &str| (t.to_string(), false);
        match s {
            Simpul::Bor => jumlah(self.bor.collar.len()),
            Simpul::Komposit => jumlah(self.k.isi.len()),
            Simpul::Blok => jumlah(self.b.isi.len()),
            Simpul::Wireframe => jumlah(self.mesh.len()),
            Simpul::Statistik => if self.ada_statistik() { selesai(false) } else { tolak("perlu data bor") },
            Simpul::Aoi => (if self.par.batas().is_empty() { "kotak" } else { "boundary" }.into(), true),
            Simpul::Section => if self.b.isi.is_empty() && self.mesh.is_empty() { tolak("perlu wireframe") } else { selesai(false) },
            Simpul::Domain | Simpul::Variogram | Simpul::Kriging if self.k.isi.is_empty() => tolak("perlu komposit"),
            Simpul::Domain => (if self.par.dari_wireframe { "wireframe" } else { "kolom" }.into(), true),
            Simpul::Variogram => {
                let isi = self.par.domain.iter().filter(|(n, p)| self.tanda.nama.contains(n) && p.vario.periksa().is_ok()).count();
                (format!("{isi}/{}", self.tanda.nama.len()), true)
            }
            Simpul::Kriging => (if self.krig.is_none() { "" } else if self.krig_lama() { "berubah" } else { "selesai" }.into(), true),
            _ if perlu.is_some() => tolak(perlu.unwrap()),
            Simpul::Klasifikasi => selesai(self.golongan.iter().any(|k| k.is_some())),
            Simpul::Simulasi => selesai(self.sim.is_some() && !self.basi),
            Simpul::Luc => selesai(self.luc.is_some() && !self.basi),
            Simpul::Validasi | Simpul::Kalibrasi | Simpul::Dukungan | Simpul::GradeTonase => selesai(self.hasil.is_some() && !self.basi),
        }
    }
    fn simpul_ui(&mut self, ui: &mut Ui, s: Simpul, n: &str, ket: String, siap: bool) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
        if self.simpul == s {
            ui.painter().rect_filled(r, 3.0, tema::sorot());
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 3.0, tema::bd());
        }
        ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, n, FontId::proportional(13.5), if siap { tema::tx() } else { tema::redup() });
        ui.painter().text(r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, ket, if siap { FontId::monospace(11.0) } else { FontId::proportional(11.0) }, tema::redup());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, n));
        if resp.clicked() {
            self.pilih_simpul(s);
        }
    }
    fn pilih_simpul(&mut self, s: Simpul) {
        self.simpul = s;
        self.tab = match s {
            Simpul::Aoi => Tab::Aoi,
            Simpul::Variogram => Tab::Vario,
            Simpul::Luc => Tab::Luc,
            Simpul::Klasifikasi => Tab::Klasifikasi,
            Simpul::Validasi => Tab::Validasi,
            Simpul::Kalibrasi => Tab::Kalibrasi,
            Simpul::GradeTonase | Simpul::Dukungan => Tab::GradeTonase,
            Simpul::Simulasi => Tab::Simulasi,
            Simpul::Section => Tab::Section,
            Simpul::Statistik => Tab::Statistik,
            _ => Tab::Tiga,
        };
        if self.sempit == Some(true) {
            (self.kiri, self.kanan) = (false, self.tab == Tab::Tiga || matches!(s, Simpul::Simulasi | Simpul::Luc | Simpul::Aoi | Simpul::Klasifikasi | Simpul::Validasi | Simpul::Section));
        }
    }

    // ------------------------------------------------------------ Properties

    fn panel_kanan(&mut self, ui: &mut Ui) {
        ui.label(seksi("Properties"));
        ui.add_space(4.0);
        match self.simpul {
            Simpul::Bor => self.prop_bor(ui),
            Simpul::Section => self.prop_section(ui),
            Simpul::Komposit => {
                ui.heading("Komposit");
                if self.k.isi.is_empty() {
                    return catatan(ui, "Belum ada komposit. Buka CSV komposit yang dipakai saat kriging.");
                }
                let c = self.k.catatan.clone();
                baris(ui, "Berkas", &self.k.nama);
                baris(ui, "Komposit terbaca", nw_core::js::ribuan(self.k.isi.len()));
                let lubang = self.k.isi.iter().map(|k| &k.lubang).filter(|l| !l.is_empty()).collect::<std::collections::HashSet<_>>().len();
                baris(ui, "Lubang bor", nw_core::js::ribuan(lubang));
                // tebakan dari judul kolom kadar; bisa dibetulkan di sini
                let lalu = (self.par.unsur.clone(), self.par.persen);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Unsur dan satuan").color(tema::redup()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("satuan").width(60.0).selected_text(self.par.satuan()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.par.persen, false, "g/t");
                            ui.selectable_value(&mut self.par.persen, true, "%");
                        });
                        ui.add(egui::TextEdit::singleline(&mut self.par.unsur).desired_width(60.0));
                    });
                });
                ui.separator();
                if lalu != (self.par.unsur.clone(), self.par.persen) {
                    self.setel_kelas();
                    self.kotor = true;
                }
                let (m, v) = nw_core::dukungan::rata_var(self.k.isi.iter().map(|k| (k.kadar, 1.0)));
                baris(ui, "Rata-rata", angka(m));
                baris(ui, "CV", angka(v.sqrt() / m));
                baris(ui, "Maksimum", angka(self.k.isi.iter().map(|k| k.kadar).fold(0.0, f64::max)));
                baris(ui, "Di bawah deteksi", format!("{} (dipakai ½ LOD)", c.di_bawah_deteksi));
                baris(ui, "Tanpa kadar", format!("{} dilewati", c.tanpa_kadar));
                baris(ui, "Tanpa koordinat", format!("{} dilewati", c.tanpa_koordinat));
                if c.berhimpit > 0 {
                    awas(ui, format!("{} komposit berada di koordinat yang sama. Periksa duplikat atau interval tumpang tindih.", c.berhimpit));
                }
            }
            Simpul::Blok => {
                ui.heading("Block model");
                if self.b.isi.is_empty() {
                    return catatan(ui, "Belum ada block model. Buka .mdl Surpac atau CSV, atau jalankan Kriging dari komposit dan wireframe.");
                }
                baris(ui, "Berkas", &self.b.nama);
                baris(ui, "Blok", nw_core::js::ribuan(self.b.isi.len()));
                baris(ui, "Tanpa kadar", nw_core::js::ribuan(self.b.catatan.tanpa_kadar));
                let u = self.b.isi[0].uk;
                let seragam = self.b.isi.iter().all(|b| b.uk == u);
                baris(ui, "Ukuran blok", if seragam { format!("{} × {} × {} m", u[0], u[1], u[2]) } else { "beragam (sub-blok)".into() });
                baris(ui, "Volume", format!("{} m³", ribuan(crate::estimasi::volume(&self.b.isi), 0)));
                let p = self.daftar_pass();
                baris(ui, "Pass", if p.iter().all(|p| p.is_empty()) { "tidak ada kolom".into() } else { p.join(", ") });
                baris(ui, "Density", if self.b_density { "dari kolom" } else if self.b.isi.iter().any(|b| b.density.is_some()) { "dari pengukuran" } else { "dari Domain" });
                let g = |k| self.golongan.iter().filter(|g| **g == Some(k)).count();
                if self.golongan.iter().all(|g| g.is_none()) {
                    baris(ui, "Klasifikasi", "belum ada");
                } else {
                    nw_core::kelas::Kelas::SEMUA.iter().for_each(|k| baris(ui, k.nama(), format!("{} blok", nw_core::js::ribuan(g(*k)))));
                }
                egui::CollapsingHeader::new("Atribut block model").show(ui, |ui| {
                    catatan(ui, self.daftar_atribut().join(", "));
                    catatan(ui, "Klasifikasi ikut ditulis ke .mdl dan CSV (klasifikasi dan klasifikasi_kode: 1 Measured, 2 Indicated, 3 Inferred, 0 belum ada), kecuali berkas asalnya sudah punya atribut kelas sendiri: atribut itu yang diperbarui.");
                });
                if let Some(f) = self.buka.as_ref().and_then(|b| b.berkas.as_ref()) {
                    baris(ui, "Atribut", format!("{}, semuanya disimpan", f.bm.atr.len()));
                    baris(ui, "Kelas", f.kelas.map_or("belum ada".into(), |k| format!("dari {}", f.bm.atr[k].nama)));
                    let u = f.bm.kisi.uk_induk();
                    baris(ui, "Blok induk", format!("{} × {} × {} m", angka(u[0]), angka(u[1]), angka(u[2])));
                    if f.bm.kisi.putar.is_some() {
                        baris(ui, "Rotasi", "ada, dipakai apa adanya");
                        awas(ui, ".mdl berotasi yang ditulis Wolf belum dicek di Surpac. Buka hasilnya di Surpac sebelum dipakai.");
                    }
                }
            }
            Simpul::Wireframe => {
                ui.heading("Wireframe domain");
                if let Some((m, _)) = &self.topo {
                    baris(ui, "Topografi", &m.nama);
                }
                if self.mesh.is_empty() {
                    return catatan(ui, "Belum ada wireframe domain. Untuk Surpac, pilih berkas .dtm dan .str bersamaan.");
                }
                let (mut hapus, mut topo) = (None, None);
                for i in 0..self.padat.len() {
                    let p = &self.padat[i];
                    let d = self.tanda.nama.iter().position(|n| *n == p.nama).unwrap_or(i) as u16;
                    ui.horizontal(|ui| {
                        ui.colored_label(self.warna_domain(Some(d)), "■");
                        ui.label(&p.nama);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("✕").on_hover_text("Keluarkan wireframe ini").clicked() {
                                hapus = Some(i);
                            }
                            ui.label(RichText::new(format!("{} m³", ribuan(p.volume, 0))).monospace());
                        });
                    });
                    if p.tepi_terbuka > 0 {
                        awas(ui, format!("Tidak tertutup: {} tepi terbuka. Volume dan penandaan domainnya bisa salah.", p.tepi_terbuka));
                        if ui.button("Jadikan topografi").on_hover_text("Blok di atas permukaan ini tidak dibuat.").clicked() {
                            topo = Some(i);
                        }
                    }
                    ui.separator();
                }
                if let Some(i) = topo {
                    self.jadikan_topo(i);
                } else if let Some(i) = hapus {
                    self.mesh.remove(i);
                    self.padat.remove(i);
                    self.par.dari_wireframe &= !self.mesh.is_empty();
                    self.data_berubah();
                }
                if !self.k.isi.is_empty() {
                    let luar = self.k.isi.iter().filter(|k| !self.padat.iter().any(|p| p.memuat(k.p))).count();
                    baris(ui, "Komposit di luar semua wireframe", format!("{} dari {}", nw_core::js::ribuan(luar), nw_core::js::ribuan(self.k.isi.len())));
                }
                catatan(ui, "Nama berkas dipakai sebagai nama domain.");
            }
            Simpul::Aoi => self.prop_aoi(ui),
            Simpul::Klasifikasi => self.prop_kelas(ui),
            Simpul::Validasi => self.prop_validasi(ui),
            Simpul::Domain => self.prop_domain(ui),
            Simpul::Variogram => self.prop_vario(ui),
            Simpul::Kalibrasi | Simpul::Dukungan => self.prop_kalibrasi(ui),
            Simpul::GradeTonase => self.prop_cutoff(ui),
            Simpul::Kriging => self.prop_kriging(ui),
            Simpul::Simulasi => self.prop_simulasi(ui),
            Simpul::Statistik => self.prop_statistik(ui),
            Simpul::Luc => self.prop_luc(ui),
        }
    }

    fn prop_domain(&mut self, ui: &mut Ui) {
        ui.heading("Domain");
        let lama = self.par.dari_wireframe;
        ui.radio_value(&mut self.par.dari_wireframe, false, "Dari kolom domain di CSV");
        ui.add_enabled_ui(!self.mesh.is_empty(), |ui| ui.radio_value(&mut self.par.dari_wireframe, true, "Dari wireframe"));
        if lama != self.par.dari_wireframe {
            self.pesan = None;
            self.data_berubah();
        }
        ui.add_space(6.0);
        let hitung = |t: &[Option<u16>], d: Option<u16>| t.iter().filter(|x| **x == d).count();
        egui::Grid::new("domain").num_columns(3).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for h in ["Domain", "Komposit", "Blok"] {
                ui.label(tebal(h));
            }
            ui.end_row();
            for d in (0..self.tanda.nama.len() as u16).map(Some).chain([None]) {
                ui.horizontal(|ui| {
                    ui.colored_label(self.warna_domain(d), "■");
                    ui.label(d.map_or("Di luar domain", |d| &self.tanda.nama[d as usize]));
                });
                ui.monospace(nw_core::js::ribuan(hitung(&self.tanda.komposit, d)));
                ui.monospace(nw_core::js::ribuan(hitung(&self.tanda.blok, d)));
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        if self.tanda.rangkap > 0 {
            awas(ui, format!("{} titik berada di lebih dari satu wireframe; dipakai wireframe yang lebih dulu dimuat.", self.tanda.rangkap));
        }
        if self.tanda.beda > 0 {
            awas(ui, format!("{} titik: kolom domain di CSV berbeda dengan wireframe.", self.tanda.beda));
        }
        catatan(ui, "Titik tengah komposit dan blok menentukan domainnya. Batas antar domain diperlakukan sebagai hard boundary.");
        ui.add_space(8.0);
        self.pilih_domain(ui);
        let Some(n) = self.tanda.nama.get(self.domain) else { return };
        let persen = self.par.persen;
        let p = self.par.domain.entry(n.clone()).or_default();
        let mut ubah = isian(ui, "Density", &mut p.density, 0.01, 0.5..=6.0, " t/m³");
        let mut pakai = p.top_cut.is_some();
        if ui.checkbox(&mut pakai, "Top-cut").changed() {
            p.top_cut = pakai.then_some(30.0);
            ubah = true;
        }
        if let Some(c) = &mut p.top_cut {
            ubah |= isian(ui, "Nilai top-cut", c, 0.1, 0.01..=10000.0, if persen { " %" } else { " g/t" });
        }
        catatan(ui, "Isi top-cut yang sama dengan saat kriging supaya perbandingannya adil.");
        self.par_ubah(ubah);
    }
    pub(crate) fn par_ubah(&mut self, ubah: bool) {
        if ubah {
            self.basi = true;
            // SMU, density, dan toleransi berlaku untuk semua unsur
            self.lembar.iter_mut().for_each(|l| l.basi = true);
            (self.pesan, self.tonase) = (None, None);
        }
    }
    pub(crate) fn pilih_domain(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Domain").color(tema::redup()));
            egui::ComboBox::from_id_salt("dom").selected_text(self.tanda.nama.get(self.domain).map_or("-", |n| n)).show_ui(ui, |ui| {
                for (i, n) in self.tanda.nama.iter().enumerate() {
                    ui.selectable_value(&mut self.domain, i, n);
                }
            });
        });
    }

    fn prop_vario(&mut self, ui: &mut Ui) {
        ui.heading("Variogram");
        self.pilih_domain(ui);
        let Some(n) = self.tanda.nama.get(self.domain).cloned() else { return catatan(ui, "Belum ada domain.") };
        let smu = self.par.smu;
        let v = &mut self.par.domain.entry(n.clone()).or_default().vario;
        let mut ubah = isian(ui, "Nugget", &mut v.nugget, 0.01, 0.0..=1e6, "");
        let mut hapus = None;
        let banyak = v.struktur.len() > 1;
        for (i, s) in v.struktur.iter_mut().enumerate() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tebal(format!("Struktur {}", i + 1)));
                let lama = s.jenis;
                egui::ComboBox::from_id_salt(("jenis", i)).selected_text(format!("{:?}", s.jenis)).show_ui(ui, |ui| {
                    for j in [Jenis::Spherical, Jenis::Exponential, Jenis::Gaussian] {
                        ui.selectable_value(&mut s.jenis, j, format!("{j:?}"));
                    }
                });
                ubah |= lama != s.jenis;
                if banyak && ui.small_button("✕").clicked() {
                    hapus = Some(i);
                }
            });
            ubah |= isian(ui, "Sill", &mut s.sill, 0.01, 0.0..=1e6, "");
            for (k, n) in ["Range major", "Range semi-major", "Range minor"].iter().enumerate() {
                ubah |= isian(ui, n, &mut s.range[k], 1.0, 0.0..=1e5, " m");
            }
        }
        if let Some(i) = hapus {
            v.struktur.remove(i);
            ubah = true;
        }
        if v.struktur.len() < 3 && ui.button("+ Struktur").clicked() {
            v.struktur.push(Struktur { jenis: Jenis::Spherical, sill: 0.0, range: v.struktur.last().map_or([0.0; 3], |s| s.range) });
            ubah = true;
        }
        ui.separator();
        ubah |= isian(ui, "Dip direction", &mut v.dip_dir, 1.0, 0.0..=360.0, "°");
        ubah |= isian(ui, "Dip", &mut v.dip, 1.0, 0.0..=90.0, "°");
        ubah |= isian(ui, "Pitch sumbu major", &mut v.pitch, 1.0, -90.0..=180.0, "°");
        if let Some((dd, dip, pitch)) = self.padat.iter().find(|w| w.nama == n).and_then(|w| w.arah()) {
            if ui.button("Arah dari wireframe").on_hover_text("Bidang terbaik lewat titik-titik wireframe domain ini; sumbu major = arah terpanjangnya.").clicked() {
                (v.dip_dir, v.dip, v.pitch) = (libm_bulat(dd), libm_bulat(dip), libm_bulat(pitch));
                ubah = true;
            }
        }
        catatan(ui, "Pitch diukur di bidang vein, dari strike (dip direction - 90°) ke arah bawah. Range Exponential dan Gaussian = range praktis.");
        ui.separator();
        match v.periksa() {
            Err(e) => awas(ui, format!("{n}: {e}.")),
            Ok(()) => {
                let sill = v.sill();
                let maks = v.struktur.iter().flat_map(|s| s.range).fold(0.0, f64::max) * 1.2;
                let sumbu = v.sumbu();
                let g: Vec<Garis> = [("major", tema::emas()), ("semi", tema::pri()), ("minor", tema::DOMAIN[2])]
                    .into_iter()
                    .enumerate()
                    .map(|(k, (nama, warna))| Garis {
                        nama,
                        warna,
                        putus: false,
                        titik: (0..=120).map(|i| maks * i as f64 / 120.0).map(|h| [h, if h == 0.0 { 0.0 } else { (sill - v.kovarians(sumbu[k].map(|a| a * h), &sumbu)) / sill }]).collect(),
                    })
                    .collect();
                grafik::garis(ui, 190.0, "Jarak (m)", "γ / sill", &g, None, None);
                baris(ui, "Target f pada SMU", angka(v.faktor_f(smu)));
                catatan(ui, format!("f = varians blok {} × {} × {} m dibagi varians komposit. Pakai variogram kadar asli; variogram normal scores hanya perkiraan.", smu[0], smu[1], smu[2]));
            }
        }
        self.par_ubah(ubah);
    }

    fn prop_kalibrasi(&mut self, ui: &mut Ui) {
        ui.heading(if self.simpul == Simpul::Kalibrasi { "Kalibrasi pass" } else { "Change of support" });
        let mut ubah = false;
        for (k, n) in ["SMU timur (X)", "SMU utara (Y)", "SMU tinggi (Z)"].iter().enumerate() {
            ubah |= isian(ui, n, &mut self.par.smu[k], 0.5, 0.1..=1000.0, " m");
        }
        if self.simpul == Simpul::Kalibrasi {
            let mut t = self.par.toleransi * 100.0;
            if isian(ui, "Toleransi varians", &mut t, 1.0, 1.0..=50.0, " %") {
                self.par.toleransi = t / 100.0;
                ubah = true;
            }
        }
        if self.simpul == Simpul::Dukungan {
            ubah |= self.isian_info(ui);
        }
        self.par_ubah(ubah);
        ui.separator();
        if self.simpul == Simpul::Kalibrasi {
            catatan(ui, "Nisbah varians = varians kriging dibagi varians nearest neighbour. Kriging yang terkalibrasi punya nisbah yang mendekati target f dari variogram.");
            catatan(ui, format!("Tidak dinilai bila kurang dari {MIN_BLOK} blok atau {MIN_KOMPOSIT} komposit."));
            return;
        }
        if let Some(h) = &self.hasil {
            for d in &h.domain {
                ui.label(tebal(&d.nama));
                baris(ui, "f (varians blok / komposit)", angka(d.f));
                baris(ui, "r (koefisien DGM)", angka(d.r));
                if let Some((f, r)) = d.info {
                    baris(ui, "f dengan information effect", angka(f));
                    baris(ui, "r dengan information effect", angka(r));
                }
            }
        }
        catatan(ui, "Kadar komposit di-decluster dengan volume nearest neighbour, lalu dipindah ke ukuran SMU dengan discrete Gaussian model (DGM).");
        awas(ui, "DGM bisa meleset bila kadar terputus tajam di dalam satu domain, misalnya bonanza shoot bercampur halo. Pisahkan domainnya lebih dulu.");
    }

    /// Pilihan information effect; benar bila berubah.
    fn isian_info(&mut self, ui: &mut Ui) -> bool {
        let mut pakai = self.par.info.is_some();
        let mut ubah = ui.checkbox(&mut pakai, "Information effect").on_hover_text("Saat menambang, ore dan waste dipilih dari taksiran grade control, bukan dari kadar sebenarnya. Sebagian ore terbuang dan sebagian waste ikut terambil.").changed();
        if ubah {
            self.par.info = pakai.then_some(self.par.smu);
        }
        if let Some(j) = &mut self.par.info {
            for (k, n) in ["Spasi GC timur (X)", "Spasi GC utara (Y)", "Spasi GC tinggi (Z)"].iter().enumerate() {
                ubah |= isian(ui, n, &mut j[k], 0.5, 0.1..=1000.0, " m");
            }
            catatan(ui, "Spasi data grade control yang akan dipakai saat menambang. Sampelnya dianggap semutu komposit bor. Berlaku juga untuk UC dan LUC.");
        }
        ubah
    }

    fn prop_kriging(&mut self, ui: &mut Ui) {
        ui.heading("Kriging");
        catatan(ui, "Ordinary kriging per domain. Blok yang belum terisi diteruskan ke pass berikutnya.");
        if self.par_lama {
            awas(ui, PAR_LAMA);
        }
        self.pilih_mode(ui);
        self.pilih_domain(ui);
        let Some(n) = self.tanda.nama.get(self.domain).cloned() else { return catatan(ui, "Belum ada domain. Buka komposit dan wireframe.") };
        ui.horizontal(|ui| {
            ui.label("Tipe deposit");
            if ui.button("Vein").on_hover_text("Mengisi nilai awal semua domain: pass 2 / 3 / 4 × range, paling banyak 4 komposit per lubang, blok seperdelapan spasi bor ke semua arah. Semua tetap bisa diubah.").clicked() {
                self.terapkan_tipe(Tipe::Vein);
            }
            if ui.button("Laterit").on_hover_text("Mengisi nilai awal semua domain: pass 1 / 2 / 3 × range, paling banyak 2 komposit per lubang, blok selebar seperdelapan spasi bor dan setinggi komposit. Semua tetap bisa diubah.").clicked() {
                self.terapkan_tipe(Tipe::Laterit);
            }
        });
        let d = self.par.domain.entry(n.clone()).or_default();
        let range = d.vario.struktur.iter().rev().find(|s| s.sill > 0.0).map(|s| s.range);
        let banyak = d.pas.len() > 1;
        let mut hapus = None;
        for (i, p) in d.pas.iter_mut().enumerate() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tebal(format!("Pass {}", i + 1)));
                if let Some(r) = range {
                    catatan(ui, r.map(|r| angka(r * p.radius)).join(" × ") + " m");
                }
                if banyak && ui.small_button("✕").on_hover_text("Hapus pass ini").clicked() {
                    hapus = Some(i);
                }
            });
            isian(ui, "Radius", &mut p.radius, 0.05, 0.05..=20.0, " × range");
            isian(ui, "Minimum komposit", &mut p.min, 0.1, 1..=MAKS, "");
            p.maks = p.maks.max(p.min);
            isian(ui, "Maksimum komposit", &mut p.maks, 0.1, p.min..=MAKS, "");
            isian(ui, "Maksimum per lubang (0 = bebas)", &mut p.per_lubang, 0.1, 0..=MAKS, "");
        }
        if let Some(i) = hapus {
            d.pas.remove(i);
        }
        if d.pas.len() < 5 && ui.button("+ Pass").clicked() {
            let p = d.pas.last().copied().unwrap_or(Pas { radius: 0.5, min: 3, maks: 16, per_lubang: 4 });
            d.pas.push(Pas { radius: p.radius * 2.0, ..p });
        }
        ui.separator();
        let buat = !self.memperbarui();
        if buat {
            let u = self.par.blok();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Blok {} × {} × {} m{}", angka(u[0]), angka(u[1]), angka(u[2]), if self.par.sub > 0 { format!(", sub-blok ÷{}", 1 << self.par.sub) } else { String::new() }));
                if ui.button("Ubah").clicked() {
                    self.ke(Simpul::Aoi, Tab::Aoi);
                }
            });
        }
        if !self.lembar.is_empty() {
            let t = format!("Semua unsur: {}", self.daftar_unsur().join(", "));
            ui.checkbox(&mut self.semua_unsur, t);
            let belum = self.unsur_belum().join(", ");
            if self.semua_unsur && !belum.is_empty() {
                awas(ui, format!("Variogram {belum} belum diisi, jadi dilewati. Pilih unsurnya di bilah atas, lalu isi atau pas variogramnya."));
            }
        }
        if let Err(e) = self.par.domain[&n].vario.periksa() {
            awas(ui, format!("{n}: {e}."));
        }
        let siap = !self.k.isi.is_empty() && (!buat || !self.mesh.is_empty());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let kurang = "Perlu komposit, dan wireframe atau block model";
            if ui.add_enabled(siap, utama("Setel otomatis")).on_disabled_hover_text(kurang).clicked() {
                self.mulai_kriging(true, self.semua_unsur);
            }
            if ui.add_enabled(siap, egui::Button::new("Jalankan apa adanya")).on_disabled_hover_text(kurang).clicked() {
                self.mulai_kriging(false, self.semua_unsur);
            }
        });
        catatan(ui, "Setel otomatis mencari maksimum komposit tiap pass yang membuat varians paling dekat ke target f, untuk semua domain. Pass dengan data terlalu sedikit tidak diubah.");
        catatan(ui, if buat { if self.par.lingkup == Lingkup::Boundary { "Blok dibuat di dalam wireframe dan boundary." } else { "Blok dibuat di dalam wireframe dan AOI." } } else { "Memperbarui block model yang dibuka. Berkas aslinya tidak berubah; hasilnya disimpan sebagai .mdl baru lewat Laporan." });
        awas(ui, "Kriging yang disetel ke target f cocok untuk tonase dan kadar global, bukan untuk menentukan ore per blok saat grade control.");
    }

    fn prop_simulasi(&mut self, ui: &mut Ui) {
        ui.heading("Simulasi");
        self.pilih_cara(ui);
        let p = &mut self.par.simulasi;
        isian(ui, "Realisasi", &mut p.realisasi, 1.0, MIN_REALISASI..=MAKS_REALISASI, "");
        isian(ui, "Benih acak", &mut p.benih, 0.1, 1..=999_999, "");
        ui.add_space(4.0);
        if ui.add_enabled(self.siap(), utama("Jalankan simulasi")).on_disabled_hover_text("Perlu komposit dan block model").clicked() {
            self.mulai_simulasi();
        }
        catatan(ui, "Kadar tiap blok disimulasikan berkali-kali dan selalu menghormati data bor. Benih yang sama memberi angka yang sama.");
        if cfg!(target_arch = "wasm32") {
            catatan(ui, "Di browser hitungan ini lebih lama. Biarkan tab ini tetap terbuka.");
        }
        ui.separator();
        for (n, t) in [("P10", "nilai rendah: hanya 10 % realisasi di bawahnya"), ("P50", "nilai tengah"), ("P90", "nilai tinggi: 90 % realisasi di bawahnya")] {
            ui.horizontal_wrapped(|ui| {
                ui.label(tebal(n));
                catatan(ui, t);
            });
        }
        if let Some(s) = &self.sim {
            ui.separator();
            baris(ui, "Hasil di layar", s.par.cara.nama());
            if s.par != self.par.simulasi {
                awas(ui, "Pilihan simulasi berubah sejak hasil ini. Jalankan simulasi lagi.");
            }
            ui.label(tebal("Varians blok simulasi"));
            for d in &s.domain {
                baris(ui, &d.nama, format!("{} (target {})", angka(d.nisbah), angka(d.f)));
                if (d.nisbah / d.f - 1.0).abs() > 0.3 {
                    awas(ui, format!("{}: jauh dari target f. Periksa variogram, terutama nugget dan range, terhadap data komposit.", d.nama));
                }
            }
        }
        ui.separator();
        awas(ui, "Rentang ini agak terlalu sempit. Pada 40 endapan buatan, nilai sebenarnya masuk P10 – P90 sekitar 7 dari 10 kali, bukan 8. Kesalahan variogram dan wireframe belum ikut dihitung.");
        catatan(ui, "Rentang berlaku untuk seluruh domain, bukan per bulan produksi. Bukan dasar otomatis kelas Measured atau Indicated (JORC / KCMI).");
    }

    fn prop_cutoff(&mut self, ui: &mut Ui) {
        ui.heading("Grade-tonase");
        ui.label(RichText::new(format!("Daftar cut-off ({})", self.par.satuan())).color(tema::redup()));
        let id = ui.scope_id().with("cutoff");
        let asli = self.par.cutoff.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("; ");
        let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| asli.clone());
        let r = ui.add(egui::TextEdit::multiline(&mut t).desired_rows(3).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
        let l: Option<Vec<f64>> = t.split([';', ' ', '\n']).filter(|s| !s.trim().is_empty()).map(nw_core::data::angka).collect();
        let l = l.filter(|l| !l.is_empty());
        if r.changed() {
            ui.data_mut(|d| d.insert_temp(id, t.clone()));
            // langsung dipakai: klik ke simpul lain menghilangkan kotak ini sebelum lost_focus terbaca
            if let Some(l) = l.clone().filter(|l| *l != self.par.cutoff) {
                self.par.cutoff = l;
                self.par_ubah(true);
            }
        }
        if !r.has_focus() && ui.data_mut(|d| d.remove_temp::<String>(id)).is_some() && l.is_none() {
            self.gagal("Daftar cut-off harus berisi angka, dipisah titik koma");
        }
        if ui.button("Daftar bawaan (0 – 5, tiap 0,25)").clicked() {
            self.par.cutoff = Par::default().cutoff;
            self.par_ubah(true);
        }
        catatan(ui, "Pisahkan dengan titik koma.");
        ui.separator();
        for (n, w, t) in [
            ("Kriging", tema::pri(), "block model di layar"),
            ("Teori SMU", tema::emas(), "yang semestinya pada ukuran SMU, menurut variogram dan komposit"),
            ("Nearest neighbour", NN, "pada ukuran komposit, tanpa dilusi internal"),
        ]
        .into_iter()
        .chain(self.luc.is_some().then_some(("UC", tema::DOMAIN[2], "kadar SMU di dalam tiap panel, dari tab UC & LUC")))
        {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(w, "■");
                ui.label(tebal(n));
                ui.label(RichText::new(t).size(12.0).color(tema::redup()));
            });
        }
        ui.separator();
        catatan(ui, "Angka ini bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi dan pelaporan JORC / KCMI tetap wewenang Competent Person.");
    }

    // ------------------------------------------------------------ tengah

    fn tengah(&mut self, ui: &mut Ui) {
        Panel::top("tab").frame(bingkai(tema::bilah())).show(ui, |ui| {
            ui.horizontal(|ui| {
                let k = self.kelompok.unwrap_or(self.simpul.kelompok());
                for (t, n, s) in std::iter::once(&(Tab::Tiga, "3D", None)).chain(k.tab()) {
                    let (t, n, s) = (*t, *n, *s);
                    if ui.add(egui::Button::selectable(self.tab == t, n)).clicked() {
                        self.tab = t;
                        if let Some(s) = s {
                            self.simpul = s;
                        }
                    }
                }
            });
        });
        (self.area, self.lebar_layar) = (ui.available_rect_before_wrap(), ui.ctx().content_rect().width());
        if self.tab == Tab::Tiga {
            return self.pandangan(ui);
        }
        if self.tab == Tab::Aoi {
            return self.isi_denah(ui);
        }
        if self.tab == Tab::Section {
            return self.isi_section(ui);
        }
        if self.tab == Tab::Statistik {
            return self.isi_statistik(ui);
        }
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(16).show(ui, |ui| {
                match self.tab {
                    Tab::TopCut => return self.isi_topcut(ui),
                    Tab::Luc => return self.isi_luc(ui),
                    Tab::Simulasi if self.sim.is_none() => return self.simulasi_kosong(ui),
                    Tab::Vario => return self.isi_vario(ui),
                    Tab::Klasifikasi => return self.isi_klasifikasi(ui),
                    Tab::Validasi => return self.isi_validasi(ui),
                    _ => {}
                }
                if self.hasil.is_none() {
                    ui.label(tebal("Belum ada hasil").size(17.0));
                    catatan(ui, if !self.siap() { "Buka komposit dan block model, isi variogram tiap domain, lalu tekan Hitung." } else { "Isi variogram tiap domain, lalu tekan Hitung." });
                    for (n, p) in self.tanda.nama.iter().filter_map(|n| Some((n, self.par.domain.get(n)?))) {
                        if let Err(e) = p.vario.periksa() {
                            awas(ui, format!("{n}: {e}"));
                        }
                    }
                    if ui.button("Isi variogram").clicked() {
                        self.simpul = Simpul::Variogram;
                        (self.kiri, self.kanan) = (self.kiri && self.sempit != Some(true), true);
                    }
                    return;
                }
                if self.basi {
                    awas(ui, "Parameter berubah sejak hitungan ini. Tekan Hitung untuk memperbarui.");
                }
                if self.krig_lama() {
                    awas(ui, "Data atau parameter berubah sejak kriging terakhir. Jalankan kriging lagi.");
                }
                match self.tab {
                    Tab::Kalibrasi => self.isi_kalibrasi(ui),
                    Tab::Simulasi => self.isi_simulasi(ui),
                    _ => self.isi_gt(ui),
                }
            });
        });
    }

    fn isi_kalibrasi(&mut self, ui: &mut Ui) {
        let h = self.hasil.as_ref().unwrap();
        let terlihat = ui.clip_rect().width() - 32.0;
        // putusan lebih dulu; satu domain tanpa kolom pass dinilai sebagai satu pass
        let dinilai: Vec<_> = h.domain.iter().flat_map(|d| d.kal.iter().filter(|k| k.pas.is_some() || d.kal.len() == 1)).filter(|k| k.putusan != Putusan::DataKurang).collect();
        let setel = dinilai.iter().filter(|k| k.putusan != Putusan::Sesuai).count();
        ui.label(tebal(match (dinilai.len(), setel) {
            (0, _) => "Data belum cukup untuk menilai kriging".to_string(),
            (n, 0) => format!("Semua {n} pass sesuai target"),
            (n, s) => format!("{s} dari {n} pass perlu disetel ulang"),
        }).size(24.0));
        catatan(ui, "Batang = nisbah varians kriging. Garis putih = target f. Pita biru = toleransi.");
        ui.add_space(12.0);
        let lebar = (ui.clip_rect().width().min(ui.available_width()) - 545.0).clamp(170.0, 420.0);
        let maks = h.domain.iter().flat_map(|d| d.kal.iter().map(|k| k.nisbah).chain([d.f * 1.5])).filter(|v| v.is_finite()).fold(0.1, f64::max);
        egui::Grid::new("kal").striped(true).spacing([16.0, 8.0]).show(ui, |ui| {
            for t in ["Domain", "Pass", "Blok", "Nisbah varians", "", "Target f", "Bias rata-rata", "Hasil"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for d in &h.domain {
                for k in &d.kal {
                    let c = warna_putusan(k.putusan);
                    match &k.pas {
                        None => ui.label(tebal(&d.nama)),
                        Some(_) => ui.label(""),
                    };
                    ui.label(k.pas.as_deref().unwrap_or("Semua"));
                    ui.monospace(nw_core::js::ribuan(k.blok));
                    grafik::batang(ui, lebar, k.nisbah, d.f, self.par.toleransi, maks, c);
                    ui.monospace(angka(k.nisbah));
                    ui.monospace(angka(d.f));
                    let b = k.bias() * 100.0;
                    let tb = RichText::new(persen(b, 1)).monospace();
                    ui.label(if b.abs() > 5.0 { tb.color(tema::awas()) } else { tb });
                    ui.colored_label(c, k.putusan.teks()).on_hover_text(k.putusan.saran());
                    ui.end_row();
                }
            }
        });
        ui.add_space(12.0);
        // tabel boleh digulir ke samping, tetapi saran harus terbaca utuh
        ui.allocate_ui(vec2(terlihat, 0.0), |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.label(tebal("Yang perlu dilihat"));
            let mut ada = false;
            for d in &h.domain {
                for k in d.kal.iter().filter(|k| k.pas.is_some() || d.kal.len() == 1) {
                    let n = format!("{}{}", d.nama, k.pas.as_ref().map_or(String::new(), |p| format!(" pass {p}")));
                    if k.putusan != Putusan::Sesuai {
                        ada = true;
                        // nomor pass dari kriging aplikasi ini = urutan di parameternya
                        let pas = self.krig.as_ref().and_then(|p| p.domain.get(&d.nama)?.pas.get(k.pas.as_ref()?.parse::<usize>().ok()?.checked_sub(1)?));
                        let (mentok, dasar) = (pas.is_some_and(|p| p.maks == MAKS), pas.is_some_and(|p| p.maks == p.min));
                        let saran = if mentok && k.putusan == Putusan::TerlaluBeragam { "Batas 40 komposit sudah terpakai. Naikkan maksimum per lubang, atau periksa nugget dan range variogram." } else if dasar && k.putusan == Putusan::TerlaluHalus { Putusan::SARAN_MIN } else { k.putusan.saran_sesudah(self.krig.is_some() && self.krig_setel) };
                        ui.label(format!("• {n}: {}. {saran}", k.putusan.teks().to_lowercase()));
                    }
                    if k.bias().abs() > 0.05 {
                        ada = true;
                        ui.label(format!("• {n}: rata-rata kriging {} % {} nearest neighbour. Periksa sebaran bor dan ekstrapolasi.", ribuan(k.bias().abs() * 100.0, 1), if k.bias() > 0.0 { "di atas" } else { "di bawah" }));
                    }
                }
            }
            for (n, a) in &h.lewat {
                ada = true;
                awas(ui, format!("• {n} tidak dihitung: {a}."));
            }
            if !ada {
                ui.label("Semua pass sesuai target dan tanpa bias berarti.");
            }
        });
    }

    fn isi_gt(&mut self, ui: &mut Ui) {
        let (sat, (mb, mt)) = (self.par.satuan(), self.par.metal());
        let co = format!("Cut-off ({sat})");
        let h = self.hasil.as_ref().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.label(tebal("Grade-tonase").size(17.0));
            ui.add_space(8.0);
            for (i, n) in std::iter::once((None, "Total")).chain(h.domain.iter().enumerate().map(|(i, d)| (Some(i), d.nama.as_str()))) {
                if ui.add(egui::Button::selectable(self.gt == i, n)).clicked() {
                    self.gt = i;
                }
            }
        });
        let d = self.gt.and_then(|i| h.domain.get(i));
        let k: &Kurva = d.map_or(&h.total, |d| &d.kurva);
        let uc = self.luc.as_ref().and_then(|l| d.map_or(Some(&l.uc), |d| l.domain.iter().find(|x| x.nama == d.nama).map(|x| &x.uc)));
        let seri = |f: &dyn Fn(&nw_core::hitung::Titik) -> f64| -> Vec<Garis<'static>> {
            [("Kriging", tema::pri(), false, &k.kriging), ("Teori SMU", tema::emas(), false, &k.smu), ("Nearest neighbour", NN, true, &k.nn)]
                .into_iter()
                .chain((!k.info.is_empty()).then_some(("SMU, information effect", tema::merah(), false, &k.info)))
                .chain(uc.map(|u| ("UC", tema::DOMAIN[2], false, u)))
                .map(|(nama, warna, putus, t)| Garis { nama, warna, putus, titik: h.cutoff.iter().zip(t).map(|(c, t)| [*c, f(t)]).collect() })
                .collect()
        };
        ui.add_space(6.0);
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(lebar, 0.0), |ui| {
            grafik::garis(ui, 230.0, &co, "Tonase (kt)", &seri(&|t| t.ton / 1000.0), None, None);
            ui.add_space(6.0);
            grafik::garis(ui, 230.0, &co, &format!("Kadar {} ({sat})", self.par.unsur), &seri(&|t| t.kadar()), None, None);
        });
        if !k.info.is_empty() {
            ui.add_space(10.0);
            ui.label(tebal("Pengaruh information effect"));
            egui::Grid::new("info").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for t in ["Cut-off".into(), "kt SMU".into(), "dengan info".into(), format!("{sat} SMU"), "dengan info".into(), format!("{mt} SMU"), "dengan info".into(), "Selisih metal".into()] {
                    ui.label(tebal(t));
                }
                ui.end_row();
                for (i, c) in h.cutoff.iter().enumerate().filter(|x| k.info[x.0].ton > 0.0) {
                    let (a, b) = (k.smu[i], k.info[i]);
                    ui.monospace(ribuan(*c, 2));
                    for (x, y, d) in [(a.ton / 1e3, b.ton / 1e3, 0), (a.kadar(), b.kadar(), 2), (a.metal / mb, b.metal / mb, 1)] {
                        ui.monospace(ribuan(x, d));
                        ui.monospace(ribuan(y, d));
                    }
                    ui.label(RichText::new(persen((b.metal / a.metal - 1.0) * 100.0, 0)).monospace().color(tema::redup()));
                    ui.end_row();
                }
            });
        }
        ui.add_space(10.0);
        ui.label(tebal("Kriging dibanding teori SMU"));
        egui::Grid::new("gt").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Cut-off".into(), "kt kriging".into(), "kt SMU".into(), "Selisih".into(), format!("{sat} kriging"), format!("{sat} SMU"), "Selisih".into(), format!("{mt} kriging"), format!("{mt} SMU"), "Selisih".into()] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for (i, c) in h.cutoff.iter().enumerate() {
                let (a, b) = (k.kriging[i], k.smu[i]);
                ui.monospace(ribuan(*c, 2));
                for (x, y, d) in [(a.ton / 1e3, b.ton / 1e3, 0), (a.kadar(), b.kadar(), 2), (a.metal / mb, b.metal / mb, 1)] {
                    ui.monospace(ribuan(x, d));
                    ui.monospace(ribuan(y, d));
                    let s = (x / y - 1.0) * 100.0;
                    let t = RichText::new(persen(s, 0)).monospace();
                    ui.label(if s.abs() > 10.0 { t.color(tema::awas()) } else { t.color(tema::redup()) });
                }
                ui.end_row();
            }
        });
    }

    /// Tab Simulasi sebelum simulasi dijalankan.
    fn simulasi_kosong(&mut self, ui: &mut Ui) {
        ui.label(tebal("Simulasi belum dijalankan").size(17.0));
        ui.label("Simulasi terpisah dari kriging, jadi tab ini tetap kosong sesudah kriging selesai. Hasilnya rentang P10, P50, P90 untuk tonase, kadar, dan metal.");
        ui.add_space(6.0);
        if self.k.isi.is_empty() {
            return awas(ui, "Belum ada komposit. Buka data bor atau komposit dulu.");
        }
        if self.b.isi.is_empty() {
            awas(ui, "Belum ada blok untuk disimulasikan. Jalankan Kriging dulu, atau buka block model.");
            if ui.button("Ke Kriging").clicked() {
                self.simpul = Simpul::Kriging;
                (self.kiri, self.kanan) = (self.kiri && self.sempit != Some(true), true);
            }
            return;
        }
        self.pilih_cara(ui);
        ui.add_space(6.0);
        if self.kerja.is_none() && ui.add(utama("Jalankan simulasi")).clicked() {
            self.mulai_simulasi();
        }
    }
    fn pilih_cara(&mut self, ui: &mut Ui) {
        ui.label("Metode");
        for c in CaraSim::SEMUA {
            ui.radio_value(&mut self.par.simulasi.cara, c, c.nama());
        }
        catatan(ui, match self.par.simulasi.cara {
            CaraSim::TurningBands => "Medan acak dibuat dari banyak garis, lalu dikondisikan ke komposit dengan kriging. Ringan di memori, cocok untuk model besar.",
            CaraSim::Sgs => "Titik di dalam blok diisi satu per satu menurut urutan acak, dari komposit dan titik yang sudah terisi. Memakai memori lebih banyak.",
        });
    }
    fn isi_simulasi(&mut self, ui: &mut Ui) {
        let (sat, (mb, mt)) = (self.par.satuan(), self.par.metal());
        let co = format!("Cut-off ({sat})");
        let (Some(h), Some(s)) = (&self.hasil, &self.sim) else { return };
        ui.horizontal_wrapped(|ui| {
            ui.label(tebal("Rentang P10 – P90").size(17.0));
            ui.add_space(8.0);
            for (i, n) in std::iter::once((None, "Total")).chain(h.domain.iter().enumerate().map(|(i, d)| (Some(i), d.nama.as_str()))) {
                if ui.add(egui::Button::selectable(self.gt == i, n)).clicked() {
                    self.gt = i;
                }
            }
        });
        let d = self.gt.and_then(|i| h.domain.get(i));
        let k = d.map_or(&h.total, |d| &d.kurva).kriging.as_slice();
        let Some(r) = d.map_or(Some(&s.total), |d| s.domain.iter().find(|x| x.nama == d.nama).map(|x| &x.rentang)) else {
            return awas(ui, "Domain ini tidak disimulasikan.");
        };
        // cut-off yang masih punya tonase
        let isi: Vec<usize> = (0..s.cutoff.len()).filter(|&i| r[i].ton[1] > 0.0).collect();
        let dalam = |v: f64, r: [f64; 3]| (r[0] * (1.0 - 1e-9)..=r[2] * (1.0 + 1e-9)).contains(&v);
        let n = isi.iter().filter(|&&i| dalam(k[i].metal, r[i].metal)).count();
        ui.label(format!("Metal kriging berada di dalam P10 – P90 pada {n} dari {} cut-off. {}, {} realisasi.", isi.len(), s.par.cara.nama(), s.par.realisasi));
        type Ambil<'a> = &'a dyn Fn(usize) -> ([f64; 3], f64);
        let seri = |f: Ambil| -> Vec<Garis<'static>> {
            [("P10", tema::emas(), true), ("P50", tema::emas(), false), ("P90", tema::emas(), true), ("Kriging", tema::pri(), false)]
                .into_iter()
                .enumerate()
                .map(|(j, (nama, warna, putus))| Garis { nama, warna, putus, titik: isi.iter().map(|&i| { let (p, k) = f(i); [s.cutoff[i], if j < 3 { p[j] } else { k }] }).collect() })
                .collect()
        };
        ui.add_space(6.0);
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(lebar, 0.0), |ui| {
            grafik::garis(ui, 230.0, &co, "Tonase (kt)", &seri(&|i| (r[i].ton.map(|t| t / 1e3), k[i].ton / 1e3)), None, Some((0, 2)));
            ui.add_space(6.0);
            grafik::garis(ui, 230.0, &co, &format!("Metal ({mt})"), &seri(&|i| (r[i].metal.map(|t| t / mb), k[i].metal / mb)), None, Some((0, 2)));
        });
        ui.add_space(10.0);
        egui::Grid::new("sim").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Cut-off".into(), "kt P10".into(), "P50".into(), "P90".into(), "Kriging".into(), format!("{sat} P10"), "P50".into(), "P90".into(), "Kriging".into(), format!("{mt} P10"), "P50".into(), "P90".into(), "Kriging".into()] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for &i in &isi {
                ui.monospace(ribuan(s.cutoff[i], 2));
                for (p, v, bagi, d) in [(r[i].ton, k[i].ton, 1e3, 0), (r[i].kadar, k[i].kadar(), 1.0, 2), (r[i].metal, k[i].metal, mb, 1)] {
                    p.iter().for_each(|p| { ui.monospace(ribuan(p / bagi, d)); });
                    ui.label(RichText::new(ribuan(v / bagi, d)).monospace().color(if dalam(v, p) { tema::pri() } else { tema::awas() }));
                }
                ui.end_row();
            }
        });
        catatan(ui, "Kriging berwarna jingga = di luar rentang P10 – P90.");
    }

    fn pandangan(&mut self, ui: &mut Ui) {
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if r.width() < 10.0 || r.height() < 10.0 {
            return;
        }
        if std::mem::take(&mut self.muat) {
            if let Some(mut g) = self.batas() {
                (0..6).for_each(|i| g[i] -= self.asal[i / 2]);
                self.kamera.muat(g, r, 1.0);
            }
            // asal adegan baru dihitung sesudah bingkai ini
            self.muat = self.kotor;
        }
        let jari = ui.input(|i| i.multi_touch());
        if let Some(j) = jari {
            self.kamera.geser(j.translation_delta, r, 1.0);
            self.kamera.dekat(1.0 / j.zoom_delta as f64, Some(j.center_pos), r, 1.0);
        } else if resp.dragged() {
            let d = resp.drag_delta();
            if resp.dragged_by(PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) { self.kamera.putar(d) } else { self.kamera.geser(d, r, 1.0) }
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta().y);
            if s != 0.0 {
                self.kamera.dekat((-s as f64 * 0.0022).exp(), resp.hover_pos(), r, 1.0);
            }
            if ui.input(|i| i.key_pressed(Key::F)) {
                self.muat = true;
            }
        }
        if !self.gpu {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "Tampilan 3D tidak tersedia di perangkat ini", FontId::proportional(14.0), tema::redup());
            return;
        }
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            r,
            Gambar { mvp: self.kamera.proyeksi(r, 1.0).as_mat4(), op: if self.lapis[2] && !self.adegan.kotak.is_empty() { 0.22 } else { 0.9 }, layar: [r.width(), r.height()], adegan: self.adegan.clone() },
        ));
        self.legenda(ui, r);
        self.kompas(ui, r);
        self.jendela_saring(ui.ctx(), r);
    }
    /// Tombol kecil di pojok kanan atas `sudut` untuk mengecilkan (–) atau membuka (+) isi viewport.
    fn kecilkan(&mut self, ui: &Ui, i: usize, sudut: Pos2, nama: &str) {
        let k = Rect::from_min_size(sudut - vec2(26.0, 0.0), vec2(26.0, 26.0));
        let t = if self.ringkas[i] { format!("Tampilkan {nama}") } else { format!("Kecilkan {nama}") };
        let resp = ui.interact(k, ui.scope_id().with(("ringkas", i)), Sense::click()).on_hover_text(t).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            self.ringkas[i] = !self.ringkas[i];
        }
        let c = if resp.hovered() { tema::tx() } else { tema::redup() };
        ui.painter().text(k.center(), Align2::CENTER_CENTER, if self.ringkas[i] { "+" } else { "–" }, FontId::proportional(16.0), c);
    }
    /// Tulisan lima kelas kadar.
    pub(crate) fn nama_kelas(&self) -> [String; 5] {
        nama_kelas(&self.kelas)
    }
    /// Judul dan isi legenda untuk pilihan Warna blok yang sedang dipakai.
    pub(crate) fn isi_legenda(&self) -> (String, Vec<(Color32, String)>) {
        match self.warna {
            Warna::Domain => ("Domain".into(), self.tanda.nama.iter().enumerate().map(|(i, n)| (self.warna_domain(Some(i as u16)), n.clone())).collect()),
            Warna::Pass => ("Pass".into(), self.daftar_pass().into_iter().enumerate().map(|(i, n)| (tema::DOMAIN[(i + 1) % tema::DOMAIN.len()], if n.is_empty() { "-".into() } else { n })).collect()),
            Warna::Kelas if self.golongan.iter().all(|k| k.is_none()) => ("Jalankan kriging dulu".into(), vec![]),
            Warna::Kelas => ("Klasifikasi (usulan)".into(), nw_core::kelas::Kelas::SEMUA.map(|k| (crate::app::WARNA_GOLONGAN[k as usize], k.nama().to_string())).into()),
            Warna::Density => ("Density (t/m³)".into(), KELAS.iter().map(|k| k.1).zip(nama_kelas(&crate::app::BATAS_DENSITY)).collect()),
            Warna::Nn if self.hasil.is_none() => ("Tekan Hitung dulu".into(), vec![]),
            Warna::Luc if self.luc.is_none() => ("Hitung UC & LUC dulu".into(), vec![]),
            Warna::Sim(_) if self.sim.is_none() => ("Jalankan simulasi dulu".into(), vec![]),
            w => (format!("{}{} {}", match w { Warna::Nn => "NN, ", Warna::Luc => "LUC, ", Warna::Sim(i) => ["P10, ", "P50, ", "P90, "][i - 1], _ => "" }, self.par.unsur, self.par.satuan()), self.palet.warna(self.par.persen).into_iter().zip(self.nama_kelas()).collect()),
        }
    }
    fn legenda(&mut self, ui: &Ui, r: Rect) {
        let (judul, isi) = self.isi_legenda();
        let judul = judul.as_str();
        let isi = if self.ringkas[0] { vec![] } else { isi };
        let p = ui.painter();
        let f = FontId::proportional(12.5);
        let lebar = isi.iter().map(|x| x.1.as_str()).chain([judul]).map(|t| p.layout_no_wrap(t.into(), f.clone(), tema::tx()).size().x).fold(0.0, f32::max) + 46.0;
        let k = Rect::from_min_size(pos2(r.right() - lebar - 14.0, r.top() + 14.0), vec2(lebar, 32.0 + 20.0 * isi.len() as f32));
        p.rect_filled(k, 5.0, tema::panel().gamma_multiply(0.93));
        p.text(k.min + vec2(12.0, 8.0), Align2::LEFT_TOP, judul, FontId::new(12.5, egui::FontFamily::Name(tema::TEBAL.into())), tema::tx());
        for (i, (c, t)) in isi.iter().enumerate() {
            let y = k.top() + 38.0 + 20.0 * i as f32;
            p.rect_filled(Rect::from_center_size(pos2(k.left() + 18.0, y), vec2(12.0, 12.0)), 2.0, *c);
            p.text(pos2(k.left() + 32.0, y), Align2::LEFT_CENTER, t, f.clone(), tema::tx());
        }
        self.kecilkan(ui, 0, pos2(k.right() - 2.0, k.top() + 3.0), "legenda");
    }
    fn kompas(&mut self, ui: &Ui, r: Rect) {
        let c = pos2(r.right() - 66.0, r.bottom() - 52.0);
        self.kecilkan(ui, 1, pos2(r.right() - 4.0, r.bottom() - 28.0), "kompas");
        if self.ringkas[1] {
            return;
        }
        let p = ui.painter();
        p.circle_filled(c, 32.0, tema::panel());
        // arah utara di layar, dilihat dari kamera
        let [k, u, _] = self.kamera.basis();
        let v = vec2(k.y as f32, -u.y as f32);
        let v = if v.length() > 0.05 { v.normalized() } else { return };
        let s = v.rot90() * 5.0;
        let seg = |a: Pos2, w: Color32| egui::Shape::convex_polygon(vec![a, c + s, c - s], w, Stroke::NONE);
        p.add(seg(c + v * 24.0, tema::merah()));
        p.add(seg(c - v * 24.0, tema::tx()));
        p.circle_filled(c + v * 42.0, 9.0, tema::panel());
        p.text(c + v * 42.0, Align2::CENTER_CENTER, "N", FontId::proportional(12.0), tema::tx());
    }

    // ------------------------------------------------------------ jendela

    fn jendela_impor(&mut self, ui: &mut Ui) {
        let sisa = self.impor.len();
        let Some(i) = self.impor.first_mut() else { return };
        let (mut pakai, mut batal) = (false, false);
        let lebar = (ui.ctx().content_rect().width() - 40.0).min(460.0);
        egui::Window::new(if i.mdl.is_some() { "Buka block model Surpac" } else { "Impor CSV" }).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).default_width(lebar).max_width(lebar).show(ui.ctx(), |ui| {
            ui.label(tebal(&i.nama));
            let (n, satuan) = i.mdl.as_ref().map_or((i.tabel.baris.len(), "baris"), |m| (m.sel.len(), "blok"));
            catatan(ui, format!("{} {satuan}{}", nw_core::js::ribuan(n), if sisa > 1 { format!(" · {} berkas lagi sesudah ini", sisa - 1) } else { String::new() }));
            // 0 = komposit, 1 = block model, 2–6 = collar, survey, assay, geologi, density
            let lama = i.bor.as_ref().map_or(i.blok as usize, |b| 2 + JENIS_BOR.iter().position(|j| *j == b.0).unwrap_or(0));
            let mut isi = lama;
            if i.mdl.is_none() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Isi berkas:");
                    for (k, n) in ["Komposit", "Block model", "Collar", "Survey", "Assay", "Geologi", "Density"].into_iter().enumerate() {
                        ui.radio_value(&mut isi, k, n);
                    }
                });
            }
            if lama != isi {
                i.blok = isi == 1;
                i.bor = (isi >= 2).then(|| (JENIS_BOR[isi - 2], nw_core::bor::PetaBor::tebak(&i.tabel)));
                i.tebak();
            }
            ui.separator();
            let kolom = &i.tabel.kolom;
            let contoh = &i.tabel.baris[0];
            egui::Grid::new("kolom").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                let pilih = |ui: &mut Ui, n: &str, v: &mut Option<usize>, wajib: bool| {
                    ui.label(RichText::new(n).color(if wajib && v.is_none() { tema::awas() } else { tema::tx() }));
                    egui::ComboBox::from_id_salt(n).width(170.0).selected_text(v.map_or(if wajib { "pilih kolom" } else { "tidak ada" }, |k| &kolom[k])).show_ui(ui, |ui| {
                        if !wajib {
                            ui.selectable_value(v, None, "tidak ada");
                        }
                        for (k, n) in kolom.iter().enumerate() {
                            ui.selectable_value(v, Some(k), n);
                        }
                    });
                    ui.label(RichText::new(v.and_then(|k| contoh.get(k)).map_or("", |s| s)).monospace().color(tema::redup()));
                    ui.end_row();
                };
                if let Some((j, p)) = &mut i.bor {
                    pilih(ui, "Hole ID", &mut p.id, true);
                    match j {
                        JenisBor::Collar => {
                            pilih(ui, "X (timur)", &mut p.x, true);
                            pilih(ui, "Y (utara)", &mut p.y, true);
                            pilih(ui, "Z (elevasi)", &mut p.z, true);
                        }
                        JenisBor::Survey => {
                            pilih(ui, "Kedalaman", &mut p.dalam, true);
                            pilih(ui, "Dip", &mut p.dip, true);
                            pilih(ui, "Azimuth", &mut p.az, true);
                        }
                        JenisBor::Assay => {
                            pilih(ui, "Dari", &mut p.dari, true);
                            pilih(ui, "Sampai", &mut p.sampai, true);
                            pilih(ui, "Kadar", &mut p.kadar, true);
                            unsur_lain(ui, kolom, p.kadar, &mut p.lain);
                            pilih(ui, "Litologi / domain", &mut p.domain, false);
                            pilih(ui, "Density", &mut p.density, false);
                        }
                        JenisBor::Density => {
                            pilih(ui, "Dari", &mut p.dari, true);
                            pilih(ui, "Sampai", &mut p.sampai, true);
                            pilih(ui, "Density", &mut p.density, true);
                        }
                        JenisBor::Geologi => {
                            pilih(ui, "Dari", &mut p.dari, true);
                            pilih(ui, "Sampai", &mut p.sampai, true);
                            pilih(ui, "Litologi / domain", &mut p.domain, true);
                        }
                    }
                    return;
                }
                let p = &mut i.peta;
                if i.mdl.is_none() {
                    pilih(ui, "X (timur)", &mut p.x, true);
                    pilih(ui, "Y (utara)", &mut p.y, true);
                    pilih(ui, "Z (elevasi)", &mut p.z, true);
                }
                pilih(ui, if i.blok { "Kadar kriging" } else { "Kadar" }, &mut p.kadar, i.mdl.is_none());
                unsur_lain(ui, kolom, p.kadar, &mut p.lain);
                pilih(ui, "Domain", &mut p.domain, false);
                pilih(ui, if i.blok { "Pass" } else { "Hole ID" }, &mut p.label, false);
                if i.blok && i.mdl.is_none() {
                    for (k, n) in ["Ukuran X", "Ukuran Y", "Ukuran Z"].iter().enumerate() {
                        pilih(ui, n, &mut p.ukuran[k], false);
                    }
                }
                pilih(ui, "Density", &mut p.density, false);
            });
            catatan(ui, if i.bor.is_some() { "Dip negatif = ke bawah; bila semua dip positif, positif dianggap ke bawah. Kadar: nilai <x dan negatif kecil dipakai separuhnya, -1 ke bawah dianggap tanpa assay." } else if i.mdl.is_some() { "Kadar dan unsur lain yang dipilih akan diperbarui di atribut yang sama. Atribut lainnya tetap ikut ke .mdl yang baru." } else if i.blok { "Tanpa kolom ukuran, ukuran blok ditebak dari jarak antar pusat blok. Nilai -99 dianggap kosong." } else { "Nilai <x dan negatif kecil dianggap di bawah batas deteksi dan dipakai separuhnya. Nilai -1 ke bawah dianggap kosong." });
            if let Some((false, t)) = &self.pesan {
                awas(ui, t);
            }
            ui.separator();
            ui.horizontal(|ui| {
                pakai = ui.add_enabled(i.bor.as_ref().map_or(i.mdl.is_some() || i.peta.lengkap(), |b| b.1.lengkap(b.0)), utama("Impor").min_size(vec2(90.0, 28.0))).clicked();
                batal = ui.add(egui::Button::new("Lewati").min_size(vec2(80.0, 28.0))).clicked();
            });
        });
        if pakai {
            self.pakai_impor();
        } else if batal {
            self.impor.remove(0);
        }
    }

    fn jendela_tentang(&mut self, ui: &mut Ui) {
        let mut buka = self.tentang;
        let lebar = (ui.ctx().content_rect().width() - 40.0).min(480.0);
        egui::Window::new("Bantuan").open(&mut buka).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).default_width(lebar).max_width(lebar).show(ui.ctx(), |ui| {
            ui.label(tebal(crate::JUDUL).size(16.0));
            for t in [
                "1. Buka data bor atau komposit, wireframe domain, dan topografi. Semua berkas bisa dipilih sekaligus. Kolom kadar unsur lain ikut dibaca.",
                "2. Di Domain, pilih sumber domain, lalu isi density dan top-cut.",
                "3. Di Variogram, isi variogram tiap domain. Unsur lain dipilih di bilah atas dan punya variogram sendiri.",
                "4. Di AOI & blok, periksa ukuran blok, sub-blok, dan area of interest. Semuanya sudah terisi nilai awal.",
                "5. Di Kriging, tekan Setel otomatis. Sudah punya block model sendiri? Buka CSV-nya, lalu tekan Hitung.",
                "6. Periksa hasilnya di Validasi, Kalibrasi, dan Klasifikasi, lalu simpan lewat menu Laporan.",
                "7. Di Simulasi, tekan Jalankan simulasi untuk rentang P10, P50, P90. Di UC & LUC, hitung tonase dan kadar SMU per panel.",
                "Statistik deskriptif assay dan komposit ada di tab Statistik.",
                "8. Simpan parameter supaya tidak perlu diketik ulang; berkasnya dibuka lewat Buka data.",
            ] {
                ui.label(t);
            }
            ui.separator();
            ui.label("3D: seret untuk memutar, Shift + seret atau tombol kanan untuk menggeser, gulir untuk mendekat, F untuk memuat semua. Di layar sentuh: satu jari memutar, dua jari menggeser dan mendekat.");
            ui.separator();
            catatan(ui, "Versi uji. Rumusnya sudah dicocokkan dengan teori dan endapan buatan, belum dengan perangkat lunak lain. Hasilnya bukan pernyataan Mineral Resource atau Ore Reserve.");
        });
        self.tentang = buka;
    }
}

#[cfg(test)]
mod uji {
    #[test]
    fn metal_dan_persen() {
        // 3.728 kt pada 1,74 g/t = 208,6 koz
        assert_eq!(super::ribuan(3_728_000.0 * 1.74 / nw_core::hitung::Par::default().metal().0, 1), "208,6");
        assert_eq!([0.3, -0.3, 12.6, f64::NAN].map(|v| super::persen(v, 0)), ["0 %", "0 %", "+13 %", "-"]);
    }
    /// Daftar cut-off yang diketik harus terpakai walau pengguna langsung pindah ke simpul lain.
    #[test]
    fn cutoff_terpakai_saat_pindah_simpul() {
        use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, pos2};
        let mut a = super::App::baru(false);
        let c = Context::default();
        let bingkai = |a: &mut super::App, events| {
            c.run_ui(RawInput { events, ..Default::default() }, |ui| a.prop_cutoff(ui)).textures_delta.clear();
        };
        bingkai(&mut a, vec![]);
        for pressed in [true, false] {
            let pos = pos2(60.0, 60.0);
            bingkai(&mut a, vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        bingkai(&mut a, vec![Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
        bingkai(&mut a, vec![Event::Text("0; 0.5; 3".into())]);
        // tidak ada bingkai lagi: panelnya sudah diganti simpul lain
        assert_eq!(a.par.cutoff, [0.0, 0.5, 3.0]);
    }
}

/// Kolom kadar unsur lain yang ikut dibaca; hanya kolom yang judulnya menyebut unsur.
fn unsur_lain(ui: &mut Ui, kolom: &[String], kadar: Option<usize>, l: &mut Vec<usize>) {
    let ada: Vec<usize> = (0..kolom.len()).filter(|&k| Some(k) != kadar && nw_core::data::unsur_satuan(&kolom[k]).is_some()).collect();
    if ada.is_empty() {
        return;
    }
    l.retain(|k| Some(*k) != kadar);
    ui.label("Unsur lain");
    let t = if l.is_empty() { "tidak ada".into() } else { l.iter().map(|k| kolom[*k].as_str()).collect::<Vec<_>>().join(", ") };
    egui::ComboBox::from_id_salt("unsurlain").width(170.0).selected_text(t).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        for k in ada {
            let mut pakai = l.contains(&k);
            if ui.checkbox(&mut pakai, &kolom[k]).changed() {
                if pakai { l.push(k) } else { l.retain(|x| *x != k) }
            }
        }
    });
    ui.label("");
    ui.end_row();
}

/// Satu angka di belakang koma, cukup untuk sudut.
fn libm_bulat(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}
