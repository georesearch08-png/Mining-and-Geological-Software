//! Halaman awal: Dua Jalan Masuk dan pemilihan berkas data bor. Pembacaan berjalan di latar.
use crate::{App, Jalur, tema};
use dh_core::bor::{Bor, Masukan};
use dh_core::periksa::{Temuan, periksa};
use dh_core::tabel::{PERAN, Tabel};
use eframe::egui::{self, RichText, Stroke};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

pub struct Hasil {
    pub bor: Bor,
    pub temuan: Vec<Temuan>,
}
enum Pesan {
    Tabel(Vec<Result<(usize, Tabel), String>>),
    Bor(Box<Result<Hasil, String>>, Jalur),
}
pub struct Awal {
    pub jalur: Jalur,
    pub nama: String,
    pub masukan: Masukan,
    pub galat: Vec<String>,
    tunggu: Option<(&'static str, Receiver<Pesan>)>,
}
impl Default for Awal {
    fn default() -> Self {
        Awal { jalur: Jalur::Nol, nama: String::new(), masukan: Masukan::default(), galat: vec![], tunggu: None }
    }
}
fn susun(nama: &str, m: &Masukan) -> Result<Hasil, String> {
    let bor = Bor::susun(nama, m)?;
    Ok(Hasil { temuan: periksa(&bor), bor })
}
pub fn baca_latihan() -> Result<Hasil, String> {
    const ISI: [(&str, &[u8]); 4] = [
        ("SIM_collar.csv", include_bytes!(concat!(env!("OUT_DIR"), "/collar.gz"))),
        ("SIM_survey.csv", include_bytes!(concat!(env!("OUT_DIR"), "/survey.gz"))),
        ("SIM_assay.csv", include_bytes!(concat!(env!("OUT_DIR"), "/assay.gz"))),
        ("SIM_geologi.csv", include_bytes!(concat!(env!("OUT_DIR"), "/geologi.gz"))),
    ];
    let mut m = Masukan::default();
    for (k, (n, z)) in ISI.into_iter().enumerate() {
        let mut b = vec![];
        flate2::read::GzDecoder::new(z).read_to_end(&mut b).map_err(|e| e.to_string())?;
        m.tabel[k] = Some(Tabel::baca(n, &b)?);
    }
    susun("VeinA_Simulasi", &m)
}

impl Awal {
    fn latar(&mut self, ket: &'static str, ctx: &egui::Context, f: impl FnOnce() -> Pesan + Send + 'static) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        self.tunggu = Some((ket, rx));
    }
    pub fn latihan(&mut self, jalur: Jalur, ctx: &egui::Context) {
        self.galat.clear();
        self.latar("Membaca data latihan…", ctx, move || Pesan::Bor(Box::new(baca_latihan()), jalur));
    }
    /// `peran` kosong = dikenali dari kolomnya.
    pub fn baca(&mut self, berkas: Vec<PathBuf>, peran: Option<usize>, ctx: &egui::Context) {
        self.galat.clear();
        self.latar("Membaca berkas…", ctx, move || {
            Pesan::Tabel(berkas.into_iter().map(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if ["xls", "xlsx", "xlsm", "mdb", "accdb"].iter().any(|x| n.to_lowercase().ends_with(&format!(".{x}"))) {
                    return Err(format!("{n}: Excel dan Access belum dibaca di versi native tahap 1. Simpan sebagai CSV dulu."));
                }
                let t = Tabel::baca(&n, &std::fs::read(&p).map_err(|e| format!("{n}: {e}"))?)?;
                let k = match peran {
                    Some(k) if t.nilai(PERAN[k]) > 0.0 => k,
                    Some(k) => return Err(format!("{n}: kolom khas {} tidak ditemukan", PERAN[k].nama())),
                    None => t.peran().ok_or_else(|| format!("{n}: isinya tidak dikenali sebagai collar, survey, assay, atau geologi"))? as usize,
                };
                Ok((k, t))
            }).collect())
        });
    }
}

