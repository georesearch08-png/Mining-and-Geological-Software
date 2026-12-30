//! GC-Ex Drill Hole native: jendela, bilah atas, dan tata letak. Hitungan berada di `dh-core`.
//! Desain: versi HTML 0.25 (rujukan/KEPUTUSAN_BERLAKU.md, "Tampilan Drill Hole sejak 0.25").
#![cfg_attr(windows, windows_subsystem = "windows")]
mod awal;
mod bahasa;
mod blok;
mod demo;
mod gerbang;
mod grafik;
mod kamera;
mod lapor;
mod lembar;
mod longsec;
mod pandang;
mod panel;
mod panel_model;
mod panel_taksir;
mod pemodelan;
#[cfg(feature = "potret")]
mod potret;
mod pref;
mod render3d;
mod simpanan;
mod taksir;
mod tema;
#[cfg(test)]
mod uji_ui;

use crate::bahasa::tr;
use dh_core::bor::Bor;
use dh_core::periksa::Temuan;
use dh_core::proyek::Proyek;
use dh_core::sayatan::Bidang;
use dh_core::spasial::Peran;
use dh_core::statistik::Kelas;
use eframe::egui::{self, Color32, RichText, Stroke};
use simpanan::Lalu;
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
    Long,
    Log,
    Geostat,
    Studio,
    Lapor,
    Lembar,
}
const TAB: [(Tab, &str, &str); 10] = [
    (Tab::Split, "Split", "Tampilan 3D dan penampang berdampingan"),
    (Tab::Denah, "Level plan", "Sayatan mendatar pada satu elevasi"),
    (Tab::Penampang, "Penampang", "Sayatan tegak atau miring sebagai gambar 2D"),
    (Tab::TigaD, "3D", "Tampilan 3D"),
    (Tab::Long, "Long section", "GT tiap lubang di sepanjang vein, dari Ore Geometry"),
    (Tab::Log, "Log", "Data satu lubang dari collar sampai dasar"),
    (Tab::Geostat, "Geostatistik", "Grafik variogram dan sebaran kadar di sayatan sekarang"),
    (Tab::Studio, "Studio Estimasi", "Semua tahap estimasi berurutan, dengan status tiap domain"),
    (Tab::Lapor, "Reporting", "Tonase dan kadar block model di dalam batas yang dipilih"),
    (Tab::Lembar, "Layout", "Lembar peta siap cetak dari gambar yang terakhir dilihat"),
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
    pub proyek: Proyek,
    /// berkas proyek yang dibuka atau terakhir disimpan
    pub asal: Option<std::path::PathBuf>,
    /// nomor perubahan sekarang dan yang tersimpan
    pub ubah: u64,
    pub tersimpan: u64,
    pub muka: Vec<simpanan::Tampilan>,
    pub versi_muka: u64,
    pub model: pemodelan::Pemodelan,
    pub taksir: taksir::Taksir,
    pub lapor: lapor::Lapor,
    pub lembar: lembar::Lembar,
    pub bm: Option<blok::Blok>,
    /// block model diganti sejak proyek dibuka: berkas sumber lama di `.prj` tidak disalin lagi
    pub bm_diganti: bool,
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
    pub meja: simpanan::Meja,
    pub kotak: Kotak,
    pub log_tampil: bool,
    pub log_buka: bool,
    pub panel_data: bool,
    /// (dari pengguna, teks)
    pub log: Vec<(bool, String)>,
    pub tentang: bool,
    /// area gambar frame terakhir
    pub layar: egui::Rect,
    pub tinggi_bilah: f32,
    /// geseran skala dan kompas dari tempat bawaannya
    pub geser: [egui::Vec2; 2],
    /// untuk menggambar lembar di luar layar; kosong di uji tanpa jendela
    pub gpu: Option<eframe::egui_wgpu::RenderState>,
    pub potretan: Option<lembar::Potretan>,
    pub gerbang: gerbang::Gerbang,
    /// kosong = lisensi tidak diperiksa
    pub lisensi: Option<gerbang::Lisensi>,
    pub info_lisensi: bool,
    pub ganti_kunci: bool,
    pub demo: Option<demo::Demo>,
    pub laju_demo: usize,
    pub pref: Option<std::path::PathBuf>,
    /// tema yang diminta alat potret
    #[cfg(feature = "potret")]
    pub uji_tema: Option<(usize, bool)>,
}

