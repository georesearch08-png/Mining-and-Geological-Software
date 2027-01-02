//! Keadaan aplikasi, impor data, dan adegan 3D.
use crate::berkas_io::{self, Berkas, Kiriman};
use crate::bulanan::Dibuka;
use crate::estimasi::{Antrean, Lembar, TonaseKelas, UnsurBaru, mirip_topo};
use crate::kamera::Kamera;
use crate::section::Section;
use crate::tema;
use crate::tiga::{Adegan, Kotak, Ruas, Titik};
use eframe::egui::{self, Color32};
use nw_core::bm::Bm;
use nw_core::bor::{CatatanBor, DataBor, JenisBor, OpsiKomposit, PetaBor, SumberDomain};
use nw_core::data::{self, Blok, Catatan, Komposit, Peta, Tabel};
use nw_core::eksperimen::Lag;
use nw_core::hitung::{self, Hasil, Lingkup, Par, SumberZ, Tanda};
use nw_core::kelas::Kelas;
use nw_core::kerangka::CatatanKerangka;
use nw_core::kriging::{Duga, Kriging, Mutu, Sembunyi, Silang, Tipe, pas_tipe};
use nw_core::mesh::{self, Mesh};
use nw_core::padat::Padat;
use nw_core::luc::{HasilLuc, Luc};
use nw_core::simulasi::{HasilSim, Simulasi};
use nw_core::validasi::Swath;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Simpul {
    Luc,
    Bor,
    Komposit,
    Blok,
    Wireframe,
    Aoi,
    Domain,
    Variogram,
    Kriging,
    Klasifikasi,
    Validasi,
    Kalibrasi,
    Dukungan,
    GradeTonase,
    Simulasi,
    Section,
    Statistik,
}
/// Kelompok menu kiri menurut urutan kerja. Hanya satu yang terbuka, dan tab di atas mengikutinya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kelompok {
    Data,
    Estimasi,
    Recoverable,
    Laporan,
}
impl Kelompok {
    pub const SEMUA: [Kelompok; 4] = [Kelompok::Data, Kelompok::Estimasi, Kelompok::Recoverable, Kelompok::Laporan];
    pub fn nama(self) -> &'static str {
        ["Data", "Estimasi", "Recoverable resources", "Laporan"][self as usize]
    }
    pub fn simpul(self) -> &'static [(Simpul, &'static str)] {
        use Simpul::*;
        match self {
            Kelompok::Data => &[(Bor, "Data bor"), (Komposit, "Komposit"), (Statistik, "Statistik"), (Blok, "Block model"), (Wireframe, "Wireframe"), (Aoi, "AOI & blok")],
            Kelompok::Estimasi => &[(Domain, "Domain"), (Variogram, "Variogram"), (Kriging, "Kriging"), (Kalibrasi, "Kalibrasi pass"), (Validasi, "Validasi"), (Klasifikasi, "Klasifikasi")],
            Kelompok::Recoverable => &[(Dukungan, "Change of support"), (Luc, "UC & LUC"), (Simulasi, "Simulasi"), (GradeTonase, "Grade-tonase")],
            Kelompok::Laporan => &[(Section, "Section & PDF")],
        }
    }
    /// Tab kelompok ini selain 3D, dan simpul yang ikut terpilih.
    pub fn tab(self) -> &'static [(Tab, &'static str, Option<Simpul>)] {
        match self {
            Kelompok::Data => &[(Tab::Statistik, "Statistik", Some(Simpul::Statistik)), (Tab::Aoi, "AOI", Some(Simpul::Aoi))],
            Kelompok::Estimasi => &[
                (Tab::TopCut, "Top-cut", Some(Simpul::Domain)),
                (Tab::Vario, "Variogram", Some(Simpul::Variogram)),
                (Tab::Kalibrasi, "Kalibrasi", Some(Simpul::Kalibrasi)),
                (Tab::Validasi, "Validasi", Some(Simpul::Validasi)),
                (Tab::Klasifikasi, "Kelas", Some(Simpul::Klasifikasi)),
            ],
            Kelompok::Recoverable => &[(Tab::Luc, "UC & LUC", Some(Simpul::Luc)), (Tab::Simulasi, "Simulasi", Some(Simpul::Simulasi)), (Tab::GradeTonase, "Grade-tonase", Some(Simpul::GradeTonase))],
            Kelompok::Laporan => &[(Tab::Section, "Section", Some(Simpul::Section))],
        }
    }
}
impl Simpul {
    pub fn kelompok(self) -> Kelompok {
        Kelompok::SEMUA.into_iter().find(|k| k.simpul().iter().any(|s| s.0 == self)).unwrap()
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Luc,
    Tiga,
    Aoi,
    TopCut,
    Vario,
    Kalibrasi,
    Validasi,
    Klasifikasi,
    GradeTonase,
    Simulasi,
    Section,
    Statistik,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warna {
    Kriging,
    Nn,
    Domain,
    Pass,
    Kelas,
    Density,
    /// 1 = P10, 2 = P50, 3 = P90
    Sim(usize),
    Luc,
}
impl Warna {
    pub const SEMUA: [(Warna, &str); 10] = [
        (Warna::Kriging, "Kadar kriging"),
        (Warna::Nn, "Kadar nearest neighbour"),
        (Warna::Domain, "Domain"),
        (Warna::Pass, "Pass"),
        (Warna::Kelas, "Klasifikasi"),
        (Warna::Density, "Density"),
        (Warna::Sim(1), "Simulasi P10"),
        (Warna::Sim(2), "Simulasi P50"),
        (Warna::Sim(3), "Simulasi P90"),
        (Warna::Luc, "Kadar LUC"),
    ];
}

/// Hitungan panjang yang dicicil tiap bingkai layar.
pub enum Kerja {
    Kriging(Box<Kriging>),
    Simulasi(Box<Simulasi>),
    Silang(Sembunyi, Box<Silang>),
    Luc(Box<Luc>),
}
impl Kerja {
    pub fn nama(&self) -> &'static str {
        match self {
            Kerja::Kriging(_) => "Kriging",
            Kerja::Simulasi(_) => "Simulasi",
            Kerja::Silang(..) => "Validasi silang",
            Kerja::Luc(_) => "UC dan LUC",
        }
    }
    pub fn kemajuan(&self) -> f64 {
        match self {
            Kerja::Kriging(k) => k.kemajuan(),
            Kerja::Simulasi(s) => s.kemajuan(),
            Kerja::Silang(_, s) => s.kemajuan(),
            Kerja::Luc(l) => l.kemajuan(),
        }
    }
    fn jalan(&mut self, n: usize) -> bool {
        match self {
            Kerja::Kriging(k) => k.jalan(n),
            Kerja::Simulasi(s) => s.jalan(n),
            Kerja::Silang(_, s) => s.jalan(n),
            Kerja::Luc(l) => l.jalan(n),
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
    KELAS[kelas_ke(&[KELAS[1].0, KELAS[2].0, KELAS[3].0, KELAS[4].0], v)].1
}
/// Nomor kelas (0 sampai 4) sebuah nilai.
pub fn kelas_ke(batas: &[f64; 4], v: f64) -> usize {
    batas.iter().filter(|b| v >= **b).count()
}
/// Warna lima kelas kadar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Palet {
    /// mode gelap: baku; mode terang: jingga untuk g/t, biru untuk persen
    Otomatis,
    Baku,
    Jingga,
    Biru,
}
impl Palet {
    pub const SEMUA: [(Palet, &str); 4] = [(Palet::Otomatis, "Otomatis"), (Palet::Baku, "Abu-abu ke merah"), (Palet::Jingga, "Jingga"), (Palet::Biru, "Biru")];
    pub fn warna(self, persen: bool) -> [Color32; 5] {
        let h = |x: [u32; 5]| x.map(|x| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8));
        match self {
            Palet::Otomatis if !tema::terang() => Palet::Baku.warna(persen),
            Palet::Otomatis => if persen { Palet::Biru } else { Palet::Jingga }.warna(persen),
            Palet::Baku => KELAS.map(|k| k.1),
            Palet::Jingga => h([0xF8DFCF, 0xEFB28C, 0xDF7F45, 0xA84E20, 0x64280E]),
            Palet::Biru => h([0xDCE7FA, 0xA3C2F3, 0x4C87E6, 0x2A56A6, 0x14295A]),
        }
    }
}
/// Batas kelas untuk unsur selain Au g/t: persentil 50, 75, 90 dan 97,5 kadar, dibulatkan dua angka penting.
pub fn batas_kelas(mut kadar: Vec<f64>) -> [f64; 4] {
    kadar.sort_by(f64::total_cmp);
    [0.5, 0.75, 0.9, 0.975].map(|q| {
        let v = kadar.get(((kadar.len() as f64 * q) as usize).min(kadar.len().saturating_sub(1))).copied().unwrap_or(0.0);
        format!("{v:.1e}").parse().unwrap_or(v)
    })
}
/// Measured, Indicated, Inferred
pub const WARNA_GOLONGAN: [Color32; 3] = [Color32::from_rgb(0xDB, 0x45, 0x3B), Color32::from_rgb(0x3D, 0xA8, 0x63), Color32::from_rgb(0x5B, 0x93, 0xE0)];
pub const WARNA_TOPO: Color32 = Color32::from_rgb(0x8A, 0x7A, 0x62);
/// batas kelas warna density (t/m³)
pub const BATAS_DENSITY: [f64; 4] = [1.5, 2.0, 2.4, 2.7];
/// blok tanpa nilai
pub fn tanpa() -> Color32 {
    if tema::terang() { Color32::from_rgb(0xD3, 0xD7, 0xDC) } else { Color32::from_rgb(0x55, 0x58, 0x5E) }
}

/// Impor CSV yang menunggu pilihan kolom.
pub struct Impor {
    pub nama: String,
    pub tabel: Tabel,
    pub blok: bool,
    pub peta: Peta,
    /// tabel data bor mentah (collar, survey atau assay), bukan komposit atau block model
    pub bor: Option<(JenisBor, PetaBor)>,
    /// berkas `.mdl`; `tabel` hanya berisi nama atribut dan contoh isinya
    pub mdl: Option<Bm>,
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
        let mut i = Impor { nama, tabel, blok, peta: b, bor, mdl: None };
        i.tebak();
        i
    }
    /// Kolom X, Y, Z lalu atribut `.mdl`, dengan contoh isi dari satu blok berkadar (bila ada).
    fn mdl(nama: String, m: Bm) -> Impor {
        let mut kolom: Vec<String> = ["X", "Y", "Z"].map(String::from).into();
        kolom.extend(m.atr.iter().map(|a| a.nama.clone()));
        let mut tabel = Tabel { kolom, baris: vec![] };
        let peta = Peta { ukuran: [None; 3], ..Peta::blok(&tabel) };
        let contoh = peta.kadar.and_then(|k| m.angka(k - 3).iter().position(|v| *v > 0.0)).unwrap_or(0);
        let p = m.blok(m.sel[contoh]).p;
        tabel.baris.push(p.iter().map(|v| format!("{v:.2}")).chain((0..m.atr.len()).map(|a| if m.atr[a].kalkulasi { "rumus".into() } else { m.teks(a).swap_remove(contoh) })).collect());
        Impor { nama, tabel, blok: true, peta, bor: None, mdl: Some(m) }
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

/// Pandangan peta di tab AOI.
#[derive(Default)]
pub struct Denah {
    /// titik tengah dan meter per piksel; `None` = muat semua
    pub pandang: Option<([f64; 2], f64)>,
    /// poligon yang sedang digambar
    pub gambar: Option<Vec<[f64; 2]>>,
    /// tepi wireframe dan letak lubang bor dari atas; dihitung sekali per data
    pub siluet: Option<Vec<Vec<[[f64; 2]; 2]>>>,
    pub lubang: Option<Vec<[f64; 2]>>,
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
    pub luc: Option<HasilLuc>,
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
    /// batas kelas yang diisi pemakai, per unsur
    pub kelas_manual: HashMap<String, [f64; 4]>,
    pub palet: Palet,
    pub sect: Section,
    /// daerah isi tengah di layar, dan tangkapan layar yang menunggu disimpan
    pub area: egui::Rect,
    pub lebar_layar: f32,
    pub foto: (Sender<Arc<egui::ColorImage>>, Receiver<Arc<egui::ColorImage>>),
    /// data berubah sejak kriging terakhir
    pub krig_basi: bool,
    /// unsur lain dengan komposit atau kadar bloknya sendiri
    pub lembar: Vec<Lembar>,
    pub antrean: Option<Antrean>,
    /// block model dari berkas yang sedang diperbarui
    pub buka: Option<Dibuka>,
    /// parameter dari berkas terakhir yang dibuka, pembanding untuk pembaruan bulanan
    pub par_acuan: Option<Par>,
    /// berkas parameter yang dibuka ditulis sebelum 0.11.0
    pub par_lama: bool,
    /// mutu kriging unsur yang dikerjakan, dan kelas tiap blok
    pub mutu: Vec<Option<Mutu>>,
    pub golongan: Vec<Option<Kelas>>,
    pub silang: Option<(Sembunyi, Vec<Duga>)>,
    /// pengukuran density (di `kadar`)
    pub density: Vec<Komposit>,
    /// block model yang dibuka punya kolom density sendiri
    pub b_density: bool,
    pub topo: Option<(Mesh, Padat)>,
    pub cat_kerangka: Option<CatatanKerangka>,
    /// ringkasan per kelas pada satu cut-off, dan swath (domain, sumbu) yang sedang tampil
    pub tonase: Option<(f64, Vec<TonaseKelas>)>,
    pub swath: Option<((usize, usize), Vec<Swath>)>,
    /// sebelum lawan sesudah pembaruan pada satu cut-off
    pub beda: Option<(f64, Vec<nw_core::perbarui::Banding>)>,
    /// halaman tab Validasi
    pub val: usize,
    pub val_sumbu: usize,
    pub cut_kelas: f64,
    pub denah: Denah,
    /// kriging menjalankan semua unsur
    pub semua_unsur: bool,
    pub simpul: Simpul,
    /// kelompok menu yang terbuka; tab di atas mengikutinya
    pub kelompok: Option<Kelompok>,
    pub simpul_lalu: (Simpul, Tab),
    pub tab: Tab,
    pub domain: usize,
    /// domain di grafik grade-tonase; None = total
    pub gt: Option<usize>,
    /// wireframe, komposit, block model, topografi
    pub lapis: [bool; 4],
    /// legenda, kompas dikecilkan
    pub ringkas: [bool; 2],
    pub ikon: Option<egui::TextureHandle>,
    pub warna: Warna,
    pub iris: Iris,
    pub saring: crate::saring::Saring,
    pub stat: crate::panel_stat::StatUi,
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
            luc: None,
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
            kelas_manual: HashMap::new(),
            palet: Palet::Otomatis,
            sect: Section::default(),
            area: egui::Rect::ZERO,
            lebar_layar: 0.0,
            foto: channel(),
            krig_basi: false,
            lembar: vec![],
            antrean: None,
            buka: None,
            par_acuan: None,
            par_lama: false,
            mutu: vec![],
            golongan: vec![],
            silang: None,
            density: vec![],
            b_density: false,
            topo: None,
            cat_kerangka: None,
            tonase: None,
            swath: None,
            beda: None,
            val: 0,
            val_sumbu: 0,
            cut_kelas: 0.0,
            denah: Denah::default(),
            semua_unsur: true,
            simpul: Simpul::Komposit,
            kelompok: Some(Kelompok::Data),
            simpul_lalu: (Simpul::Komposit, Tab::Tiga),
            tab: Tab::Tiga,
            domain: 0,
            gt: None,
            lapis: [true, true, true, false],
            ringkas: [false; 2],
            ikon: None,
            warna: Warna::Kriging,
            iris: Iris { aktif: false, sumbu: 1, posisi: 0.0, tebal: 20.0 },
            saring: Default::default(),
            stat: Default::default(),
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
        self.k.isi.is_empty() && self.b.isi.is_empty() && self.mesh.is_empty() && self.topo.is_none() && self.par.poligon.is_empty() && self.bor.density.is_empty() && !self.bor.siap() && self.bor.survey.is_empty() && self.bor.geo.is_empty() && self.bor.collar.is_empty() && self.bor.assay.is_empty()
    }
    pub fn gagal(&mut self, e: impl Into<String>) {
        self.pesan = Some((false, e.into()));
    }

    pub fn terima(&mut self, l: Berkas) {
        let (mut wf, mut par) = (vec![], None);
        for (n, u) in l {
            match nw_core::berkas::ekstensi(&n).as_str() {
                "json" => match serde_json::from_slice::<Par>(&u) {
                    Ok(p) => {
                        self.par_acuan = Some(p.clone());
                        par = Some(p);
                    }
                    Err(e) => self.gagal(format!("{n} bukan berkas parameter Nugget Wolf: {e}")),
                },
                "csv" | "txt" | "tsv" => match Tabel::baca(&u) {
                    Ok(t) => self.impor.push(Impor::baru(n, t)),
                    Err(e) => self.gagal(format!("{n}: {e}")),
                },
                "mdl" => match Bm::baca(u, &n) {
                    Ok(m) => self.impor.push(Impor::mdl(n, m)),
                    Err(e) => self.gagal(format!("{n}: {e}")),
                },
                _ => wf.push((n, u)),
            }
        }
        // .str tanpa .dtm dan .dxf tanpa segitiga berisi garis: batas AOI, bukan wireframe
        let dtm: Vec<String> = wf.iter().filter(|f| nw_core::berkas::ekstensi(&f.0) == "dtm").map(|f| nw_core::berkas::pangkal(&f.0).to_lowercase()).collect();
        let (mut batas, mut rl) = (vec![], None::<[f64; 2]>);
        wf.retain(|(n, u)| {
            let garis = match nw_core::berkas::ekstensi(n).as_str() {
                "str" => dtm.is_empty(),
                "dxf" => mesh::baca_dxf(u, n).is_err(),
                _ => false,
            };
            let l = garis.then(|| nw_core::berkas::poligon(n, u).ok()).flatten();
            let ada = l.is_some();
            if let Some((l, z)) = l {
                batas.extend(l);
                rl = z.map(|z| rl.map_or(z, |r| [r[0].min(z[0]), r[1].max(z[1])])).or(rl);
            }
            !ada
        });
        if !batas.is_empty() {
            self.par.z.poligon = rl;
            self.pesan = Some((true, format!("{} poligon dipakai sebagai boundary, dan mode estimasi menjadi Di dalam boundary. {} Untuk wireframe Surpac, buka .dtm dan .str bersamaan.", batas.len(), match rl {
                Some(z) => {
                    let n = |v| crate::grafik::ribuan(v, 1);
                    format!("Elevasinya RL {} sampai {} m{}", n(z[0]), n(z[1]), if self.par.rl_poligon().is_some() { ", dipakai sebagai Batas Z." } else if self.par.sumber_z() == SumberZ::Poligon { ". Tebalnya nol, jadi RL semula tetap dipakai; isi tambahan ke bawah atau ke atas." } else { "; untuk memakainya, pilih Poligon di Batas Z." })
                }
                None => "Poligon ini tanpa elevasi.".into(),
            })));
            (self.par.poligon, self.par.lingkup) = (batas, Lingkup::Boundary);
            self.denah = Denah::default();
            self.ke(Simpul::Aoi, Tab::Aoi);
        }
        if !wf.is_empty() {
            match mesh::baca(&wf, true) {
                Ok((m, lewat)) => {
                    if !lewat.is_empty() {
                        self.gagal(lewat.join("; "));
                    }
                    for m in m {
                        let p = Padat::baru(&m);
                        if mirip_topo(&m.nama, p.tepi_terbuka) {
                            self.topo = Some((m, p));
                            continue;
                        }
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
                    if !ada_kolom && !self.mesh.is_empty() {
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
            self.pakai_par(p);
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
        // satu kali baca per kolom kadar; nama unsur dan satuan dari judul kolomnya
        let nama = i.nama.clone();
        let mut kolom = vec![];
        for (n, k) in i.peta.kadar.into_iter().chain(i.peta.lain.iter().copied().filter(|k| Some(*k) != i.peta.kadar)).enumerate() {
            let u = data::unsur_satuan(&i.tabel.kolom[k]).or_else(|| (n == 0).then(|| (self.par.unsur.clone(), self.par.persen)));
            if let Some(u) = u.filter(|u| !kolom.iter().any(|x: &(_, Peta)| x.0 == *u)) {
                kolom.push((u, Peta { kadar: Some(k), ..i.peta.clone() }));
            }
        }
        let r = if i.blok { self.impor_blok(nama, kolom) } else { self.impor_komposit(nama, kolom) };
        match r {
            Ok(()) => {
                self.impor.remove(0);
                self.pesan = self.pesan.take().filter(|p| p.0);
            }
            Err(e) => self.gagal(e),
        }
    }
    fn impor_komposit(&mut self, nama: String, kolom: Vec<((String, bool), Peta)>) -> Result<(), String> {
        let t = &self.impor[0].tabel;
        let mut l: Vec<UnsurBaru> = vec![];
        for (n, ((u, p), m)) in kolom.iter().enumerate() {
            match data::komposit(t, m) {
                Ok((k, c)) => l.push((u.clone(), *p, k, c)),
                Err(e) if n == 0 => return Err(e),
                // kolom unsur lain yang seluruhnya kosong
                Err(_) => {}
            }
        }
        self.density = data::density(t, &self.impor[0].peta);
        self.pasang_komposit(nama, l);
        self.simpul = Simpul::Komposit;
        Ok(())
    }
    fn impor_blok(&mut self, nama: String, kolom: Vec<((String, bool), Peta)>) -> Result<(), String> {
        let mdl = self.impor[0].mdl.take();
        if let Some(m) = mdl {
            self.buka_mdl(nama, m, kolom);
            return Ok(());
        }
        let t = &self.impor[0].tabel;
        // komposit yang sudah ada menang: kolom unsurnya yang dikerjakan
        let a = kolom.iter().position(|k| k.0.0 == self.par.unsur).unwrap_or(0);
        let ((unsur, persen), m) = &kolom[a];
        let (isi, catatan) = data::blok(t, m, None)?;
        let mut lain = vec![];
        for (_, ((u, p), m)) in kolom.iter().enumerate().filter(|x| x.0 != a) {
            lain.push((u.clone(), *p, data::blok(t, m, None)?.0.into_iter().map(|b| (b.kadar, b.pas)).collect::<Vec<_>>()));
        }
        if self.k.isi.is_empty() {
            (self.par.unsur, self.par.persen) = (unsur.clone(), *persen);
        }
        // kolom kelas (mis. dari ekspor aplikasi ini) dibaca dengan cara yang sama supaya barisnya sejajar
        let kelas = crate::bulanan::KELAS.iter().filter_map(|n| t.kolom.iter().position(|k| k.trim().replace([' ', '-'], "_").eq_ignore_ascii_case(n))).find_map(|k| {
            let l: Vec<_> = data::blok(t, &Peta { domain: Some(k), ..m.clone() }, None).ok()?.0.iter().map(|b| nw_core::kelas::Kelas::dari_teks(&b.domain)).collect();
            l.iter().any(|k| k.is_some()).then_some(l)
        });
        let uk = isi[0].uk;
        self.b_density = isi.iter().any(|b| b.density.is_some());
        self.b = Sumber { nama, isi, catatan };
        (self.b_buatan, self.krig, self.cat_kerangka, self.mutu) = (false, None, None, vec![]);
        self.lembar.iter_mut().for_each(|l| (l.nilai, l.krig, l.mutu) = (vec![], None, vec![]));
        for (u, p, nilai) in lain.into_iter().filter(|x| x.0 != self.par.unsur).collect::<Vec<_>>() {
            self.lembar_unsur(&u, p).nilai = nilai;
        }
        self.model_dibuka(uk, None, kelas);
        Ok(())
    }
    /// Komposit dari data bor mentah menggantikan komposit yang ada.
    pub fn buat_komposit(&mut self) {
        match nw_core::bor::komposit(&self.bor, &self.padat, &self.opsi_kom) {
            Ok((isi, catatan, c)) => {
                let (u, p) = data::unsur_satuan(&self.bor.kolom_kadar).unwrap_or((self.par.unsur.clone(), self.par.persen));
                let mut l: Vec<UnsurBaru> = vec![(u, p, isi, catatan)];
                for i in 0..self.bor.lain.len() {
                    if let (Some((u, p)), Ok((isi, catatan, _))) = (data::unsur_satuan(&self.bor.lain[i].kolom_kadar), nw_core::bor::komposit(&self.bor.unsur_lain(i), &self.padat, &self.opsi_kom)) {
                        l.push((u, p, isi, catatan));
                    }
                }
                self.density = self.bor.komposit_density(&self.padat, &self.opsi_kom);
                (self.cat_bor, self.pesan, self.ve.hasil) = (Some(c), None, None);
                self.pasang_komposit(format!("dari data bor, {} m", self.opsi_kom.panjang), l);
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
        self.kelas = if let Some(k) = self.kelas_manual.get(&self.par.unsur) {
            *k
        } else if self.par.unsur == "Au" && !self.par.persen {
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
        for l in &mut self.lembar {
            // dengan wireframe, domain blok tidak bergantung pada unsurnya
            let w = self.par.dari_wireframe && !self.padat.is_empty();
            l.tanda = hitung::tandai(&l.k, if w { &[] } else { &self.b.isi }, &self.padat, self.par.dari_wireframe);
            if w {
                l.tanda.blok = self.tanda.blok.clone();
            }
            (l.hasil, l.sim, l.luc, l.silang, l.krig_basi, l.basi) = (None, None, None, None, true, true);
        }
        for n in &self.tanda.nama {
            self.par.domain.entry(n.clone()).or_default();
        }
        self.domain = self.domain.min(self.tanda.nama.len().saturating_sub(1));
        self.gt = None;
        self.hasil = None;
        (self.sim, self.luc) = (None, None);
        (self.kerja, self.antrean, self.silang, self.tonase, self.swath, self.beda) = (None, None, None, None, None, None);
        (self.denah.siluet, self.denah.lubang) = (None, None);
        self.isi_density();
        self.krig_basi = true;
        self.basi = true;
        if !self.b_buatan || self.b.isi.is_empty() {
            self.mutu.resize(self.b.isi.len(), None);
        }
        self.isi_kelas();
        self.muat = true;
    }
    pub fn siap(&self) -> bool {
        !self.k.isi.is_empty() && !self.b.isi.is_empty()
    }
    /// Kadar di layar berasal dari kriging aplikasi ini, tetapi data atau parameternya sudah berubah.
    pub fn krig_lama(&self) -> bool {
        let inti = |p: &Par| p.domain.iter().map(|(n, d)| (n.clone(), d.vario.clone(), d.top_cut, d.pas.clone())).collect::<Vec<_>>();
        self.krig.as_ref().is_some_and(|p| self.krig_basi || inti(p) != inti(&self.par) || (self.b_buatan && (p.blok(), p.sub, p.aoi, p.sumber_z(), p.rl_poligon(), p.batas(), p.asal) != (self.par.blok(), self.par.sub, self.par.aoi, self.par.sumber_z(), self.par.rl_poligon(), self.par.batas(), self.par.asal)))
    }
    /// Nilai awal pencarian semua domain dan semua unsur menurut tipe deposit; bila blok dibuat aplikasi, juga ukuran bloknya.
    pub fn terapkan_tipe(&mut self, t: Tipe) {
        for n in self.tanda.nama.clone() {
            self.par.domain.entry(n).or_default().pas = pas_tipe(t);
        }
        self.par.lain.iter_mut().flat_map(|l| l.domain.values_mut()).for_each(|d| d.pas = pas_tipe(t));
        if self.b.isi.is_empty() || self.b_buatan {
            self.setel_blok(self.blok_bawaan(t));
        }
        self.par_ubah(true);
    }
    /// Hitungan baru mulai dengan langkah kecil, lalu menyesuaikan diri.
    pub(crate) fn langkah_awal(&mut self, n: usize) {
        self.langkah = n;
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
                let l = lewat(&k.lewat);
                self.kriging_selesai(*k, l);
            }
            Kerja::Silang(cara, s) => {
                self.pesan = Some((true, format!("Validasi silang selesai: {} komposit{}", nw_core::js::ribuan(s.hasil.len()), lewat(&s.lewat))));
                self.silang = Some((cara, s.hasil));
                (self.tab, self.val) = (Tab::Validasi, 2);
            }
            Kerja::Luc(l) => {
                let l = l.selesai();
                self.pesan = Some((true, format!("UC dan LUC selesai: {} panel{}", nw_core::js::ribuan(l.panel.len()), lewat(&l.lewat))));
                self.luc = Some(l);
                self.tab = Tab::Luc;
            }
            Kerja::Simulasi(s) => {
                let s = s.hasil();
                self.pesan = Some((true, format!("Simulasi {} selesai: {} realisasi{}", s.par.cara.nama(), s.par.realisasi, lewat(&s.lewat))));
                self.sim = Some(s);
                self.tab = Tab::Simulasi;
            }
        }
        self.kotor = true;
    }
    pub fn hitung(&mut self) {
        (self.sim, self.luc, self.tonase, self.swath, self.beda) = (None, None, None, None, None);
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
        d.map_or(tanpa(), |d| tema::DOMAIN[d as usize % tema::DOMAIN.len()])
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
        for p in self.k.isi.iter().map(|k| k.p).chain(self.b.isi.iter().map(|b| b.p)).chain(self.mesh.iter().chain(self.topo.iter().map(|t| &t.0)).flat_map(|m| m.v.iter().copied())).chain(self.bor.collar.iter().map(|c| c.p)) {
            for d in 0..3 {
                g[2 * d] = g[2 * d].min(p[d]);
                g[2 * d + 1] = g[2 * d + 1].max(p[d]);
            }
        }
        g[0].is_finite().then_some(g)
    }

    /// Warna tiap blok menurut pilihan Warna blok.
    pub fn pewarna(&self) -> impl Fn(usize) -> Color32 + '_ {
        let pas: HashMap<String, usize> = if self.warna == Warna::Pass { self.daftar_pass().into_iter().enumerate().map(|(i, p)| (p, i)).collect() } else { HashMap::new() };
        let palet = self.palet.warna(self.par.persen);
        move |n| {
            let b = &self.b.isi[n];
            match self.warna {
                Warna::Kriging | Warna::Nn | Warna::Sim(_) | Warna::Luc => self.nilai_blok(n).map_or(tanpa(), |v| palet[kelas_ke(&self.kelas, v)]),
                Warna::Domain => self.warna_domain(self.tanda.blok[n]),
                Warna::Kelas => self.golongan[n].map_or(tanpa(), |k| WARNA_GOLONGAN[k as usize]),
                Warna::Density => b.density.or_else(|| self.tanda.blok[n].and_then(|d| self.par.domain.get(&self.tanda.nama[d as usize])).map(|p| p.density)).map_or(tanpa(), |v| KELAS[kelas_ke(&BATAS_DENSITY, v)].1),
                Warna::Pass => b.kadar.and_then(|_| pas.get(&b.pas)).map_or(tanpa(), |p| tema::DOMAIN[(p + 1) % tema::DOMAIN.len()]),
            }
        }
    }
    /// Kadar blok yang sedang dilihat: nearest neighbour atau simulasi bila itu yang diwarnai, selain itu kriging.
    pub fn nilai_blok(&self, n: usize) -> Option<f64> {
        match self.warna {
            Warna::Nn => self.hasil.as_ref().map(|h| h.nn[n] as f64),
            Warna::Luc => self.luc.as_ref().map(|l| l.blok[n] as f64),
            Warna::Sim(i) => self.sim.as_ref().map(|s| s.blok[n][i] as f64),
            _ => self.b.isi[n].kadar,
        }
        .filter(|v| v.is_finite())
    }
    pub fn ganti_mode(&mut self, terang: bool, ctx: &egui::Context) {
        tema::setel_terang(terang);
        tema::gaya(ctx);
        self.kotor = true;
    }

    fn susun_adegan(&mut self) {
        let Some(g) = self.batas() else {
            self.adegan = Arc::new(Adegan { versi: self.adegan.versi + 1, ..Default::default() });
            return;
        };
        self.asal = [0, 1, 2].map(|d| ((g[2 * d] + g[2 * d + 1]) / 2.0).round());
        let lolos = self.saring_blok();
        let o = self.asal;
        let lokal = |p: [f64; 3]| [0, 1, 2].map(|d| (p[d] - o[d]) as f32);
        let i = &self.iris;
        let tampak = |p: [f64; 3]| !i.aktif || (p[i.sumbu] - i.posisi).abs() <= i.tebal / 2.0;
        let mut a = Adegan { versi: self.adegan.versi + 1, putar: self.par.putar, tepi: tema::terang(), ..Default::default() };
        if self.lapis[2] {
            let warna = self.pewarna();
            // celah tipis supaya batas blok terbaca; di mode terang batasnya digambar shader
            let isi = if tema::terang() { 1.0 } else { 0.94 };
            for (n, b) in self.b.isi.iter().enumerate().filter(|(n, b)| tampak(b.p) && lolos.as_ref().is_none_or(|l| l[*n])) {
                let w = warna(n);
                a.kotak.push(Kotak { pos: lokal(b.p), ukuran: b.uk.map(|u| (u * isi) as f32), warna: w.to_srgba_unmultiplied() });
            }
        }
        if self.lapis[1] {
            let palet = self.palet.warna(self.par.persen);
            let mut lalu: Option<&Komposit> = None;
            for (n, k) in self.k.isi.iter().enumerate() {
                if !tampak(k.p) {
                    lalu = None;
                    continue;
                }
                let w = if self.warna == Warna::Domain { self.warna_domain(self.tanda.komposit[n]) } else { palet[kelas_ke(&self.kelas, k.kadar)] }.to_srgba_unmultiplied();
                // garis bor: komposit berurutan pada lubang yang sama
                if let Some(l) = lalu.filter(|l| !k.lubang.is_empty() && l.lubang == k.lubang) {
                    a.ruas.push(Ruas { a: lokal(l.p), b: lokal(k.p), warna: w, tebal: 2.5 });
                } else {
                    a.ruas.push(Ruas { a: lokal(k.p), b: lokal(k.p), warna: w, tebal: 5.0 });
                }
                lalu = Some(k);
            }
        }
        if self.lapis[0] || self.lapis[3] {
            let nama = |m: &Mesh, i: usize| self.tanda.nama.iter().position(|n| *n == m.nama).unwrap_or(i) as u16;
            let warna = |i: usize, m: &Mesh| self.warna_domain(Some(nama(m, i)));
            let topo = self.topo.iter().filter(|_| self.lapis[3]).map(|t| (&t.0, WARNA_TOPO));
            for (m, c) in self.mesh.iter().enumerate().filter(|_| self.lapis[0]).map(|(i, m)| (m, warna(i, m))).chain(topo) {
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
        while let Ok(g) = self.foto.1.try_recv() {
            self.simpan_foto(&g);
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
    use nw_core::hitung::Cara;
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
        assert_ne!(KELAS[kelas_ke(&a.kelas, 2.1)].1, warna_kadar(2.1));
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
        // tanpa data bor: spasi dari letak lubang di komposit (16 m), tinggi 1 m
        a.terapkan_tipe(Tipe::Laterit);
        assert_eq!((a.par.blok(), a.par.smu), ([2.0, 2.0, 1.0], [2.0, 2.0, 1.0]));
        a.bor.collar = (0..9).map(|i| nw_core::bor::Collar { id: i.to_string(), p: [(i % 3) as f64 * 50.0, (i / 3) as f64 * 50.0, 0.0] }).collect();
        a.terapkan_tipe(Tipe::Laterit);
        // spasi 50 m: lebar blok seperdelapannya, dibulatkan ke 0,5 m
        assert_eq!(a.par.smu, [6.5, 6.5, 1.0]);
        a.terapkan_tipe(Tipe::Vein);
        assert!(a.par.smu == [6.5; 3] && a.tanda.nama.iter().all(|n| a.par.domain[n].pas.iter().map(|p| p.radius).eq([2.0, 3.0, 4.0])));
    }
    /// Radius pencarian yang lebih besar tidak melonggarkan usulan kelas.
    #[test]
    fn kelas_tidak_ikut_radius_pencarian() {
        let mut a = App::baru(false);
        a.buka_contoh();
        a.lepas_model();
        let n = [1.0, 3.0].map(|awal| {
            for n in a.tanda.nama.clone() {
                a.par.domain.get_mut(&n).unwrap().pas = [0.0, 1.0, 2.0].map(|n| nw_core::kriging::Pas { radius: awal + n, min: 3, maks: 16, per_lubang: 4 }).into();
            }
            a.mulai_kriging(false, false);
            tuntas(&mut a);
            Kelas::SEMUA.map(|k| a.golongan.iter().filter(|g| **g == Some(k)).count() as f64 / a.b.isi.len() as f64)
        });
        assert!(n[0][2] > 0.05 && (0..3).all(|k| (n[0][k] - n[1][k]).abs() < 0.02), "{n:?}");
    }
    /// Hanya komposit, wireframe, dan parameter: blok, kriging, kalibrasi, dan simulasi dibuat aplikasi.
    #[test]
    fn kriging_dan_simulasi_tanpa_block_model() {
        let mut a = App::baru(false);
        a.buka_contoh();
        let luar = a.b.isi.len();
        a.par.simulasi.realisasi = 20;
        a.lepas_model();
        assert!(!a.siap());
        a.mulai_kriging(true, true);
        tuntas(&mut a);
        assert!(a.b.isi.len() == luar && a.hasil.is_some() && !a.basi && a.tab == Tab::Kalibrasi && !a.krig_lama() && a.krig_setel);
        a.par.simulasi.cara = nw_core::simulasi::CaraSim::Sgs;
        a.mulai_simulasi();
        tuntas(&mut a);
        assert!(a.pesan.as_ref().unwrap().1.contains("Sequential Gaussian") && a.sim.is_some());
        a.par.simulasi.cara = Default::default();
        // UC dan LUC: atribut blok, filter, CSV, dan warna; hilang bila data dihitung ulang
        a.mulai_luc();
        tuntas(&mut a);
        assert!(a.tab == Tab::Luc && a.luc.is_some(), "{:?}", a.pesan);
        a.warna = Warna::Luc;
        assert!((0..a.b.isi.len()).all(|n| a.nilai_blok(n).is_some() == a.b.isi[n].kadar.is_some()));
        a.warna = Warna::Kriging;
        let u = a.par.unsur.clone();
        assert!([format!("{u}_luc"), format!("{u}_panel")].iter().all(|n| a.daftar_atribut().contains(n)));
        let kepala = a.csv_blok().lines().next().unwrap().to_string();
        assert!(kepala.contains(&format!("{u}_LUC,{u}_PANEL").to_uppercase()), "{kepala}");
        let l = nw_core::lapor::luc(a.luc.as_ref().unwrap(), a.hasil.as_ref().unwrap(), &a.par);
        assert_eq!(l.lines().skip_while(|l| !l.starts_with("Nomor,")).skip(1).count(), a.luc.as_ref().unwrap().panel.len());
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
        a.mulai_kriging(false, true);
        assert!(a.kerja.is_some() && !a.krig_setel && a.b.isi.len() < luar);
        a.data_berubah();
        assert!(a.kerja.is_none());
    }
    /// Data bor dua unsur dengan density, wireframe balok, dan topografi terbuka: satu kali jalan untuk semua unsur.
    fn dua_unsur() -> App {
        let mut a = App::baru(false);
        let f = |n: &str, t: String| (n.to_string(), t.into_bytes());
        let (mut collar, mut assay, mut sg) = (String::from("Hole_ID,X,Y,Z\n"), String::from("Hole_ID,From,To,Au,Ag\n"), String::from("Hole_ID,From,To,Density\n"));
        for i in 0..25 {
            let (x, y) = ((i % 5) as f64 * 40.0, (i / 5) as f64 * 40.0);
            collar += &format!("L{i},{x},{y},100\n");
            for d in 0..30 {
                let v = 2.0 + (x * 0.05).sin() + (y * 0.04 + d as f64 * 0.3).cos() * 0.5 + (i * 7 + d * 13) as f64 % 5.0 * 0.1;
                assay += &format!("L{i},{d},{},{v},{}\n", d + 1, v * 12.0 + (d % 3) as f64);
            }
            sg += &format!("L{i},10,11,{}\n", 2.0 + x * 0.005);
        }
        let kotak = |n: &str, a: [f64; 3], b: [f64; 3], tutup: bool| {
            let mut s = String::new();
            (0..8).for_each(|i| s += &format!("v {} {} {}\n", if i & 1 == 1 { b[0] } else { a[0] }, if i & 2 == 2 { b[1] } else { a[1] }, if i & 4 == 4 { b[2] } else { a[2] }));
            let t = [[1, 3, 2], [2, 3, 4], [5, 6, 7], [6, 8, 7], [1, 2, 5], [2, 6, 5], [3, 7, 4], [4, 7, 8], [1, 5, 3], [3, 5, 7], [2, 4, 6], [4, 8, 6]];
            t.iter().take(if tutup { 12 } else { 2 }).for_each(|t| s += &format!("f {} {} {}\n", t[0], t[1], t[2]));
            f(n, s)
        };
        a.terima(vec![f("collar.csv", collar), f("assay.csv", assay), f("sg.csv", sg)]);
        assert_eq!(a.impor.iter().map(|i| i.bor.as_ref().unwrap().0).collect::<Vec<_>>(), [JenisBor::Collar, JenisBor::Assay, JenisBor::Density]);
        (0..3).for_each(|_| a.pakai_impor());
        a.terima(vec![kotak("ORE.obj", [-20.0, -20.0, 72.0], [181.0, 180.0, 98.0], true), kotak("Topo.obj", [-500.0, -500.0, 95.0], [500.0, 500.0, 95.0], false)]);
        assert!(a.topo.is_some() && a.mesh.len() == 1 && a.simpul == Simpul::Wireframe, "{:?}", a.pesan);
        a.opsi_kom.panjang = 2.0;
        a.buat_komposit();
        a
    }
    /// Filter hanya mengubah yang digambar, dan kelas kembali utuh lewat CSV dan `.mdl`.
    fn filter_dan_kelas_sebagai_atribut(a: &mut App) {
        use crate::saring::{Saring, Syarat};
        let semua = a.b.isi.len();
        let gambar = |a: &mut App| { a.susun_adegan(); (a.adegan.kotak.len(), a.saring.lolos) };
        assert_eq!(gambar(a), (semua, None));
        let n = |f: &dyn Fn(usize) -> bool| (0..semua).filter(|i| f(*i)).count();
        let ind = n(&|i| a.golongan[i] == Some(Kelas::Indicated));
        assert!(ind > 0 && ind < semua);
        a.saring.golongan = [false, true, false, false];
        assert_eq!(gambar(a), (ind, Some(ind)));
        // dua syarat sekaligus: Indicated dan kelas kadar tertinggi yang ada
        let atas = a.b.isi.iter().map(|b| kelas_ke(&a.kelas, b.kadar.unwrap())).max().unwrap();
        a.saring.kadar = std::array::from_fn(|k| k == atas);
        let dua = n(&|i| a.golongan[i] == Some(Kelas::Indicated) && kelas_ke(&a.kelas, a.b.isi[i].kadar.unwrap()) == atas);
        assert_eq!(gambar(a).0, dua);
        // rentang atribut angka unsur lain, lalu atribut teks
        let ag: Vec<f64> = a.lembar[0].nilai.iter().map(|n| n.0.unwrap()).collect();
        let batas = ag.iter().sum::<f64>() / semua as f64;
        a.saring = Saring { syarat: vec![Syarat { atribut: "Ag_est".into(), min: Some(batas), ..Default::default() }], ..Default::default() };
        let tinggi = n(&|i| ag[i] >= batas);
        assert!(gambar(a).0 == tinggi && tinggi > 0 && tinggi < semua);
        a.saring.syarat = vec![Syarat { atribut: "klasifikasi".into(), mati: ["Inferred".to_string(), "Measured".into()].into(), ..Default::default() }];
        assert_eq!(gambar(a).0, ind);
        // tiap atribut yang ditawarkan punya isi; yang tidak dikenal tidak menyaring
        for t in a.daftar_atribut() {
            a.saring.syarat = vec![Syarat { atribut: t.clone(), ..Default::default() }];
            assert_eq!(gambar(a).0, if t.ends_with("spasi") { a.adegan.kotak.len() } else { semua }, "{t}");
        }
        a.saring.syarat = vec![Syarat { atribut: "tidak_ada".into(), min: Some(1e9), ..Default::default() }];
        assert_eq!(gambar(a).0, semua);
        // ekspor tidak ikut tersaring
        a.saring = Saring { golongan: [false; 4], ..Default::default() };
        assert_eq!((gambar(a).0, a.csv_blok().lines().count()), (0, semua + 1));
        a.saring = Saring::default();
        let kelas = |a: &App| { let mut l: Vec<_> = a.b.isi.iter().zip(&a.golongan).map(|(b, g)| (b.p.map(|v| (v * 1000.0).round() as i64), *g)).collect(); l.sort(); l };
        for (nama, isi) in [("bm.csv", a.csv_blok().into_bytes()), ("bm.mdl", a.mdl_blok("bm").unwrap())] {
            let mut b = App::baru(false);
            b.terima(vec![(nama.into(), isi)]);
            b.pakai_impor();
            assert!(b.impor.is_empty() && b.golongan.iter().any(|g| *g == Some(Kelas::Indicated)), "{nama}: {:?}", b.pesan);
            assert!(kelas(&b) == kelas(a), "{nama}");
            assert_eq!(b.daftar_atribut().iter().filter(|n| *n == "klasifikasi").count(), 1);
            b.saring.golongan = [false, true, false, false];
            assert_eq!(gambar(&mut b).0, ind, "{nama}");
        }
    }
    #[test]
    fn dua_unsur_sekali_jalan() {
        let mut a = dua_unsur();
        // statistik: 25 lubang x 30 m assay; komposit 2 m di dalam wireframe
        assert!(a.ada_statistik());
        let s = a.csv_statistik();
        assert!(s.contains("SEMUA,Au,g/t,750,750,") && s.contains("SEMUA,Ag,g/t,750,750,") && s.contains("\nORE,Au,") && s.contains("\nDi luar domain,Au,"), "{s}");
        assert_eq!(s.lines().count(), 7);
        assert_eq!((a.daftar_unsur(), a.density.len()), (vec!["Au".to_string(), "Ag".into()], 25), "{:?}", a.pesan);
        // semua kolom terisi sendiri: spasi 40 m jadi blok 5 m, sub-blok separuhnya, AOI sebaran bor
        assert_eq!((a.par.blok(), a.par.smu, a.par.sub, a.aoi()), ([5.0; 3], [5.0; 3], 1, Some([-50.0, 210.0, -50.0, 210.0, 53.0, 110.0])));
        let vario = |s: f64| nw_core::vario::Variogram { nugget: 0.1 * s, struktur: vec![nw_core::vario::Struktur { jenis: nw_core::vario::Jenis::Spherical, sill: 0.9 * s, range: [100.0, 100.0, 20.0] }], ..Default::default() };
        a.par.domain.get_mut("ORE").unwrap().vario = vario(0.6);
        assert_eq!(a.unsur_belum(), ["Ag"]);
        // Ag belum punya variogram: dilewati, dan aplikasi mengatakannya
        a.mulai_kriging(false, true);
        tuntas(&mut a);
        assert!(a.pesan.as_ref().unwrap().1.contains("Ag dilewati") && a.lembar[0].nilai.iter().all(|n| n.0.is_none()), "{:?}", a.pesan);
        let au: Vec<Option<f64>> = a.b.isi.iter().map(|b| b.kadar).collect();
        a.ganti_unsur("Ag");
        assert!(a.par.unsur == "Ag" && a.hasil.is_none() && a.b.isi.iter().all(|b| b.kadar.is_none()) && a.k.isi.iter().all(|k| k.kadar > 3.0));
        a.par.domain.get_mut("ORE").unwrap().vario = vario(80.0);
        a.ganti_unsur("Au");
        assert_eq!(a.b.isi.iter().map(|b| b.kadar).collect::<Vec<_>>(), au);
        assert!(a.unsur_belum().is_empty());
        a.mulai_kriging(true, true);
        tuntas(&mut a);
        assert!(a.par.unsur == "Au" && a.antrean.is_none() && a.par.unsur_kelas == "Au" && !a.krig_lama());
        assert!(a.lembar[0].hasil.is_some() && !a.lembar[0].basi && a.lembar[0].nilai.iter().filter(|n| n.0.is_some()).count() == a.b.isi.len());
        // kriging Au sendirian = Au di dalam antrean, dan Ag tidak ikut hilang
        let kini: Vec<Option<f64>> = a.b.isi.iter().map(|b| b.kadar).collect();
        let ag: Vec<_> = a.lembar[0].nilai.clone();
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        assert!(a.b.isi.iter().map(|b| b.kadar).eq(kini) && a.lembar[0].nilai == ag);
        // sub-blok mengikuti batas: sisi timur 181 m dibulatkan ke 2,5 m, topografi 95 m
        assert!(a.b.isi.iter().any(|b| b.uk == [2.5; 3]) && a.b.isi.iter().all(|b| b.p[2] < 95.0));
        assert!(a.teks_terpotong().unwrap().contains("di atas topografi") && a.pesan.as_ref().unwrap().1.contains("di atas topografi"));
        // density naik ke timur menurut pengukuran, dan dipakai semua unsur
        let d = |x: f64| { let l: Vec<f64> = a.b.isi.iter().filter(|b| (b.p[0] - x).abs() < 10.0).map(|b| b.density.unwrap()).collect(); l.iter().sum::<f64>() / l.len() as f64 };
        assert!((d(0.0) - 2.0).abs() < 0.2 && (d(160.0) - 2.8).abs() < 0.2, "{} {}", d(0.0), d(160.0));
        // Setel otomatis memangkas komposit sampai di bawah syarat kelas: aplikasi mengatakannya
        assert!(a.golongan.iter().all(|g| *g == Some(Kelas::Inferred)) && a.kelas_mentok().unwrap().1 == 4);
        a.par.domain.get_mut("ORE").unwrap().pas = nw_core::kriging::pas_bawaan();
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        assert!(a.kelas_mentok().is_none());
        let n = |a: &App, k| a.golongan.iter().filter(|g| **g == Some(k)).count();
        assert_eq!(a.golongan.iter().filter(|g| g.is_none()).count(), 0);
        let dulu = n(&a, Kelas::Inferred);
        filter_dan_kelas_sebagai_atribut(&mut a);
        a.par.ambang.indicated.sor = 5.0;
        a.par.ambang.measured.sor = 5.0;
        a.isi_kelas();
        assert!(n(&a, Kelas::Inferred) == a.b.isi.len() && dulu < a.b.isi.len());
        // ekspor memuat kedua unsur
        let csv = a.csv_blok();
        let judul = csv.lines().next().unwrap();
        for k in ["AU_EST", "AG_EST", "AU_SOR", "AG_NN", "DENSITY", "KLASIFIKASI", "AG_PASS"] {
            assert!(judul.split(',').any(|j| j == k), "{k}: {judul}");
        }
        assert!(a.mdl_blok("uji").unwrap().len() > 10_000 && a.csv_sumber_daya().contains("Inferred") && a.csv_validasi().unwrap().contains("SWATH"));
        let t = a.tonase_kelas(0.0);
        let ton: f64 = a.b.isi.iter().zip(a.rapat()).map(|(b, d)| b.uk.iter().product::<f64>() * d).sum();
        assert!(t.len() == 1 && (t[0].2 / ton - 1.0).abs() < 1e-9 && t[0].3.len() == 2);
        // validasi silang per unsur, tidak terbawa ke unsur lain
        a.mulai_silang(Sembunyi::Lubang);
        tuntas(&mut a);
        assert!(a.tab == Tab::Validasi && a.val == 2 && a.silang.is_some());
        a.ganti_unsur("Ag");
        assert!(a.silang.is_none());
        // berkas parameter sebelum 0.11.0 tidak menyebut versinya: pengguna diberi tahu angkanya bisa bergeser
        let mut lama = serde_json::to_value(&a.par).unwrap();
        lama.as_object_mut().unwrap().remove("versi").unwrap();
        a.terima(vec![("lama.nwolf.json".into(), serde_json::to_vec(&lama).unwrap())]);
        assert!(a.par_lama);
        // parameter dua unsur bolak-balik lewat berkas; unsur yang dikerjakan mengikuti berkas
        let (s, p) = (serde_json::to_vec(&a.par).unwrap(), a.par.clone());
        a.ganti_unsur("Au");
        a.terima(vec![("x.nwolf.json".into(), s)]);
        assert!(!a.par_lama && a.par == p && a.k.isi.iter().all(|k| k.kadar > 3.0) && a.lembar.len() == 1 && a.lembar[0].unsur == "Au");
    }
    /// Model miring dari berkas fiktif: dibuka, diestimasi ulang, dan digambar searah sumbunya.
    #[test]
    fn model_miring_diestimasi_ulang() {
        use nw_core::bm::Bm;
        let u = include_bytes!("../../nw-core/tests/data/rotasi_fiktif.mdl").to_vec();
        let m = Bm::baca(u.clone(), "x").unwrap();
        let mut a = App::baru(false);
        let k: String = m.sel.iter().enumerate().map(|(i, s)| { let p = m.blok(*s).p; format!("L{i},{},{},{},{}\n", p[0], p[1], p[2], 2.0 + (i % 5) as f64 * 0.1) }).collect();
        a.terima(vec![("k.csv".into(), format!("Hole_ID,X,Y,Z,Au\n{k}").into_bytes()), ("miring.mdl".into(), u)]);
        a.pakai_impor();
        a.pakai_impor();
        assert!(a.par.putar.is_some() && a.par.blok() == [100.0, 100.0, 8.0] && a.tanda.nama == ["Semua"], "{:?}", a.pesan);
        a.par.domain.get_mut("Semua").unwrap().vario = nw_core::vario::Variogram { nugget: 0.1, struktur: vec![nw_core::vario::Struktur { jenis: nw_core::vario::Jenis::Spherical, sill: 0.9, range: [300.0; 3] }], ..Default::default() };
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        assert!(a.b.isi.iter().all(|b| (1.9..2.5).contains(&b.kadar.unwrap())));
        a.susun_adegan();
        assert!(a.adegan.putar == m.kisi.putar && a.adegan.kotak.len() == 76);
        let o = Bm::baca(a.mdl_blok("baru").unwrap(), "y").unwrap();
        assert!(o.sel == m.sel && o.kisi == m.kisi && o.angka(o.cari("au").unwrap()).iter().zip(&a.b.isi).all(|(v, b)| Some(*v) == b.kadar) && o.teks(o.cari("batuan").unwrap()) == m.teks(m.cari("batuan").unwrap()));
        a.lepas_model();
        assert!(a.par.putar.is_none() && a.b.isi.is_empty());
    }
    /// Model bulan lalu (Au saja) ditulis Wolf, dibuka lagi, lalu diperbarui di dalam boundary dan diisi unsur baru.
    #[test]
    fn pembaruan_bulanan() {
        let vario = |s: f64| nw_core::vario::Variogram { nugget: 0.1 * s, struktur: vec![nw_core::vario::Struktur { jenis: nw_core::vario::Jenis::Spherical, sill: 0.9 * s, range: [100.0, 100.0, 20.0] }], ..Default::default() };
        let mut a = dua_unsur();
        // bulan lalu wireframe-nya hanya sampai x = 100
        let penuh = a.mesh[0].clone();
        a.mesh[0].v.iter_mut().for_each(|v| v[0] = v[0].min(100.0));
        a.padat[0] = Padat::baru(&a.mesh[0]);
        a.data_berubah();
        a.par.domain.get_mut("ORE").unwrap().vario = vario(0.6);
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        let (lama, par) = (a.mdl_blok("juni").unwrap(), serde_json::to_vec(&a.par).unwrap());

        // bulan ini: kadar bor naik di semua tempat, wireframe lebih luas, boundary hanya y < 80
        let mut a = dua_unsur();
        a.k.isi.iter_mut().for_each(|k| k.kadar *= 1.5);
        a.terima(vec![("juni.mdl".into(), lama.clone())]);
        let i = &a.impor[0];
        assert!(i.mdl.is_some() && i.tabel.kolom[i.peta.kadar.unwrap()] == "au_est" && i.peta.lain.is_empty(), "{:?} {:?}", i.tabel.kolom, i.peta);
        a.pakai_impor();
        assert!(a.impor.is_empty() && a.memperbarui() && a.par.blok() == [5.0; 3], "{:?}", a.pesan);
        a.terima(vec![("juni.nwolf.json".into(), par)]);
        assert!(a.memperbarui() && a.par.cara == Cara::Ulang && a.par.beda(a.par_acuan.as_ref().unwrap()).is_empty());
        let n = a.b.isi.len();
        let au: Vec<Option<f64>> = a.b.isi.iter().map(|b| b.kadar).collect();
        assert!(a.mesh[0].v == penuh.v && au.iter().all(|k| k.is_some()) && a.golongan.iter().all(|g| g.is_some()) && !a.ada_banding());
        a.par.lingkup = Lingkup::Boundary;
        a.mulai_kriging(false, false);
        assert!(a.kerja.is_none() && a.pesan.as_ref().unwrap().1.contains("Belum ada boundary"));
        a.par.poligon = vec![vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 80.0], [-300.0, 80.0]]];
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        let baru = a.b.isi.len() - n;
        assert!(baru > 0 && a.buka.as_ref().unwrap().tambahan() == baru && a.buka.as_ref().unwrap().jangkau > 0, "{:?}", a.pesan);
        for (i, b) in a.b.isi.iter().enumerate() {
            // boundary dinilai di pusat blok induk 5 m; blok baru hanya di dalam boundary dan di luar model lama
            let dalam = b.p[1] < 80.0;
            assert!(i < n || (dalam && b.p[0] > 100.0 && b.kadar.is_some()));
            if i < n {
                assert_eq!(b.kadar == au[i], !dalam, "{:?}", b.p);
            }
        }
        // sub-blok baru menyambung model lama tanpa celah maupun tumpang tindih
        let v = |x: &dyn Fn(&Blok) -> bool| a.b.isi.iter().filter(|b| x(b)).map(|b| b.uk.iter().product::<f64>()).sum::<f64>();
        assert_eq!(v(&|b| b.p[1] < 80.0), 200.0 * 100.0 * 22.5);
        assert!(a.krig_lama() == false && a.ada_banding());
        // kriging diulang: blok tambahannya sama, bukan digandakan
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        assert_eq!(a.b.isi.len(), n + baru);

        // `.mdl` baru: di luar boundary sama persis di semua atribut lama
        use nw_core::bm::Bm;
        let (x, y) = (Bm::baca(lama.clone(), "x").unwrap(), Bm::baca(a.mdl_blok("juli").unwrap(), "y").unwrap());
        let kunci = |m: &Bm| -> HashMap<[u64; 3], usize> { m.sel.iter().enumerate().map(|(i, s)| (m.blok(*s).p.map(|v| (v * 100.0).round().to_bits()), i)).collect() };
        let (kx, ky) = (kunci(&x), kunci(&y));
        assert_eq!((kx.len(), ky.len()), (n, n + baru));
        let tgl = y.teks(y.cari("tgl_estimasi").unwrap());
        let no = y.angka(y.cari("no_estimasi").unwrap());
        for (j, atr) in x.atr.iter().enumerate() {
            let (p, q) = (x.teks(j), y.teks(y.cari(&atr.nama).unwrap()));
            for (k, i) in &kx {
                let luar = x.blok(x.sel[*i]).p[1] > 80.0;
                assert!(!luar || (p[*i] == q[ky[k]] && tgl[ky[k]].is_empty() && no[ky[k]] == -99.0), "{}", atr.nama);
                assert!(luar || (tgl[ky[k]].len() == 10 && no[ky[k]] == 1.0));
            }
        }
        // CSV: mutu kriging blok di luar boundary ikut nilai lama, di dalamnya nilai baru
        let t = a.csv_blok();
        let kol: Vec<usize> = ["Y", "AU_NSAMP", "AU_KV"].iter().map(|n| t.lines().next().unwrap().split(',').position(|k| k == *n).unwrap()).collect();
        let (ns, kv) = (x.angka(x.cari("au_nsamp").unwrap()), x.angka(x.cari("au_kv").unwrap()));
        for (i, l) in t.lines().skip(1).enumerate() {
            let l: Vec<f64> = kol.iter().map(|k| l.split(',').nth(*k).unwrap().parse().unwrap_or(f64::NAN)).collect();
            assert!(l[1] > 0.0 && l[2].is_finite() && (l[0] < 80.0 || (l[1] == ns[i] && l[2] == kv[i])), "{i}: {l:?}");
        }
        let csv = a.csv_banding();
        assert!(csv.contains("Di dalam boundary: estimasi ulang") && csv.contains("VOLUME SEMUA BLOK") && csv.contains("berubah,tidak"), "{csv}");
        let r = a.banding(0.0);
        assert!(r[0].nama == "Total" && r[0].titik[1].ton > r[0].titik[0].ton && r[0].titik[1].kadar() > r[0].titik[0].kadar());

        // variogram berubah: diberitahukan
        a.par.domain.get_mut("ORE").unwrap().vario = vario(0.7);
        assert_eq!(a.par.beda(a.par_acuan.as_ref().unwrap()), ["ORE"]);

        // unsur baru hanya mengisi yang kosong; Au, density, dan kelas blok lama tidak berubah
        let mut a = dua_unsur();
        a.terima(vec![("juni.mdl".into(), lama)]);
        a.pakai_impor();
        a.par.dari_wireframe = false;
        a.data_berubah();
        a.ganti_unsur("Ag");
        a.par.domain.get_mut("ORE").unwrap().vario = vario(80.0);
        a.k.isi.iter_mut().for_each(|k| k.domain = "ORE".into());
        a.data_berubah();
        a.par.lingkup = Lingkup::Kosong;
        a.mulai_kriging(false, false);
        tuntas(&mut a);
        assert!(a.b.isi.iter().all(|b| b.kadar.is_some()), "{:?}", a.pesan);
        let z = Bm::baca(a.mdl_blok("ag").unwrap(), "z").unwrap();
        assert!(z.sel == x.sel && z.angka(z.cari("ag_est").unwrap()).iter().all(|v| *v > 0.0));
        for (j, atr) in x.atr.iter().enumerate() {
            assert!(x.teks(j) == z.teks(z.cari(&atr.nama).unwrap()), "{}", atr.nama);
        }
        a.mulai_kriging(false, false);
        assert!(a.kerja.is_none() && a.pesan.as_ref().unwrap().1.contains("tidak ada blok kosong"));
        // mulai dari nol melepas model yang dibuka
        (a.par.lingkup, a.par.cara, a.par.dari_wireframe) = (Lingkup::Aoi, Cara::Nol, true);
        a.data_berubah();
        a.mulai_kriging(false, false);
        assert!(a.buka.is_none() && a.b_buatan && a.b.isi.len() > n);
    }
    #[test]
    fn aoi_dari_garis_dan_kerangka() {
        let mut a = dua_unsur();
        a.buat_kerangka().unwrap();
        let v = crate::estimasi::volume(&a.b.isi);
        // setengah barat lewat poligon .str
        a.terima(vec![("batas.str".into(), b"batas,30-Dec-26,0,\n0,0,0,0,\n1,-300,-300,0,\n1,300,-300,0,\n1,300,80,0,\n1,-300,80,0,\n1,-300,-300,0,\n0,0,0,0,\n0,0,0,0,END\n".to_vec())]);
        assert!(a.par.poligon.len() == 1 && a.tab == Tab::Aoi && a.pesan.as_ref().unwrap().0, "{:?}", a.pesan);
        assert_eq!(a.par.poligon[0][2], [80.0, 300.0]);
        a.buat_kerangka().unwrap();
        assert!((crate::estimasi::volume(&a.b.isi) / v - 100.0 / 201.0).abs() < 0.01 && a.b.isi.iter().all(|b| b.p[0] < 80.0));
        assert!(a.teks_terpotong().unwrap().contains("di luar AOI"));
        // batas Z: bor, poligon, lalu angka sendiri
        let bor = a.aoi().unwrap();
        assert!(a.par.z.poligon.is_none() && a.pesan.as_ref().unwrap().1.contains("tanpa elevasi"));
        a.par.z.sumber = Some(SumberZ::Poligon);
        // poligon datar: pesan tidak mengaku memakainya
        a.terima(vec![("datar.str".into(), b"batas,30-Dec-26,0,\n0,0,0,0,\n1,-300,-300,80,\n1,300,-300,80,\n1,300,80,80,\n1,-300,80,80,\n1,-300,-300,80,\n0,0,0,0,\n0,0,0,0,END\n".to_vec())]);
        assert!(a.pesan.as_ref().unwrap().1.contains("Tebalnya nol") && a.par.rl_poligon().is_none(), "{:?}", a.pesan);
        assert_eq!(a.aoi().unwrap(), bor);
        a.terima(vec![("batas.str".into(), b"batas,30-Dec-26,0,\n0,0,0,0,\n1,-300,-300,80,\n1,300,-300,85,\n1,300,80,90,\n1,-300,80,80,\n1,-300,-300,80,\n0,0,0,0,\n0,0,0,0,END\n".to_vec())]);
        assert!(a.pesan.as_ref().unwrap().1.contains("RL 80,0 sampai 90,0 m, dipakai"), "{:?}", a.pesan);
        assert_eq!(a.aoi().unwrap(), [bor[0], bor[1], bor[2], bor[3], 80.0, 90.0]);
        a.par.z.tambah = [5.0, 0.0];
        a.buat_kerangka().unwrap();
        let z = |a: &App| a.b.isi.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |z, b| [z[0].min(b.p[2] - b.uk[2] / 2.0), z[1].max(b.p[2] + b.uk[2] / 2.0)]);
        assert_eq!(z(&a), [75.0, 90.0]);
        // poligon datar tanpa tambahan tidak menjadi AOI setebal nol
        (a.par.z.poligon, a.par.z.tambah) = (Some([80.0; 2]), [0.0; 2]);
        assert_eq!(a.aoi().unwrap(), bor);
        // berkas lama: kotak yang diketik tetap menang; tanpa kotak, sebaran bor
        a.par.z = Default::default();
        a.par.aoi = Some([-50.0, 210.0, -50.0, 210.0, 60.0, 75.0]);
        assert_eq!((a.par.sumber_z(), a.aoi()), (SumberZ::Set, a.par.aoi));
        // kotak samping diketik, Z tetap mengikuti bor
        a.par.z.sumber = Some(SumberZ::Bor);
        assert_eq!(a.aoi().unwrap(), [-50.0, 210.0, -50.0, 210.0, bor[4], bor[5]]);
        (a.par.z, a.par.aoi) = Default::default();
        // ukuran blok diubah: SMU ikut selama belum dibedakan
        a.setel_blok([10.0, 10.0, 5.0]);
        assert_eq!(a.par.smu, [10.0, 10.0, 5.0]);
        a.par.smu = [5.0; 3];
        a.setel_blok([4.0; 3]);
        assert_eq!((a.par.smu, a.par.blok()), ([5.0; 3], [4.0; 3]));
        a.lepas_topo();
        a.data_berubah();
        assert!(a.mesh.len() == 2 && a.topo.is_none());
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
        // cara estimasi mengikuti model yang terbuka, bukan berkas parameternya
        let p = Par { cara: Cara::Nol, ..a.par.clone() };
        a.lepas_model();
        a.par = Par::default();
        a.terima(vec![("x.nwolf.json".into(), s)]);
        assert_eq!(a.par, p);
        a.terima(vec![("rusak.json".into(), b"{}".to_vec())]);
        assert!(a.pesan.as_ref().is_some_and(|p| !p.0) && a.par == p);
    }
}
