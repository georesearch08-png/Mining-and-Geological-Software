//! Alur utama: domain, nearest neighbour, kalibrasi pass, change of support, grade-tonase.
use crate::data::{Blok, Komposit};
use crate::dukungan::{self, rata_var};
use crate::kelas::Ambang;
use crate::kriging::{Pas, pas_bawaan};
use crate::padat::Padat;
use crate::pohon::Pohon;
use crate::simulasi::ParSim;
use crate::vario::Variogram;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParDomain {
    pub vario: Variogram,
    /// top-cut yang dipakai saat kriging; kosong = tanpa top-cut
    pub top_cut: Option<f64>,
    /// t/m3, dipakai bila block model tidak punya kolom density
    pub density: f64,
    /// pencarian kriging; tidak ada di berkas parameter versi 0.1
    #[serde(default = "pas_bawaan")]
    pub pas: Vec<Pas>,
}
impl Default for ParDomain {
    fn default() -> Self {
        ParDomain { vario: Variogram::default(), top_cut: None, density: 2.5, pas: pas_bawaan() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Par {
    /// versi Wolf yang menulis berkas parameter ini; kosong = sebelum 0.11.0
    #[serde(default)]
    pub versi: String,
    /// domain dari wireframe, bukan dari kolom tabel
    pub dari_wireframe: bool,
    pub smu: [f64; 3],
    /// toleransi varians terhadap target (0,10 = 10%)
    pub toleransi: f64,
    pub cutoff: Vec<f64>,
    pub domain: BTreeMap<String, ParDomain>,
    /// tidak ada di berkas parameter versi 0.1
    #[serde(default)]
    pub simulasi: ParSim,
    /// nama unsur kadar, dari judul kolom; tidak ada di berkas parameter sebelum 0.3
    #[serde(default = "unsur_bawaan")]
    pub unsur: String,
    /// kadar dalam persen, bukan g/t: metal dilaporkan dalam ton
    #[serde(default)]
    pub persen: bool,
    /// parameter unsur lain; unsur yang sedang dikerjakan ada di `unsur`, `persen`, `cutoff` dan `domain`
    #[serde(default)]
    pub lain: Vec<ParUnsur>,
    /// ukuran blok induk; kosong = sama dengan SMU
    #[serde(default)]
    pub blok: Option<[f64; 3]>,
    /// tingkat sub-blok: induk dibagi 2^sub
    #[serde(default)]
    pub sub: u8,
    /// x min, x maks, y min, y maks, z min, z maks; kosong = sebaran bor ditambah margin
    #[serde(default)]
    pub aoi: Option<[f64; 6]>,
    /// poligon AOI (x, y); kosong = kotak `aoi` saja
    #[serde(default)]
    pub poligon: Vec<Vec<[f64; 2]>>,
    /// asal batas RL kotak `aoi`
    #[serde(default)]
    pub z: BatasZ,
    /// titik asal kisi blok
    #[serde(default)]
    pub asal: [f64; 3],
    #[serde(default)]
    pub ambang: Ambang,
    /// unsur yang mutu krigingnya menentukan kelas; kosong = unsur yang sedang dikerjakan
    #[serde(default)]
    pub unsur_kelas: String,
    /// abaikan pengukuran density, pakai angka density domain
    #[serde(default)]
    pub tanpa_density_data: bool,
    /// blok yang diestimasi
    #[serde(default)]
    pub lingkup: Lingkup,
    #[serde(default)]
    pub cara: Cara,
    #[serde(default)]
    pub luc: crate::luc::ParLuc,
    /// information effect: spasi data grade control ke x, y, z (m); kosong = tidak dihitung
    #[serde(default)]
    pub info: Option<[f64; 3]>,
    /// arah sumbu block model yang dibuka; milik modelnya, jadi tidak ikut berkas parameter
    #[serde(skip)]
    pub putar: Option<crate::bm::Sumbu>,
}
/// Asal RL minimum dan maksimum AOI.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SumberZ {
    Bor,
    Poligon,
    /// angka di `Par::aoi`
    Set,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BatasZ {
    /// `None` (juga berkas sebelum 0.7.0) = angka di `Par::aoi` bila ada, selain itu sebaran bor
    pub sumber: Option<SumberZ>,
    /// elevasi terendah dan tertinggi poligon; `None` = poligonnya tanpa elevasi
    pub poligon: Option<[f64; 2]>,
    /// tambahan ke bawah dan ke atas dari elevasi poligon (m)
    pub tambah: [f64; 2],
}
/// Mode estimasi: seluruh AOI, di dalam poligon boundary, atau blok yang masih kosong di seluruh AOI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Lingkup {
    #[default]
    Aoi,
    Boundary,
    Kosong,
}
/// Pilihan di dalam mode Seluruh AOI dan Boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Cara {
    /// block model baru
    #[default]
    Nol,
    /// block model yang dibuka: semua kadar di dalam lingkupnya dihitung lagi
    Ulang,
    /// ... hanya blok tanpa kadar
    Kosong,
}
/// Parameter satu unsur yang tidak sedang dikerjakan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParUnsur {
    pub unsur: String,
    pub persen: bool,
    pub cutoff: Vec<f64>,
    pub domain: BTreeMap<String, ParDomain>,
}
fn unsur_bawaan() -> String {
    "Au".into()
}
impl Par {
    pub fn sumber_z(&self) -> SumberZ {
        self.z.sumber.unwrap_or(if self.aoi.is_some() { SumberZ::Set } else { SumberZ::Bor })
    }
    /// RL minimum dan maksimum dari poligon; `None` bila tidak dipilih, tanpa elevasi, atau tebalnya nol.
    pub fn rl_poligon(&self) -> Option<[f64; 2]> {
        let z = self.z.poligon.filter(|_| self.sumber_z() == SumberZ::Poligon)?;
        Some([z[0] - self.z.tambah[0], z[1] + self.z.tambah[1]]).filter(|z| z[1] - z[0] > 1e-6)
    }
    /// Poligon yang membatasi estimasi; hanya dipakai pada mode Boundary.
    pub fn batas(&self) -> &[Vec<[f64; 2]>] {
        if self.lingkup == Lingkup::Boundary { &self.poligon } else { &[] }
    }
    /// Domain (dengan nama unsur bila lebih dari satu) yang variogram, top-cut, atau pencariannya berbeda dengan `lama`. Yang tidak
    /// ada di `lama` tidak bisa dibandingkan.
    pub fn beda(&self, lama: &Par) -> Vec<String> {
        let isi = |p: &Par| -> Vec<(String, BTreeMap<String, ParDomain>)> { std::iter::once((p.unsur.clone(), p.domain.clone())).chain(p.lain.iter().map(|l| (l.unsur.clone(), l.domain.clone()))).collect() };
        let a = isi(lama);
        let mut o = vec![];
        for (u, d) in isi(self) {
            let Some((_, l)) = a.iter().find(|x| x.0 == u) else { continue };
            for (n, p) in d {
                if l.get(&n).is_some_and(|l| (&l.vario, l.top_cut, &l.pas) != (&p.vario, p.top_cut, &p.pas)) {
                    o.push(if self.lain.is_empty() { n } else { format!("{n} ({u})") });
                }
            }
        }
        o
    }
    /// Hanya blok tanpa kadar yang diestimasi.
    pub fn isi_kosong(&self) -> bool {
        self.lingkup == Lingkup::Kosong || self.cara == Cara::Kosong
    }
    pub fn blok(&self) -> [f64; 3] {
        self.blok.unwrap_or(self.smu)
    }
    /// Menjadikan `unsur` yang dikerjakan; parameter unsur sekarang disimpan ke `lain`. Unsur yang belum punya parameter mulai
    /// dari arah dan pencarian unsur sekarang, dengan variogram kosong. Density milik domain, jadi ikut unsur yang dikerjakan.
    pub fn ganti_unsur(&mut self, unsur: &str, persen: bool) {
        if self.unsur == unsur {
            return;
        }
        let mut baru = match self.lain.iter().position(|l| l.unsur == unsur) {
            Some(i) => self.lain.remove(i),
            None => {
                let kosong = |d: &ParDomain| ParDomain { vario: Variogram { dip_dir: d.vario.dip_dir, dip: d.vario.dip, pitch: d.vario.pitch, ..Default::default() }, top_cut: None, ..d.clone() };
                ParUnsur { unsur: unsur.into(), persen, cutoff: Par::default().cutoff, domain: self.domain.iter().map(|(n, d)| (n.clone(), kosong(d))).collect() }
            }
        };
        for (n, d) in &mut baru.domain {
            if let Some(l) = self.domain.get(n) {
                d.density = l.density;
            }
        }
        let lalu = ParUnsur { unsur: std::mem::replace(&mut self.unsur, baru.unsur), persen: std::mem::replace(&mut self.persen, baru.persen), cutoff: std::mem::replace(&mut self.cutoff, baru.cutoff), domain: std::mem::replace(&mut self.domain, baru.domain) };
        self.lain.push(lalu);
    }
    pub fn satuan(&self) -> &'static str {
        if self.persen { "%" } else { "g/t" }
    }
    /// Pembagi `Titik::metal` (ton x kadar) dan satuan metal di layar: koz untuk g/t, ton untuk persen.
    pub fn metal(&self) -> (f64, &'static str) {
        if self.persen { (100.0, "t") } else { (31_103.4768, "koz") }
    }
}
impl Default for Par {
    fn default() -> Self {
        Par { versi: env!("CARGO_PKG_VERSION").into(), dari_wireframe: false, smu: [5.0; 3], toleransi: 0.10, cutoff: (0..=20).map(|i| i as f64 / 4.0).collect(), domain: BTreeMap::new(), simulasi: ParSim::default(), unsur: unsur_bawaan(), persen: false, lain: vec![], blok: None, sub: 1, aoi: None, poligon: vec![], z: BatasZ::default(), asal: [0.0; 3], ambang: Ambang::default(), unsur_kelas: String::new(), tanpa_density_data: false, lingkup: Lingkup::Aoi, cara: Cara::Nol, luc: Default::default(), info: None, putar: None }
    }
}

