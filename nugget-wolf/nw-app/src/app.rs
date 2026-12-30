//! Keadaan aplikasi, impor data, dan adegan 3D.
use crate::berkas_io::{self, Berkas, Kiriman};
use crate::kamera::Kamera;
use crate::tema;
use crate::tiga::{Adegan, Kotak, Ruas, Titik};
use eframe::egui::{self, Color32};
use nw_core::bor::{CatatanBor, DataBor, JenisBor, OpsiKomposit, PetaBor, SumberDomain};
use nw_core::data::{self, Blok, Catatan, Komposit, Peta, Tabel};
use nw_core::eksperimen::Lag;
use nw_core::hitung::{self, Hasil, Par, Tanda};
use nw_core::kriging::{Kriging, Tipe, blok_dari_wireframe, pas_tipe};
use nw_core::mesh::{self, Mesh};
use nw_core::padat::Padat;
use nw_core::simulasi::{HasilSim, Simulasi};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Simpul {
    Bor,
    Komposit,
    Blok,
    Wireframe,
    Domain,
    Variogram,
    Kriging,
    Kalibrasi,
    Dukungan,
    GradeTonase,
    Simulasi,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Tiga,
    TopCut,
    Vario,
    Kalibrasi,
    GradeTonase,
    Simulasi,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warna {
    Kriging,
    Nn,
    Domain,
    Pass,
    /// 1 = P10, 2 = P50, 3 = P90
    Sim(usize),
}
impl Warna {
    pub const SEMUA: [(Warna, &str); 7] = [
        (Warna::Kriging, "Kadar kriging"),
        (Warna::Nn, "Kadar nearest neighbour"),
        (Warna::Domain, "Domain"),
        (Warna::Pass, "Pass"),
        (Warna::Sim(1), "Simulasi P10"),
        (Warna::Sim(2), "Simulasi P50"),
        (Warna::Sim(3), "Simulasi P90"),
    ];
}

/// Hitungan panjang yang dicicil tiap bingkai layar.
pub enum Kerja {
    Kriging(Box<Kriging>),
    Simulasi(Box<Simulasi>),
}
impl Kerja {
    pub fn nama(&self) -> &'static str {
        if let Kerja::Kriging(_) = self { "Kriging" } else { "Simulasi" }
    }
    pub fn kemajuan(&self) -> f64 {
        match self {
            Kerja::Kriging(k) => k.kemajuan(),
            Kerja::Simulasi(s) => s.kemajuan(),
        }
    }
    fn jalan(&mut self, n: usize) -> bool {
        match self {
            Kerja::Kriging(k) => k.jalan(n),
            Kerja::Simulasi(s) => s.jalan(n),
        }
    }
}

/// Jam untuk mengukur lama satu langkah hitungan (detik).
fn jam() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() / 1000.0;
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}
/// Jumlah blok langkah berikutnya, dari lama hitungan langkah tadi (`kerja`) dan lama seluruh bingkai layar (detik).
/// Yang diatur hanya lama hitungannya: bila layar lambat digambar, memperkecil langkah tidak menolong dan hitungan malah merangkak.
fn langkah_berikut(n: usize, kerja: f64, bingkai: f64) -> usize {
    if kerja < (bingkai * 0.5).clamp(0.05, 0.25) {
        (n * 3 / 2).min(20_000)
    } else if kerja > (bingkai * 0.75).clamp(0.12, 0.4) {
        (n * 2 / 3).max(4)
    } else {
        n
    }
}

