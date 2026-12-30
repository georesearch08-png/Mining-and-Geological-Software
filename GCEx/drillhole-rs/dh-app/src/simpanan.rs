//! Menu Berkas: buka dan simpan proyek, import topografi, desain pit, dan wireframe. Pekerjaan berkas berjalan di latar.
use crate::bahasa::tr;
use crate::awal::Hasil;
use crate::{App, Jalur, Kerja, tema};
use dh_core::berkas::{self, P3, Ruas};
use dh_core::mesh::Mesh;
use dh_core::model::Model;
use dh_core::proyek::Proyek;
use dh_core::rujukan::{self, Muka};
use dh_core::spasial::{self, KOTAK_KOSONG, Lembar, Peran};
use dh_core::{blok, simpan, waktu};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub const PROYEK: &[&str] = &["prj", "dh3d"];
const GARIS: &[&str] = &["str", "dxf", "dtm", "csv", "txt", "xyz"];
const SOLID: &[&str] = &["dxf", "dtm", "str", "obj", "msh"];

/// Satu permukaan yang bisa digambar.
#[derive(Clone)]
pub struct Tampilan {
    pub asal: Asal,
    pub muka: Muka,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Asal {
    Lapangan(Peran),
    /// letaknya di `work.md.models`
    Model(usize),
}

/// Langkah yang menunggu jawaban "simpan dulu?".
#[derive(Clone, PartialEq, Debug)]
pub enum Lalu {
    Baru,
    Latihan,
    /// jalan masuk dan langkah pertama yang ditampilkan
    Demo(Jalur, usize),
    Buka(PathBuf),
    Keluar,
}
enum Selesai {
    Buka(PathBuf, Box<Result<Hasil, String>>),
    Simpan(PathBuf, u64, Result<(), String>),
    Lapangan(Peran, Result<Lembar, String>),
    Wireframe(Result<(Vec<Mesh>, Vec<String>), String>),
    Tali(String, Result<Vec<Ruas>, String>),
    /// block model dan pekerjaan proyek yang sudah memuatnya
    Blok(PathBuf, Box<Result<Model, String>>),
}
#[derive(Default)]
pub struct Meja {
    tugas: Option<(&'static str, Receiver<Selesai>)>,
    /// pertanyaan simpan yang sedang tampil
    pub tanya: Option<Lalu>,
    /// dijalankan setelah penyimpanan berhasil
    lalu: Option<Lalu>,
    pub galat: Option<String>,
    boleh_tutup: bool,
}

fn nama(p: &std::path::Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
fn baca_berkas(f: Vec<PathBuf>) -> Result<Vec<(String, Vec<u8>)>, String> {
    f.into_iter().map(|p| std::fs::read(&p).map(|b| (nama(&p), b)).map_err(|e| format!("{}: tidak terbaca ({e})", nama(&p)))).collect()
}
/// Tandai acuan yang dimiliki, dibaca jalur "Lanjutkan" di HTML.
fn acuan(work: &mut serde_json::Value, k: &str) {
    if let Some(a) = work.get_mut("jalur").and_then(|j| j.get_mut("acuan")).and_then(|a| a.as_object_mut()) {
        a.insert(k.into(), true.into());
    }
}
/// Permukaan aktif di data proyek.
fn lapangan(p: &Proyek, peran: Peran) -> Option<Tampilan> {
    let warna = if peran == Peran::Topo { [0xCD, 0xBD, 0x9B] } else { [0x8F, 0xA9, 0xC4] };
    let m = spasial::permukaan(&p.data, peran)?;
    Some(Tampilan { asal: Asal::Lapangan(peran), muka: Muka { m: Arc::new(m), warna, op: 0.5, tampak: true, permukaan: true } })
}
/// Semua permukaan proyek; hasil kedua = yang tidak terbaca.
pub fn semua_muka(p: &Proyek) -> (Vec<Tampilan>, Vec<String>) {
    let (m, galat) = rujukan::baca(&p.work);
    let l = [Peran::Topo, Peran::Pit].into_iter().filter_map(|r| lapangan(p, r));
    (l.chain(m.into_iter().map(|(i, muka)| Tampilan { asal: Asal::Model(i), muka })).collect(), galat)
}

impl Kerja {
    pub fn berubah(&self) -> bool {
        self.ubah != self.tersimpan
    }
    /// Permukaan atau isinya berganti: gambar disusun ulang.
    fn muka_berganti(&mut self) {
        self.versi_muka += 1;
        self.ubah += 1;
        self.model.jadwalkan();
    }
    fn pasang_lapangan(&mut self, peran: Peran) {
        self.muka.retain(|t| t.asal != Asal::Lapangan(peran));
        self.muka.extend(lapangan(&self.proyek, peran));
        if peran == Peran::Topo {
            self.model.topo_baru();
        }
        self.muka_berganti();
    }
    pub fn aktifkan(&mut self, peran: Peran, id: &str) {
        spasial::aktifkan(Arc::make_mut(&mut self.proyek.data), peran, id, waktu::sekarang());
        self.pasang_lapangan(peran);
    }
    pub fn tampakkan(&mut self, i: usize, on: bool) {
        self.muka[i].muka.tampak = on;
        self.versi_muka += 1;
        // topografi dan pit: hanya di layar; wireframe: ikut tersimpan seperti di HTML
        if let Asal::Model(j) = self.muka[i].asal {
            rujukan::setel_tampak(Arc::make_mut(&mut self.proyek.work), j, on);
            self.ubah += 1;
        }
    }
    pub fn hapus_model(&mut self, i: usize) {
        let Asal::Model(j) = self.muka[i].asal else { return };
        rujukan::hapus(Arc::make_mut(&mut self.proyek.work), j);
        self.lapor.hapus_muka(j);
        self.muka.remove(i);
        for t in &mut self.muka {
            if let Asal::Model(x) = &mut t.asal
                && *x > j
            {
                *x -= 1;
            }
        }
        self.muka_berganti();
    }
    /// Lebih dari 2 km di luar area lubang bor.
    fn jauh(&self, k: &[f64; 6]) -> bool {
        let (g, o) = (&self.bor.batas, &self.bor.offset);
        (0..2).any(|i| k[2 * i + 1] - o[i] < g[2 * i] - 2000.0 || k[2 * i] - o[i] > g[2 * i + 1] + 2000.0)
    }
}

impl App {
    pub fn sibuk(&self) -> bool {
        self.meja.tugas.is_some()
    }
    pub fn ket_sibuk(&self) -> Option<&'static str> {
        self.meja.tugas.as_ref().map(|t| t.0)
    }
    fn latar(&mut self, ket: &'static str, ctx: &egui::Context, f: impl FnOnce() -> Selesai + Send + 'static) {
        if self.meja.tugas.is_some() {
            return self.gagal("Masih ada pekerjaan berkas yang berjalan. Tunggu sebentar, lalu coba lagi.".into());
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        self.meja.tugas = Some((ket, rx));
    }
    pub fn gagal(&mut self, t: String) {
        self.catat(false, t.clone());
        self.meja.galat = Some(t);
    }

    /// Jalankan langkah yang menutup proyek; proyek yang belum tersimpan ditanyakan dulu.
    pub fn minta(&mut self, l: Lalu, ctx: &egui::Context) {
        if self.kerja.as_ref().is_some_and(Kerja::berubah) {
            self.meja.tanya = Some(l);
        } else {
            self.jalankan(l, ctx);
        }
    }
    fn jalankan(&mut self, l: Lalu, ctx: &egui::Context) {
        match l {
            Lalu::Baru => {
                self.kerja = None;
                self.awal = Default::default();
            }
            Lalu::Latihan => self.awal.latihan(self.kerja.as_ref().map_or(Jalur::Nol, |k| k.jalur), ctx),
            Lalu::Demo(j, ke) => self.demo_mulai(j, ke),
            Lalu::Buka(p) => self.latar("Membuka proyek…", ctx, move || {
                let h = simpan::buka(&p).and_then(Hasil::dari_proyek);
                Selesai::Buka(p, Box::new(h))
            }),
            Lalu::Keluar => {
                self.meja.boleh_tutup = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
    pub fn pilih_buka(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new().add_filter(tr("Proyek GC-Ex Drill Hole"), PROYEK).pick_file() {
            self.minta(Lalu::Buka(p), ctx);
        }
    }
    /// `sebagai` = selalu tanya letaknya.
    pub fn simpan(&mut self, sebagai: bool, ctx: &egui::Context) {
        let Some(k) = &self.kerja else { return };
        let prj = k.asal.clone().filter(|p| !sebagai && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prj")));
        let bersih: String = k.proyek.nama.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' }).collect();
        let ke = prj.or_else(|| rfd::FileDialog::new().add_filter(tr("Proyek GC-Ex Drill Hole"), &["prj"]).set_file_name(format!("{bersih}.prj")).save_file());
        match ke {
            Some(p) => self.simpan_ke(p, ctx),
            None => self.meja.lalu = None,
        }
    }
    pub fn simpan_ke(&mut self, mut p: PathBuf, ctx: &egui::Context) {
        let Some(k) = &mut self.kerja else { return };
        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prj")) {
            p.as_mut_os_string().push(".prj");
        }
        let jam = waktu::sekarang();
        k.proyek.tanggal = waktu::iso(jam);
        Arc::make_mut(&mut k.proyek.work)["date"] = k.proyek.tanggal.as_str().into();
        let (isi, asal, ubah) = (k.proyek.clone(), k.asal.clone().filter(|a| !k.bm_diganti && a.extension().is_some_and(|e| e.eq_ignore_ascii_case("prj"))), k.ubah);
        let sumber = k.bm.as_ref().filter(|_| k.taksir.dasar.as_ref().is_some_and(|m| blok::besar(m))).and_then(|b| b.berkas.clone());
        self.latar("Menyimpan proyek…", ctx, move || {
            let r = simpan::simpan(&isi, asal.as_deref(), sumber.as_deref(), &p, jam);
            Selesai::Simpan(p, ubah, r)
        });
    }
    pub fn pilih_lapangan(&mut self, peran: Peran, ctx: &egui::Context) {
        if let Some(f) = rfd::FileDialog::new().add_filter(tr("STR, DTM, DXF, CSV, XYZ"), GARIS).add_filter(tr("Semua berkas"), &["*"]).pick_files() {
            self.impor_lapangan(peran, f, ctx);
        }
    }
    pub fn impor_lapangan(&mut self, peran: Peran, f: Vec<PathBuf>, ctx: &egui::Context) {
        self.latar("Membaca permukaan…", ctx, move || Selesai::Lapangan(peran, baca_berkas(f).and_then(|f| spasial::baca(&f))));
    }
    pub fn pilih_wireframe(&mut self, ctx: &egui::Context) {
        if let Some(f) = rfd::FileDialog::new().add_filter(tr("DXF, DTM + STR, OBJ, MSH"), SOLID).pick_files() {
            self.impor_wireframe(f, ctx);
        }
    }
    pub fn impor_wireframe(&mut self, f: Vec<PathBuf>, ctx: &egui::Context) {
        self.latar("Membaca wireframe…", ctx, move || Selesai::Wireframe(baca_berkas(f).and_then(|f| dh_core::mesh::baca(&f, true))));
    }

    pub fn pilih_blok(&mut self, ctx: &egui::Context) {
        if let Some(f) = rfd::FileDialog::new().add_filter(tr("Block model MDL, CSV, TXT"), &["mdl", "csv", "txt"]).pick_file() {
            self.impor_blok(f, ctx);
        }
    }
    pub fn impor_blok(&mut self, f: PathBuf, ctx: &egui::Context) {
        self.latar("Membaca block model…", ctx, move || {
            let r = blok::baca(&f);
            Selesai::Blok(f, Box::new(r))
        });
    }
    fn terima_blok(&mut self, f: PathBuf, r: Result<Model, String>) {
        let Some(k) = &mut self.kerja else { return };
        let m = match r {
            Ok(m) => m,
            Err(e) => return self.gagal(e),
        };
        let jauh = k.jauh(&m.ext);
        let mut t = format!("Block model {}: {} blok, {}", m.nama, tema::angka(m.n as f64, 0), m.ukuran.replace('.', ","));
        if jauh {
            t += ". Letaknya lebih dari 2 km dari lubang bor; periksa sistem koordinatnya";
        }
        if blok::besar(&m) {
            t += ". Terlalu besar untuk ikut di dalam proyek, jadi berkas aslinya disertakan saat disimpan";
        }
        acuan(Arc::make_mut(&mut k.proyek.work), "bm");
        k.pasang_dasar(m, Some(f));
        k.pilih = "bm";
        self.catat(false, t);
    }

    pub fn detak(&mut self, ctx: &egui::Context) {
        for t in self.kerja.as_mut().map(|k| k.detak_model(ctx)).unwrap_or_default() {
            self.catat(false, t);
        }
        for t in self.kerja.as_mut().map(|k| k.detak_taksir(ctx)).unwrap_or_default() {
            self.catat(false, t);
        }
        if let Some(t) = self.kerja.as_mut().and_then(Kerja::detak_lapor) {
            self.catat(false, t);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.meja.boleh_tutup && self.kerja.as_ref().is_some_and(Kerja::berubah) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.meja.tanya = Some(Lalu::Keluar);
        }
        let Some((_, rx)) = &self.meja.tugas else { return };
        let s = match rx.try_recv() {
            Ok(s) => s,
            Err(TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            Err(_) => {
                (self.meja.tugas, self.meja.lalu) = (None, None);
                return self.gagal("Pekerjaan berkas berhenti karena galat di aplikasi. Laporkan berkasnya.".into());
            }
        };
        self.meja.tugas = None;
        match s {
            Selesai::Buka(p, h) => match *h {
                Ok(h) => {
                    self.awal = Default::default();
                    self.buka(h);
                    if let Some(k) = &mut self.kerja {
                        (k.asal, k.tersimpan) = (Some(p), k.ubah);
                    }
                }
                Err(e) => self.gagal(format!("{}: {e}", nama(&p))),
            },
            Selesai::Simpan(p, ubah, r) => {
                let lalu = self.meja.lalu.take();
                if let Err(e) = r {
                    return self.gagal(e);
                }
                self.catat(false, format!("Proyek tersimpan di {}", p.display()));
                if let Some(k) = &mut self.kerja {
                    (k.asal, k.tersimpan) = (Some(p), ubah);
                }
                if let Some(l) = lalu {
                    self.minta(l, ctx);
                }
            }
            Selesai::Lapangan(peran, r) => self.terima_lapangan(peran, r),
            Selesai::Wireframe(r) => self.terima_wireframe(r),
            Selesai::Tali(n, r) => self.terima_tali(n, r),
            Selesai::Blok(p, r) => self.terima_blok(p, *r),
        }
    }
    fn terima_lapangan(&mut self, peran: Peran, r: Result<Lembar, String>) {
        let Some(k) = &mut self.kerja else { return };
        match r {
            Err(e) => self.gagal(e),
            Ok(l) if k.jauh(&l.kotak) => self.gagal(format!("{} berada lebih dari 2 km dari lubang bor, jadi tidak dimasukkan. Periksa sistem koordinat atau urutan kolomnya.", l.sumber)),
            Ok(l) => {
                let t = format!("{} {} dimasukkan: {}", peran.nama(), l.sumber, l.info);
                spasial::pasang(Arc::make_mut(&mut k.proyek.data), peran, l, waktu::sekarang());
                k.pasang_lapangan(peran);
                if k.pilih == "rep" {
                    k.lapor.permukaan_masuk(peran);
                } else {
                    k.pilih = "spasial";
                }
                self.catat(false, t);
            }
        }
    }
    pub fn pilih_tali(&mut self, ctx: &egui::Context) {
        if let Some(f) = rfd::FileDialog::new().add_filter(tr("STR, DXF"), &["str", "dxf"]).pick_file() {
            self.impor_tali(f, ctx);
        }
    }
    pub fn impor_tali(&mut self, f: PathBuf, ctx: &egui::Context) {
        self.latar("Membaca string…", ctx, move || {
            let n = nama(&f);
            let r = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|u| berkas::baca_garis(&u, &n, true));
            Selesai::Tali(n, r)
        });
    }
    fn terima_tali(&mut self, n: String, r: Result<Vec<Ruas>, String>) {
        let Some(k) = &mut self.kerja else { return };
        match r.and_then(|g| if g.iter().any(|r| r.p.len() >= 3) { Ok(g) } else { Err("tidak ada garis dengan tiga titik atau lebih".into()) }) {
            Err(e) => self.gagal(format!("{n}: {e}")),
            Ok(g) => {
                let i = rujukan::tambah_tali(Arc::make_mut(&mut k.proyek.work), &n, &g);
                k.lapor.poligon_masuk(i);
                k.ubah += 1;
                self.catat(false, format!("String {n} dimasukkan: {} segmen", tema::angka(g.len() as f64, 0)));
            }
        }
    }
    fn terima_wireframe(&mut self, r: Result<(Vec<Mesh>, Vec<String>), String>) {
        let Some(k) = &mut self.kerja else { return };
        let (ms, lewat) = match r {
            Ok(x) => x,
            Err(e) => return self.gagal(e),
        };
        let mut ket = lewat;
        for m in ms {
            let mut kotak = KOTAK_KOSONG;
            m.v.iter().for_each(|p: &P3| spasial::perluas(&mut kotak, *p));
            ket.push(format!("Wireframe {}: {} segitiga{}", m.nama, tema::angka(m.t.len() as f64, 0), if k.jauh(&kotak) { ". Letaknya lebih dari 2 km dari lubang bor; periksa sistem koordinatnya" } else { "" }));
            let n = k.muka.iter().filter(|t| matches!(t.asal, Asal::Model(_))).count();
            let muka = Muka::baru(m, false, n);
            let i = rujukan::tambah(Arc::make_mut(&mut k.proyek.work), &muka);
            k.muka.push(Tampilan { asal: Asal::Model(i), muka });
        }
        acuan(Arc::make_mut(&mut k.proyek.work), "wf");
        k.muka_berganti();
        k.pilih = "wf";
        ket.into_iter().for_each(|t| self.catat(false, t));
    }

    pub fn ui_tanya(&mut self, ctx: &egui::Context) {
        let jendela = |judul: &str| egui::Window::new(tr(judul.to_string())).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).max_width(440.0);
        if let Some(l) = self.meja.tanya.clone() {
            let n = self.kerja.as_ref().map_or(String::new(), |k| k.proyek.nama.clone());
            jendela("Simpan proyek dulu?").show(ctx, |ui| {
                ui.label(tr(format!("Perubahan di proyek {n} belum disimpan.")));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(tema::utama("Simpan")).clicked() {
                        (self.meja.tanya, self.meja.lalu) = (None, Some(l.clone()));
                        self.simpan(false, ctx);
                    }
                    if ui.button(tr("Jangan simpan")).clicked() {
                        self.meja.tanya = None;
                        self.jalankan(l.clone(), ctx);
                    }
                    if ui.button(tr("Batal")).clicked() {
                        self.meja.tanya = None;
                    }
                });
            });
        }
        if let Some(t) = self.meja.galat.clone() {
            jendela("Tidak berhasil").show(ctx, |ui| {
                ui.label(tr(t));
                ui.add_space(6.0);
                if ui.add(tema::utama("Tutup pesan")).clicked() {
                    self.meja.galat = None;
                }
            });
        }
    }
}