/// Penandaan domain. `None` = di luar semua domain.
#[derive(Debug, Clone, Default)]
pub struct Tanda {
    pub nama: Vec<String>,
    pub komposit: Vec<Option<u16>>,
    pub blok: Vec<Option<u16>>,
    /// di lebih dari satu wireframe: dipakai yang pertama
    pub rangkap: usize,
    /// kolom domain berbeda dengan wireframe
    pub beda: usize,
}

pub fn tandai(k: &[Komposit], b: &[Blok], w: &[Padat], dari_wireframe: bool) -> Tanda {
    let mut t = Tanda::default();
    if dari_wireframe && !w.is_empty() {
        t.nama = w.iter().map(|w| w.nama.clone()).collect();
        let mut cari = |p: [f64; 3], kolom: &str| {
            let mut i = w.iter().enumerate().filter(|x| x.1.memuat(p)).map(|x| x.0 as u16);
            let a = i.next();
            t.rangkap += i.next().is_some() as usize;
            t.beda += (!kolom.is_empty() && a.map(|a| w[a as usize].nama.as_str()) != Some(kolom)) as usize;
            a
        };
        t.komposit = k.iter().map(|k| cari(k.p, &k.domain)).collect();
        t.blok = b.iter().map(|b| cari(b.p, &b.domain)).collect();
    } else {
        // tanpa kolom domain sama sekali: semua data satu domain. Selain itu domain kosong = waste
        let ada = |mut i: Box<dyn Iterator<Item = &String> + '_>| i.any(|d| !d.is_empty());
        let (ak, ab) = (ada(Box::new(k.iter().map(|k| &k.domain))), ada(Box::new(b.iter().map(|b| &b.domain))));
        if !ak && !ab {
            t.nama = vec!["Semua".into()];
            t.komposit = vec![Some(0); k.len()];
            t.blok = vec![Some(0); b.len()];
        } else {
            let s: BTreeSet<&String> = b.iter().map(|b| &b.domain).chain(k.iter().map(|k| &k.domain)).filter(|d| !d.is_empty()).collect();
            t.nama = s.into_iter().cloned().collect();
            let no = |s: &String| t.nama.binary_search(s).ok().map(|i| i as u16);
            t.komposit = k.iter().map(|k| no(&k.domain)).collect();
            t.blok = b.iter().map(|b| no(&b.domain)).collect();
        }
    }
    t
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Putusan {
    Sesuai,
    TerlaluHalus,
    TerlaluBeragam,
    DataKurang,
}
impl Putusan {
    pub fn teks(self) -> &'static str {
        match self {
            Putusan::Sesuai => "Sesuai",
            Putusan::TerlaluHalus => "Terlalu halus",
            Putusan::TerlaluBeragam => "Terlalu beragam",
            Putusan::DataKurang => "Data kurang",
        }
    }
    pub fn saran(self) -> &'static str {
        match self {
            Putusan::Sesuai => "Varians kriging sudah dekat dengan target.",
            Putusan::TerlaluHalus => "Kurangi jumlah maksimum komposit pada pass ini, lalu kriging ulang.",
            Putusan::TerlaluBeragam => "Tambah jumlah maksimum komposit pada pass ini, lalu kriging ulang.",
            Putusan::DataKurang => "Blok atau komposit terlalu sedikit untuk dinilai.",
        }
    }
    /// Pass yang masih terlalu halus walaupun `maks` sudah di `min`: mengurangi maksimum tidak mungkin lagi.
    pub const SARAN_MIN: &str = "Jumlah maksimum komposit sudah sama dengan minimumnya. Perbesar ukuran blok (dan SMU), turunkan minimum komposit pass ini, atau periksa nugget dan range variogram.";
    /// Saran sesudah kriging. `disetel` = Setel otomatis sudah mencoba semua jumlah maksimum komposit, jadi menambahnya tidak menolong.
    pub fn saran_sesudah(self, disetel: bool) -> &'static str {
        match self {
            Putusan::TerlaluBeragam if disetel => "Setel otomatis sudah mencoba semua jumlah maksimum komposit dan target belum tercapai. Naikkan maksimum per lubang atau radius pass ini, atau periksa nugget dan range variogram.",
            _ => self.saran(),
        }
    }
}
/// Batas minimum supaya varians layak dinilai.
pub const MIN_BLOK: usize = 30;
pub const MIN_KOMPOSIT: usize = 10;

