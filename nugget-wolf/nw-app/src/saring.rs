//! Filter blok di tampilan 3D: kelas kadar, klasifikasi, dan atribut. Hanya tampilan; hitungan, laporan, dan ekspor tetap memakai semua blok.
use crate::app::{App, WARNA_GOLONGAN, Warna, kelas_ke, tanpa};
use crate::panel::{awas, catatan};
use crate::tema::{self, tebal};
use eframe::egui::{self, Color32, RichText, Ui, vec2};
use nw_core::js::ribuan;
use nw_core::kelas::Kelas;
use std::collections::BTreeSet;

/// Atribut teks dengan isi berbeda lebih banyak dari ini tidak bisa dipilih satu per satu.
const MAKS_ISI: usize = 60;

pub struct Saring {
    pub jendela: bool,
    /// lima kelas kadar, lalu tanpa kadar
    pub kadar: [bool; 6],
    /// Measured, Indicated, Inferred, belum diklasifikasi
    pub golongan: [bool; 4],
    pub syarat: Vec<Syarat>,
    /// jumlah blok yang lolos; `None` = tidak ada yang disaring
    pub lolos: Option<usize>,
}
impl Default for Saring {
    fn default() -> Self {
        Saring { jendela: false, kadar: [true; 6], golongan: [true; 4], syarat: vec![], lolos: None }
    }
}
/// Satu atribut. Blok yang tidak punya nilainya disembunyikan.
#[derive(Default)]
pub struct Syarat {
    pub atribut: String,
    /// `None` = tanpa batas
    pub min: Option<f64>,
    pub maks: Option<f64>,
    /// isi atribut teks yang disembunyikan
    pub mati: BTreeSet<String>,
    /// rentang data atau isi yang ada; diperbarui bersama adegan
    pub ada: Ada,
}
#[derive(Default, PartialEq, Debug)]
pub enum Ada {
    #[default]
    Tidak,
    Angka(f64, f64),
    Teks(Vec<String>),
}
enum Isi {
    Angka(Vec<f64>),
    Teks(Vec<String>),
}

