//! Block model acuan di jendela: pilihan atribut dan saringan, gambar 3D dan sayatan, panel, legenda.
use crate::bahasa::tr;
use crate::render3d::{Ruas, Titik};
use crate::pandang::{f3, warna_kelas, warna_kode};
use crate::pemodelan::MintaModel;
use crate::{Kerja, tema};
use dh_core::blok::{self, SISI};
use dh_core::jejak::P3;
use dh_core::model::{KOSONG, Model};
use dh_core::statistik::Kelas;
use eframe::egui::{self, Color32, Sense, vec2};
use std::path::PathBuf;
use std::sync::Arc;

/// sisi blok paling banyak di 3D, supaya kartu grafis kecil tetap lancar
const SISI_MAKS: usize = 1_500_000;

#[derive(Clone)]
pub struct Blok {
    pub m: Arc<Model>,
    pub atribut: String,
    /// kelas terendah yang ditampilkan; 0 = semua blok
    pub mulai: usize,
    pub tampak: bool,
    /// berkas aslinya bila baru diimpor
    pub berkas: Option<PathBuf>,
}
/// Kelas satu blok.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Isi {
    Kelas(usize),
    Kode(usize),
    Kosong,
}
impl Blok {
    /// Atribut awal: bernama sama dengan unsur bor, atau emas, atau angka pertama.
    #[cfg(test)]
    pub fn baru(m: Model, unsur: &str, kelas: &Kelas, berkas: Option<PathBuf>) -> Blok {
        Blok::dari(Arc::new(m), unsur, kelas, berkas)
    }
    pub fn dari(m: Arc<Model>, unsur: &str, kelas: &Kelas, berkas: Option<PathBuf>) -> Blok {
        let awal = |a: &str| m.num.keys().find(|k| !a.is_empty() && k.to_lowercase().starts_with(&a.to_lowercase())).cloned();
        let atribut = awal(unsur).or_else(|| awal("au")).or_else(|| m.atribut().next().cloned()).unwrap_or_default();
        let mut b = Blok { m, atribut, mulai: 0, tampak: true, berkas };
        b.mulai_bawaan(kelas);
        b
    }
    /// Hanya blok di atas batas kelas terendah, bila ada.
    pub fn mulai_bawaan(&mut self, kelas: &Kelas) {
        self.mulai = (!kelas.batas.is_empty() && (0..self.m.n).any(|i| matches!(self.isi(i, kelas), Isi::Kelas(k) if k > 0))) as usize;
    }
    fn isi(&self, i: usize, kelas: &Kelas) -> Isi {
        if let Some(v) = self.m.num.get(&self.atribut) {
            // Surpac dan GC-Ex menulis −99 untuk blok tanpa nilai
            return if v[i].is_nan() || v[i] <= -90.0 { Isi::Kosong } else { Isi::Kelas(kelas.dari(v[i] as f64)) };
        }
        match self.m.kat.get(&self.atribut).map(|k| k.kode[i]) {
            Some(k) if k != KOSONG => Isi::Kode(k as usize),
            _ => Isi::Kosong,
        }
    }
    pub fn terpilih(&self, kelas: &Kelas) -> Vec<usize> {
        (0..self.m.n).filter(|&i| blok::sah(&self.m, i) && (self.mulai == 0 || matches!(self.isi(i, kelas), Isi::Kelas(k) if k >= self.mulai))).collect()
    }
    fn warna(&self, i: usize, kelas: &Kelas) -> Color32 {
        match self.isi(i, kelas) {
            Isi::Kelas(k) => warna_kelas(k),
            Isi::Kode(k) => warna_kode(k),
            Isi::Kosong => tema::garis(),
        }
    }
}

/// Hasil saringan dan gambar yang disimpan antar-frame.
#[derive(Default)]
pub struct Gambaran {
    kunci: Option<(usize, String, usize, Vec<f64>, u64)>,
    pub pilih: Arc<Vec<usize>>,
    sisi: Option<Arc<Vec<Titik>>>,
    pub terlalu_banyak: bool,
}

