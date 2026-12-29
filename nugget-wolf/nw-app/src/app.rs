//! Keadaan aplikasi, impor data, dan adegan 3D.
use crate::berkas_io::{self, Berkas, Kiriman};
use crate::kamera::Kamera;
use crate::tema;
use crate::tiga::{Adegan, Kotak, Ruas, Titik};
use eframe::egui::{self, Color32};
use nw_core::data::{self, Blok, Catatan, Komposit, Peta, Tabel};
use nw_core::hitung::{self, Hasil, Par, Tanda};
use nw_core::mesh::{self, Mesh};
use nw_core::padat::Padat;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Simpul {
    Komposit,
    Blok,
    Wireframe,
    Domain,
    Variogram,
    Kalibrasi,
    Dukungan,
    GradeTonase,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Tiga,
    Kalibrasi,
    GradeTonase,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warna {
    Kriging,
    Nn,
    Domain,
    Pass,
}
impl Warna {
    pub const SEMUA: [(Warna, &str); 4] = [(Warna::Kriging, "Kadar kriging"), (Warna::Nn, "Kadar nearest neighbour"), (Warna::Domain, "Domain"), (Warna::Pass, "Pass")];
}

/// Kelas warna kadar Au (g/t), sama dengan GC-Ex Drill Hole.
pub const KELAS: [(f64, Color32, &str); 5] = [
    (0.0, Color32::from_rgb(0x8C, 0x92, 0x99), "< 0,4"),
    (0.4, Color32::from_rgb(0x3D, 0xA8, 0x63), "0,4 – 1"),
    (1.0, Color32::from_rgb(0xE5, 0xC2, 0x3B), "1 – 2"),
    (2.0, Color32::from_rgb(0xE8, 0x93, 0x2E), "2 – 5"),
    (5.0, Color32::from_rgb(0xDB, 0x45, 0x3B), "≥ 5"),
];
pub fn warna_kadar(v: f64) -> Color32 {
    KELAS.iter().rev().find(|k| v >= k.0).unwrap_or(&KELAS[0]).1
}
const TANPA: Color32 = Color32::from_rgb(0x55, 0x58, 0x5E);

/// Impor CSV yang menunggu pilihan kolom.
pub struct Impor {
    pub nama: String,
    pub tabel: Tabel,
    pub blok: bool,
    pub peta: Peta,
}
impl Impor {
    fn baru(nama: String, tabel: Tabel) -> Impor {
        let b = Peta::blok(&tabel);
        // Hole ID = komposit; kolom ukuran atau pass = block model
        let blok = Peta::komposit(&tabel).label.is_none() && (b.ukuran.iter().any(|u| u.is_some()) || b.label.is_some() || tabel.baris.len() > 20_000);
        let mut i = Impor { nama, tabel, blok, peta: b };
        i.tebak();
        i
    }
    pub fn tebak(&mut self) {
        self.peta = if self.blok { Peta::blok(&self.tabel) } else { Peta::komposit(&self.tabel) };
    }
}

pub struct Sumber<T> {
    pub nama: String,
    pub isi: Vec<T>,
    pub catatan: Catatan,
}
impl<T> Default for Sumber<T> {
    fn default() -> Self {
        Sumber { nama: String::new(), isi: vec![], catatan: Catatan::default() }
    }
}

pub struct Iris {
    pub aktif: bool,
    /// 0 = timur, 1 = utara, 2 = elevasi
    pub sumbu: usize,
    pub posisi: f64,
    pub tebal: f64,
}

pub struct App {
    pub k: Sumber<Komposit>,
    pub b: Sumber<Blok>,
    pub mesh: Vec<Mesh>,
    pub padat: Vec<Padat>,
    pub tanda: Tanda,
    pub par: Par,
    pub hasil: Option<Hasil>,
    /// data atau parameter berubah sejak hitungan terakhir
    pub basi: bool,
    pub simpul: Simpul,
    pub tab: Tab,
    pub domain: usize,
    /// domain di grafik grade-tonase; None = total
    pub gt: Option<usize>,
    pub lapis: [bool; 3],
    /// legenda, kompas dikecilkan
    pub ringkas: [bool; 2],
    pub ikon: Option<egui::TextureHandle>,
    pub warna: Warna,
    pub iris: Iris,
    pub kamera: Kamera,
    pub muat: bool,
    pub adegan: Arc<Adegan>,
    pub asal: [f64; 3],
    pub kotor: bool,
    pub impor: Vec<Impor>,
    pub pesan: Option<(bool, String)>,
    pub kiri: bool,
    pub kanan: bool,
    pub sempit: Option<bool>,
    pub tentang: bool,
    pub gpu: bool,
    pub tx: Sender<Kiriman>,
    rx: Receiver<Kiriman>,
}

impl App {
    pub fn baru(gpu: bool) -> App {
        let (tx, rx) = channel();
        App {
            k: Default::default(),
            b: Default::default(),
            mesh: vec![],
            padat: vec![],
            tanda: Tanda::default(),
            par: Par::default(),
            hasil: None,
            basi: false,
            simpul: Simpul::Komposit,
            tab: Tab::Tiga,
            domain: 0,
            gt: None,
            lapis: [true; 3],
            ringkas: [false; 2],
            ikon: None,
            warna: Warna::Kriging,
            iris: Iris { aktif: false, sumbu: 1, posisi: 0.0, tebal: 20.0 },
            kamera: Kamera { az: 145.0, miring: 28.0, ..Default::default() },
            muat: true,
            adegan: Default::default(),
            asal: [0.0; 3],
            kotor: false,
            impor: vec![],
            pesan: None,
            kiri: true,
            kanan: true,
            sempit: None,
            tentang: false,
            gpu,
            tx,
            rx,
        }
    }
    pub fn kosong(&self) -> bool {
        self.k.isi.is_empty() && self.b.isi.is_empty() && self.mesh.is_empty()
    }
    pub fn gagal(&mut self, e: impl Into<String>) {
        self.pesan = Some((false, e.into()));
    }

    pub fn terima(&mut self, l: Berkas) {
        let (mut wf, mut par) = (vec![], None);
        for (n, u) in l {
            match nw_core::berkas::ekstensi(&n).as_str() {
                "json" => match serde_json::from_slice::<Par>(&u) {
                    Ok(p) => par = Some(p),
                    Err(e) => self.gagal(format!("{n} bukan berkas parameter Nugget Wolf: {e}")),
                },
                "csv" | "txt" | "tsv" => match Tabel::baca(&u) {
                    Ok(t) => self.impor.push(Impor::baru(n, t)),
                    Err(e) => self.gagal(format!("{n}: {e}")),
                },
                _ => wf.push((n, u)),
            }
        }
        if !wf.is_empty() {
            match mesh::baca(&wf, true) {
                Ok((m, lewat)) => {
                    if !lewat.is_empty() {
                        self.gagal(lewat.join("; "));
                    }
                    for m in m {
                        let p = Padat::baru(&m);
                        match self.mesh.iter().position(|x| x.nama == m.nama) {
                            Some(i) => (self.mesh[i], self.padat[i]) = (m, p),
                            None => {
                                self.mesh.push(m);
                                self.padat.push(p);
                            }
                        }
                    }
                    let ada_kolom = self.k.isi.iter().any(|k| !k.domain.is_empty()) && self.b.isi.iter().any(|b| !b.domain.is_empty());
                    if !ada_kolom {
                        self.par.dari_wireframe = true;
                    }
                    self.simpul = Simpul::Wireframe;
                    self.lapis[0] = self.b.isi.is_empty();
                    self.data_berubah();
                }
                Err(e) => self.gagal(e),
            }
        }
        if let Some(p) = par {
            self.par = p;
            self.data_berubah();
        }
    }
    /// Memakai pilihan kolom di jendela impor terdepan.
    pub fn pakai_impor(&mut self) {
        let Some(i) = self.impor.first() else { return };
        let r = if i.blok {
            data::blok(&i.tabel, &i.peta, None).map(|(isi, catatan)| {
                let uk = isi[0].uk;
                self.b = Sumber { nama: i.nama.clone(), isi, catatan };
                self.par.smu = uk;
                self.simpul = Simpul::Blok;
                // wireframe di depan blok mengubah warna kadarnya
                self.lapis[0] = false;
            })
        } else {
            data::komposit(&i.tabel, &i.peta).map(|(isi, catatan)| {
                self.k = Sumber { nama: i.nama.clone(), isi, catatan };
                self.simpul = Simpul::Komposit;
            })
        };
        match r {
            Ok(()) => {
                self.impor.remove(0);
                self.pesan = None;
                self.data_berubah();
            }
            Err(e) => self.gagal(e),
        }
    }
    pub fn buka_contoh(&mut self) {
        let mut baru = App::baru(self.gpu);
        std::mem::swap(self, &mut baru);
        (self.kiri, self.kanan, self.sempit) = (baru.kiri, baru.kanan, baru.sempit);
        let f = |n: &str, u: &[u8]| (n.to_string(), u.to_vec());
        self.terima(vec![f("komposit.csv", include_bytes!("../../contoh/komposit.csv"))]);
        self.pakai_impor();
        self.terima(vec![f("block_model.csv", include_bytes!("../../contoh/block_model.csv"))]);
        self.pakai_impor();
        self.terima(vec![f("VN_01.obj", include_bytes!("../../contoh/VN_01.obj")), f("VN_02.obj", include_bytes!("../../contoh/VN_02.obj")), f("parameter.nwolf.json", include_bytes!("../../contoh/parameter.nwolf.json"))]);
        self.hitung();
        self.simpul = Simpul::Blok;
        self.tab = Tab::Tiga;
    }

    /// Domain ditandai ulang; hasil lama tidak berlaku lagi.
    pub fn data_berubah(&mut self) {
        self.tanda = hitung::tandai(&self.k.isi, &self.b.isi, &self.padat, self.par.dari_wireframe);
        for n in &self.tanda.nama {
            self.par.domain.entry(n.clone()).or_default();
        }
        self.domain = self.domain.min(self.tanda.nama.len().saturating_sub(1));
        self.gt = None;
        self.hasil = None;
        self.basi = true;
        self.muat = true;
        self.kotor = true;
    }
    pub fn siap(&self) -> bool {
        !self.k.isi.is_empty() && !self.b.isi.is_empty()
    }
    pub fn hitung(&mut self) {
        match hitung::hitung(&self.k.isi, &self.b.isi, &self.tanda, &self.par) {
            Ok(h) => {
                self.pesan = Some((true, format!("Selesai: {} domain dihitung{}", h.domain.len(), if h.lewat.is_empty() { String::new() } else { format!(", {} dilewati", h.lewat.len()) })));
                self.hasil = Some(h);
                self.basi = false;
            }
            Err(e) => {
                self.hasil = None;
                self.gagal(e);
            }
        }
        self.kotor = true;
    }
    pub fn simpan(&mut self, nama: &str, isi: String) {
        match berkas_io::simpan(nama, isi.as_bytes()) {
            Ok(Some(n)) => self.pesan = Some((true, format!("Tersimpan: {n}"))),
            Ok(None) => {}
            Err(e) => self.gagal(e),
        }
    }

    pub fn warna_domain(&self, d: Option<u16>) -> Color32 {
        d.map_or(TANPA, |d| tema::DOMAIN[d as usize % tema::DOMAIN.len()])
    }
    /// Daftar pass yang ada, untuk warna dan legenda.
    pub fn daftar_pass(&self) -> Vec<String> {
        let mut l: Vec<String> = self.b.isi.iter().filter(|b| b.kadar.is_some()).map(|b| b.pas.clone()).collect::<std::collections::HashSet<_>>().into_iter().collect();
        l.sort();
        l
    }
    /// Batas data: x min, x maks, y min, y maks, z min, z maks.
    pub fn batas(&self) -> Option<[f64; 6]> {
        let mut g = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        for p in self.k.isi.iter().map(|k| k.p).chain(self.b.isi.iter().map(|b| b.p)).chain(self.mesh.iter().flat_map(|m| m.v.iter().copied())) {
            for d in 0..3 {
                g[2 * d] = g[2 * d].min(p[d]);
                g[2 * d + 1] = g[2 * d + 1].max(p[d]);
            }
        }
        g[0].is_finite().then_some(g)
    }

    fn susun_adegan(&mut self) {
        let Some(g) = self.batas() else {
            self.adegan = Arc::new(Adegan { versi: self.adegan.versi + 1, ..Default::default() });
            return;
        };
        self.asal = [0, 1, 2].map(|d| ((g[2 * d] + g[2 * d + 1]) / 2.0).round());
        let o = self.asal;
        let lokal = |p: [f64; 3]| [0, 1, 2].map(|d| (p[d] - o[d]) as f32);
        let i = &self.iris;
        let tampak = |p: [f64; 3]| !i.aktif || (p[i.sumbu] - i.posisi).abs() <= i.tebal / 2.0;
        let mut a = Adegan { versi: self.adegan.versi + 1, ..Default::default() };
        if self.lapis[2] {
            let pas: HashMap<String, usize> = self.daftar_pass().into_iter().enumerate().map(|(i, p)| (p, i)).collect();
            for (n, b) in self.b.isi.iter().enumerate().filter(|(_, b)| tampak(b.p)) {
                let w = match self.warna {
                    Warna::Kriging => b.kadar.map_or(TANPA, warna_kadar),
                    Warna::Nn => self.hasil.as_ref().map(|h| h.nn[n]).filter(|v| v.is_finite()).map_or(TANPA, |v| warna_kadar(v as f64)),
                    Warna::Domain => self.warna_domain(self.tanda.blok[n]),
                    Warna::Pass => b.kadar.and_then(|_| pas.get(&b.pas)).map_or(TANPA, |p| tema::DOMAIN[(p + 1) % tema::DOMAIN.len()]),
                };
                // 0,94: celah tipis supaya batas blok terbaca
                a.kotak.push(Kotak { pos: lokal(b.p), ukuran: b.uk.map(|u| (u * 0.94) as f32), warna: w.to_srgba_unmultiplied() });
            }
        }
        if self.lapis[1] {
            let mut lalu: Option<&Komposit> = None;
            for (n, k) in self.k.isi.iter().enumerate() {
                if !tampak(k.p) {
                    lalu = None;
                    continue;
                }
                let w = if self.warna == Warna::Domain { self.warna_domain(self.tanda.komposit[n]) } else { warna_kadar(k.kadar) }.to_srgba_unmultiplied();
                // garis bor: komposit berurutan pada lubang yang sama
                if let Some(l) = lalu.filter(|l| !k.lubang.is_empty() && l.lubang == k.lubang) {
                    a.ruas.push(Ruas { a: lokal(l.p), b: lokal(k.p), warna: w, tebal: 2.5 });
                } else {
                    a.ruas.push(Ruas { a: lokal(k.p), b: lokal(k.p), warna: w, tebal: 5.0 });
                }
                lalu = Some(k);
            }
        }
        if self.lapis[0] {
            let nama = |m: &Mesh, i: usize| self.tanda.nama.iter().position(|n| *n == m.nama).unwrap_or(i) as u16;
            for (i, m) in self.mesh.iter().enumerate() {
                let c = self.warna_domain(Some(nama(m, i)));
                for t in &m.t {
                    let p = t.map(|k| m.v[k as usize]);
                    let q = [0, 1, 2].map(|d| (p[0][d] + p[1][d] + p[2][d]) / 3.0);
                    if !tampak(q) {
                        continue;
                    }
                    let (u, v) = ([0, 1, 2].map(|d| p[1][d] - p[0][d]), [0, 1, 2].map(|d| p[2][d] - p[0][d]));
                    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
                    let terang = (0.62 + 0.38 * ((n[0] * 0.35 - n[1] * 0.45 + n[2] * 0.82) / l).abs()) as f32;
                    let w = [(c.r() as f32 * terang) as u8, (c.g() as f32 * terang) as u8, (c.b() as f32 * terang) as u8, 255];
                    a.segitiga.extend(p.map(|p| Titik { pos: lokal(p), warna: w }));
                }
            }
        }
        self.adegan = Arc::new(a);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        while let Ok(r) = self.rx.try_recv() {
            match r {
                Ok(l) => self.terima(l),
                Err(e) => self.gagal(e),
            }
        }
        let jatuh = ui.input(|i| i.raw.dropped_files.clone());
        if !jatuh.is_empty() {
            berkas_io::jatuh(jatuh, self.tx.clone(), ui.ctx().clone());
        }
        self.lukis(ui);
        if std::mem::take(&mut self.kotor) {
            self.susun_adegan();
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn contoh_terbuka_dan_terhitung() {
        let mut a = App::baru(false);
        a.buka_contoh();
        assert!(a.impor.is_empty() && a.hasil.is_some() && !a.basi, "{:?}", a.pesan);
        a.susun_adegan();
        assert_eq!(a.adegan.kotak.len(), a.b.isi.len());
        // wireframe mulai mati di depan block model, dan tampil bila dinyalakan
        assert!(a.adegan.segitiga.is_empty() && !a.adegan.ruas.is_empty());
        a.lapis[0] = true;
        a.susun_adegan();
        assert!(!a.adegan.segitiga.is_empty());
        // laporan dari aplikasi = acuan mesin hitung
        let acuan = include_str!("../../nw-core/tests/acuan_ringkasan.csv").replace("\r\n", "\n");
        assert_eq!(nw_core::lapor::ringkasan(a.hasil.as_ref().unwrap(), &a.par), acuan);
        // mengganti data membuang hasil lama
        a.data_berubah();
        assert!(a.hasil.is_none() && a.basi);
    }
    #[test]
    fn jenis_csv_ditebak() {
        let i = |s: &str| Impor::baru("a.csv".into(), Tabel::baca(s.as_bytes()).unwrap()).blok;
        assert!(!i("HOLE_ID,X,Y,Z,AU\nA,1,1,1,1"));
        assert!(i("X,Y,Z,DX,AU\n1,1,1,5,1"));
        assert!(i("X,Y,Z,AU_OK,PASS\n1,1,1,5,1"));
        assert!(!i("X,Y,Z,AU\n1,1,1,5"));
    }
    #[test]
    fn parameter_bolak_balik() {
        let mut a = App::baru(false);
        a.buka_contoh();
        let s = serde_json::to_vec(&a.par).unwrap();
        let p = a.par.clone();
        a.par = Par::default();
        a.terima(vec![("x.nwolf.json".into(), s)]);
        assert_eq!(a.par, p);
        a.terima(vec![("rusak.json".into(), b"{}".to_vec())]);
        assert!(a.pesan.as_ref().is_some_and(|p| !p.0) && a.par == p);
    }
}
