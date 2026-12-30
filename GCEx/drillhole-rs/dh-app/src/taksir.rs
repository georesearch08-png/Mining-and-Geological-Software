//! Keadaan Geostatistik, Model Estimation, dan Studio Estimasi: hitungan di latar, hasil yang tersimpan di proyek, dan yang digambar.
use crate::blok::Blok;
use crate::pemodelan::MintaModel;
use crate::{Kerja, Tab, tema};
use dh_core::bor::Bor;
use dh_core::domain::{Domain, Gm};
use dh_core::ekspor;
use dh_core::estimasi::{self, Aoi, Bahan, HasilUji, HitungAoi, Keadaan, Opsi, Salin, Terpasang, Toko, Validasi};
use dh_core::geostat::{self, Analisis, Atur, Isi, Langkah, Saran, Saring, Tersimpan, UsulIrisan};
use dh_core::krige::{self, AturKna, AturUji, Kna, Maju, PASS_BAWAAN, Uji};
use dh_core::kelas::{self, Ambang};
use dh_core::model::Model;
use dh_core::sayatan::Bidang;
use dh_core::solid::{Solid, Topo};
use dh_core::waktu;
use eframe::egui;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// Tahap Studio Estimasi dan panel kanannya, urut seperti di HTML.
pub const TAHAP: [(&str, &str); 8] = [("Data", "db"), ("Domain", "dom"), ("Komposit & top-cut", "gs"), ("Variogram", "gs"), ("Parameter", "me"), ("Jalankan", "me"), ("Validasi", "me"), ("Laporan", "me")];
pub const KOMPOSIT: usize = 2;
pub const VARIOGRAM: usize = 3;
pub const PARAMETER: usize = 4;
pub const JALANKAN: usize = 5;
pub const VALIDASI: usize = 6;
pub const LAPORAN: usize = 7;