/// Warna lima kelas kadar; batas di sini untuk Au (g/t), sama dengan GC-Ex Drill Hole.
/// Unsur lain memakai batas dari datanya sendiri (`App::kelas`).
pub const KELAS: [(f64, Color32, &str); 5] = [
    (0.0, Color32::from_rgb(0x8C, 0x92, 0x99), "< 0,4"),
    (0.4, Color32::from_rgb(0x3D, 0xA8, 0x63), "0,4 – 1"),
    (1.0, Color32::from_rgb(0xE5, 0xC2, 0x3B), "1 – 2"),
    (2.0, Color32::from_rgb(0xE8, 0x93, 0x2E), "2 – 5"),
    (5.0, Color32::from_rgb(0xDB, 0x45, 0x3B), "≥ 5"),
];
pub fn warna_kadar(v: f64) -> Color32 {
    warna_kelas(&[KELAS[1].0, KELAS[2].0, KELAS[3].0, KELAS[4].0], v)
}
pub fn warna_kelas(batas: &[f64; 4], v: f64) -> Color32 {
    KELAS[batas.iter().filter(|b| v >= **b).count()].1
}
/// Batas kelas untuk unsur selain Au g/t: persentil 50, 75, 90 dan 97,5 kadar, dibulatkan dua angka penting.
pub fn batas_kelas(mut kadar: Vec<f64>) -> [f64; 4] {
    kadar.sort_by(f64::total_cmp);
    [0.5, 0.75, 0.9, 0.975].map(|q| {
        let v = kadar.get(((kadar.len() as f64 * q) as usize).min(kadar.len().saturating_sub(1))).copied().unwrap_or(0.0);
        format!("{v:.1e}").parse().unwrap_or(v)
    })
}
const TANPA: Color32 = Color32::from_rgb(0x55, 0x58, 0x5E);

