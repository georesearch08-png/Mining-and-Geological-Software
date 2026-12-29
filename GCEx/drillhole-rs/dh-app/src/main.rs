//! GC-Ex Drill Hole native: jendela, bilah atas, dan tata letak. Hitungan berada di `dh-core`.
//! Desain: versi HTML 0.25 (rujukan/KEPUTUSAN_BERLAKU.md, "Tampilan Drill Hole sejak 0.25").
#![cfg_attr(windows, windows_subsystem = "windows")]
mod awal;
mod kamera;
mod pandang;
mod panel;
#[cfg(feature = "potret")]
mod potret;
mod render3d;
mod tema;
#[cfg(test)]
mod uji_ui;

use dh_core::bor::Bor;
use dh_core::periksa::Temuan;
use dh_core::sayatan::Bidang;
use dh_core::statistik::{Kelas, Statistik};
use eframe::egui::{self, Color32, RichText, Stroke};
use std::sync::Arc;

pub const VERSI: &str = env!("CARGO_PKG_VERSION");

/// Dua Jalan Masuk (JLR.mode di HTML).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Jalur {
    Nol,
    Lanjut,
}
impl Jalur {
    pub fn nama(self) -> &'static str {
        if self == Jalur::Nol { "Mulai dari nol" } else { "Lanjutkan" }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Split,
    Denah,
    Penampang,
    TigaD,
    Log,
}
const TAB: [(Tab, &str, &str); 5] = [
    (Tab::Split, "Split", "Tampilan 3D dan penampang berdampingan"),
    (Tab::Denah, "Level plan", "Sayatan mendatar pada satu elevasi"),
    (Tab::Penampang, "Penampang", "Sayatan tegak atau miring sebagai gambar 2D"),
    (Tab::TigaD, "3D", "Tampilan 3D"),
    (Tab::Log, "Log", "Data satu lubang dari collar sampai dasar"),
];
/// Kotak di atas area gambar yang bisa dikecilkan.
#[derive(Clone, Copy)]
pub struct Kotak {
    pub legenda: bool,
    pub kompas: bool,
    pub skala: bool,
    pub bilah: bool,
}

/// Project yang terbuka.
pub struct Kerja {
    pub bor: Arc<Bor>,
    pub temuan: Vec<Temuan>,
    pub jalur: Jalur,
    pub unsur: usize,
    pub kelas: Kelas,
    pub teks_kelas: String,
    pub tampil_bor: bool,
    pub tab: Tab,
    /// bidang Penampang; Level plan memakai `elevasi`
    pub bidang: Bidang,
    pub pos: f64,
    pub elevasi: f64,
    pub tebal: f64,
    /// 3D hanya menampilkan isi slab
    pub potong: bool,
    pub pilih: &'static str,
    pub lubang: Option<usize>,
    pub cari: String,
    pub g: pandang::Gambaran,
}

pub struct App {
    pub awal: awal::Awal,
    pub kerja: Option<Kerja>,
    pub kotak: Kotak,
    pub log_tampil: bool,
    pub log_buka: bool,
    pub panel_data: bool,
    /// (dari pengguna, teks)
    pub log: Vec<(bool, String)>,
    pub tentang: bool,
}

impl Default for App {
    fn default() -> Self {
        App { awal: Default::default(), kerja: None, kotak: Kotak { legenda: true, kompas: true, skala: true, bilah: true }, log_tampil: true, log_buka: false, panel_data: false, log: vec![], tentang: false }
    }
}

impl App {
    pub fn catat(&mut self, pengguna: bool, t: impl Into<String>) {
        let t = t.into();
        if self.log.last().is_none_or(|l| l.1 != t) {
            self.log.push((pengguna, t));
        }
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }
    pub fn buka(&mut self, h: awal::Hasil, jalur: Jalur) {
        let b = Arc::new(h.bor);
        let c = b.pusat();
        let kelas = Kelas::default();
        self.log.clear();
        self.catat(false, format!("{} terbuka: {} lubang, {} interval assay", b.nama, tema::angka(b.lubang.len() as f64, 0), tema::angka(b.n_assay() as f64, 0)));
        let buang = h.temuan.iter().filter(|t| t.tingkat == dh_core::periksa::Tingkat::Dibuang).count();
        if !h.temuan.is_empty() {
            self.catat(false, format!("Pemeriksaan data: {} temuan, {buang} di antaranya baris yang dibuang. Lihat Validasi data.", h.temuan.len()));
        }
        self.kerja = Some(Kerja {
            unsur: b.unsur_awal(),
            bor: b,
            temuan: h.temuan,
            jalur,
            teks_kelas: "0,5; 1".into(),
            kelas,
            tampil_bor: true,
            tab: Tab::TigaD,
            bidang: Bidang { dip: 90.0, dip_az: 0.0, pusat: c },
            pos: 0.0,
            elevasi: c[2].round(),
            tebal: 10.0,
            potong: false,
            pilih: "db",
            lubang: None,
            cari: String::new(),
            g: Default::default(),
        });
    }