enum Kabar {
    Analisis(Option<Box<(Analisis, UsulIrisan)>>),
    Terbaik(Option<(Atur, [u8; 2])>),
    Uji(Result<Option<Box<Uji>>, String>),
    Kna(Result<Box<Kna>, String>),
    #[allow(clippy::type_complexity)]
    Run(Result<Option<(Box<Toko>, Vec<(String, String)>)>, String>),
    /// domain, hasil satu skenario
    Skenario(String, Result<Option<HasilUji>, String>),
    SkenarioSelesai,
    Aoi(Result<Box<(Model, HitungAoi)>, String>),
    HitungAoi(Result<HitungAoi, String>),
    Status(Vec<(String, Result<Keadaan, String>)>, HashMap<String, Validasi>),
}
#[derive(Clone, PartialEq)]
pub enum Dialog {
    /// domain sumber dan bagian yang disalin
    Salin(Option<String>, Salin),
    /// nama skenario baru
    Skenario(String),
}
/// Hitungan yang diulang sendiri begitu masukannya berganti dan sudah diam sebentar.
#[derive(Default)]
struct Otomatis {
    /// masukan yang terakhir terlihat, dan yang sudah dihitung
    lihat: u64,
    jadi: Option<u64>,
    tunda: Option<Instant>,
    sibuk: bool,
}
impl Otomatis {
    /// `true` = hitung sekarang.
    fn perlu(&mut self, k: u64) -> bool {
        if self.lihat != k {
            (self.lihat, self.tunda) = (k, Some(Instant::now() + Duration::from_millis(if self.jadi.is_none() { 0 } else { 250 })));
        }
        if self.jadi == Some(k) {
            self.tunda = None;
        }
        let mulai = !self.sibuk && self.jadi != Some(k) && self.tunda.is_some_and(|t| t <= Instant::now());
        if mulai {
            (self.jadi, self.sibuk, self.tunda) = (Some(k), true, None);
        }
        mulai
    }
    fn jalan(&self) -> bool {
        self.sibuk || self.tunda.is_some()
    }
}
pub struct Taksir {
    // Geostatistik
    pub atur: Atur,
    pub dalam_domain: bool,
    pub a: Option<Arc<Analisis>>,
    pub irisan: UsulIrisan,
    pub langkah: Vec<Langkah>,
    /// kerapian sebelum dan sesudah pencarian terbaik
    pub terbaik: Option<[u8; 2]>,
    pub tersimpan: Vec<Tersimpan>,
    pub atur_uji: AturUji,
    pub uji: Option<Arc<Uji>>,
    /// blok uji estimasi, digambar menggantikan block model selama `lihat_uji`
    pub blok_uji: Option<Blok>,
    pub lihat_uji: bool,
    pub atur_kna: AturKna,
    pub kna: Option<Kna>,
    pub galat_gs: Option<String>,
    // Model Estimation
    pub dasar: Option<Arc<Model>>,
    pub toko: Option<Arc<Toko>>,
    pub pas: Option<Arc<Terpasang>>,
    pub urung: Option<Option<Arc<Toko>>>,
    /// ambang klasifikasi yang terpasang di block model
    pub kelas: Option<Ambang>,
    pub opsi: Opsi,
    /// domain yang tidak ikut run
    pub lewat: HashSet<String>,
    pub status: Vec<(String, Result<Keadaan, String>)>,
    pub validasi: HashMap<String, Validasi>,
    /// perlu perhatian, teks
    pub pesan: Option<(bool, String)>,
    pub aoi: Option<Aoi>,
    pub hitung_aoi: Option<Result<HitungAoi, String>>,
    // Studio
    pub tahap: usize,
    pub tabel: bool,
    pub dialog: Option<Dialog>,
    /// pekerjaan panjang yang sedang berjalan; hanya satu
    pub berat: Option<(&'static str, Arc<Maju>)>,
    nama_dom: Vec<String>,
    oto: [Otomatis; 3],
    tx: Sender<Kabar>,
    rx: Receiver<Kabar>,
}
impl Taksir {
    pub fn baru(b: &Bor, dasar: Option<Arc<Model>>, toko: Option<Toko>, kelas: Option<Ambang>) -> Taksir {
        let (tx, rx) = channel();
        Taksir {
            atur: Atur { unsur: b.unsur_awal(), ..Default::default() },
            dalam_domain: true,
            a: None,
            irisan: Default::default(),
            langkah: vec![],
            terbaik: None,
            tersimpan: vec![],
            atur_uji: AturUji { bs: [10.0, 10.0, 5.0], nd: [3, 3, 2], pass: PASS_BAWAAN.to_vec(), slab: false, topo: false },
            uji: None,
            blok_uji: None,
            lihat_uji: false,
            atur_kna: Default::default(),
            kna: None,
            galat_gs: None,
            dasar,
            toko: toko.map(Arc::new),
            pas: None,
            urung: None,
            kelas,
            opsi: Default::default(),
            lewat: HashSet::new(),
            status: vec![],
            validasi: HashMap::new(),
            pesan: None,
            aoi: None,
            hitung_aoi: None,
            tahap: 0,
            tabel: true,
            dialog: None,
            berat: None,
            nama_dom: vec![],
            oto: Default::default(),
            tx,
            rx,
        }
    }
    pub fn sibuk_analisis(&self) -> bool {
        self.oto[0].jalan()
    }
    pub fn sibuk(&self) -> bool {
        self.berat.is_some() || self.oto.iter().any(Otomatis::jalan)
    }
    pub fn batal(&self) {
        if let Some((_, m)) = &self.berat {
            m.batal.store(true, Relaxed);
        }
    }
    pub fn isi(&self) -> Option<&Isi> {
        self.a.as_ref()?.isi.as_ref()
    }
    /// Range minor dari sayatan tegak lurus, bila sudah tersimpan.
    pub fn minor_gabungan(&self) -> Option<f64> {
        geostat::gabung(&self.tersimpan)?.1.map(|x| x.1)
    }
    fn segarkan_langkah(&mut self, ada_domain: bool) {
        self.langkah = self.a.as_ref().map_or(vec![], |a| geostat::panduan(a, &self.irisan, ada_domain));
    }
}
fn sidik(f: impl FnOnce(&mut DefaultHasher)) -> u64 {
    let mut h = DefaultHasher::new();
    f(&mut h);
    h.finish()
}
/// Galat di dalam hitungan menjadi pesan, bukan menghentikan aplikasi.
fn aman<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(Err("Tidak bisa dihitung karena galat di aplikasi.".into()))
}
fn model_uji(u: &Uji, off: [f64; 2]) -> Model {
    let mut m = Model { nama: format!("Uji estimasi {}", u.el), n: u.p.len(), ..Default::default() };
    let f = |f: &dyn Fn(usize) -> f64| (0..u.p.len()).map(|i| f(i) as f32).collect::<Vec<f32>>();
    m.x = u.p.iter().map(|p| p[0] + off[0]).collect();
    m.y = u.p.iter().map(|p| p[1] + off[1]).collect();
    m.z = u.p.iter().map(|p| p[2]).collect();
    [m.sx, m.sy, m.sz] = u.atur.bs.map(|s| vec![s as f32; m.n]);
    m.num.insert(format!("{}_uji", u.el.to_lowercase()), f(&|i| u.h[i].est));
    m.num.insert("pass".into(), f(&|i| u.pass[i] as f64));
    m.num.insert("sor".into(), f(&|i| u.h[i].sor));
    m.num.insert("ke".into(), f(&|i| u.h[i].ke));
    m.num.insert("kv".into(), f(&|i| u.h[i].kv));
    m.num.insert("nsamp".into(), f(&|i| u.ns[i] as f64));
    m.ukuran = format!("{} m", dh_core::model::ukuran_teks(u.atur.bs[0], u.atur.bs[1], u.atur.bs[2]));
    m.hitung_batas();
    m
}