/// Impor CSV yang menunggu pilihan kolom.
pub struct Impor {
    pub nama: String,
    pub tabel: Tabel,
    pub blok: bool,
    pub peta: Peta,
    /// tabel data bor mentah (collar, survey atau assay), bukan komposit atau block model
    pub bor: Option<(JenisBor, PetaBor)>,
}
/// Variogram eksperimental di layar.
pub struct VarioEks {
    /// 0 = segala arah, 1 = sepanjang lubang, 2–4 = sumbu major, semi-major, minor model
    pub arah: usize,
    pub lag: f64,
    pub n_lag: usize,
    /// toleransi sudut, derajat
    pub tol: f64,
    /// hasil terakhir dan judulnya
    pub hasil: Option<(String, Vec<Lag>, f64)>,
    /// domain dan ringkasan pas otomatis terakhir
    pub pas: Option<(String, String)>,
}
/// Histogram dan log-probability plot di tab Top-cut.
pub struct TopCutUi {
    pub log: bool,
    pub kelas: usize,
    pub batas: f64,
    /// domain yang nilai potongnya sedang dicoba; domain lain mulai lagi dari P99
    pub domain: Option<String>,
}
impl Impor {
    fn baru(nama: String, tabel: Tabel) -> Impor {
        let b = Peta::blok(&tabel);
        // Hole ID = komposit; kolom ukuran atau pass = block model
        let blok = Peta::komposit(&tabel).label.is_none() && (b.ukuran.iter().any(|u| u.is_some()) || b.label.is_some() || tabel.baris.len() > 20_000);
        let pb = PetaBor::tebak(&tabel);
        let bor = pb.jenis().map(|j| (j, pb));
        let mut i = Impor { nama, tabel, blok, peta: b, bor };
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
    pub sim: Option<HasilSim>,
    pub kerja: Option<Kerja>,
    /// blok per langkah, disesuaikan dengan kecepatan perangkat
    langkah: usize,
    /// block model dibuat dari wireframe, bukan dari CSV
    pub b_buatan: bool,
    /// parameter kriging terakhir; None = kadar dari CSV
    pub krig: Option<Par>,
    /// kriging terakhir dijalankan dengan Setel otomatis
    pub krig_setel: bool,
    /// data bor mentah dan cara membuat kompositnya
    pub bor: DataBor,
    pub opsi_kom: OpsiKomposit,
    pub cat_bor: Option<CatatanBor>,
    pub ve: VarioEks,
    pub tc: TopCutUi,
    /// batas empat kelas warna kadar teratas
    pub kelas: [f64; 4],
    /// data berubah sejak kriging terakhir
    krig_basi: bool,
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
            sim: None,
            kerja: None,
            langkah: 16,
            b_buatan: false,
            krig: None,
            krig_setel: false,
            bor: DataBor::default(),
            opsi_kom: OpsiKomposit::default(),
            cat_bor: None,
            ve: VarioEks { arah: 0, lag: 10.0, n_lag: 15, tol: 22.5, hasil: None, pas: None },
            tc: TopCutUi { log: true, kelas: 30, batas: 0.0, domain: None },
            kelas: [KELAS[1].0, KELAS[2].0, KELAS[3].0, KELAS[4].0],
            krig_basi: false,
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
        self.k.isi.is_empty() && self.b.isi.is_empty() && self.mesh.is_empty() && !self.bor.siap() && self.bor.survey.is_empty() && self.bor.geo.is_empty() && self.bor.collar.is_empty() && self.bor.assay.is_empty()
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
                    // wireframe tertutup yang dibuka = domain untuk komposit dari data bor
                    if self.padat.iter().any(|p| p.tepi_terbuka == 0) {
                        self.opsi_kom.domain = SumberDomain::Wireframe;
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
        if let Some((j, m)) = &i.bor {
            let j = *j;
            match self.bor.muat(&i.tabel, m, j) {
                Ok(_) => {
                    self.impor.remove(0);
                    (self.pesan, self.cat_bor, self.simpul, self.tab) = (None, None, Simpul::Bor, Tab::Tiga);
                    if let Some((u, p)) = data::unsur_satuan(&self.bor.kolom_kadar).filter(|_| j == JenisBor::Assay) {
                        (self.par.unsur, self.par.persen) = (u, p);
                        self.setel_kelas();
                    }
                    if self.bor.punya_domain() && self.opsi_kom.domain == SumberDomain::Tanpa && matches!(j, JenisBor::Assay | JenisBor::Geologi) {
                        self.opsi_kom.domain = SumberDomain::Kolom;
                    }
                }
                Err(e) => self.gagal(e),
            }
            return;
        }
        // unsur dan satuan mengikuti judul kolom kadar; komposit menang atas block model
        if let Some((u, p)) = i.peta.kadar.and_then(|k| data::unsur_satuan(&i.tabel.kolom[k])).filter(|_| !i.blok || self.k.isi.is_empty()) {
            (self.par.unsur, self.par.persen) = (u, p);
        }
        let r = if i.blok {
            data::blok(&i.tabel, &i.peta, None).map(|(isi, catatan)| {
                let uk = isi[0].uk;
                self.b = Sumber { nama: i.nama.clone(), isi, catatan };
                (self.b_buatan, self.krig) = (false, None);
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
    /// Komposit dari data bor mentah menggantikan komposit yang ada.
    pub fn buat_komposit(&mut self) {
        match nw_core::bor::komposit(&self.bor, &self.padat, &self.opsi_kom) {
            Ok((isi, catatan, c)) => {
                if let Some((u, p)) = data::unsur_satuan(&self.bor.kolom_kadar) {
                    (self.par.unsur, self.par.persen) = (u, p);
                }
                self.k = Sumber { nama: format!("dari data bor, {} m", self.opsi_kom.panjang), isi, catatan };
                (self.cat_bor, self.pesan, self.ve.hasil) = (Some(c), None, None);
                self.data_berubah();
            }
            Err(e) => self.gagal(e),
        }
    }
    /// Komposit satu domain; `None` = semua.
    pub fn komposit_domain(&self, d: Option<usize>) -> Vec<&Komposit> {
        self.k.isi.iter().zip(&self.tanda.komposit).filter(|(_, t)| d.is_none() || t.map(|t| t as usize) == d).map(|x| x.0).collect()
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
    /// Au g/t memakai kelas baku; unsur lain memakai kelas dari kadar komposit (atau blok bila komposit belum ada).
    pub fn setel_kelas(&mut self) {
        self.kelas = if self.par.unsur == "Au" && !self.par.persen {
            [KELAS[1].0, KELAS[2].0, KELAS[3].0, KELAS[4].0]
        } else if self.k.isi.is_empty() {
            batas_kelas(self.b.isi.iter().filter_map(|b| b.kadar).collect())
        } else {
            batas_kelas(self.k.isi.iter().map(|k| k.kadar).collect())
        };
        self.muat = true;
    }
    pub fn data_berubah(&mut self) {
        self.setel_kelas();
        self.tanda = hitung::tandai(&self.k.isi, &self.b.isi, &self.padat, self.par.dari_wireframe);
        for n in &self.tanda.nama {
            self.par.domain.entry(n.clone()).or_default();
        }
        self.domain = self.domain.min(self.tanda.nama.len().saturating_sub(1));
        self.gt = None;
        self.hasil = None;
        self.sim = None;
        self.kerja = None;
        self.krig_basi = true;
        self.basi = true;
        self.muat = true;
        self.kotor = true;
    }
    pub fn siap(&self) -> bool {
        !self.k.isi.is_empty() && !self.b.isi.is_empty()
    }
    /// Kadar di layar berasal dari kriging aplikasi ini, tetapi data atau parameternya sudah berubah.
    pub fn krig_lama(&self) -> bool {
        let inti = |p: &Par| p.domain.iter().map(|(n, d)| (n.clone(), d.vario.clone(), d.top_cut, d.pas.clone())).collect::<Vec<_>>();
        self.krig.as_ref().is_some_and(|p| self.krig_basi || inti(p) != inti(&self.par) || (self.b_buatan && p.smu != self.par.smu))
    }
    /// Nilai awal pencarian semua domain menurut tipe deposit; bila blok dibuat aplikasi, juga ukuran bloknya:
    /// lebar seperdelapan spasi bor (dibulatkan ke 0,5 m), tinggi sama dengan lebar untuk vein dan setinggi komposit untuk laterit.
    pub fn terapkan_tipe(&mut self, t: Tipe) {
        for n in self.tanda.nama.clone() {
            self.par.domain.entry(n).or_default().pas = pas_tipe(t);
        }
        if self.b.isi.is_empty() || self.b_buatan {
            let xy = self.bor.spasi().map_or(self.par.smu[0], |s| ((s / 4.0).round() / 2.0).max(0.5));
            let z = match t {
                Tipe::Vein => xy,
                Tipe::Laterit if self.cat_bor.is_some() => self.opsi_kom.panjang,
                Tipe::Laterit => 1.0,
            };
            self.par.smu = [xy, xy, z];
        }
        self.par_ubah(true);
    }
    /// Block model yang dibuka dipakai apa adanya; tanpa block model, blok seukuran SMU dibuat dari wireframe.
    pub fn mulai_kriging(&mut self, setel: bool) {
        if self.b.isi.is_empty() || self.b_buatan {
            match blok_dari_wireframe(&self.padat, self.par.smu) {
                Ok(isi) => {
                    self.b = Sumber { nama: "dibuat dari wireframe".into(), catatan: Catatan { baris: isi.len(), ..Default::default() }, isi };
                    self.b_buatan = true;
                    self.lapis[0] = false;
                    self.data_berubah();
                }
                Err(e) => return self.gagal(e),
            }
        }
        match Kriging::siapkan(&self.k.isi, &self.b.isi, &self.tanda, &self.par, setel) {
            Ok(k) => (self.kerja, self.langkah, self.pesan, self.krig_setel) = (Some(Kerja::Kriging(Box::new(k))), 64, None, setel),
            Err(e) => self.gagal(e),
        }
    }
    pub fn mulai_simulasi(&mut self) {
        if self.basi || self.hasil.is_none() {
            self.hitung();
        }
        let Some(h) = &self.hasil else { return };
        match Simulasi::siapkan(&self.k.isi, &self.b.isi, &self.tanda, &self.par, h) {
            Ok(s) => (self.kerja, self.langkah, self.pesan) = (Some(Kerja::Simulasi(Box::new(s))), 16, None),
            Err(e) => self.gagal(e),
        }
    }
    /// Mencicil hitungan yang berjalan; `dt` = lama bingkai sebelumnya (detik).
    fn lanjut_kerja(&mut self, dt: f32) {
        let Some(k) = &mut self.kerja else { return };
        let mulai = jam();
        let selesai = k.jalan(self.langkah);
        self.langkah = langkah_berikut(self.langkah, jam() - mulai, dt as f64);
        if !selesai {
            return;
        }
        let lewat = |l: &[(String, String)]| l.iter().map(|(n, e)| format!("; {n} dilewati: {e}")).collect::<String>();
        match self.kerja.take().unwrap() {
            Kerja::Kriging(k) => {
                k.tulis(&mut self.b.isi);
                self.b.catatan.tanpa_kadar = k.hasil.iter().filter(|h| h.is_none()).count();
                self.par = k.par().clone();
                (self.krig, self.krig_basi) = (Some(self.par.clone()), false);
                self.hitung();
                if self.hasil.is_some() {
                    let (n, kosong) = (self.b.isi.len(), self.b.catatan.tanpa_kadar);
                    let t = if kosong > 0 { format!(", {} tidak terjangkau", nw_core::js::ribuan(kosong)) } else { String::new() };
                    self.pesan = Some((true, format!("Kriging selesai: {} blok terisi{t}{}", nw_core::js::ribuan(n - kosong), lewat(&k.lewat))));
                    self.tab = Tab::Kalibrasi;
                }
            }
            Kerja::Simulasi(s) => {
                let s = s.hasil();
                self.pesan = Some((true, format!("Simulasi selesai: {} realisasi{}", s.par.realisasi, lewat(&s.lewat))));
                self.sim = Some(s);
                self.tab = Tab::Simulasi;
            }
        }
        self.kotor = true;
    }
    pub fn hitung(&mut self) {
        self.sim = None;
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
        self.simpan_biner(nama, isi.as_bytes());
    }
    pub fn simpan_biner(&mut self, nama: &str, isi: &[u8]) {
        match berkas_io::simpan(nama, isi) {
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
                    Warna::Kriging => b.kadar.map_or(TANPA, |v| warna_kelas(&self.kelas, v)),
                    Warna::Nn => self.hasil.as_ref().map(|h| h.nn[n]).filter(|v| v.is_finite()).map_or(TANPA, |v| warna_kelas(&self.kelas, v as f64)),
                    Warna::Domain => self.warna_domain(self.tanda.blok[n]),
                    Warna::Sim(i) => self.sim.as_ref().map(|s| s.blok[n][i]).filter(|v| v.is_finite()).map_or(TANPA, |v| warna_kelas(&self.kelas, v as f64)),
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
                let w = if self.warna == Warna::Domain { self.warna_domain(self.tanda.komposit[n]) } else { warna_kelas(&self.kelas, k.kadar) }.to_srgba_unmultiplied();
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
        if self.kerja.is_some() {
            self.lanjut_kerja(ui.input(|i| i.unstable_dt));
            ui.ctx().request_repaint();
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
    fn data_bor_menjadi_komposit() {
        let mut a = App::baru(false);
        let f = |n: &str, t: &str| (n.to_string(), t.as_bytes().to_vec());
        a.terima(vec![
            f("collar.csv", "Hole_ID,Easting,Northing,RL,Depth\nL1,100,200,50,6\nL2,125,200,52,4"),
            f("survey.csv", "Hole_ID,Depth,Dip,Azimuth\nL1,0,-90,0\nL2,0,-90,0"),
            f("assay.csv", "Hole_ID,From,To,Ni,Lith\nL1,0,1,0.8,LIM\nL1,1,2,1.0,LIM\nL1,2,3,1.9,SAP\nL1,3,4,2.1,SAP\nL1,4,6,0.3,BRK\nL2,0,2,1.2,LIM\nL2,2,4,1.6,SAP"),
        ]);
        // ketiganya dikenali sebagai tabel bor, bukan komposit atau block model
        assert_eq!(a.impor.iter().map(|i| i.bor.as_ref().map(|b| b.0)).collect::<Vec<_>>(), [Some(JenisBor::Collar), Some(JenisBor::Survey), Some(JenisBor::Assay)]);
        (0..3).for_each(|_| a.pakai_impor());
        assert!(a.impor.is_empty() && a.bor.siap() && a.simpul == Simpul::Bor && a.k.isi.is_empty(), "{:?}", a.pesan);
        // data bor saja sudah cukup untuk meninggalkan layar awal
        assert!(!a.kosong());
        assert_eq!(a.opsi_kom.domain, SumberDomain::Kolom);
        a.opsi_kom.panjang = 2.0;
        a.buat_komposit();
        assert_eq!(a.cat_bor, Some(CatatanBor { lubang: 2, tanpa_collar: 0, tanpa_survey: 0, di_luar: 0, tumpang: 0, sampel: 7 }), "{:?}", a.pesan);
        let k: Vec<(&str, &str, f64, f64)> = a.k.isi.iter().map(|k| (k.lubang.as_str(), k.domain.as_str(), k.p[2], (k.kadar * 1e9).round() / 1e9)).collect();
        assert_eq!(k, [("L1", "LIM", 49.0, 0.9), ("L1", "SAP", 47.0, 2.0), ("L1", "BRK", 45.0, 0.3), ("L2", "LIM", 51.0, 1.2), ("L2", "SAP", 49.0, 1.6)]);
        assert_eq!((a.par.unsur.as_str(), a.par.satuan(), a.tanda.nama.as_slice()), ("Ni", "%", &["BRK".to_string(), "LIM".into(), "SAP".into()][..]));
        // komposit yang disimpan bisa dibuka lagi sebagai CSV komposit dengan isi yang sama
        let csv = nw_core::lapor::komposit(&a.k.isi, &a.par.unsur);
        let lama = a.k.isi.clone();
        a.terima(vec![("komposit.csv".into(), csv.into_bytes())]);
        assert!(a.impor[0].bor.is_none() && !a.impor[0].blok);
        a.pakai_impor();
        assert_eq!(a.k.isi, lama);
        assert_eq!(a.komposit_domain(Some(1)).len(), 2);
    }
    #[test]
    fn unsur_dan_satuan_mengikuti_data() {
        let mut a = App::baru(false);
        assert_eq!((a.par.unsur.as_str(), a.par.satuan(), a.par.metal().1), ("Au", "g/t", "koz"));
        let mut csv = String::from("HoleID,X,Y,Z,Ni\n");
        (0..40).for_each(|i| csv.push_str(&format!("L{},{},0,{},{}\n", i / 10, i / 10 * 25, -(i % 10), 0.5 + i as f64 * 0.05)));
        a.terima(vec![("komposit_ni.csv".into(), csv.into_bytes())]);
        a.pakai_impor();
        assert!(a.impor.is_empty() && a.k.isi.len() == 40, "{:?}", a.pesan);
        assert_eq!((a.par.unsur.as_str(), a.par.satuan(), a.par.metal()), ("Ni", "%", (100.0, "t")));
        // kelas warna dari persentil 50, 75, 90, 97,5 kadar Ni, bukan kelas emas 0,4 / 1 / 2 / 5
        assert_eq!(a.kelas, [1.5, 2.0, 2.3, 2.5]);
        assert_ne!(warna_kelas(&a.kelas, 2.1), warna_kadar(2.1));
        // dibetulkan pemakai ke Au g/t: kembali ke kelas baku
        (a.par.unsur, a.par.persen) = ("Au".into(), false);
        a.setel_kelas();
        assert_eq!(a.kelas, [0.4, 1.0, 2.0, 5.0]);
    }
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
    fn tuntas(a: &mut App) {
        assert!(a.kerja.is_some(), "{:?}", a.pesan);
        while a.kerja.is_some() {
            a.lanjut_kerja(0.01);
        }
        assert!(a.pesan.as_ref().is_some_and(|p| p.0), "{:?}", a.pesan);
    }
    /// Layar yang lambat digambar (0,3 detik per bingkai) tidak boleh mengecilkan langkah hitungan yang cepat.
    #[test]
    fn layar_lambat_tidak_menahan_hitungan() {
        let akhir = |biaya: f64, layar: f64| (0..60).fold(64, |n, _| langkah_berikut(n, n as f64 * biaya, layar + n as f64 * biaya));
        assert_eq!(akhir(1e-6, 0.3), 20_000);
        assert!(akhir(1e-4, 0.3) > 1_000);
        // hitungan berat: satu langkah tetap pendek supaya layar tidak macet
        for layar in [0.016, 0.3, 2.0] {
            assert!(akhir(1e-3, layar) as f64 * 1e-3 <= 0.4);
        }
        assert_eq!(akhir(1.0, 0.016), 4);
    }
    /// Tombol tipe deposit mengisi pencarian semua domain, dan ukuran blok bila blok dibuat aplikasi.
    #[test]
    fn tipe_deposit_mengisi_pencarian() {
        let mut a = App::baru(false);
        a.buka_contoh();
        let smu = a.par.smu;
        // block model dari CSV: ukuran blok tidak disentuh
        a.terapkan_tipe(Tipe::Laterit);
        assert!(a.basi && a.par.smu == smu && a.tanda.nama.len() > 1);
        assert!(a.tanda.nama.iter().all(|n| a.par.domain[n].pas == pas_tipe(Tipe::Laterit)));
        assert!(pas_tipe(Tipe::Laterit).iter().all(|p| p.per_lubang == 2) && pas_tipe(Tipe::Laterit)[0].radius == 1.0);
        a.b = Sumber::default();
        a.data_berubah();
        // tanpa data bor: lebar blok tetap, tinggi 1 m
        a.terapkan_tipe(Tipe::Laterit);
        assert_eq!(a.par.smu, [smu[0], smu[0], 1.0]);
        a.bor.collar = (0..9).map(|i| nw_core::bor::Collar { id: i.to_string(), p: [(i % 3) as f64 * 50.0, (i / 3) as f64 * 50.0, 0.0] }).collect();
        a.terapkan_tipe(Tipe::Laterit);
        // spasi 50 m: lebar blok seperdelapannya, dibulatkan ke 0,5 m
        assert_eq!(a.par.smu, [6.5, 6.5, 1.0]);
        a.terapkan_tipe(Tipe::Vein);
        assert!(a.par.smu == [6.5; 3] && a.tanda.nama.iter().all(|n| a.par.domain[n].pas == nw_core::kriging::pas_bawaan()));
    }
    /// Hanya komposit, wireframe, dan parameter: blok, kriging, kalibrasi, dan simulasi dibuat aplikasi.
    #[test]
    fn kriging_dan_simulasi_tanpa_block_model() {
        let mut a = App::baru(false);
        a.buka_contoh();
        let luar = a.b.isi.len();
        (a.b, a.par.simulasi.realisasi) = (Sumber::default(), 20);
        a.data_berubah();
        assert!(!a.siap());
        a.mulai_kriging(true);
        tuntas(&mut a);
        assert!(a.b.isi.len() == luar && a.hasil.is_some() && !a.basi && a.tab == Tab::Kalibrasi && !a.krig_lama() && a.krig_setel);
        // laporan simulasi dari aplikasi memakai parameter yang sudah disetel
        assert_ne!(a.par.domain["VN_01"].pas[0].maks, 16);
        a.mulai_simulasi();
        tuntas(&mut a);
        assert!(a.sim.is_some() && a.tab == Tab::Simulasi);
        a.warna = Warna::Sim(2);
        a.susun_adegan();
        assert_eq!(a.adegan.kotak.len(), luar);
        // Hitung ulang membuang simulasi lama; ukuran SMU baru menandai kriging lama
        a.par.smu = [10.0; 3];
        assert!(a.krig_lama());
        a.hitung();
        assert!(a.sim.is_none());
        // data berubah di tengah jalan: hitungan dihentikan
        a.mulai_kriging(false);
        assert!(a.kerja.is_some() && !a.krig_setel && a.b.isi.len() < luar);
        a.data_berubah();
        assert!(a.kerja.is_none());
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