    pub fn lukis(&mut self, ui: &mut egui::Ui) {
        self.awal_detak(ui.ctx());
        let atas = |f: Color32| egui::Frame::new().fill(f).inner_margin(egui::Margin::symmetric(12, 0));
        egui::Panel::top("atas").exact_size(42.0).frame(atas(tema::ATAS)).show(ui, |ui| self.bilah_atas(ui));
        if self.kerja.is_none() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(tema::LATAR)).show(ui, |ui| self.ui_awal(ui));
        } else {
            egui::Panel::top("alat").exact_size(44.0).frame(atas(tema::PANEL)).show(ui, |ui| self.bilah_alat(ui));
            egui::Panel::bottom("status").exact_size(26.0).frame(atas(tema::ATAS)).show(ui, |ui| self.bilah_status(ui));
            egui::Panel::left("pohon").default_size(250.0).size_range(200.0..=420.0).frame(egui::Frame::new().fill(tema::PANEL)).show(ui, |ui| self.ui_pohon(ui));
            egui::Panel::right("properti").default_size(310.0).size_range(260.0..=520.0).frame(egui::Frame::new().fill(tema::PANEL).inner_margin(egui::Margin::symmetric(12, 0))).show(ui, |ui| self.ui_properti(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(tema::DASAR)).show(ui, |ui| {
                egui::Panel::top("tab").exact_size(38.0).frame(atas(tema::LATAR)).show(ui, |ui| self.bilah_tab(ui));
                if self.log_tampil {
                    let t = if self.log_buka { 150.0 } else { 28.0 };
                    egui::Panel::top("log").exact_size(t).frame(atas(tema::LOG)).show(ui, |ui| self.ui_log(ui));
                }
                self.ui_pandang(ui);
            });
        }
        let mut buka = self.tentang;
        egui::Window::new("Tentang").open(&mut buka).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ui.ctx().clone(), |ui| {
            ui.label(tema::tebal("GC-Ex Drill Hole Ultimate").size(16.0));
            ui.label(format!("Versi native {VERSI}, tahap 1"));
            ui.label(tema::redup("Pekerjaan nyata masih memakai GC-Ex Drill Hole yang biasa.\nTahap ini membaca data bor dan menampilkannya; belum ada pemodelan, estimasi, dan simpan proyek."));
            ui.label(tema::redup("© Copyright Habil Abdillah 2026"));
        });
        self.tentang = buka;
    }

    fn bilah_atas(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            // logo dua baris (permintaan pemilik): lebar baris bawah = "GC-Ex"
            let (r, _) = ui.allocate_exact_size(egui::vec2(78.0, 38.0), egui::Sense::hover());
            let p = ui.painter();
            p.text(r.center_top() + egui::vec2(0.0, 1.0), egui::Align2::CENTER_TOP, "GC-Ex", tema::huruf_tebal(22.0), tema::TX);
            p.text(r.center_bottom() + egui::vec2(0.0, -1.0), egui::Align2::CENTER_BOTTOM, "DRILL HOLE ULTIMATE", tema::huruf_tebal(6.8), tema::EMAS);
            ui.separator();
            if let Some(k) = &self.kerja {
                ui.label(tema::tebal(&k.bor.nama));
                ui.add(egui::Label::new(RichText::new(k.jalur.nama()).size(12.0))).on_hover_text("Jalan masuk proyek ini");
                ui.separator();
            }
            for m in [Self::menu_berkas as fn(&mut Self, &mut egui::Ui), Self::menu_tampilan] {
                let t = if m as usize == Self::menu_berkas as fn(&mut Self, &mut egui::Ui) as usize { "Berkas ▾" } else { "Tampilan ▾" };
                if t.starts_with('T') && self.kerja.is_none() {
                    continue;
                }
                ui.scope(|ui| {
                    let w = &mut ui.visuals_mut().widgets.inactive;
                    (w.weak_bg_fill, w.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
                    ui.menu_button(t, |ui| m(self, ui));
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::redup("Grade Control Excellence")));
        });
    }
    fn menu_berkas(&mut self, ui: &mut egui::Ui) {
        if ui.button("Proyek baru: import data bor…").clicked() {
            self.kerja = None;
            self.awal = Default::default();
        }
        if ui.button("Buka data latihan").clicked() {
            self.awal.latihan(self.kerja.as_ref().map_or(Jalur::Nol, |k| k.jalur), ui.ctx());
        }
        ui.separator();
        if ui.button("Tentang…").clicked() {
            self.tentang = true;
        }
        if ui.button("Keluar").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn menu_tampilan(&mut self, ui: &mut egui::Ui) {
        if ui.button("Semua data").clicked() {
            self.semua();
        }
        ui.separator();
        ui.checkbox(&mut self.log_tampil, "Log sesi");
        ui.checkbox(&mut self.kotak.legenda, "Legenda");
        ui.checkbox(&mut self.kotak.kompas, "Kompas");
        ui.checkbox(&mut self.kotak.skala, "Skala");
        ui.checkbox(&mut self.kotak.bilah, "Bilah Sayatan");
    }

    fn bilah_alat(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            for (t, v, k) in [("Top", [0.0, 0.0, 1.0], "Dari atas, utara di atas"), ("Front", [0.0, -1.0, 0.0], "Dari selatan ke utara"), ("Side", [1.0, 0.0, 0.0], "Dari timur ke barat"), ("Iso", [-1.0, -1.0, 0.9], "Serong dari barat daya")] {
                if ui.add(tema::sakelar(t, false)).on_hover_text(k).clicked() {
                    self.arah(v);
                }
            }
            let Some(k) = &mut self.kerja else { return };
            if ui.add(tema::sakelar("Slicer", k.potong)).on_hover_text("3D hanya menampilkan data di dalam slab sayatan").clicked() {
                k.potong = !k.potong;
                let t = if k.potong { "Slicer menyala: 3D dipotong slab" } else { "Slicer mati: semua data tampil" };
                self.catat(true, t);
            }
            let Some(k) = &mut self.kerja else { return };
            if ui.add(tema::sakelar("Ortho", k.g.kam.orto)).on_hover_text("Tanpa perspektif: ukuran tidak mengecil karena jauh").clicked() {
                k.g.kam.orto = !k.g.kam.orto;
            }
        });
    }

    fn bilah_tab(&mut self, ui: &mut egui::Ui) {
        let mut pindah = None;
        ui.horizontal_centered(|ui| {
            let kini = self.kerja.as_ref().map(|k| k.tab);
            for (t, n, ket) in TAB {
                let on = kini == Some(t);
                let b = egui::Button::new(if on { tema::tebal(n) } else { RichText::new(n) }).fill(if on { tema::TAB } else { Color32::TRANSPARENT }).stroke(Stroke::NONE);
                if ui.add(b).on_hover_text(ket).clicked() {
                    pindah = Some((t, n));
                }
            }
            if !self.log_tampil {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Log sesi +").clicked() {
                        self.log_tampil = true;
                    }
                });
            }
        });
        if let Some((t, n)) = pindah {
            self.ke_tab(t);
            self.catat(true, format!("Tampilan {n}"));
        }
    }
    pub fn ke_tab(&mut self, t: Tab) {
        if let Some(k) = &mut self.kerja {
            k.tab = t;
            if t == Tab::Log && k.lubang.is_none() {
                k.lubang = Some(0);
            }
        }
    }

    fn ui_log(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            ui.add_space(-4.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                if ui.add(egui::Button::new("−").small().fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text("Kecilkan log sesi").clicked() {
                    self.log_tampil = false;
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                let baris = |ui: &mut egui::Ui, (p, t): &(bool, String)| {
                    let (n, l, w) = if *p { ("GEOLOG", tema::PILIH, tema::AKSEN_TX) } else { ("GC-EX", tema::KUNING_LATAR, Color32::from_rgb(0xFF, 0xD9, 0xA0)) };
                    egui::Frame::new().fill(l).corner_radius(3).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| ui.label(tema::tebal(n).size(10.0).color(w)));
                    ui.add(egui::Label::new(tema::mono(t)).truncate());
                };
                ui.vertical(|ui| {
                    ui.add_space(5.0);
                    let t = tema::tebal(if self.log_buka { "Log sesi ▾" } else { "Log sesi ▸" }).size(12.0).color(tema::KUNING);
                    if ui.add(egui::Label::new(t).sense(egui::Sense::click())).on_hover_text("Buka atau lipat seluruh log sesi").clicked() {
                        self.log_buka = !self.log_buka;
                    }
                });
                if self.log_buka {
                    egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                        ui.add_space(4.0);
                        for l in &self.log {
                            ui.horizontal(|ui| baris(ui, l));
                        }
                    });
                } else if let Some(l) = self.log.last() {
                    ui.vertical(|ui| {
                        ui.add_space(3.0);
                        ui.horizontal(|ui| baris(ui, l));
                    });
                }
            });
        });
    }

    fn bilah_status(&mut self, ui: &mut egui::Ui) {
        let Some(k) = &self.kerja else { return };
        ui.horizontal_centered(|ui| {
            let kecil = |t: String| tema::redup(t).size(11.5);
            let u = k.bor.unsur.get(k.unsur).map_or("tanpa assay", |u| u);
            ui.label(kecil(format!("{} · {u} ({} lubang)", k.bor.nama, tema::angka(k.bor.lubang.len() as f64, 0))));
            let a = |v: f64| tema::angka(v, 1);
            ui.label(RichText::new(k.g.kursor.map_or("E —  N —  RL —".into(), |p| format!("E {}  N {}  RL {}", a(p[0] + k.bor.offset[0]), a(p[1] + k.bor.offset[1]), a(p[2])))).size(11.5));
            ui.label(RichText::new(k.ket_sayatan()).size(11.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(kecil("© Copyright Habil Abdillah 2026".into())));
        });
    }
}