impl Kerja {
    /// Domain aktif; cabang diwakili induknya, karena parameter estimasi milik domain mandiri.
    pub fn domain_utama(&self) -> Option<&Domain> {
        let g = &self.model.gm;
        let d = g.cari(g.aktif.as_ref()?)?;
        Some(g.induk(d).unwrap_or(d))
    }
    pub fn solid_jadi(&self) -> HashMap<String, Arc<Solid>> {
        self.model.jadi().map(|(d, s)| (d.id.clone(), s.clone())).collect()
    }
    pub fn siap(&self, d: &Domain) -> bool {
        let m = &self.model;
        self.taksir.dasar.is_some() && m.gm.induk(d).is_none() && estimasi::Par::domain(d).is_some() && m.solid.get(&d.id).is_some_and(|s| s.1.is_ok())
    }
    /// Domain yang ikut run berikutnya.
    pub fn ikut(&self) -> Vec<String> {
        estimasi::mandiri(&self.model.gm).filter(|d| self.siap(d) && !self.taksir.lewat.contains(&d.id)).map(|d| d.id.clone()).collect()
    }
    /// Block model yang digambar: hasil uji estimasi selama ditampilkan, selain itu block model proyek.
    pub fn bm_lihat(&self) -> Option<&Blok> {
        self.taksir.blok_uji.as_ref().filter(|_| self.taksir.lihat_uji).or(self.bm.as_ref())
    }
    pub fn bm_lihat_mut(&mut self) -> Option<&mut Blok> {
        if self.taksir.lihat_uji && self.taksir.blok_uji.is_some() { self.taksir.blok_uji.as_mut() } else { self.bm.as_mut() }
    }
    /// Sumber sampel Geostatistik: domain aktif bila dibatasi.
    pub fn domain_gs(&self) -> Option<&Domain> {
        self.domain_utama().filter(|_| self.taksir.dalam_domain)
    }
    fn lihat_gs(&self) -> bool {
        self.pilih == "gs" || self.tab == Tab::Geostat || (self.tab == Tab::Studio && [KOMPOSIT, VARIOGRAM].contains(&self.taksir.tahap))
    }
    fn lihat_me(&self) -> bool {
        self.pilih == "me" || self.tab == Tab::Studio
    }

