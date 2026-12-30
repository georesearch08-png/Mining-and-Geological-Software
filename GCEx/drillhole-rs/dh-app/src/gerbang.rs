//! Gerbang aplikasi, sama dengan versi Electron: syarat penggunaan disetujui sekali per versi, lalu lisensi GC-Ex terikat
//! komputer. Kedua berkasnya dipakai bersama GC-Ex Drill Hole yang terpasang. Diringkas dari `block-model/blockmodel-rs/bm-app/src/gerbang.rs`.
use crate::bahasa::tr;
use crate::{App, tema};
use dh_core::lisensi::{self, KODE_APP, Penyimpan};
use dh_core::waktu;
use eframe::egui;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gerbang {
    #[default]
    Buka,
    Syarat,
    Aktivasi,
}
pub struct Lisensi {
    pub p: Penyimpan,
    pub appdata: PathBuf,
    pub teks: String,
    /// (pesan, baik)
    pub pesan: Option<(String, bool)>,
}
impl Lisensi {
    /// `None` = tidak diperiksa: exe pengembang dengan `DH_UJI_TANPA_LISENSI`, dan alat potret.
    pub fn komputer_ini() -> Option<Lisensi> {
        let bebas = cfg!(feature = "potret") || (cfg!(debug_assertions) && std::env::var_os("DH_UJI_TANPA_LISENSI").is_some());
        (!bebas).then(|| Lisensi { p: Penyimpan::baru(), appdata: lisensi::folder_appdata(), teks: String::new(), pesan: None })
    }
}

const SYARAT: &str = include_str!("../../../legal-gcex/SYARAT_PENGGUNAAN.txt");

impl App {
    pub fn hitung_gerbang(&mut self) {
        let Some(l) = &mut self.lisensi else { return };
        if !lisensi::syarat_disetujui(&l.appdata) {
            self.gerbang = Gerbang::Syarat;
            return;
        }
        let r = l.p.periksa(KODE_APP);
        self.gerbang = if r.ok { Gerbang::Buka } else { Gerbang::Aktivasi };
        if !r.ok && !r.tidak_ada {
            l.pesan = Some((r.alasan.clone(), false));
        }
        if let Some(d) = r.sisa_hari.filter(|d| r.ok && *d <= 14) {
            let e = r.info.map(|i| i.e).unwrap_or_default();
            self.gagal(format!("Lisensi GC-Ex berakhir dalam {d} hari ({e}). Minta kunci perpanjangan ke penerbit GC-Ex, lalu pasang lewat menu Berkas, Lisensi GC-Ex."));
        }
    }