impl Kerja {
    pub fn statistik(&mut self) -> Arc<Statistik> {
        self.g.statistik(&self.bor, self.unsur, &self.kelas)
    }
    pub fn ket_sayatan(&self) -> String {
        if self.tab == Tab::Denah || (self.tab != Tab::Penampang && self.bidang.datar()) {
            return format!("Bidang mendatar RL {} m, tebal {} m", tema::angka(self.elevasi, 1), tema::angka(self.tebal, 1));
        }
        let az = |v: f64| tema::angka((v * 10.0).round().rem_euclid(3600.0) / 10.0, 0);
        format!("Strike {}°, dip {}° ke {}°, geser {} m, tebal {} m", az(self.bidang.dip_az - 90.0), tema::angka(self.bidang.dip, 0), az(self.bidang.dip_az), tema::angka(self.pos, 1), tema::angka(self.tebal, 1))
    }
}

struct Jendela {
    app: App,
    #[cfg(feature = "potret")]
    potret: Option<potret::Potret>,
}
impl eframe::App for Jendela {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        #[cfg(feature = "potret")]
        if let Some(p) = &mut self.potret {
            p.detak(&mut self.app, ui.ctx());
        }
        self.app.lukis(ui);
    }
}

fn kotak_galat(isi: &str) {
    eprintln!("{isi}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("GC-Ex Drill Hole - galat").set_description(isi).show();
}
fn main() {
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(format!("GC-Ex Drill Hole native {VERSI} (tahap 1)")).with_inner_size([1600.0, 900.0]).with_min_inner_size([1000.0, 600.0]),
        depth_buffer: 32,
        multisampling: render3d::MSAA as u16,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let r = eframe::run_native("GCEx-DrillHole", opsi, Box::new(|cc| {
        tema::pasang(&cc.egui_ctx);
        if let Some(rs) = &cc.wgpu_render_state {
            render3d::pasang(rs);
        }
        Ok(Box::new(Jendela {
            app: App::default(),
            #[cfg(feature = "potret")]
            potret: potret::Potret::dari_argumen(),
        }))
    }));
    if let Err(e) = r {
        kotak_galat(&format!("Tampilan 3D tidak bisa dibuka di komputer ini. Perbarui driver kartu grafis, lalu coba lagi.\n\n{e}"));
        std::process::exit(1);
    }
}