    /// Block model dasar berganti: hasil estimasi yang tersimpan dipasang lagi di atasnya.
    pub fn pasang_dasar(&mut self, m: Model, berkas: Option<std::path::PathBuf>) {
        let w = Arc::make_mut(&mut self.proyek.work);
        dh_core::blok::pasang(w, Some(&m));
        self.taksir.dasar = Some(Arc::new(m));
        self.taksir.kelas = None;
        self.bm = None;
        self.pasang_hasil(berkas);
        self.bm_diganti = true;
        self.ubah += 1;
    }
    /// Susun block model yang tampil: dasar ditambah hasil estimasi.
    pub fn pasang_hasil(&mut self, berkas: Option<std::path::PathBuf>) {
        let t = &mut self.taksir;
        let Some(mut dasar) = t.dasar.clone() else { return };
        let mut pas = t.toko.as_ref().map(|s| estimasi::pasang(&dasar, s, &self.model.gm));
        if let Some(a) = &t.kelas {
            kelas::pasang(Arc::make_mut(pas.as_mut().map_or(&mut dasar, |p| &mut p.m)), a);
        }
        t.pas = pas.map(Arc::new);
        t.nama_dom = self.model.gm.dom.iter().map(|d| d.nama.clone()).collect();
        let m = t.pas.as_ref().map_or(dasar, |p| p.m.clone());
        match &mut self.bm {
            Some(b) => {
                b.m = m;
                if !b.m.atribut().any(|a| *a == b.atribut) {
                    b.atribut = b.m.atribut().next().cloned().unwrap_or_default();
                    b.mulai_bawaan(&self.kelas);
                }
            }
            None => self.bm = Some(Blok::dari(m, self.bor.unsur.get(self.unsur).map_or("", |u| u), &self.kelas, berkas)),
        }
    }
    /// Klasifikasi Measured, Indicated, Inferred dari hasil estimasi; ambangnya ikut block model di proyek.
    pub fn pasang_kelas(&mut self, a: Ambang) {
        self.taksir.kelas = Some(a);
        a.ke_work(Arc::make_mut(&mut self.proyek.work));
        self.pasang_hasil(None);
        self.ubah += 1;
    }
    /// Block model yang tampil sebagai berkas `.mdl` Surpac.
    pub fn berkas_mdl(&self) -> Result<dh_core::mdl_tulis::Mdl, String> {
        let m = &self.bm.as_ref().ok_or("Belum ada block model.")?.m;
        dh_core::mdl_tulis::tulis(m, self.taksir.dasar.as_ref().map_or(m.n, |d| d.n), &waktu::iso(waktu::sekarang())[..10].replace('-', ""))
    }
    /// Simpanan hasil estimasi berganti: tulis ke proyek dan pasang.
    fn ganti_toko(&mut self, t: Option<Arc<Toko>>) {
        let w = Arc::make_mut(&mut self.proyek.work);
        dh_core::rujukan::md(w)["me"] = t.as_ref().map_or(Value::Null, |t| t.tulis());
        self.taksir.toko = t;
        self.pasang_hasil(None);
        self.ubah += 1;
    }
    /// Kadar asli atau SG diganti dari panel.
    pub fn ubah_toko(&mut self, f: impl FnOnce(&mut Toko)) {
        let mut t = self.taksir.toko.as_deref().cloned().unwrap_or_default();
        f(&mut t);
        t.ver = waktu::sekarang();
        self.ganti_toko(Some(Arc::new(t)));
    }
    pub fn urungkan_run(&mut self) {
        if let Some(t) = self.taksir.urung.take() {
            self.ganti_toko(t);
            self.taksir.pesan = Some((false, "Run terakhir dibatalkan.".into()));
        }
    }
    pub fn hapus_hasil(&mut self, dom: &str) {
        self.taksir.urung = Some(self.taksir.toko.clone());
        self.ubah_toko(|t| t.hapus(dom));
        self.taksir.pesan = Some((false, "Hasil estimasi domain itu dihapus; bloknya kembali ke kadar asli.".into()));
    }
    /// Tampilkan kadar akhir hasil estimasi di 3D.
    pub fn lihat_hasil(&mut self) {
        let Some(a) = self.taksir.toko.as_ref().map(|t| t.final_()) else { return };
        self.taksir.lihat_uji = false;
        if let Some(b) = self.bm.as_mut().filter(|b| b.m.num.contains_key(&a)) {
            (b.atribut, b.tampak) = (a, true);
            b.mulai_bawaan(&self.kelas);
        }
    }

    /// Ubah model variogram hasil analisis dari panel.
    pub fn ubah_model(&mut self, f: impl FnOnce(&mut Isi)) {
        let ada = self.domain_gs().is_some();
        if let Some(i) = self.taksir.a.as_mut().and_then(|a| Arc::make_mut(a).isi.as_mut()) {
            f(i);
            self.taksir.segarkan_langkah(ada);
        }
    }
    pub fn terapkan(&mut self, s: &Saran, ctx: &egui::Context) {
        let a = &mut self.taksir.atur;
        match s {
            Saran::Tebal(t) => self.tebal = *t,
            Saran::Pos(p) => self.setel_pos(*p),
            Saran::Topcut(t) => a.topcut = Some(*t),
            Saran::TanpaTopcut => a.topcut = None,
            Saran::NormalScore => a.trans = geostat::Trans::Ns,
            Saran::Lag(l) => (a.lag, a.nl) = (Some(*l), None),
            Saran::Sudut45 => a.tol_sudut = 45.0,
            Saran::JumlahLag(n) => a.nl = Some(*n),
            Saran::CariTerbaik => self.cari_terbaik(ctx),
        }
    }
    /// Sayatan disejajarkan dengan bidang vein domain aktif, lewat pusat sampelnya.
    pub fn sejajar_vein(&mut self) -> bool {
        let Some((id, r)) = self.domain_utama().and_then(|d| Some((d.id.clone(), self.model.solid.get(&d.id)?.1.as_ref().ok()?.r.clone()))) else { return false };
        if r.dip.is_nan() || r.dip <= 0.0 {
            return false;
        }
        let bid = Bidang { dip: r.dip.round(), dip_az: r.ddir.round(), ..self.bidang };
        self.setel_arah(bid.dip, bid.dip_az);
        let c = geostat::komposit(&self.bor, self.taksir.atur.unsur, 0.0, None, Saring { gm: &self.model.gm, dom: Some(&id) });
        let q = bid.rangka();
        if !c.is_empty() {
            let p = c.iter().map(|c| q.sepanjang(q.n, c.p)).sum::<f64>() / c.len() as f64;
            self.setel_pos((p * 2.0).round() / 2.0);
        }
        true
    }