/// Satu baris tabel kalibrasi: satu pass, atau seluruh domain (`pas` = None).
#[derive(Debug, Clone, PartialEq)]
pub struct Kalibrasi {
    pub pas: Option<String>,
    pub blok: usize,
    /// komposit berbeda yang menjadi nearest neighbour
    pub komposit: usize,
    pub rata_est: f64,
    pub rata_nn: f64,
    pub var_est: f64,
    pub var_nn: f64,
    /// varians kriging / varians nearest neighbour
    pub nisbah: f64,
    pub putusan: Putusan,
}
impl Kalibrasi {
    /// Selisih rata-rata kriging terhadap nearest neighbour (0,05 = 5%).
    pub fn bias(&self) -> f64 {
        self.rata_est / self.rata_nn - 1.0
    }
}

/// Di atas satu cut-off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Titik {
    pub ton: f64,
    /// ton x kadar: gram bila kadar g/t, ton x 100 bila persen
    pub metal: f64,
}
impl Titik {
    pub fn kadar(&self) -> f64 {
        if self.ton > 0.0 { self.metal / self.ton } else { f64::NAN }
    }
}
/// Tiga kurva pada daftar cut-off yang sama.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kurva {
    pub kriging: Vec<Titik>,
    /// teori pada ukuran SMU
    pub smu: Vec<Titik>,
    /// teori SMU yang dipilih dari taksiran grade control; kosong bila `Par::info` kosong
    pub info: Vec<Titik>,
    /// nearest neighbour (ukuran komposit)
    pub nn: Vec<Titik>,
}