impl Default for App {
    fn default() -> Self {
        App { awal: Default::default(), kerja: None, meja: Default::default(), kotak: Kotak { legenda: true, kompas: true, skala: true, bilah: true }, log_tampil: true, log_buka: false, panel_data: false, log: vec![], tentang: false, layar: egui::Rect::NOTHING, tinggi_bilah: 42.0, geser: [egui::Vec2::ZERO; 2], gpu: None, potretan: None, gerbang: Default::default(), lisensi: None, info_lisensi: false, ganti_kunci: false, demo: None, laju_demo: 1, pref: None, #[cfg(feature = "potret")] uji_tema: None }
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
    pub fn buka(&mut self, mut h: awal::Hasil) {
        let b = Arc::new(h.bor);
        let c = b.pusat();
        let kelas = Kelas::default();
        self.log.clear();
        self.catat(false, format!("{} terbuka: {} lubang, {} interval assay", b.nama, tema::angka(b.lubang.len() as f64, 0), tema::angka(b.n_assay() as f64, 0)));
        let buang = h.temuan.iter().filter(|t| t.tingkat == dh_core::periksa::Tingkat::Dibuang).count();
        if !h.temuan.is_empty() {
            self.catat(false, format!("Pemeriksaan data: {} temuan, {buang} di antaranya baris yang dibuang. Lihat Validasi data.", h.temuan.len()));
        }
        for g in h.galat {
            self.catat(false, g);
        }
        let jalur = if dh_core::simpan::lanjut(&h.proyek) { Jalur::Lanjut } else { Jalur::Nol };
        let model = pemodelan::Pemodelan::baru(&h.proyek.work);
        let toko = dh_core::estimasi::Toko::baca(&h.proyek.work["md"]["me"]).unwrap_or_else(|e| {
            self.catat(false, format!("Hasil estimasi di proyek tidak terbaca, tetap disimpan: {e}"));
            None
        });
        // klasifikasi disusun ulang dari hasil estimasi dengan ambang yang tersimpan
        let ambang = dh_core::kelas::Ambang::dari_work(&h.proyek.work);
        if let (Some(m), true) = (&mut h.bm, ambang.is_some()) {
            dh_core::kelas::lepas(m);
        }
        // proyek HTML menyimpan block model beserta hasil estimasinya; di sini dasarnya dipisah lagi
        if let (Some(m), Some(t)) = (&mut h.bm, &toko) {
            let lama = (m.n, m.num.len());
            dh_core::estimasi::lepas(m, t);
            if lama != (m.n, m.num.len()) {
                let w = Arc::make_mut(&mut h.proyek.work);
                dh_core::blok::pasang(w, Some(m));
                if let Some(a) = &ambang {
                    a.ke_work(w);
                }
            }
        }
        self.kerja = Some(Kerja {
            model,
            proyek: h.proyek,
            asal: None,
            ubah: 1,
            tersimpan: h.latihan as u64,
            muka: h.muka,
            versi_muka: 1,
            taksir: taksir::Taksir::baru(&b, h.bm.map(Arc::new), toko, ambang),
            lapor: Default::default(),
            lembar: Default::default(),
            bm: None,
            bm_diganti: false,
            unsur: b.unsur_awal(),
            bor: b,
            temuan: h.temuan,
            jalur,
            teks_kelas: "0,5; 1".into(),
            kelas,
            tampil_bor: true,
            tab: Tab::TigaD,
            bidang: Bidang { dip: 90.0, dip_az: 180.0, pusat: c },
            pos: 0.0,
            elevasi: c[2].round(),
            tebal: 10.0,
            potong: false,
            pilih: "db",
            lubang: None,
            cari: String::new(),
            g: Default::default(),
        });
        let k = self.kerja.as_mut().unwrap();
        k.pasang_hasil(None);
        k.lihat_hasil();
    }

    pub fn lukis(&mut self, ui: &mut egui::Ui) {
        if self.gerbang != gerbang::Gerbang::Buka {
            return self.ui_gerbang(ui);
        }
        self.demo_detak(&ui.ctx().clone());
        self.awal_detak(ui.ctx());
        self.detak(ui.ctx());
        self.detak_tampilan(ui.ctx());
        if self.kerja.is_some() && self.meja.tanya.is_none() {
            let tekan = |k| egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, k);
            if ui.input_mut(|i| i.consume_shortcut(&tekan(egui::Key::S))) {
                self.simpan(false, &ui.ctx().clone());
            }
            // Ctrl+Z di kolom isian milik kolom itu
            if !ui.ctx().egui_wants_keyboard_input() && ui.input_mut(|i| i.consume_shortcut(&tekan(egui::Key::Z))) {
                self.urungkan();
            }
        }
        self.ui_tanya(&ui.ctx().clone());
        self.ui_dialog(&ui.ctx().clone());
        let atas = |f: Color32| egui::Frame::new().fill(f).inner_margin(egui::Margin::symmetric(12, 0));
        egui::Panel::top("atas").exact_size(42.0).frame(atas(tema::atas())).show(ui, |ui| self.bilah_atas(ui));
        if self.kerja.is_none() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(tema::latar())).show(ui, |ui| self.ui_awal(ui));
        } else {
            egui::Panel::top("alat").exact_size(44.0).frame(atas(tema::panel())).show(ui, |ui| self.bilah_alat(ui));
            egui::Panel::bottom("status").exact_size(26.0).frame(atas(tema::atas())).show(ui, |ui| self.bilah_status(ui));
            egui::Panel::left("pohon").default_size(250.0).size_range(200.0..=420.0).frame(egui::Frame::new().fill(tema::panel())).show(ui, |ui| self.ui_pohon(ui));
            egui::Panel::right("properti").default_size(310.0).size_range(260.0..=520.0).frame(egui::Frame::new().fill(tema::panel()).inner_margin(egui::Margin::symmetric(12, 0))).show(ui, |ui| self.ui_properti(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(tema::dasar())).show(ui, |ui| {
                egui::Panel::top("tab").exact_size(38.0).frame(atas(tema::latar())).show(ui, |ui| self.bilah_tab(ui));
                if self.log_tampil {
                    let t = if self.log_buka { 150.0 } else { 28.0 };
                    egui::Panel::top("log").exact_size(t).frame(atas(tema::log())).show(ui, |ui| self.ui_log(ui));
                }
                self.ui_pandang(ui);
            });
        }
        let mut buka = self.tentang;
        egui::Window::new(tr("Tentang")).open(&mut buka).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ui.ctx().clone(), |ui| {
            ui.label(tema::tebal("GC-Ex Drill Hole Ultimate").size(16.0));
            ui.label(tr(format!("Versi native {VERSI}")));
            ui.label(tema::redup("Belum pernah dipakai untuk pekerjaan nyata. Cocokkan hasilnya dengan GC-Ex Drill Hole yang biasa dulu.\nProyeknya (.prj) bisa dibuka di kedua versi."));
            ui.label(tema::redup("© Copyright Habil Abdillah 2026"));
        });
        self.tentang = buka;
        self.ui_info_lisensi(&ui.ctx().clone());
        self.ui_demo(&ui.ctx().clone());
    }

    fn bilah_atas(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            // logo dua baris (permintaan pemilik): lebar baris bawah = "GC-Ex"
            let (r, _) = ui.allocate_exact_size(egui::vec2(78.0, 38.0), egui::Sense::hover());
            let p = ui.painter();
            p.text(r.center_top() + egui::vec2(0.0, 1.0), egui::Align2::CENTER_TOP, tr("GC-Ex"), tema::huruf_tebal(22.0), tema::tx());
            p.text(r.center_bottom() + egui::vec2(0.0, -1.0), egui::Align2::CENTER_BOTTOM, tr("DRILL HOLE ULTIMATE"), tema::huruf_tebal(6.8), tema::emas());
            ui.separator();
            if let Some(k) = &self.kerja {
                ui.label(tema::tebal(format!("{}{}", k.proyek.nama, if k.berubah() { " •" } else { "" }))).on_hover_text(tr(match (&k.asal, k.berubah()) {
                    (_, true) => "Ada perubahan yang belum disimpan".into(),
                    (Some(p), _) => p.display().to_string(),
                    _ => "Belum disimpan sebagai berkas".into(),
                }));
                let chip = egui::Button::new(RichText::new(tr(k.jalur.nama())).size(12.0)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, tema::garis())).corner_radius(12).sense(egui::Sense::hover());
                ui.add(chip).on_hover_text(tr("Jalan masuk proyek ini"));
                ui.separator();
            }
            let w = &mut ui.visuals_mut().widgets.inactive;
            (w.weak_bg_fill, w.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
            ui.menu_button(tr("Berkas ▾"), |ui| self.menu_berkas(ui));
            ui.menu_button(tr("Tampilan ▾"), |ui| self.menu_tampilan(ui));
            ui.menu_button(tr("Demo ▾"), |ui| self.menu_demo(ui));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(tema::redup("Grade Control Excellence"));
                if let Some(k) = self.ket_sibuk() {
                    ui.label(tr(k));
                    ui.spinner();
                }
            });
        });
    }
    fn menu_berkas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if ui.button(tr("Proyek baru: import data bor…")).clicked() {
            self.minta(Lalu::Baru, &ctx);
        }
        if ui.button(tr("Buka proyek…")).clicked() {
            self.pilih_buka(&ctx);
        }
        if self.kerja.is_some() {
            if ui.add(egui::Button::new(tr("Simpan proyek")).shortcut_text("Ctrl+S")).clicked() {
                self.simpan(false, &ctx);
            }
            if ui.button(tr("Simpan sebagai…")).clicked() {
                self.simpan(true, &ctx);
            }
        }
        ui.separator();
        if let Some(j) = self.kerja.as_ref().map(|k| k.jalur) {
            for p in [Peran::Topo, Peran::Pit] {
                if ui.button(tr(format!("Import {}…", p.nama().to_lowercase()))).clicked() {
                    self.pilih_lapangan(p, &ctx);
                }
            }
            if j == Jalur::Lanjut && ui.button(tr("Import wireframe geologi…")).clicked() {
                self.pilih_wireframe(&ctx);
            }
            if j == Jalur::Lanjut && ui.button(tr("Import block model…")).clicked() {
                self.pilih_blok(&ctx);
            }
            ui.separator();
        }
        if self.kerja.is_some() {
            if ui.button(tr("Simpan gambar tampilan (PNG)…")).clicked() {
                self.pilih_tampilan(&ctx);
            }
            if ui.button(tr("Layout peta…")).clicked() {
                self.ke_tab(Tab::Lembar);
            }
            ui.separator();
        }
        if ui.button(tr("Buka data latihan")).clicked() {
            self.minta(Lalu::Latihan, &ctx);
        }
        ui.separator();
        if ui.button(tr("Lisensi GC-Ex…")).clicked() {
            self.info_lisensi = true;
        }
        if ui.button(tr("Tentang…")).clicked() {
            self.tentang = true;
        }
        if ui.button(tr("Keluar")).clicked() {
            self.minta(Lalu::Keluar, &ctx);
        }
    }
    pub fn urungkan(&mut self) {
        if self.kerja.as_mut().is_some_and(Kerja::urungkan) {
            self.catat(true, "Perubahan domain diurungkan");
        }
    }
    fn menu_tampilan(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("Tema"), |ui| self.menu_tema(ui));
        ui.menu_button(tr("Bahasa"), |ui| self.menu_bahasa(ui));
        if self.kerja.is_none() {
            return;
        }
        ui.separator();
        if ui.button(tr("Semua data")).clicked() {
            self.semua();
        }
        ui.separator();
        ui.checkbox(&mut self.log_tampil, tr("Log sesi"));
        ui.checkbox(&mut self.kotak.legenda, tr("Legenda"));
        ui.checkbox(&mut self.kotak.kompas, tr("Kompas"));
        ui.checkbox(&mut self.kotak.skala, tr("Skala"));
        ui.checkbox(&mut self.kotak.bilah, tr("Bilah Sayatan"));
    }

    fn bilah_alat(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            for (t, v, k) in [("Top", [0.0, 0.0, 1.0], "Dari atas, utara di atas"), ("Front", [0.0, -1.0, 0.0], "Dari selatan ke utara"), ("Side", [1.0, 0.0, 0.0], "Dari timur ke barat"), ("Iso", [-1.0, -1.0, 0.9], "Serong dari barat daya")] {
                if ui.add(tema::sakelar(t, false)).on_hover_text(tr(k)).clicked() {
                    self.arah(v);
                }
            }
            let Some(k) = &mut self.kerja else { return };
            if ui.add(tema::sakelar("Slicer", k.potong)).on_hover_text(tr("3D hanya menampilkan data di dalam slab sayatan")).clicked() {
                k.potong = !k.potong;
                if k.potong && !matches!(k.tab, Tab::Split | Tab::Studio) {
                    k.tab = Tab::TigaD;
                }
                let t = if k.potong { "Slicer menyala: 3D dipotong slab" } else { "Slicer mati: semua data tampil" };
                self.catat(true, t);
            }
            let Some(k) = &mut self.kerja else { return };
            if ui.add(tema::sakelar("Ortho", k.g.kam.orto)).on_hover_text(tr("Tanpa perspektif: ukuran tidak mengecil karena jauh")).clicked() {
                k.g.kam.orto = !k.g.kam.orto;
            }
        });
    }

    fn bilah_tab(&mut self, ui: &mut egui::Ui) {
        let mut pindah = None;
        ui.horizontal_centered(|ui| {
            let kini = self.kerja.as_ref().map(|k| k.tab);
            let sisa = ui.available_width() - if self.log_tampil { 0.0 } else { 92.0 };
            egui::ScrollArea::horizontal().max_width(sisa).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| for (t, n, ket) in TAB {
                let on = kini == Some(t);
                let b = egui::Button::new(tr(if on { tema::tebal(n) } else { RichText::new(tr(n)) })).fill(if on { tema::tab() } else { Color32::TRANSPARENT }).stroke(Stroke::NONE);
                if ui.add(b).on_hover_text(tr(ket)).clicked() {
                    pindah = Some((t, n));
                }
            });
            if !self.log_tampil {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Log sesi +")).clicked() {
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
            // panel kanan mengikuti tab yang punya pengaturannya sendiri
            match t {
                Tab::Geostat => k.pilih = "gs",
                Tab::Lapor => k.pilih = "rep",
                Tab::Lembar => k.pilih = "out",
                Tab::Studio => k.buka_tahap(k.taksir.tahap),
                _ => {}
            }
        }
    }

    fn ui_log(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().interact_size.y = 20.0;
        let baris = |ui: &mut egui::Ui, (p, t): &(bool, String)| {
            let (n, l, w) = if *p { ("GEOLOG", tema::pilih(), tema::aksen_tx()) } else { ("GC-EX", tema::kuning_latar(), tema::kuning_tx()) };
            egui::Frame::new().fill(l).corner_radius(3).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| ui.label(tema::tebal(n).size(10.0).color(w)));
            ui.add(egui::Label::new(tema::mono(t)).truncate());
        };
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let t = tema::tebal(if self.log_buka { "Log sesi ▾" } else { "Log sesi ▸" }).size(12.0).color(tema::kuning());
            if ui.add(egui::Label::new(tr(t)).sense(egui::Sense::click())).on_hover_text(tr("Buka atau lipat seluruh log sesi")).clicked() {
                self.log_buka = !self.log_buka;
            }
            let sisa = ui.available_width() - 30.0;
            ui.allocate_ui_with_layout(egui::vec2(sisa, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(sisa);
                if let Some(l) = self.log.last().filter(|_| !self.log_buka) {
                    baris(ui, l);
                }
            });
            if ui.add(egui::Button::new("−").small().fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text(tr("Kecilkan log sesi")).clicked() {
                self.log_tampil = false;
            }
        });
        if self.log_buka {
            egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for l in &self.log {
                    ui.horizontal(|ui| baris(ui, l));
                }
            });
        }
    }

    fn bilah_status(&mut self, ui: &mut egui::Ui) {
        let Some(k) = &self.kerja else { return };
        ui.horizontal_centered(|ui| {
            let kecil = |t: String| tema::redup(t).size(11.5);
            let u = k.bor.unsur.get(k.unsur).map_or("tanpa assay", |u| u);
            ui.label(tr(kecil(format!("{} · {u} ({} lubang)", k.bor.nama, tema::angka(k.bor.lubang.len() as f64, 0)))));
            let a = |v: f64| tema::angka(v, 1);
            ui.label(RichText::new(tr(k.g.kursor.map_or("E —  N —  RL —".into(), |p| format!("E {}  N {}  RL {}", a(p[0] + k.bor.offset[0]), a(p[1] + k.bor.offset[1]), a(p[2]))))).size(11.5));
            ui.label(RichText::new(tr(k.ket_sayatan())).size(11.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tr(kecil("© Copyright Habil Abdillah 2026".into()))));
        });
    }
}