    fn sidik_analisis(&self) -> u64 {
        let (b, p) = self.sayatan();
        let g = self.domain_gs().map(|d| self.model.gm.grup(&d.id));
        sidik(|h| {
            format!("{:?} {b:?} {p} {}", Atur { minor: None, ..self.taksir.atur.clone() }, self.tebal).hash(h);
            g.hash(h);
            if let Some(g) = &g {
                for (l, f) in &self.model.gm.flag {
                    f.iter().filter(|f| g.contains(&f.2)).for_each(|f| (l, f.0.to_bits(), f.1.to_bits()).hash(h));
                }
            }
        })
    }
    fn kirim(&self, ctx: &egui::Context, f: impl FnOnce(&Sender<Kabar>) + Send + 'static) {
        let (tx, ctx) = (self.taksir.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            f(&tx);
            ctx.request_repaint();
        });
    }
    /// Mulai satu pekerjaan panjang; `None` bila yang lain masih berjalan.
    fn mulai(&mut self, nama: &'static str) -> Option<Arc<Maju>> {
        if self.taksir.berat.is_some() {
            return None;
        }
        let m = Arc::new(Maju::default());
        self.taksir.berat = Some((nama, m.clone()));
        Some(m)
    }
    fn bahan_gs(&self) -> (Arc<Bor>, Gm, Option<String>) {
        (self.bor.clone(), self.model.gm.clone(), self.domain_gs().map(|d| d.id.clone()))
    }
    pub fn cari_terbaik(&mut self, ctx: &egui::Context) {
        let Some(a) = self.taksir.a.clone() else { return };
        if self.mulai("Mencari pengaturan terbaik").is_some() {
            let o = self.taksir.atur.clone();
            self.kirim(ctx, move |tx| drop(tx.send(Kabar::Terbaik(aman(|| Ok(geostat::cari_terbaik(&a, &o))).unwrap_or(None)))));
        }
    }
    pub fn uji_estimasi(&mut self, ctx: &egui::Context) {
        let Some(a) = self.taksir.a.clone() else { return };
        let Some(maju) = self.mulai("Uji estimasi") else { return };
        let ((b, g, d), o, s, topo, data) = (self.bahan_gs(), self.taksir.atur_uji.clone(), self.slab(), self.model.topo.clone(), self.proyek.data.clone());
        self.taksir.galat_gs = None;
        self.kirim(ctx, move |tx| {
            let r = aman(|| {
                let t = if o.topo { topo.get_or_init(|| Topo::dari(&data, b.offset)).as_ref() } else { None };
                krige::uji(&b, Saring { gm: &g, dom: d.as_deref() }, &a, &o, &s, t, &maju)
            });
            let _ = tx.send(Kabar::Uji(r.map(|u| u.map(Box::new))));
        });
    }
    pub fn hitung_kna(&mut self, ctx: &egui::Context) {
        let Some(a) = self.taksir.a.clone() else { return };
        if self.mulai("KNA").is_none() {
            return;
        }
        let ((b, g, d), o, k) = (self.bahan_gs(), self.taksir.atur_uji.clone(), self.taksir.atur_kna.clone());
        self.taksir.galat_gs = None;
        self.kirim(ctx, move |tx| drop(tx.send(Kabar::Kna(aman(|| krige::kna(&b, Saring { gm: &g, dom: d.as_deref() }, &a, o.bs, o.nd, &k)).map(Box::new)))));
    }
    /// Model variogram, pencarian, top-cut, dan komposit dari Geostatistik menjadi parameter domain `id`.
    pub fn simpan_parameter(&mut self, id: &str) -> Result<String, String> {
        let t = &self.taksir;
        let a = t.a.as_ref().ok_or("Hitung variogramnya dulu.")?;
        let d = self.model.gm.cari(id).ok_or("Domain tidak ditemukan.")?;
        let e = estimasi::dari_analisis(a, &t.atur_uji.pass, t.atur_uji.nd, d.lain("est"), waktu::sekarang()).ok_or("Variogramnya belum terbentuk.")?;
        let n = d.nama.clone();
        self.ubah_gm(false, |g| g.cari_mut(id).unwrap().atur_lain("est", e));
        Ok(format!("Parameter estimasi disimpan ke domain {n}"))
    }
    pub fn jalankan(&mut self, ikut: Vec<String>, ctx: &egui::Context) {
        let Some(dasar) = self.taksir.dasar.clone() else { return };
        let Some(maju) = self.mulai("Estimasi blok") else { return };
        let (b, g, s, t, o) = (self.bor.clone(), self.model.gm.clone(), self.solid_jadi(), self.taksir.toko.clone(), self.taksir.opsi.clone());
        self.taksir.pesan = None;
        self.kirim(ctx, move |tx| {
            let r = aman(|| estimasi::jalankan(&Bahan { b: &b, gm: &g, solid: &s }, &dasar, t.as_deref(), &ikut, &o, &maju));
            let _ = tx.send(Kabar::Run(r.map(|r| r.map(|(t, g)| (Box::new(t), g)))));
        });
    }
    /// Uji skenario domain utama; `nama` kosong = semuanya.
    pub fn uji_skenario(&mut self, nama: Option<&str>, ctx: &egui::Context) {
        let Some(d) = self.domain_utama().cloned() else { return };
        let Some(m) = self.bm.as_ref().map(|b| b.m.clone()) else { return self.taksir.pesan = Some((true, "Uji skenario memerlukan block model.".into())) };
        let Some(maju) = self.mulai("Uji skenario") else { return };
        let l: Vec<_> = estimasi::skenario(&d).into_iter().filter(|s| nama.is_none_or(|n| n == s.nama)).collect();
        let (b, g, s, sg) = (self.bor.clone(), self.model.gm.clone(), self.solid_jadi(), self.taksir.toko.as_ref().map_or(2.6, |t| t.sg));
        self.taksir.pesan = None;
        self.kirim(ctx, move |tx| {
            // batas kadar pertama dipakai semua skenario supaya tabelnya sebanding
            let mut co: Option<Vec<f64>> = d.lain("skCo").as_array().map(|c| c.iter().filter_map(Value::as_f64).collect());
            let mut d = d;
            for x in &l {
                let r = aman(|| estimasi::uji_skenario(&Bahan { b: &b, gm: &g, solid: &s }, &d, x, co.as_deref(), &m, sg, &maju));
                if let Ok(Some(h)) = &r {
                    estimasi::terima_uji(&mut d, h.clone());
                    co = d.lain("skCo").as_array().map(|c| c.iter().filter_map(Value::as_f64).collect());
                }
                let henti = !matches!(r, Ok(Some(_)));
                let _ = tx.send(Kabar::Skenario(d.id.clone(), r));
                if henti {
                    break;
                }
            }
            let _ = tx.send(Kabar::SkenarioSelesai);
        });
    }
    pub fn bangun_aoi(&mut self, ctx: &egui::Context) {
        let Some(o) = self.taksir.aoi.clone() else { return };
        if self.mulai("Membuat kerangka blok").is_none() {
            return;
        }
        let (b, m, topo, data) = (self.bor.clone(), self.taksir.dasar.clone(), self.model.topo.clone(), self.proyek.data.clone());
        self.kirim(ctx, move |tx| {
            let r = aman(|| o.bangun(&b, m.as_deref(), topo.get_or_init(|| Topo::dari(&data, b.offset)).as_ref()));
            let _ = tx.send(Kabar::Aoi(r.map(Box::new)));
        });
    }

    fn hitung_otomatis(&mut self, ctx: &egui::Context) {
        if self.lihat_gs() && !self.bor.unsur.is_empty() {
            let k = self.sidik_analisis();
            if self.taksir.oto[0].perlu(k) {
                let ((b, g, d), o, (bid, pos), tebal) = (self.bahan_gs(), self.taksir.atur.clone(), self.sayatan(), self.tebal);
                self.kirim(ctx, move |tx| {
                    let r = aman(|| {
                        let s = Saring { gm: &g, dom: d.as_deref() };
                        let a = geostat::analisis(&b, s, &bid, pos, tebal, &o);
                        let u = geostat::usul_irisan(&b, s, &a, pos);
                        Ok(Box::new((a, u)))
                    });
                    let _ = tx.send(Kabar::Analisis(r.ok()));
                });
            }
        }
        if let Some(o) = self.taksir.aoi.clone().filter(|_| self.pilih == "bm") {
            let k = sidik(|h| (format!("{o:?}"), self.taksir.dasar.as_ref().map(|m| Arc::as_ptr(m) as usize), Arc::as_ptr(&self.model.topo) as usize).hash(h));
            if self.taksir.oto[1].perlu(k) {
                let (b, m, topo, data) = (self.bor.clone(), self.taksir.dasar.clone(), self.model.topo.clone(), self.proyek.data.clone());
                self.kirim(ctx, move |tx| {
                    let r = aman(|| o.hitung(&b, m.as_deref(), topo.get_or_init(|| Topo::dari(&data, b.offset)).as_ref()));
                    let _ = tx.send(Kabar::HitungAoi(r));
                });
            }
        }
        if self.lihat_me() && self.taksir.berat.is_none() && self.taksir.dasar.is_some() {
            let t = &self.taksir;
            let siap: Vec<String> = estimasi::mandiri(&self.model.gm).filter(|d| self.siap(d)).map(|d| d.id.clone()).collect();
            let k = sidik(|h| (self.model.versi, &siap, t.toko.as_ref().map(|t| Arc::as_ptr(t) as usize), t.pas.as_ref().map(|t| Arc::as_ptr(t) as usize), format!("{:?}", t.opsi.ex)).hash(h));
            if self.taksir.oto[2].perlu(k) {
                let t = &self.taksir;
                let (b, g, s, toko, pas, o) = (self.bor.clone(), self.model.gm.clone(), self.solid_jadi(), t.toko.clone(), t.pas.clone(), t.opsi.clone());
                self.kirim(ctx, move |tx| {
                    let r = aman(|| {
                        let a = Bahan { b: &b, gm: &g, solid: &s };
                        let st = g.dom.iter().filter(|d| siap.contains(&d.id)).map(|d| (d.id.clone(), estimasi::keadaan(&a, d, toko.as_deref(), &o))).collect();
                        let v = toko.as_ref().zip(pas.as_ref()).map_or(HashMap::new(), |(t, p)| g.dom.iter().filter_map(|d| Some((d.id.clone(), estimasi::validasi(&a, d, p, t)?))).collect());
                        Ok((st, v))
                    });
                    let (s, v) = r.unwrap_or_default();
                    let _ = tx.send(Kabar::Status(s, v));
                });
            }
        }
        if self.taksir.oto.iter().any(Otomatis::jalan) || self.taksir.berat.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    /// Terima hasil hitungan dan mulai yang sudah waktunya. Hasil: catatan untuk log sesi.
    pub fn detak_taksir(&mut self, ctx: &egui::Context) -> Vec<String> {
        let mut catat = vec![];
        while let Ok(k) = self.taksir.rx.try_recv() {
            let ada = self.domain_gs().is_some();
            let t = &mut self.taksir;
            match k {
                Kabar::Analisis(r) => {
                    t.oto[0].sibuk = false;
                    t.galat_gs = r.is_none().then(|| "Sayatan ini tidak bisa dianalisis karena galat di aplikasi.".into());
                    t.a = None;
                    if let Some((mut a, u)) = r.map(|r| *r) {
                        if let Some(i) = &mut a.isi {
                            i.m.minor = t.atur.minor;
                        }
                        (t.a, t.irisan) = (Some(Arc::new(a)), u);
                    }
                    t.segarkan_langkah(ada);
                }
                Kabar::Terbaik(r) => {
                    t.berat = None;
                    match r {
                        Some((o, k)) => {
                            catat.push(format!("Pengaturan variogram terbaik dipakai: lag {} m, {} lag, toleransi sudut {}°. Skor {} menjadi {}.", tema::angka(o.lag.unwrap_or(0.0), 1), o.nl.unwrap_or(0), tema::angka(o.tol_sudut, 1), k[0], k[1]));
                            (t.atur, t.terbaik) = (o, Some(k));
                        }
                        None => t.galat_gs = Some("Tidak ada pengaturan yang menghasilkan variogram. Tambah datanya dulu.".into()),
                    }
                }
                Kabar::Uji(r) => {
                    t.berat = None;
                    match r {
                        Ok(Some(u)) if u.p.is_empty() => t.galat_gs = Some("Tidak ada blok yang mendapat cukup sampel. Perbesar radius atau kurangi jumlah minimum.".into()),
                        Ok(Some(u)) => {
                            catat.push(format!("Uji estimasi selesai: {} dari {} blok terestimasi", tema::angka(u.p.len() as f64, 0), tema::angka(u.kandidat as f64, 0)));
                            let mut b = Blok::dari(Arc::new(model_uji(&u, self.bor.offset)), &format!("{}_uji", u.el), &self.kelas, None);
                            b.mulai = 0;
                            (t.uji, t.blok_uji, t.lihat_uji) = (Some(Arc::new(*u)), Some(b), true);
                        }
                        Ok(None) => catat.push("Uji estimasi dibatalkan".into()),
                        Err(e) => t.galat_gs = Some(e),
                    }
                }
                Kabar::Kna(r) => {
                    t.berat = None;
                    match r {
                        Ok(k) => {
                            catat.push(format!("KNA selesai di {} blok contoh", k.blok.len()));
                            t.kna = Some(*k);
                        }
                        Err(e) => t.galat_gs = Some(e),
                    }
                }
                Kabar::Run(r) => {
                    t.berat = None;
                    match r {
                        Err(e) => t.pesan = Some((true, e)),
                        Ok(None) => t.pesan = Some((false, "Dibatalkan, tidak ada perubahan.".into())),
                        Ok(Some((s, galat))) => {
                            let id = s.run.last().map(|r| r["id"].clone()).unwrap_or_default();
                            let n = |r: &Value, k: &str| r[k].as_f64().unwrap_or(0.0);
                            let mut l: Vec<String> = s.run.iter().filter(|r| r["id"] == id).map(|r| {
                                let gagal = n(r, "nFail");
                                format!("{} {} blok terestimasi{}", r["dom"].as_str().unwrap_or(""), tema::angka(n(r, "nEst"), 0), if gagal > 0.0 { format!(", {} tanpa sampel cukup", tema::angka(gagal, 0)) } else { String::new() })
                            }).collect();
                            l.extend(galat.iter().map(|(d, e)| format!("{d}: {e}")));
                            let pesan = format!("Run {id} selesai. {}.", l.join("; "));
                            catat.push(pesan.clone());
                            t.pesan = Some((!galat.is_empty(), pesan));
                            t.urung = Some(t.toko.clone());
                            self.ganti_toko(Some(Arc::new(*s)));
                            self.lihat_hasil();
                        }
                    }
                }
                Kabar::Skenario(id, r) => match r {
                    Ok(Some(h)) => {
                        let n = h.nama.clone();
                        self.ubah_gm(true, |g| {
                            if let Some(d) = g.cari_mut(&id) {
                                estimasi::terima_uji(d, h);
                            }
                        });
                        catat.push(format!("{n} selesai diuji"));
                    }
                    Ok(None) => t.pesan = Some((false, "Uji skenario dibatalkan.".into())),
                    Err(e) => t.pesan = Some((true, e)),
                },
                Kabar::SkenarioSelesai => t.berat = None,
                Kabar::Aoi(r) => {
                    t.berat = None;
                    match r {
                        Ok(r) => {
                            let (m, h) = *r;
                            catat.push(format!("{}: {} blok baru{}", m.nama, tema::angka(h.n as f64, 0), if h.topo > 0 { format!(", {} di atas topografi dilewati", tema::angka(h.topo as f64, 0)) } else { String::new() }));
                            t.aoi = None;
                            self.pasang_dasar(m, None);
                            if let Some(b) = &mut self.bm {
                                b.mulai = 0;
                            }
                        }
                        Err(e) => t.hitung_aoi = Some(Err(e)),
                    }
                }
                Kabar::HitungAoi(r) => {
                    t.oto[1].sibuk = false;
                    t.hitung_aoi = Some(r);
                }
                Kabar::Status(s, v) => {
                    t.oto[2].sibuk = false;
                    (t.status, t.validasi) = (s, v);
                }
            }
        }
        // nama domain tercatat di block model hasil
        if self.taksir.toko.is_some() && self.taksir.pas.is_some() && !self.model.gm.dom.iter().map(|d| &d.nama).eq(self.taksir.nama_dom.iter()) {
            self.pasang_hasil(None);
        }
        self.hitung_otomatis(ctx);
        catat
    }
    pub fn berkas_taksir(&self, m: MintaModel) -> Vec<(String, String)> {
        let (t, nama) = (&self.taksir, self.slug());
        let el = |e: &str| ekspor::slug(e);
        let a = t.a.as_ref();
        match m {
            MintaModel::GsTeks => a.map(|a| (format!("Geostat_Parameter_{}.txt", el(&a.el)), a.teks())),
            MintaModel::GsKomposit => a.map(|a| (format!("Geostat_Komposit_{}.csv", el(&a.el)), a.csv_komposit(&self.bor))),
            MintaModel::GsVariogram => a.map(|a| (format!("Geostat_Variogram_{}.csv", el(&a.el)), a.csv_variogram())),
            MintaModel::GsSayatan => (!t.tersimpan.is_empty()).then(|| (format!("Geostat_Sayatan_{nama}.csv"), geostat::csv_sayatan(&t.tersimpan))),
            MintaModel::UjiBlok => t.uji.as_ref().map(|u| (format!("UjiEstimasi_{}_{nama}.csv", el(&u.el)), u.csv(self.bor.offset))),
            MintaModel::MeBlok => t.toko.as_ref().zip(t.pas.as_ref()).map(|(s, p)| (format!("ModelEstimation_{}_{nama}.csv", el(&s.el)), estimasi::csv_blok(p, s))),
            MintaModel::MeRun => t.toko.as_ref().map(|s| (format!("ModelEstimation_riwayat_{nama}.csv"), estimasi::csv_run(s))),
            _ => None,
        }.into_iter().collect()
    }
}