impl Kerja {
    /// Nomor blok yang lolos saringan.
    pub fn blok_tampil(&mut self) -> Arc<Vec<usize>> {
        let Some(b) = self.bm_lihat() else { return Default::default() };
        let k = Some((Arc::as_ptr(&b.m) as usize, b.atribut.clone(), b.mulai, self.kelas.batas.clone(), self.lapor.kunci_topeng(&b.m)));
        if self.g.blok.kunci != k {
            self.g.blok = Gambaran { kunci: k, pilih: Arc::new(self.lapor.saring(&b.m, b.terpilih(&self.kelas))), ..Default::default() };
        }
        self.g.blok.pilih.clone()
    }
    /// Sisi blok yang tampak dari luar, untuk 3D. Dengan Slicer: hanya blok yang menyentuh slab.
    pub fn sisi_blok(&mut self) -> Arc<Vec<Titik>> {
        let pilih = self.blok_tampil();
        let Some(b) = self.bm_lihat().filter(|b| b.tampak) else { return Default::default() };
        if let Some(s) = self.g.blok.sisi.as_ref().filter(|_| !self.potong) {
            return s.clone();
        }
        let off = self.bor.offset;
        let iris: Vec<usize> = if self.potong {
            let (bid, pos) = self.sayatan();
            let r = bid.rangka();
            pilih.iter().copied().filter(|&i| blok::di_slab(&b.m, i, off, &r, pos, self.tebal)).collect()
        } else {
            vec![]
        };
        let sisi = blok::sisi_luar(&b.m, if self.potong { &iris } else { &pilih });
        // gelap terang per sisi: −x, +x, −y, +y, −z, +z; cahaya dari barat laut atas
        const TERANG: [f32; 6] = [0.86, 0.66, 0.72, 0.92, 0.5, 1.0];
        let mut o = Vec::with_capacity(sisi.len().min(SISI_MAKS) * 6);
        for &(i, s) in sisi.iter().take(SISI_MAKS) {
            let p = blok::sudut(&b.m, i, off);
            let w = b.warna(i, &self.kelas);
            let w = [w.r(), w.g(), w.b()].map(|c| (c as f32 * TERANG[s]) as u8);
            let q = SISI[s].map(|k| Titik { pos: f3(p[k]), warna: [w[0], w[1], w[2], 255] });
            o.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
        self.g.blok.terlalu_banyak = sisi.len() > SISI_MAKS;
        let o = Arc::new(o);
        if !self.potong {
            self.g.blok.sisi = Some(o.clone());
        }
        o
    }
    /// Penampang blok di bidang tengah sayatan: isi dan garis tepinya.
    pub fn iris_blok(&mut self) -> (Vec<Titik>, Vec<Ruas>) {
        let pilih = self.blok_tampil();
        let (bid, pos) = self.sayatan();
        let r = bid.rangka();
        let Some(b) = self.bm_lihat().filter(|b| b.tampak) else { return Default::default() };
        let off = self.bor.offset;
        let (mut isi, mut tepi) = (vec![], vec![]);
        for &i in pilih.iter().filter(|&&i| blok::di_slab(&b.m, i, off, &r, pos, 0.0)) {
            let p = blok::irisan(&r, pos, &blok::sudut(&b.m, i, off));
            let w = b.warna(i, &self.kelas);
            let t = |q: P3| Titik { pos: f3(q), warna: [w.r(), w.g(), w.b(), 150] };
            for k in 1..p.len().saturating_sub(1) {
                isi.extend([t(p[0]), t(p[k]), t(p[k + 1])]);
            }
            for k in 0..p.len() {
                tepi.push(Ruas { a: f3(p[k]), b: f3(p[(k + 1) % p.len()]), warna: [0x1c, 0x1d, 0x21, 255], tebal: 0.8 });
            }
        }
        (isi, tepi)
    }
    /// Blok yang memuat titik lokal `p` di bidang sayatan.
    pub fn blok_di(&mut self, p: P3) -> Option<usize> {
        let pilih = self.blok_tampil();
        let b = self.bm_lihat().filter(|b| b.tampak)?;
        let (m, o) = (&b.m, self.bor.offset);
        let q = m.ke_model3([p[0] + o[0], p[1] + o[1], p[2]]);
        pilih.iter().copied().find(|&i| {
            let c = m.ke_model3([m.x[i], m.y[i], m.z[i]]);
            [m.sx[i], m.sy[i], m.sz[i]].iter().enumerate().all(|(k, s)| (q[k] - c[k]).abs() <= *s as f64 / 2.0)
        })
    }

    /// `true` = import diminta.
    pub fn ui_blok(&mut self, ui: &mut egui::Ui, ekspor: &mut Option<MintaModel>) -> bool {
        if self.taksir.lihat_uji && self.taksir.blok_uji.is_some() {
            ui.colored_label(tema::kuning(), tr("Yang tampil sekarang blok uji estimasi, bukan block model proyek."));
            if ui.button(tr("Tampilkan block model proyek")).clicked() {
                self.taksir.lihat_uji = false;
            }
        }
        // jalur "Mulai dari nol": kerangka blok dibuat di sini, tidak diimpor
        let kerangka = self.taksir.dasar.as_ref().is_some_and(|m| m.src["kind"] == "aoi");
        let lanjut = self.jalur == crate::Jalur::Lanjut;
        ui.label(tema::tebal(if kerangka || !lanjut { "Block model" } else { "Block model acuan" }).size(15.0));
        let mut minta = false;
        if lanjut {
            minta = ui.add(egui::Button::new(tr(if self.bm.is_some() { "Ganti block model…" } else { "Import block model…" })).min_size(vec2(ui.available_width(), 30.0))).clicked();
            ui.label(tema::redup("Surpac .mdl, atau CSV berisi pusat blok dan ukurannya."));
        }
        self.ui_aoi(ui);
        ui.separator();
        let jml = self.blok_tampil().len();
        let kelas = self.kelas.clone();
        let Some(b) = self.bm_lihat_mut() else { return minta };
        let m = b.m.clone();
        ui.label(tema::tebal(&m.nama).size(15.0));
        crate::panel::fakta(ui, &[("Jumlah blok", tema::angka(m.n as f64, 0)), ("Ukuran blok", m.ukuran.replace('.', ",")), ("Blok tampil", tema::angka(jml as f64, 0))]);
        if let Some(r) = &m.rot {
            ui.label(tema::redup(format!("Model berotasi: {}", r.teks().replace('.', ","))));
        }
        if let Some(a) = &m.awas {
            ui.colored_label(tema::kuning(), tr(a));
        }
        ui.checkbox(&mut b.tampak, tr("Tampilkan"));
        ui.horizontal(|ui| {
            ui.label(tr("Atribut"));
            let lama = b.atribut.clone();
            egui::ComboBox::from_id_salt("atribut").width(ui.available_width() - 8.0).selected_text(tr(&b.atribut)).show_ui(ui, |ui| {
                for a in m.atribut() {
                    ui.selectable_value(&mut b.atribut, a.clone(), tr(a));
                }
            });
            if b.atribut != lama {
                b.mulai_bawaan(&kelas);
            }
        });
        if m.num.contains_key(&b.atribut) && !kelas.batas.is_empty() {
            let nama = |i: usize| if i == 0 { "Semua blok".to_string() } else { format!("≥ {}", kelas.batas[i - 1]).replace('.', ",") };
            b.mulai = b.mulai.min(kelas.batas.len());
            ui.horizontal(|ui| {
                ui.label(tr("Tampilkan blok"));
                egui::ComboBox::from_id_salt("mulai").width(ui.available_width() - 8.0).selected_text(tr(nama(b.mulai))).show_ui(ui, |ui| {
                    for i in 0..=kelas.batas.len() {
                        ui.selectable_value(&mut b.mulai, i, tr(nama(i)));
                    }
                });
            });
            ui.label(tema::redup("Warna memakai batas kelas yang sama dengan data bor."));
        } else {
            b.mulai = 0;
        }
        if !(self.taksir.lihat_uji && self.taksir.blok_uji.is_some()) {
            self.ui_sub_blok(ui);
            if ui.add(egui::Button::new(tr("Ekspor .mdl…")).min_size(vec2(ui.available_width(), 28.0))).on_hover_text(tr("Untuk Surpac: semua blok beserta atributnya")).clicked() {
                *ekspor = Some(MintaModel::Mdl);
            }
            if self.lapor.hanya {
                ui.colored_label(tema::kuning(), tr("Hanya blok terlapor yang tampil."));
                if ui.button(tr("Tampilkan semua blok")).clicked() {
                    self.lapor.hanya = false;
                }
            }
        }
        if self.g.blok.terlalu_banyak {
            ui.colored_label(tema::kuning(), tr("Blok terlalu banyak untuk digambar semua di 3D; hanya sebagian yang tampak. Naikkan batas tampil atau nyalakan Slicer."));
        }
        minta
    }
    pub fn legenda_blok(&mut self, ui: &mut egui::Ui) {
        let n = self.blok_tampil().len();
        let Some(b) = self.bm_lihat().filter(|b| b.tampak) else { return };
        for t in [format!("Block model, {}", b.atribut), format!("{} blok tampil", tema::angka(n as f64, 0))] {
            ui.add(egui::Label::new(tema::redup(t).size(12.0)).extend());
        }
        let Some(k) = b.m.kat.get(&b.atribut) else { return };
        for (i, t) in k.kamus.iter().enumerate().take(8) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 12.0), Sense::hover());
                ui.painter().rect_filled(egui::Rect::from_center_size(r.center(), vec2(10.0, 10.0)), 2.0, warna_kode(i));
                ui.label(tr(t));
            });
        }
        if k.kamus.len() > 8 {
            ui.label(tema::redup(format!("dan {} kode lain", k.kamus.len() - 8)).size(11.0));
        }
    }
}
/// Isi satu blok untuk keterangan di bawah kursor.
pub fn keterangan(ui: &mut egui::Ui, m: &Model, i: usize) {
    ui.label(tema::tebal(format!("Blok {}", m.nama)));
    ui.label(tema::redup(format!("RL {} m, {} m", tema::angka(m.z[i], 1), dh_core::model::ukuran_teks(m.sx[i] as f64, m.sy[i] as f64, m.sz[i] as f64).replace('.', ","))));
    for (k, v) in m.num.iter().take(14) {
        ui.label(tr(format!("{k}: {}", if v[i].is_nan() || v[i] <= -90.0 { "—".into() } else { tema::angka(v[i] as f64, 3) })));
    }
    for (k, v) in m.kat.iter().take(8) {
        ui.label(tr(format!("{k}: {}", v.teks(i).unwrap_or("—"))));
    }
}