impl Kerja {
    pub fn ket_sayatan(&self) -> String {
        if self.tab == Tab::Long {
            return self.model.ket_long();
        }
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
    /// tetikus layar maya tidak ikut terpotret
    #[cfg(feature = "potret")]
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if self.potret.is_some() {
            raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_)));
        }
    }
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
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(tr("GC-Ex Drill Hole - galat")).set_description(isi).show();
}
fn main() {
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(format!("GC-Ex Drill Hole native {VERSI}")).with_inner_size([1600.0, 900.0]).with_min_inner_size([1000.0, 600.0]),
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
        let mut app = App { gpu: cc.wgpu_render_state.clone(), lisensi: gerbang::Lisensi::komputer_ini(), ..Default::default() };
        app.pasang_pref((!cfg!(feature = "potret")).then(pref::berkas), &cc.egui_ctx);
        app.hitung_gerbang();
        Ok(Box::new(Jendela {
            app,
            #[cfg(feature = "potret")]
            potret: potret::Potret::dari_argumen(),
        }))
    }));
    if let Err(e) = r {
        kotak_galat(&format!("Tampilan 3D tidak bisa dibuka di komputer ini. Perbarui driver kartu grafis, lalu coba lagi.\n\n{e}"));
        std::process::exit(1);
    }
}