#[derive(Debug, Clone)]
pub struct HasilDomain {
    pub nama: String,
    pub f: f64,
    /// koefisien change of support DGM
    pub r: f64,
    /// f dan r dengan information effect
    pub info: Option<(f64, f64)>,
    pub volume_blok: f64,
    pub kal: Vec<Kalibrasi>,
    pub kurva: Kurva,
}

#[derive(Debug, Clone, Default)]
pub struct Hasil {
    pub cutoff: Vec<f64>,
    pub domain: Vec<HasilDomain>,
    pub total: Kurva,
    /// kadar nearest neighbour per blok
    pub nn: Vec<f32>,
    /// domain yang dilewati dan alasannya
    pub lewat: Vec<(String, String)>,
}

/// Koordinat sepanjang sumbu variogram dalam satuan range struktur terjauh.
pub(crate) fn satuan(v: &Variogram, s: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    let a = v.struktur.iter().rev().find(|s| s.sill > 0.0).map_or([1.0; 3], |s| s.range);
    [0, 1, 2].map(|i| (s[i][0] * p[0] + s[i][1] * p[1] + s[i][2] * p[2]) / a[i])
}
/// Data satu domain: blok, komposit sesudah top-cut, dan komposit terdekat tiap blok (hard boundary).
pub(crate) struct DataDomain {
    pub blok: Vec<usize>,
    pub kadar: Vec<f64>,
    pub titik: Vec<[f64; 3]>,
    pub dekat: Vec<usize>,
}
impl DataDomain {
    /// Histogram yang sudah di-decluster: bobot = volume blok yang diwakili tiap komposit.
    pub fn bobot(&self, b: &[Blok]) -> Vec<(f64, f64)> {
        let mut w = vec![0.0; self.kadar.len()];
        for (&i, &j) in self.blok.iter().zip(&self.dekat) {
            w[j] += b[i].uk[0] * b[i].uk[1] * b[i].uk[2];
        }
        self.kadar.iter().copied().zip(w).collect()
    }
}
pub(crate) fn dekat_blok(k: &[Komposit], b: &[Blok], t: &Tanda, d: u16, p: &ParDomain, berkadar: bool) -> DataDomain {
    let blok: Vec<usize> = (0..b.len()).filter(|&i| t.blok[i] == Some(d) && (!berkadar || b[i].kadar.is_some())).collect();
    let ik: Vec<usize> = (0..k.len()).filter(|&i| t.komposit[i] == Some(d)).collect();
    let kadar = ik.iter().map(|&i| p.top_cut.map_or(k[i].kadar, |c| k[i].kadar.min(c))).collect();
    let titik: Vec<[f64; 3]> = ik.iter().map(|&i| k[i].p).collect();
    let s = p.vario.sumbu();
    let pohon = Pohon::baru(titik.iter().map(|q| satuan(&p.vario, &s, *q)));
    let dekat = if ik.is_empty() { vec![] } else { blok.iter().map(|&i| pohon.terdekat(satuan(&p.vario, &s, b[i].p)).expect("ada komposit")).collect() };
    DataDomain { blok, kadar, titik, dekat }
}