    pub fn ui_gerbang(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(tema::latar()).inner_margin(24)).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                egui::Frame::new().fill(tema::panel()).stroke(egui::Stroke::new(1.0, tema::garis())).inner_margin(18).corner_radius(8).show(ui, |ui| {
                    ui.set_max_width(660.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| if self.gerbang == Gerbang::Syarat { self.ui_syarat(ui) } else { self.ui_aktivasi(ui) });
                });
            });
        });
    }

    fn ui_syarat(&mut self, ui: &mut egui::Ui) {
        ui.label(tema::tebal("Syarat penggunaan dan penafian GC-Ex").size(17.0));
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height((ui.available_height() - 60.0).max(120.0)).show(ui, |ui| ui.label(egui::RichText::new(SYARAT).monospace()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(tema::utama("Setuju")).clicked() {
                let r = self.lisensi.as_ref().map(|l| lisensi::setujui_syarat(&l.appdata, &waktu::iso(waktu::sekarang())));
                self.hitung_gerbang();
                if let (Some(Err(e)), Some(l)) = (r, &self.lisensi) {
                    // tidak bisa dicatat: jangan mengunci pengguna di layar ini, tanyakan lagi lain kali
                    self.gerbang = if l.p.periksa(KODE_APP).ok { Gerbang::Buka } else { Gerbang::Aktivasi };
                    self.gagal(format!("Persetujuan tidak bisa dicatat, akan ditanyakan lagi lain kali. {e}"));
                }
            }
            if ui.button(tr("Tidak setuju, keluar")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn ui_aktivasi(&mut self, ui: &mut egui::Ui) {
        let Some(l) = &mut self.lisensi else { return };
        ui.label(tema::tebal("Aktivasi GC-Ex Drill Hole").size(17.0));
        ui.label(tr("Kirim ID komputer ini ke penerbit GC-Ex, lalu tempel kunci lisensi yang Anda terima atau buka berkas .gcexlic."));
        ui.add_space(8.0);
        ui.label(tema::tebal("ID komputer"));
        ui.horizontal(|ui| {
            ui.label(tema::mono(&l.p.mid).size(20.0).color(tema::aksen_tx()));
            if ui.button(tr("Salin")).clicked() {
                ui.ctx().copy_text(l.p.mid.clone());
                l.pesan = Some(("ID komputer disalin.".into(), true));
            }
        });
        ui.add_space(8.0);
        ui.label(tema::tebal("Kunci lisensi"));
        ui.add(egui::TextEdit::multiline(&mut l.teks).desired_rows(4).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text(tr("GCEX1.…")));
        let mut aktifkan = false;
        ui.horizontal(|ui| {
            if ui.add_enabled(!l.teks.trim().is_empty(), tema::utama("Aktifkan")).on_disabled_hover_text(tr("Tempel kunci lisensi dulu")).clicked() {
                aktifkan = true;
            }
            if ui.button(tr("Buka berkas lisensi…")).clicked()
                && let Some(f) = rfd::FileDialog::new().add_filter(tr("Lisensi GC-Ex"), &["gcexlic", "txt"]).pick_file()
            {
                match std::fs::read_to_string(&f) {
                    Ok(t) => {
                        l.teks = t.trim().to_string();
                        aktifkan = true;
                    }
                    Err(e) => l.pesan = Some((format!("Berkas tidak terbaca. {e}"), false)),
                }
            }
            // dibuka dari menu selagi lisensi lamanya masih sah
            if self.ganti_kunci && ui.button(tr("Batal")).clicked() {
                self.gerbang = Gerbang::Buka;
            }
            if ui.button(tr("Keluar")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if aktifkan {
            let r = l.p.aktifkan(&l.teks, KODE_APP);
            if r.ok {
                l.pesan = None;
                l.teks.clear();
                self.gerbang = Gerbang::Buka;
                self.catat(false, "Lisensi GC-Ex aktif");
                return;
            }
            l.pesan = Some((r.alasan, false));
        }
        if let Some((m, baik)) = &l.pesan {
            ui.colored_label(if *baik { tema::tx() } else { tema::kuning() }, tr(m));
        }
        ui.label(tema::redup(format!("Berkas lisensi: {}", l.p.berkas.display())).size(11.5));
    }

    /// Isi jendela Berkas > Lisensi GC-Ex.
    pub fn ui_info_lisensi(&mut self, ctx: &egui::Context) {
        let mut buka = self.info_lisensi;
        egui::Window::new(tr("Lisensi GC-Ex")).open(&mut buka).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let Some(l) = &self.lisensi else { return drop(ui.label(tr("Lisensi tidak diperiksa di exe pengembang."))) };
            let r = l.p.periksa(KODE_APP);
            let mut baris = vec![("ID komputer", l.p.mid.clone()), ("Status", if r.ok { "aktif".into() } else { r.alasan })];
            if let Some(i) = r.info {
                baris.push(("Pemegang", if i.o.is_empty() { i.n } else { format!("{} ({})", i.n, i.o) }));
                baris.push(("Berlaku sampai", if i.e.is_empty() { "tanpa batas waktu".into() } else { i.e }));
                baris.push(("Nomor lisensi", i.id));
            }
            egui::Grid::new("info_lisensi").num_columns(2).show(ui, |ui| {
                for (k, v) in baris {
                    ui.label(tema::redup(k));
                    ui.label(tr(v));
                    ui.end_row();
                }
            });
            if ui.button(tr("Ganti kunci…")).clicked() {
                (self.ganti_kunci, self.gerbang, self.info_lisensi) = (r.ok, Gerbang::Aktivasi, false);
            }
        });
        self.info_lisensi &= buka;
    }
}