impl App {
    /// Nama atribut block model, sama dengan nama kolom di ekspor, lalu atribut berkas `.mdl` yang dibuka.
    pub fn daftar_atribut(&self) -> Vec<String> {
        let mut o: Vec<String> = vec![];
        for u in self.daftar_unsur() {
            let (mutu, nn, sim, luc) = if u == self.par.unsur {
                (&self.mutu, self.hasil.is_some(), self.sim.is_some(), self.luc.is_some())
            } else {
                let Some(l) = self.lembar.iter().find(|l| l.unsur == u && l.nilai.iter().any(|n| n.0.is_some())) else { continue };
                (&l.mutu, l.hasil.is_some(), l.sim.is_some(), l.luc.is_some())
            };
            let mutu = mutu.iter().any(|m| m.is_some());
            for (n, ada) in [("est", true), ("nn", nn), ("sim_rata", sim), ("sim_p10", sim), ("sim_p50", sim), ("sim_p90", sim), ("luc", luc), ("panel", luc), ("nsamp", mutu), ("nhole", mutu), ("spasi", mutu), ("kv", mutu), ("sor", mutu), ("ke", mutu)] {
                if ada {
                    o.push(format!("{u}_{n}"));
                }
            }
        }
        let u: Vec<&str> = o.iter().filter_map(|n| n.strip_suffix("_est")).collect();
        let pas: Vec<String> = if u.len() == 1 { vec!["pass".into()] } else { u.iter().map(|u| format!("{u}_pass")).collect() };
        o.extend(["density", "domain"].map(String::from));
        o.extend(pas);
        if self.golongan.iter().any(|g| g.is_some()) {
            o.push("klasifikasi".into());
        }
        if let Some(f) = self.buka.as_ref().and_then(|b| b.berkas.as_ref()) {
            let lama: Vec<String> = f.bm.atr.iter().filter(|a| !a.kalkulasi && !o.iter().any(|n| n.eq_ignore_ascii_case(&a.nama))).map(|a| a.nama.clone()).collect();
            o.extend(lama);
        }
        o
    }
    fn isi_atribut(&self, nama: &str) -> Option<Isi> {
        let n = self.b.isi.len();
        match nama {
            "pass" => return Some(Isi::Teks(self.b.isi.iter().map(|b| b.pas.clone()).collect())),
            "density" => return Some(Isi::Angka(self.rapat())),
            "domain" => return Some(Isi::Teks(self.tanda.blok.iter().map(|t| t.map_or(String::new(), |t| self.tanda.nama[t as usize].clone())).collect())),
            "klasifikasi" if self.golongan.iter().any(|g| g.is_some()) => return Some(Isi::Teks(self.golongan.iter().map(|g| g.map_or("", |g| g.nama()).to_string()).collect())),
            _ => {}
        }
        if let Some((u, a)) = self.daftar_unsur().into_iter().find_map(|u| Some((u.clone(), nama.strip_prefix(&u)?.strip_prefix('_')?.to_string()))) {
            let l = self.lembar.iter().find(|l| l.unsur == u);
            let (mutu, hasil, sim, luc) = if u == self.par.unsur { (&self.mutu, &self.hasil, &self.sim, &self.luc) } else { l.map(|l| (&l.mutu, &l.hasil, &l.sim, &l.luc))? };
            let sim = |j: usize| sim.as_ref().map(|s| Isi::Angka(s.blok.iter().map(|v| v[j] as f64).collect()));
            let mutu = |f: fn(&nw_core::kriging::Mutu) -> f64| Some(Isi::Angka(mutu.iter().map(|m| m.as_ref().map_or(f64::NAN, f)).collect()));
            let isi = match a.as_str() {
                "est" if u == self.par.unsur => Some(Isi::Angka(self.b.isi.iter().map(|b| b.kadar.unwrap_or(f64::NAN)).collect())),
                "est" => Some(Isi::Angka(l?.nilai.iter().map(|n| n.0.unwrap_or(f64::NAN)).collect())),
                "pass" if u == self.par.unsur => Some(Isi::Teks(self.b.isi.iter().map(|b| b.pas.clone()).collect())),
                "pass" => Some(Isi::Teks(l?.nilai.iter().map(|n| n.1.clone()).collect())),
                "nn" => hasil.as_ref().map(|h| Isi::Angka(h.nn.iter().map(|v| *v as f64).collect())),
                "luc" => luc.as_ref().map(|l| Isi::Angka(l.blok.iter().map(|v| *v as f64).collect())),
                "panel" => luc.as_ref().map(|l| Isi::Angka(l.nomor())),
                "sim_rata" => sim(0),
                "sim_p10" => sim(1),
                "sim_p50" => sim(2),
                "sim_p90" => sim(3),
                "nsamp" => mutu(|m| m.komposit as f64),
                "nhole" => mutu(|m| m.lubang as f64),
                "spasi" => mutu(|m| m.spasi as f64),
                "kv" => mutu(|m| m.kv as f64),
                "sor" => mutu(|m| m.sor as f64),
                "ke" => mutu(|m| m.ke as f64),
                _ => None,
            };
            if isi.is_some() {
                return isi;
            }
        }
        // blok tambahan di belakang blok berkas tidak punya nilai atribut lama
        let bm = &self.buka.as_ref()?.berkas.as_ref()?.bm;
        let i = bm.cari(nama)?;
        Some(if bm.atr[i].teks() {
            let mut t = bm.teks(i);
            t.resize(n, String::new());
            Isi::Teks(t)
        } else {
            let mut v = bm.angka(i);
            v.resize(n, f64::NAN);
            Isi::Angka(v)
        })
    }
    /// Blok yang lolos filter; `None` bila tidak ada yang disaring.
    pub(crate) fn saring_blok(&mut self) -> Option<Vec<bool>> {
        let mut syarat = std::mem::take(&mut self.saring.syarat);
        let s = &self.saring;
        let mut o = vec![true; self.b.isi.len()];
        if s.kadar.contains(&false) {
            o.iter_mut().enumerate().for_each(|(n, o)| *o &= s.kadar[self.nilai_blok(n).map_or(5, |v| kelas_ke(&self.kelas, v))]);
        }
        if s.golongan.contains(&false) {
            o.iter_mut().zip(&self.golongan).for_each(|(o, g)| *o &= s.golongan[g.map_or(3, |g| g as usize)]);
        }
        for s in &mut syarat {
            // atribut yang belum atau tidak lagi ada tidak menyaring apa pun
            s.ada = match self.isi_atribut(&s.atribut) {
                None => Ada::Tidak,
                Some(Isi::Angka(v)) => {
                    let (a, b) = (s.min.unwrap_or(f64::NEG_INFINITY), s.maks.unwrap_or(f64::INFINITY));
                    o.iter_mut().zip(&v).for_each(|(o, v)| *o &= v.is_finite() && *v >= a && *v <= b);
                    let g = v.iter().filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |g, v| (g.0.min(*v), g.1.max(*v)));
                    if g.0 <= g.1 { Ada::Angka(g.0, g.1) } else { Ada::Angka(0.0, 0.0) }
                }
                Some(Isi::Teks(t)) => {
                    o.iter_mut().zip(&t).for_each(|(o, t)| *o &= !s.mati.contains(t));
                    Ada::Teks(t.into_iter().collect::<BTreeSet<_>>().into_iter().collect())
                }
            };
        }
        let aktif = s.kadar.contains(&false) || s.golongan.contains(&false) || !syarat.is_empty();
        self.saring.syarat = syarat;
        self.saring.lolos = aktif.then(|| o.iter().filter(|o| **o).count());
        aktif.then_some(o)
    }

    pub(crate) fn tombol_saring(&mut self, ui: &mut Ui) {
        let t = self.saring.lolos.map_or("Filter".into(), |n| format!("Filter: {} dari {} blok", ribuan(n), ribuan(self.b.isi.len())));
        let r = ui.add_enabled(!self.b.isi.is_empty(), egui::Button::selectable(self.saring.jendela || self.saring.lolos.is_some(), t));
        if r.on_hover_text("Pilih blok yang ditampilkan: kelas kadar, klasifikasi, atau atribut").on_disabled_hover_text("Belum ada block model").clicked() {
            self.saring.jendela = !self.saring.jendela;
            self.tab = crate::app::Tab::Tiga;
        }
    }
    pub(crate) fn jendela_saring(&mut self, ctx: &egui::Context, r: egui::Rect) {
        if !self.saring.jendela || self.b.isi.is_empty() {
            return;
        }
        let mut buka = true;
        egui::Window::new("Filter blok").open(&mut buka).resizable(false).default_pos(r.min + vec2(12.0, 12.0)).default_width(290.0).constrain_to(r).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height((r.height() - 90.0).max(120.0)).min_scrolled_height((r.height() - 90.0).max(120.0)).show(ui, |ui| self.isi_saring(ui));
        });
        self.saring.jendela = buka;
    }
    fn isi_saring(&mut self, ui: &mut Ui) {
        let mut ubah = false;
        let (n, semua) = (self.saring.lolos.unwrap_or(self.b.isi.len()), self.b.isi.len());
        ui.horizontal(|ui| {
            ui.label(format!("Tampil {} dari {} blok", ribuan(n), ribuan(semua)));
            if ui.add_enabled(self.saring.lolos.is_some(), egui::Button::new("Tampilkan semua")).clicked() {
                self.saring = Saring { jendela: true, ..Default::default() };
                ubah = true;
            }
        });
        if !self.lapis[2] {
            awas(ui, "Lapisan Block model sedang off.");
        }
        ui.separator();
        let jenis = match self.warna { Warna::Nn => "NN ", Warna::Luc => "LUC ", Warna::Sim(i) => ["P10 ", "P50 ", "P90 "][i - 1], _ => "" };
        ui.label(tebal(format!("Kadar {jenis}{} ({})", self.par.unsur, self.par.satuan())));
        let baris = self.palet.warna(self.par.persen).into_iter().zip(self.nama_kelas()).chain([(tanpa(), "Tanpa kadar".to_string())]);
        ubah |= pilihan(ui, baris, &mut self.saring.kadar);
        ui.separator();
        ui.label(tebal("Klasifikasi"));
        if self.golongan.iter().all(|g| g.is_none()) && !self.saring.golongan.contains(&false) {
            catatan(ui, "Belum ada. Jalankan kriging, atau buka block model yang punya atribut kelas.");
        } else {
            let baris = Kelas::SEMUA.iter().map(|k| (WARNA_GOLONGAN[*k as usize], k.nama().to_string())).chain([(tanpa(), "Belum ada kelas".to_string())]);
            ubah |= pilihan(ui, baris, &mut self.saring.golongan);
        }
        ui.separator();
        ui.label(tebal("Atribut"));
        let mut hapus = None;
        for (i, s) in self.saring.syarat.iter_mut().enumerate() {
            ui.push_id(("syarat", i), |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&s.atribut).monospace());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Hapus syarat ini").clicked() {
                            hapus = Some(i);
                        }
                    });
                });
                match &s.ada {
                    Ada::Tidak => awas(ui, "Atribut ini tidak ada di block model sekarang, jadi tidak menyaring."),
                    Ada::Angka(a, b) => {
                        let cepat = ((b - a) / 200.0).max(1e-4);
                        ui.horizontal(|ui| {
                            for (v, batas, nama) in [(&mut s.min, *a, "dari "), (&mut s.maks, *b, "sampai ")] {
                                let mut x = v.unwrap_or(batas);
                                if ui.add(egui::DragValue::new(&mut x).speed(cepat).max_decimals(4).prefix(nama)).changed() {
                                    *v = Some(x);
                                    ubah = true;
                                }
                            }
                        });
                        if s.min.zip(s.maks).is_some_and(|(a, b)| a > b) {
                            awas(ui, "Batas bawah lebih besar dari batas atas.");
                        }
                    }
                    Ada::Teks(l) if l.len() > MAKS_ISI => awas(ui, format!("{} isi berbeda, terlalu banyak untuk dipilih satu per satu.", l.len())),
                    Ada::Teks(l) => {
                        ui.horizontal_wrapped(|ui| {
                            for t in l {
                                let mut on = !s.mati.contains(t);
                                if ui.checkbox(&mut on, if t.is_empty() { "(kosong)" } else { t }).changed() {
                                    if on { s.mati.remove(t); } else { s.mati.insert(t.clone()); }
                                    ubah = true;
                                }
                            }
                        });
                    }
                }
            });
        }
        if let Some(i) = hapus {
            self.saring.syarat.remove(i);
            ubah = true;
        }
        let mut baru = None;
        egui::ComboBox::from_id_salt("atribut baru").width(ui.available_width().min(270.0)).selected_text("+ Tambah atribut").show_ui(ui, |ui| {
            for n in self.daftar_atribut() {
                if !self.saring.syarat.iter().any(|s| s.atribut == n) && ui.selectable_label(false, &n).clicked() {
                    baru = Some(n);
                }
            }
        });
        if let Some(atribut) = baru {
            self.saring.syarat.push(Syarat { atribut, ..Default::default() });
            ubah = true;
        }
        ui.add_space(4.0);
        catatan(ui, "Hanya tampilan 3D. Hitungan, laporan, dan ekspor tetap memakai semua blok.");
        self.kotor |= ubah;
    }
}
/// Kotak centang berwarna; "hanya" menyisakan satu baris. Hasilnya `true` bila ada yang berubah.
fn pilihan<const N: usize>(ui: &mut Ui, baris: impl Iterator<Item = (Color32, String)>, on: &mut [bool; N]) -> bool {
    let lama = *on;
    for (i, (w, t)) in baris.enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut on[i], "");
            ui.colored_label(w, "■");
            ui.label(RichText::new(t).color(if on[i] { tema::tx() } else { tema::redup() }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("hanya ini").clicked() {
                    *on = std::array::from_fn(|k| k == i);
                }
            });
        });
    }
    lama != *on
}
