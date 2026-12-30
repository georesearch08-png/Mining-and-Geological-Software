//! Halaman awal: Dua Jalan Masuk dan pemilihan berkas data bor. Pembacaan berjalan di latar.
use crate::bahasa::tr;
use crate::simpanan::{Lalu, PROYEK, Tampilan, semua_muka};
use crate::{App, Jalur, tema};
use dh_core::bor::{self, Bor, Buangan, Masukan};
use dh_core::estimasi::Aoi;
use dh_core::periksa::{Temuan, periksa};
use dh_core::proyek::Proyek;
use dh_core::solid::Topo;
use dh_core::tabel::{PERAN, Tabel};
use dh_core::model::Model;
use dh_core::{blok, simpan, waktu, xlsx};
use eframe::egui::{self, RichText, Stroke};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// Proyek siap tampil.
pub struct Hasil {
    pub proyek: Proyek,
    pub bor: Bor,
    pub temuan: Vec<Temuan>,
    pub muka: Vec<Tampilan>,
    pub bm: Option<Model>,
    /// bagian proyek yang tidak terbaca
    pub galat: Vec<String>,
    /// data latihan tidak perlu disimpan
    pub latihan: bool,
}
impl Hasil {
    fn susun(proyek: Proyek, b: Buangan) -> Result<Hasil, String> {
        let bor = Bor::dari_data(&proyek.data, b)?;
        let (muka, galat) = semua_muka(&proyek);
        let mut galat: Vec<String> = galat.into_iter().map(|g| format!("Wireframe tidak terbaca, tetap disimpan di proyek: {g}")).collect();
        let bm = blok::dari_kerja(&proyek.work).unwrap_or_else(|e| {
            // kerangka blok besar disusun lagi dari ukurannya, seperti di HTML
            let ulang = blok::sumber_besar(&proyek.work).and_then(Aoi::dari_src).map(|o| o.bangun(&bor, None, Topo::dari(&proyek.data, bor.offset).as_ref()));
            match ulang {
                Some(Ok((m, _))) => return Some(m),
                Some(Err(t)) => galat.push(format!("{e} {t}")),
                None => galat.push(e),
            }
            None
        });
        Ok(Hasil { temuan: periksa(&bor), bor, muka, bm, galat, proyek, latihan: false })
    }
    pub fn dari_proyek(p: Proyek) -> Result<Hasil, String> {
        Hasil::susun(p, Buangan::default())
    }
}
enum Pesan {
    Tabel(Vec<Result<(usize, Tabel), String>>),
    Bor(Box<Result<Hasil, String>>),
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
fn susun(nama: &str, m: &Masukan, jalur: Jalur) -> Result<Hasil, String> {
    let (d, b) = bor::data(nama, m)?;
    Hasil::susun(simpan::proyek_baru(d, jalur == Jalur::Lanjut, waktu::sekarang()), b)
}
/// Tabel di dalam satu berkas: CSV satu, Excel satu per lembar.
fn tabel(p: &std::path::Path) -> Result<Vec<Tabel>, String> {
    let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match dh_core::berkas::ekstensi(&n).as_str() {
        "xlsx" | "xlsm" => xlsx::baca(p),
        "xls" => Err(format!("{n}: format Excel lama. Simpan ulang sebagai .xlsx atau CSV.")),
        "mdb" | "accdb" => Err(format!("{n}: Access belum dibaca di versi native. Ekspor tabelnya ke Excel atau CSV dulu.")),
        _ => Ok(vec![Tabel::baca(&n, &std::fs::read(p).map_err(|e| format!("{n}: {e}"))?)?]),
    }
}
/// Tabel dan tempatnya. `peran` kosong = dikenali dari kolomnya; lembar Excel lain (catatan, peta kolom) dilewati.
fn kenali(p: &std::path::Path, peran: Option<usize>) -> Result<Vec<(usize, Tabel)>, String> {
    let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let t = tabel(p)?;
    let Some(k) = peran else {
        let mut o: Vec<(usize, Tabel)> = vec![];
        for t in t {
            if let Some(k) = t.peran().map(|k| k as usize)
                && !o.iter().any(|x| x.0 == k)
            {
                o.push((k, t));
            }
        }
        return if o.is_empty() { Err(format!("{n}: isinya tidak dikenali sebagai collar, survey, assay, atau geologi")) } else { Ok(o) };
    };
    let nilai = |t: &Tabel| t.nilai(PERAN[k]);
    t.into_iter().filter(|t| nilai(t) > 0.0).max_by(|a, b| nilai(a).total_cmp(&nilai(b))).map(|t| vec![(k, t)]).ok_or_else(|| format!("{n}: kolom khas {} tidak ditemukan", PERAN[k].nama()))
}
pub fn baca_latihan(jalur: Jalur) -> Result<Hasil, String> {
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
    susun("VeinA_Simulasi", &m, jalur).map(|h| Hasil { latihan: true, ..h })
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
        self.latar("Membaca data latihan…", ctx, move || Pesan::Bor(Box::new(baca_latihan(jalur))));
    }
    /// `peran` kosong = dikenali dari kolomnya.
    pub fn baca(&mut self, berkas: Vec<PathBuf>, peran: Option<usize>, ctx: &egui::Context) {
        self.galat.clear();
        self.latar("Membaca berkas…", ctx, move || {
            Pesan::Tabel(berkas.iter().flat_map(|p| match kenali(p, peran) {
                Ok(v) => v.into_iter().map(Ok).collect(),
                Err(e) => vec![Err(e)],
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
                                self.awal.nama = dh_core::berkas::pangkal(t.sumber.split(" › ").next().unwrap_or("")).into();
                            }
                            self.awal.masukan.tabel[k] = Some(t);
                        }
                        Err(e) => self.awal.galat.push(e),
                    }
                }
            }
            Pesan::Bor(r) => match *r {
                Ok(h) => {
                    self.awal = Default::default();
                    self.buka(h);
                }
                Err(e) => self.awal.galat.push(e),
            },
        }
    }

    pub fn ui_awal(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let jatuh: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = jatuh.iter().find(|p| PROYEK.iter().any(|x| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x)))) {
            return self.minta(Lalu::Buka(p.clone()), &ctx);
        }
        let (mut buka, sibuk) = (false, self.ket_sibuk());
        let a = &mut self.awal;
        if !jatuh.is_empty() && a.tunggu.is_none() {
            a.baca(jatuh, None, &ctx);
        }
        let kartu = |ui: &mut egui::Ui, isi: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Frame::new().fill(tema::panel()).stroke(Stroke::new(1.0, tema::garis())).corner_radius(8).inner_margin(16).show(ui, |ui| {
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
                            let r = egui::Frame::new().fill(if on { tema::pilih() } else { tema::panel2() }).stroke(Stroke::new(1.0, if on { tema::aksen_tx() } else { tema::garis() })).corner_radius(8).inner_margin(14).show(ui, |ui| {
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
                    ui.label(tema::redup("Pilih berkas Excel, CSV, atau TXT, atau jatuhkan semuanya sekaligus ke jendela ini. Satu berkas Excel boleh berisi keempat tabel. Hanya collar yang wajib."));
                    ui.add_space(4.0);
                    ui.columns(4, |c| {
                        for (k, ui) in c.iter_mut().enumerate() {
                            ui.label(tema::tebal(PERAN[k].nama()));
                            let b = ui.add_enabled(a.tunggu.is_none(), tema::utama(&format!("Pilih {}…", PERAN[k].nama())).min_size([ui.available_width(), 32.0].into()));
                            if b.clicked()
                                && let Some(p) = rfd::FileDialog::new().add_filter(tr("Excel, CSV, atau TXT"), &["xlsx", "xlsm", "csv", "txt"]).add_filter(tr("Semua berkas"), &["*"]).pick_file()
                            {
                                a.baca(vec![p], Some(k), &ctx);
                            }
                            let mut buang = false;
                            match &a.masukan.tabel[k] {
                                Some(t) => {
                                    ui.horizontal(|ui| {
                                        buang = ui.small_button("×").on_hover_text(tr("Batalkan berkas ini")).clicked();
                                        ui.add(egui::Label::new(tr(format!("{}, {} baris", t.sumber, tema::angka(t.r.len() as f64, 0)))).truncate());
                                    });
                                    if t.bukan_utf8 {
                                        ui.colored_label(tema::kuning(), tr("Bukan UTF-8, dibaca sebagai Windows-1252"));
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
                        ui.colored_label(tema::merah(), tr(g));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(tr("Nama proyek"));
                        ui.add(egui::TextEdit::singleline(&mut a.nama).desired_width(280.0).hint_text(tr("mis. Vein A")));
                        let siap = a.masukan.tabel[0].is_some() && a.tunggu.is_none();
                        if ui.add_enabled(siap, tema::utama("Tampilkan")).on_disabled_hover_text(tr("Pilih berkas collar dulu")).clicked() {
                            let (n, m, j) = (if a.nama.trim().is_empty() { "Tanpa nama".to_string() } else { a.nama.trim().to_string() }, a.masukan.clone(), a.jalur);
                            a.galat.clear();
                            a.latar("Menyusun data…", &ctx, move || Pesan::Bor(Box::new(susun(&n, &m, j))));
                        }
                        if let Some((k, _)) = &a.tunggu {
                            ui.spinner();
                            ui.label(tr(*k));
                        }
                    });
                });
                kartu(ui, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(tema::tebal("Proyek tersimpan").size(16.0));
                            ui.label(tema::redup("Berkas .prj atau .dh3d, juga yang dibuat di GC-Ex Drill Hole yang biasa."));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            buka = ui.add_enabled(sibuk.is_none(), egui::Button::new(tr("Buka proyek…"))).clicked();
                            if let Some(k) = sibuk {
                                ui.label(tr(k));
                                ui.spinner();
                            }
                        });
                    });
                });
                kartu(ui, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(tema::tebal("Data latihan").size(16.0));
                            ui.label(tema::redup("610 lubang rekaan untuk mencoba tampilan, tanpa berkas apa pun."));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(a.tunggu.is_none(), egui::Button::new(RichText::new(tr("Buka data latihan")))).clicked() {
                                a.latihan(a.jalur, &ctx);
                            }
                        });
                    });
                });
                });
            });
        });
        if buka {
            self.pilih_buka(&ctx);
        }
    }
}