pub fn hitung(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par) -> Result<Hasil, String> {
    if par.smu.iter().any(|x| !x.is_finite() || *x <= 0.0) {
        return Err("ukuran SMU harus lebih dari 0".into());
    }
    if par.info.is_some_and(|j| j.iter().any(|x| !x.is_finite() || *x <= 0.0)) {
        return Err("spasi grade control harus lebih dari 0".into());
    }
    let mut cutoff: Vec<f64> = par.cutoff.iter().copied().filter(|c| c.is_finite() && *c >= 0.0).collect();
    cutoff.sort_by(f64::total_cmp);
    cutoff.dedup();
    if cutoff.is_empty() {
        return Err("daftar cut-off kosong".into());
    }
    let mut h = Hasil { nn: vec![f32::NAN; b.len()], total: Kurva { kriging: vec![Titik::default(); cutoff.len()], smu: vec![Titik::default(); cutoff.len()], info: vec![Titik::default(); if par.info.is_some() { cutoff.len() } else { 0 }], nn: vec![Titik::default(); cutoff.len()] }, cutoff, ..Default::default() };
    for (d, nama) in t.nama.iter().enumerate() {
        let bawaan = ParDomain::default();
        let p = par.domain.get(nama).unwrap_or(&bawaan);
        let c = dekat_blok(k, b, t, d as u16, p, true);
        let alasan = if c.blok.is_empty() {
            Some("tidak ada blok berkadar".to_string())
        } else if c.kadar.is_empty() {
            Some("tidak ada komposit".to_string())
        } else {
            p.vario.periksa().err()
        };
        if let Some(a) = alasan {
            h.lewat.push((nama.clone(), a));
            continue;
        }
        let (ib, kadar, dekat) = (&c.blok, &c.kadar, &c.dekat);
        let vol = |i: usize| b[i].uk[0] * b[i].uk[1] * b[i].uk[2];
        let est = |i: usize| b[i].kadar.unwrap_or(0.0);
        for (&i, &j) in ib.iter().zip(dekat) {
            h.nn[i] = kadar[j] as f32;
        }
        let f = p.vario.faktor_f(par.smu);

        let baris = |pas: Option<String>, pilih: &[usize]| {
            let (rata_est, var_est) = rata_var(pilih.iter().map(|&n| (est(ib[n]), vol(ib[n]))));
            let (rata_nn, var_nn) = rata_var(pilih.iter().map(|&n| (kadar[dekat[n]], vol(ib[n]))));
            let komposit = pilih.iter().map(|&n| dekat[n]).collect::<HashSet<_>>().len();
            let nisbah = var_est / var_nn;
            let putusan = if pilih.len() < MIN_BLOK || komposit < MIN_KOMPOSIT || !nisbah.is_finite() || f <= 0.0 {
                Putusan::DataKurang
            } else if nisbah < f * (1.0 - par.toleransi) {
                Putusan::TerlaluHalus
            } else if nisbah > f * (1.0 + par.toleransi) {
                Putusan::TerlaluBeragam
            } else {
                Putusan::Sesuai
            };
            Kalibrasi { pas, blok: pilih.len(), komposit, rata_est, rata_nn, var_est, var_nn, nisbah, putusan }
        };
        let mut pas: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (n, &i) in ib.iter().enumerate() {
            pas.entry(&b[i].pas).or_default().push(n);
        }
        let mut kal = vec![baris(None, &(0..ib.len()).collect::<Vec<_>>())];
        if pas.len() > 1 || !pas.contains_key("") {
            kal.extend(pas.iter().map(|(p, n)| baris(Some(if p.is_empty() { "-".into() } else { p.to_string() }), n)));
        }

        let bobot = c.bobot(b);
        let info = par.info.map(|j| crate::info::faktor_info(&p.vario, par.smu, j, &par.putar));
        let teori = match dukungan::dgm(&bobot, f).and_then(|t| Ok((t, info.map(|f| dukungan::dgm(&bobot, f)).transpose()?))) {
            Ok(x) => x,
            Err(a) => {
                h.lewat.push((nama.clone(), a));
                continue;
            }
        };
        let ton = |i: usize| vol(i) * b[i].density.unwrap_or(p.density);
        let ton_total: f64 = ib.iter().map(|&i| ton(i)).sum();
        let di_atas = |zc: f64, z: &dyn Fn(usize) -> f64| {
            let mut o = Titik::default();
            for n in (0..ib.len()).filter(|&n| z(n) >= zc) {
                o.ton += ton(ib[n]);
                o.metal += ton(ib[n]) * z(n);
            }
            o
        };
        let (teori, teori_info) = teori;
        let smu = |t: &dukungan::Blok| -> Vec<Titik> { h.cutoff.iter().map(|&c| t.di_atas(c)).map(|(t, q)| Titik { ton: t * ton_total, metal: q * ton_total }).collect() };
        let kurva = Kurva {
            kriging: h.cutoff.iter().map(|&c| di_atas(c, &|n| est(ib[n]))).collect(),
            nn: h.cutoff.iter().map(|&c| di_atas(c, &|n| kadar[dekat[n]])).collect(),
            smu: smu(&teori),
            info: teori_info.as_ref().map_or(vec![], smu),
        };
        for (a, b) in [(&mut h.total.kriging, &kurva.kriging), (&mut h.total.smu, &kurva.smu), (&mut h.total.info, &kurva.info), (&mut h.total.nn, &kurva.nn)] {
            for (a, b) in a.iter_mut().zip(b) {
                a.ton += b.ton;
                a.metal += b.metal;
            }
        }
        h.domain.push(HasilDomain { nama: nama.clone(), f, r: teori.r, info: info.zip(teori_info.map(|t| t.r)), volume_blok: ib.iter().map(|&i| vol(i)).sum(), kal, kurva });
    }
    if h.domain.is_empty() {
        let s: Vec<String> = h.lewat.iter().map(|(n, a)| format!("{n}: {a}")).collect();
        return Err(format!("Belum ada domain yang bisa dihitung. {}", s.join("; ")));
    }
    Ok(h)
}