impl App {
    #[cfg(test)]
    pub fn awal_sibuk(&self) -> bool {
        self.awal.tunggu.is_some()
    }
    pub fn awal_detak(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.awal.tunggu else { return };
        let p = match rx.try_recv() {
            Ok(p) => p,
            Err(std::sync::mpsc::TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            Err(_) => {
                self.awal.tunggu = None;
                return self.awal.galat.push("Pembacaan berhenti karena galat di aplikasi. Laporkan berkasnya.".into());
            }
        };
        self.awal.tunggu = None;
        match p {
            Pesan::Tabel(v) => {
                for r in v {
                    match r {
                        Ok((k, t)) => {
                            if k == 0 && self.awal.nama.is_empty() {
                                self.awal.nama = t.nama.clone();
                            }
                            self.awal.masukan.tabel[k] = Some(t);
                        }
                        Err(e) => self.awal.galat.push(e),
                    }
                }
            }
            Pesan::Bor(r, jalur) => match *r {
                Ok(h) => {
                    self.awal = Default::default();
                    self.buka(h, jalur);
                }
                Err(e) => self.awal.galat.push(e),
            },
        }
    }

    pub fn ui_awal(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let jatuh: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        let a = &mut self.awal;
        if !jatuh.is_empty() && a.tunggu.is_none() {
            a.baca(jatuh, None, &ctx);
        }
        let kartu = |ui: &mut egui::Ui, isi: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Frame::new().fill(tema::PANEL).stroke(Stroke::new(1.0, tema::GARIS)).corner_radius(8).inner_margin(16).show(ui, |ui| {
                ui.set_width(ui.available_width());
                isi(ui);
            });
            ui.add_space(8.0);
        };
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(28.0);
            let lebar = (ui.available_width() - 32.0).min(1040.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(lebar);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                kartu(ui, &mut |ui| {
                    ui.label(tema::tebal("Dari mana proyek ini dimulai?").size(16.0));
                    ui.label(tema::redup("Pilih satu jalan masuk. Project Tree menyesuaikan."));
                    ui.add_space(4.0);
                    ui.columns(2, |c| {
                        for (ui, (j, t, k)) in c.iter_mut().zip([
                            (Jalur::Nol, "Mulai dari nol", "Domain, solid, dan block model dibuat di GC-Ex dari data bor."),
                            (Jalur::Lanjut, "Lanjutkan dari Surpac / Leapfrog", "Memakai wireframe atau block model yang sudah ada sebagai acuan."),
                        ]) {
                            let on = a.jalur == j;
                            let r = egui::Frame::new().fill(if on { tema::PILIH } else { tema::PANEL2 }).stroke(Stroke::new(1.0, if on { tema::AKSEN_TX } else { tema::GARIS })).corner_radius(8).inner_margin(14).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(egui::Label::new(tema::tebal(t).size(14.0)).selectable(false));
                                ui.add(egui::Label::new(tema::redup(k)).selectable(false));
                            });
                            if r.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                a.jalur = j;
                            }
                        }
                    });
                });
                kartu(ui, &mut |ui| {
                    ui.label(tema::tebal("Data bor").size(16.0));
                    ui.label(tema::redup("Pilih berkas CSV atau TXT, atau jatuhkan semuanya sekaligus ke jendela ini. Hanya collar yang wajib."));
                    ui.add_space(4.0);
                    ui.columns(4, |c| {
                        for (k, ui) in c.iter_mut().enumerate() {
                            ui.label(tema::tebal(PERAN[k].nama()));
                            let b = ui.add_enabled(a.tunggu.is_none(), tema::utama(&format!("Pilih {}…", PERAN[k].nama())).min_size([ui.available_width(), 32.0].into()));
                            if b.clicked()
                                && let Some(p) = rfd::FileDialog::new().add_filter("CSV atau TXT", &["csv", "txt"]).add_filter("Semua berkas", &["*"]).pick_file()
                            {
                                a.baca(vec![p], Some(k), &ctx);
                            }
                            let mut buang = false;
                            match &a.masukan.tabel[k] {
                                Some(t) => {
                                    ui.horizontal(|ui| {
                                        buang = ui.small_button("×").on_hover_text("Batalkan berkas ini").clicked();
                                        ui.add(egui::Label::new(format!("{}, {} baris", t.sumber, tema::angka(t.r.len() as f64, 0))).truncate());
                                    });
                                    if t.bukan_utf8 {
                                        ui.colored_label(tema::KUNING, "Bukan UTF-8, dibaca sebagai Windows-1252");
                                    }
                                }
                                None => drop(ui.label(tema::redup(["wajib", "tanpa ini lubang dianggap tegak", "tanpa ini hanya garis jejak", "opsional"][k]))),
                            }
                            if buang {
                                a.masukan.tabel[k] = None;
                            }
                        }
                    });
                    for g in &a.galat {
                        ui.colored_label(tema::MERAH, g);
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Nama proyek");
                        ui.add(egui::TextEdit::singleline(&mut a.nama).desired_width(280.0).hint_text("mis. Vein A"));
                        let siap = a.masukan.tabel[0].is_some() && a.tunggu.is_none();
                        if ui.add_enabled(siap, tema::utama("Tampilkan")).on_disabled_hover_text("Pilih berkas collar dulu").clicked() {
                            let (n, m, j) = (if a.nama.trim().is_empty() { "Tanpa nama".to_string() } else { a.nama.trim().to_string() }, a.masukan.clone(), a.jalur);
                            a.galat.clear();
                            a.latar("Menyusun data…", &ctx, move || Pesan::Bor(Box::new(susun(&n, &m)), j));
                        }
                        if let Some((k, _)) = &a.tunggu {
                            ui.spinner();
                            ui.label(*k);
                        }
                    });
                });
                kartu(ui, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(tema::tebal("Data latihan").size(16.0));
                            ui.label(tema::redup("610 lubang rekaan untuk mencoba tampilan, tanpa berkas apa pun."));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(a.tunggu.is_none(), egui::Button::new(RichText::new("Buka data latihan"))).clicked() {
                                a.latihan(a.jalur, &ctx);
                            }
                        });
                    });
                });
                });
            });
        });
    }
}
