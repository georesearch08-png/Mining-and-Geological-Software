//! Data bor mentah: collar, survey dan assay → desurvey minimum curvature → komposit panjang tetap di dalam domain.
use crate::data::{Catatan, DOMAIN, Kadar, Komposit, Tabel, X, Y, Z, angka, isi, kadar, kode};
use crate::padat::Padat;
use std::collections::{BTreeMap, HashMap};

const ID: &[&str] = &["HOLE_ID", "HOLEID", "BHID", "HOLE", "DHID", "HOLENAME", "LUBANG", "ID"];
const DARI: &[&str] = &["FROM", "DARI", "FROM_M", "DEPTH_FROM", "MFROM", "SAMPFROM"];
const SAMPAI: &[&str] = &["TO", "SAMPAI", "TO_M", "DEPTH_TO", "MTO", "SAMPTO"];
const DALAM: &[&str] = &["DEPTH", "AT", "SURVEY_DEPTH", "KEDALAMAN", "DEPTH_M", "MAX_DEPTH", "TOTAL_DEPTH", "EOH", "TD", "LENGTH", "PANJANG"];
const DIP: &[&str] = &["DIP", "INCLINATION", "INCL", "KEMIRINGAN", "INKLINASI"];
const AZ: &[&str] = &["AZIMUTH", "AZI", "AZ", "AZIM", "BEARING", "ARAH", "AZIMUT", "BRG"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JenisBor {
    Collar,
    Survey,
    Assay,
    /// interval litologi di tabel terpisah dari assay
    Geologi,
    /// interval pengukuran density di tabel terpisah dari assay
    Density,
}
impl JenisBor {
    pub fn nama(self) -> &'static str {
        match self {
            JenisBor::Collar => "Collar",
            JenisBor::Survey => "Survey",
            JenisBor::Assay => "Assay",
            JenisBor::Geologi => "Geologi",
            JenisBor::Density => "Density",
        }
    }
}

/// Kolom tabel bor yang dipakai; `None` = tidak ada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PetaBor {
    pub id: Option<usize>,
    pub x: Option<usize>,
    pub y: Option<usize>,
    pub z: Option<usize>,
    /// collar: kedalaman akhir; survey: kedalaman stasiun
    pub dalam: Option<usize>,
    pub dip: Option<usize>,
    pub az: Option<usize>,
    pub dari: Option<usize>,
    pub sampai: Option<usize>,
    pub kadar: Option<usize>,
    /// kolom litologi / domain di tabel assay
    pub domain: Option<usize>,
    pub density: Option<usize>,
    /// kolom kadar unsur lain di tabel assay
    pub lain: Vec<usize>,
}
impl PetaBor {
    pub fn tebak(t: &Tabel) -> PetaBor {
        let kadar = crate::data::Peta::komposit(t).kadar;
        PetaBor {
            density: t.cari(crate::data::DENSITY),
            lain: crate::data::kolom_lain(t, kadar),
            id: t.cari(ID),
            x: t.cari(X),
            y: t.cari(Y),
            z: t.cari(Z),
            dalam: t.cari(DALAM),
            dip: t.cari(DIP),
            az: t.cari(AZ),
            dari: t.cari(DARI),
            sampai: t.cari(SAMPAI),
            kadar,
            domain: t.cari(DOMAIN).or_else(|| t.cari(&["LITH", "LITHO", "LITHOLOGY", "LITOLOGI", "ROCK", "BATUAN", "CODE", "KODE", "LAYER", "LAPISAN"])),
        }
    }
    /// Jenis tabel menurut kolomnya; `None` = bukan tabel bor mentah (mis. komposit yang sudah punya X, Y, Z dan kadar).
    pub fn jenis(&self) -> Option<JenisBor> {
        if self.id.is_none() {
            None
        } else if self.dari.is_some() && self.sampai.is_some() && self.x.is_none() {
            if self.kadar.is_none() && self.density.is_some() {
                Some(JenisBor::Density)
            } else if self.kadar.is_none() && self.domain.is_some() {
                Some(JenisBor::Geologi)
            } else {
                Some(JenisBor::Assay)
            }
        } else if self.dip.is_some() && self.az.is_some() && self.x.is_none() {
            Some(JenisBor::Survey)
        } else if self.x.is_some() && self.y.is_some() && self.z.is_some() && self.kadar.is_none() && self.dari.is_none() {
            Some(JenisBor::Collar)
        } else {
            None
        }
    }
    pub fn lengkap(&self, j: JenisBor) -> bool {
        self.id.is_some()
            && match j {
                JenisBor::Collar => self.x.is_some() && self.y.is_some() && self.z.is_some(),
                JenisBor::Survey => self.dalam.is_some() && self.dip.is_some() && self.az.is_some(),
                JenisBor::Assay => self.dari.is_some() && self.sampai.is_some() && self.kadar.is_some(),
                JenisBor::Geologi => self.dari.is_some() && self.sampai.is_some() && self.domain.is_some(),
                JenisBor::Density => self.dari.is_some() && self.sampai.is_some() && self.density.is_some(),
            }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collar {
    pub id: String,
    pub p: [f64; 3],
}
#[derive(Debug, Clone, PartialEq)]
pub struct Stasiun {
    pub id: String,
    pub d: f64,
    pub dip: f64,
    pub az: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Sampel {
    pub id: String,
    pub dari: f64,
    pub sampai: f64,
    /// `None` = tanpa assay
    pub kadar: Option<f64>,
    pub domain: String,
}

/// Assay satu unsur tambahan, dari tabel yang sama dengan `DataBor::assay`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssayLain {
    pub kolom_kadar: String,
    pub assay: Vec<Sampel>,
    pub di_bawah_deteksi: usize,
    pub tanpa_kadar: usize,
}
/// Tiga tabel bor yang sudah dibaca.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataBor {
    pub collar: Vec<Collar>,
    pub survey: Vec<Stasiun>,
    pub assay: Vec<Sampel>,
    /// interval litologi dari tabel geologi (kadar selalu kosong)
    pub geo: Vec<Sampel>,
    /// judul kolom kadar di tabel assay
    pub kolom_kadar: String,
    /// tabel assay punya kolom litologi / domain sendiri
    pub ada_domain: bool,
    pub di_bawah_deteksi: usize,
    pub tanpa_kadar: usize,
    pub lain: Vec<AssayLain>,
    /// pengukuran density (di `kadar`), dari kolom di tabel assay atau tabel sendiri
    pub density: Vec<Sampel>,
}
impl DataBor {
    /// Data bor yang sama dengan assay unsur tambahan ke-`i`.
    pub fn unsur_lain(&self, i: usize) -> DataBor {
        let l = self.lain[i].clone();
        DataBor { assay: l.assay, kolom_kadar: l.kolom_kadar, di_bawah_deteksi: l.di_bawah_deteksi, tanpa_kadar: l.tanpa_kadar, lain: vec![], density: vec![], ..self.clone() }
    }
    /// Komposit density, dengan domain seperti komposit kadar. Kosong bila tidak ada pengukuran.
    pub fn komposit_density(&self, w: &[Padat], o: &OpsiKomposit) -> Vec<Komposit> {
        if self.density.is_empty() {
            return vec![];
        }
        let mut assay = self.density.clone();
        if self.ada_domain {
            // tabel density tidak punya litologi: ikut interval assay yang memuat titik tengahnya
            let mut per: HashMap<&str, Vec<&Sampel>> = HashMap::new();
            self.assay.iter().for_each(|s| per.entry(&s.id).or_default().push(s));
            for s in assay.iter_mut().filter(|s| s.domain.is_empty()) {
                let t = (s.dari + s.sampai) / 2.0;
                s.domain = per.get(s.id.as_str()).and_then(|l| l.iter().find(|l| l.dari <= t && t < l.sampai)).map_or(String::new(), |l| l.domain.clone());
            }
        }
        komposit(&DataBor { assay, lain: vec![], density: vec![], ..self.clone() }, w, o).map_or(vec![], |x| x.0)
    }
    /// Spasi bor: median jarak mendatar tiap collar ke collar terdekatnya.
    pub fn spasi(&self) -> Option<f64> {
        let c = &self.collar;
        let mut d: Vec<f64> = (0..c.len())
            .filter_map(|i| (0..c.len()).filter(|&j| j != i).map(|j| libm::hypot(c[i].p[0] - c[j].p[0], c[i].p[1] - c[j].p[1])).filter(|d| *d > 0.0).min_by(f64::total_cmp))
            .collect();
        d.sort_by(f64::total_cmp);
        d.get(d.len() / 2).copied()
    }
    pub fn siap(&self) -> bool {
        !self.collar.is_empty() && !self.assay.is_empty()
    }
    /// Domain bisa diambil dari kolom assay atau dari tabel geologi.
    pub fn punya_domain(&self) -> bool {
        self.ada_domain || !self.geo.is_empty()
    }
    /// Kode litologi / domain yang ada dan jumlah intervalnya, urut abjad.
    pub fn kode(&self) -> Vec<(String, usize)> {
        let mut m = BTreeMap::<&str, usize>::new();
        for s in if self.ada_domain { &self.assay } else { &self.geo } {
            *m.entry(s.domain.as_str()).or_default() += 1;
        }
        m.into_iter().filter(|(k, _)| !k.is_empty()).map(|(k, n)| (k.to_string(), n)).collect()
    }
    /// Membaca satu tabel ke tempatnya; mengembalikan jumlah baris yang terbaca.
    pub fn muat(&mut self, t: &Tabel, m: &PetaBor, j: JenisBor) -> Result<usize, String> {
        if !m.lengkap(j) {
            return Err(format!("kolom tabel {} belum lengkap", j.nama()));
        }
        let id = |r: &[String]| isi(r, m.id).trim().to_string();
        let n = match j {
            JenisBor::Collar => {
                self.collar = t.baris.iter().filter(|r| !id(r).is_empty()).filter_map(|r| Some(Collar { id: id(r), p: [angka(isi(r, m.x))?, angka(isi(r, m.y))?, angka(isi(r, m.z))?] })).collect();
                self.collar.len()
            }
            JenisBor::Survey => {
                self.survey = t.baris.iter().filter(|r| !id(r).is_empty()).filter_map(|r| Some(Stasiun { id: id(r), d: angka(isi(r, m.dalam))?, dip: angka(isi(r, m.dip))?, az: angka(isi(r, m.az))? })).collect();
                self.survey.len()
            }
            JenisBor::Assay => {
                let baca = |kolom: Option<usize>| {
                    let mut o = AssayLain { kolom_kadar: kolom.map(|k| t.kolom[k].clone()).unwrap_or_default(), ..Default::default() };
                    for r in t.baris.iter().filter(|r| !id(r).is_empty()) {
                        let (Some(a), Some(b)) = (angka(isi(r, m.dari)), angka(isi(r, m.sampai))) else { continue };
                        if b <= a {
                            continue;
                        }
                        let k = match kadar(isi(r, kolom)) {
                            Kadar::Ada(v) => Some(v),
                            Kadar::Bdl(v) => {
                                o.di_bawah_deteksi += 1;
                                Some(v)
                            }
                            Kadar::Kosong => {
                                o.tanpa_kadar += 1;
                                None
                            }
                        };
                        o.assay.push(Sampel { id: id(r), dari: a, sampai: b, kadar: k, domain: kode(isi(r, m.domain)) });
                    }
                    o
                };
                let u = baca(m.kadar);
                (self.kolom_kadar, self.assay, self.di_bawah_deteksi, self.tanpa_kadar) = (u.kolom_kadar, u.assay, u.di_bawah_deteksi, u.tanpa_kadar);
                self.lain = m.lain.iter().map(|k| baca(Some(*k))).collect();
                if m.density.is_some() {
                    self.density = baca(m.density).assay.into_iter().filter(|s| s.kadar.is_some_and(|v| v > 0.0)).collect();
                }
                self.ada_domain = m.domain.is_some();
                self.assay.len()
            }
            JenisBor::Geologi => {
                self.geo = t.baris.iter().filter(|r| !id(r).is_empty()).filter_map(|r| Some(Sampel { id: id(r), dari: angka(isi(r, m.dari))?, sampai: angka(isi(r, m.sampai))?, kadar: None, domain: kode(isi(r, m.domain)) })).filter(|s| s.sampai > s.dari).collect();
                self.geo.len()
            }
            JenisBor::Density => {
                self.density = t.baris.iter().filter(|r| !id(r).is_empty()).filter_map(|r| Some(Sampel { id: id(r), dari: angka(isi(r, m.dari))?, sampai: angka(isi(r, m.sampai))?, kadar: Some(angka(isi(r, m.density)).filter(|v| *v > 0.0)?), domain: String::new() })).filter(|s| s.sampai > s.dari).collect();
                self.density.len()
            }
        };
        if n == 0 { Err(format!("tidak ada baris {} yang terbaca; periksa pilihan kolom", j.nama())) } else { Ok(n) }
    }
}

/// Lintasan satu lubang: stasiun survey dan posisinya menurut minimum curvature.
pub struct Lintasan {
    /// (kedalaman, inklinasi dari vertikal ke bawah dalam radian, azimut dalam radian)
    st: Vec<(f64, f64, f64)>,
    p: Vec<[f64; 3]>,
}
fn arah(i: f64, a: f64) -> [f64; 3] {
    let (si, ci) = libm::sincos(i);
    let (sa, ca) = libm::sincos(a);
    [si * sa, si * ca, -ci]
}
/// Sudut antara dua arah (radian).
fn belok(u: [f64; 3], v: [f64; 3]) -> f64 {
    libm::acos((u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0))
}
/// Perpindahan antara dua stasiun berjarak `l` (minimum curvature: busur lingkaran yang menyinggung kedua arah).
fn langkah(l: f64, u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    let dl = belok(u, v);
    let rf = if dl < 1e-7 { 1.0 } else { 2.0 / dl * libm::tan(dl / 2.0) };
    [0, 1, 2].map(|k| l / 2.0 * (u[k] + v[k]) * rf)
}
impl Lintasan {
    /// `survey` = (kedalaman, dip, azimut) dalam derajat. `turun_positif`: dip positif berarti ke bawah.
    /// Tanpa survey lubang dianggap tegak. Stasiun pertama berlaku sejak collar.
    pub fn baru(collar: [f64; 3], survey: &[(f64, f64, f64)], turun_positif: bool) -> Lintasan {
        let r = std::f64::consts::PI / 180.0;
        let mut st: Vec<(f64, f64, f64)> = survey.iter().filter(|s| s.0 >= 0.0).map(|s| (s.0, (90.0 - if turun_positif { s.1 } else { -s.1 }) * r, s.2 * r)).collect();
        st.sort_by(|a, b| a.0.total_cmp(&b.0));
        st.dedup_by(|b, a| b.0 == a.0);
        match st.first().copied() {
            None => st.push((0.0, 0.0, 0.0)),
            Some(s) if s.0 > 0.0 => st.insert(0, (0.0, s.1, s.2)),
            _ => {}
        }
        let mut p = vec![collar];
        for w in st.windows(2) {
            let (d, q) = (langkah(w[1].0 - w[0].0, arah(w[0].1, w[0].2), arah(w[1].1, w[1].2)), p[p.len() - 1]);
            p.push([q[0] + d[0], q[1] + d[1], q[2] + d[2]]);
        }
        Lintasan { st, p }
    }
    /// Posisi pada kedalaman `d`; di antara stasiun titiknya di busur minimum curvature yang sama, di bawah stasiun terakhir lubang diteruskan lurus.
    pub fn posisi(&self, d: f64) -> [f64; 3] {
        let n = self.st.len();
        let i = self.st.partition_point(|s| s.0 <= d).clamp(1, n) - 1;
        let (a, q) = (self.st[i], self.p[i]);
        let u = arah(a.1, a.2);
        let w = match self.st.get(i + 1) {
            Some(b) => {
                let (t, v) = ((d - a.0) / (b.0 - a.0), arah(b.1, b.2));
                let dl = belok(u, v);
                if dl < 1e-7 {
                    u
                } else {
                    // arah lubang berputar merata di bidang u dan v
                    let (p, q) = (libm::sin((1.0 - t) * dl) / libm::sin(dl), libm::sin(t * dl) / libm::sin(dl));
                    [0, 1, 2].map(|k| p * u[k] + q * v[k])
                }
            }
            None => u,
        };
        let s = langkah(d - a.0, u, w);
        [q[0] + s[0], q[1] + s[1], q[2] + s[2]]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumberDomain {
    /// semua sampel satu domain
    Tanpa,
    /// kolom litologi / domain di tabel assay; tanpa kolom itu, interval tabel geologi yang memuat titik tengah sampel
    Kolom,
    /// wireframe tertutup yang memuat titik tengah sampel; sampel di luar semua wireframe tidak dipakai
    Wireframe,
}
#[derive(Debug, Clone, PartialEq)]
pub struct OpsiKomposit {
    pub panjang: f64,
    /// sisa di ujung domain yang lebih pendek dari bagian ini digabung ke komposit sebelumnya
    pub min_bagian: f64,
    pub domain: SumberDomain,
    /// kode litologi -> nama domain, untuk `SumberDomain::Kolom`; kode yang tidak terdaftar atau bernama kosong tetap memakai kodenya.
    /// Beberapa kode bernama sama menjadi satu domain (mis. SAP dan RSAP -> Saprolit).
    pub gabung: BTreeMap<String, String>,
}
impl Default for OpsiKomposit {
    fn default() -> Self {
        OpsiKomposit { panjang: 1.0, min_bagian: 0.5, domain: SumberDomain::Tanpa, gabung: BTreeMap::new() }
    }
}
/// Catatan pembuatan komposit dari data bor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatatanBor {
    pub lubang: usize,
    /// lubang di assay yang tidak ada di collar
    pub tanpa_collar: usize,
    /// lubang tanpa survey, dianggap tegak
    pub tanpa_survey: usize,
    /// sampel yang titik tengahnya di luar semua wireframe
    pub di_luar: usize,
    /// interval yang mulai sebelum interval sebelumnya selesai
    pub tumpang: usize,
    pub sampel: usize,
}

/// Lintasan tiap lubang dari collar sampai interval terdalam, satu titik tiap 5 m; untuk digambar.
pub fn jejak(b: &DataBor) -> Vec<(String, Vec<[f64; 3]>)> {
    let mut dalam: HashMap<&str, f64> = HashMap::new();
    for (id, d) in b.assay.iter().chain(&b.geo).map(|s| (s.id.as_str(), s.sampai)).chain(b.survey.iter().map(|s| (s.id.as_str(), s.d))) {
        let x = dalam.entry(id).or_default();
        *x = x.max(d);
    }
    let mut survey: HashMap<&str, Vec<(f64, f64, f64)>> = HashMap::new();
    b.survey.iter().for_each(|s| survey.entry(s.id.as_str()).or_default().push((s.d, s.dip, s.az)));
    let turun_positif = !b.survey.is_empty() && b.survey.iter().all(|s| s.dip >= 0.0);
    b.collar
        .iter()
        .filter_map(|c| {
            let d = *dalam.get(c.id.as_str()).filter(|d| **d > 0.0)?;
            let l = Lintasan::baru(c.p, survey.get(c.id.as_str()).map_or(&[][..], |v| v), turun_positif);
            let n = libm::ceil(d / 5.0) as usize;
            Some((c.id.clone(), (0..=n).map(|i| l.posisi(d * i as f64 / n as f64)).collect()))
        })
        .collect()
}

/// Komposit panjang tetap. Tiap rangkaian sampel berurutan dengan domain yang sama dipotong dari atas;
/// kadar = rata-rata berbobot panjang bagian yang ber-assay; posisi = titik tengah komposit di lintasan lubang.
pub fn komposit(b: &DataBor, w: &[Padat], o: &OpsiKomposit) -> Result<(Vec<Komposit>, Catatan, CatatanBor), String> {
    if !b.siap() {
        return Err("collar dan assay harus dibuka dulu".into());
    }
    if !(o.panjang > 0.0) {
        return Err("panjang komposit harus lebih dari 0".into());
    }
    if o.domain == SumberDomain::Wireframe && w.is_empty() {
        return Err("belum ada wireframe tertutup untuk domain".into());
    }
    let collar: HashMap<&str, [f64; 3]> = b.collar.iter().map(|c| (c.id.as_str(), c.p)).collect();
    let mut survey: HashMap<&str, Vec<(f64, f64, f64)>> = HashMap::new();
    b.survey.iter().for_each(|s| survey.entry(s.id.as_str()).or_default().push((s.d, s.dip, s.az)));
    let turun_positif = !b.survey.is_empty() && b.survey.iter().all(|s| s.dip >= 0.0);
    // urutan lubang seperti di tabel assay
    let mut urut: Vec<&str> = vec![];
    let mut per: HashMap<&str, Vec<&Sampel>> = HashMap::new();
    for s in &b.assay {
        per.entry(s.id.as_str()).or_insert_with(|| { urut.push(s.id.as_str()); vec![] }).push(s);
    }
    let mut geo: HashMap<&str, Vec<&Sampel>> = HashMap::new();
    if !b.ada_domain {
        b.geo.iter().for_each(|g| geo.entry(g.id.as_str()).or_default().push(g));
    }
    let mut c = CatatanBor::default();
    let mut hasil = vec![];
    for id in urut {
        let Some(&p0) = collar.get(id) else {
            c.tanpa_collar += 1;
            continue;
        };
        c.lubang += 1;
        let sv = survey.get(id).map_or(&[][..], |v| v.as_slice());
        if sv.is_empty() {
            c.tanpa_survey += 1;
        }
        let l = Lintasan::baru(p0, sv, turun_positif);
        let mut iv = per.remove(id).unwrap_or_default();
        iv.sort_by(|a, b| a.dari.total_cmp(&b.dari));
        c.sampel += iv.len();
        c.tumpang += iv.windows(2).filter(|w| w[1].dari < w[0].sampai - 1e-9).count();
        // (dari, sampai, kadar, domain); None = di luar domain
        let bagian: Vec<(f64, f64, Option<f64>, Option<String>)> = iv
            .iter()
            .map(|s| {
                let d = match o.domain {
                    SumberDomain::Tanpa => Some(String::new()),
                    SumberDomain::Kolom => {
                        let t = (s.dari + s.sampai) / 2.0;
                        let kode = if b.ada_domain { s.domain.as_str() } else { geo.get(id).and_then(|g| g.iter().find(|g| g.dari <= t && t < g.sampai)).map_or("", |g| g.domain.as_str()) };
                        Some(o.gabung.get(kode).filter(|n| !n.trim().is_empty()).map_or(kode, |n| n.trim()).to_string())
                    }
                    SumberDomain::Wireframe => {
                        let t = l.posisi((s.dari + s.sampai) / 2.0);
                        let d = w.iter().find(|w| w.memuat(t)).map(|w| w.nama.clone());
                        c.di_luar += d.is_none() as usize;
                        d
                    }
                };
                (s.dari, s.sampai, s.kadar, d)
            })
            .collect();
        let mut i = 0;
        while i < bagian.len() {
            let Some(dom) = bagian[i].3.clone() else {
                i += 1;
                continue;
            };
            let j = (i..bagian.len()).find(|&j| bagian[j].3.as_ref() != Some(&dom)).unwrap_or(bagian.len());
            let (awal, akhir) = (bagian[i].0, bagian[i..j].iter().map(|s| s.1).fold(f64::MIN, f64::max));
            // (dari, sampai, jumlah kadar x panjang, panjang ber-assay)
            let mut kom: Vec<(f64, f64, f64, f64)> = vec![];
            let n = libm::ceil((akhir - awal) / o.panjang - 1e-9).max(1.0) as usize;
            for k in 0..n {
                let (a, z) = (awal + k as f64 * o.panjang, (awal + (k + 1) as f64 * o.panjang).min(akhir));
                let (mut gl, mut pj) = (0.0, 0.0);
                for s in &bagian[i..j] {
                    let t = s.1.min(z) - s.0.max(a);
                    if let (true, Some(g)) = (t > 0.0, s.2) {
                        gl += g * t;
                        pj += t;
                    }
                }
                match kom.last_mut() {
                    Some(lalu) if z - a < o.min_bagian * o.panjang - 1e-9 => *lalu = (lalu.0, z, lalu.2 + gl, lalu.3 + pj),
                    _ => kom.push((a, z, gl, pj)),
                }
            }
            for (a, z, gl, pj) in kom {
                if pj > 0.0 {
                    hasil.push(Komposit { p: l.posisi((a + z) / 2.0), kadar: gl / pj, domain: dom.clone(), lubang: id.to_string() });
                }
            }
            i = j;
        }
    }
    if hasil.is_empty() {
        return Err(if c.lubang == 0 { "tidak ada Hole ID assay yang cocok dengan collar".into() } else { "tidak ada komposit yang terbentuk; periksa domain dan kolom kadar".to_string() });
    }
    let cat = Catatan { baris: b.assay.len(), tanpa_kadar: b.tanpa_kadar, di_bawah_deteksi: b.di_bawah_deteksi, ..Default::default() };
    Ok((hasil, cat, c))
}

#[cfg(test)]
mod uji {
    use super::*;
    fn tabel(s: &str) -> Tabel {
        Tabel::baca(s.as_bytes()).unwrap()
    }
    #[test]
    fn spasi_bor_dari_collar() {
        let mut b = DataBor::default();
        assert_eq!(b.spasi(), None);
        // kisi 25 m, satu lubang kembar di titik yang sama tidak dihitung sebagai jarak nol
        b.collar = (0..12).map(|i| Collar { id: i.to_string(), p: [(i % 4) as f64 * 25.0, (i / 4) as f64 * 25.0, 0.0] }).collect();
        b.collar.push(Collar { id: "kembar".into(), p: [0.0, 0.0, 5.0] });
        assert_eq!(b.spasi(), Some(25.0));
    }
    #[test]
    fn unsur_lain_dan_density() {
        let mut b = DataBor::default();
        let muat = |b: &mut DataBor, s: &str| { let t = tabel(s); let m = PetaBor::tebak(&t); let j = m.jenis().unwrap(); b.muat(&t, &m, j).unwrap(); j };
        muat(&mut b, "Hole_ID,X,Y,Z\nA,0,0,100");
        muat(&mut b, "Hole_ID,From,To,Au,Ag,Lith,SampleNo\nA,0,1,1,10,OX,1\nA,1,2,3,-99,OX,2\nA,2,4,5,30,FR,3");
        assert_eq!(b.lain.iter().map(|l| (l.kolom_kadar.as_str(), l.tanpa_kadar)).collect::<Vec<_>>(), [("Ag", 1)]);
        let o = OpsiKomposit { panjang: 2.0, domain: SumberDomain::Kolom, ..Default::default() };
        let ag: Vec<(f64, f64)> = komposit(&b.unsur_lain(0), &[], &o).unwrap().0.iter().map(|k| (k.p[2], k.kadar)).collect();
        assert_eq!(ag, [(99.0, 10.0), (97.0, 30.0)]);
        assert!(b.komposit_density(&[], &o).is_empty());
        // tabel density terpisah: litologinya ikut interval assay
        assert_eq!(muat(&mut b, "Hole_ID,From,To,SG\nA,0.5,0.7,2.1\nA,3,3.2,2.7\nA,3.5,3.6,0"), JenisBor::Density);
        let d: Vec<(f64, String)> = b.komposit_density(&[], &o).into_iter().map(|k| (k.kadar, k.domain)).collect();
        assert_eq!(d, [(2.1, "OX".to_string()), (2.7, "FR".to_string())]);
    }
    #[test]
    fn jenis_tabel_ditebak() {
        let j = |s| PetaBor::tebak(&tabel(s)).jenis();
        assert_eq!(j("Hole_ID,Easting,Northing,RL,Total_Depth\nA,1,2,3,50"), Some(JenisBor::Collar));
        assert_eq!(j("BHID,Depth,Dip,Azimuth\nA,0,-60,90"), Some(JenisBor::Survey));
        assert_eq!(j("HoleID,From,To,Ni,Lith\nA,0,1,1.2,LIM"), Some(JenisBor::Assay));
        assert_eq!(j("depth_from,depth_to,hole_id,rock,samp_id\n0,2,A,S2,"), Some(JenisBor::Geologi));
        assert_eq!(j("depth_from,depth_to,gold,hole_id,samp_id\n0,2,0.03,A,W1"), Some(JenisBor::Assay));
        // komposit yang sudah berkoordinat bukan tabel bor mentah
        assert_eq!(j("HoleID,X,Y,Z,Au\nA,1,2,3,1.2"), None);
        let m = PetaBor::tebak(&tabel("HoleID,From,To,Ni,Lith\nA,0,1,1.2,LIM"));
        assert_eq!((m.kadar, m.domain), (Some(3), Some(4)));
    }
    /// Angka pembanding dihitung terpisah dengan rumus baku minimum curvature (Python, presisi ganda).
    #[test]
    fn desurvey_minimum_curvature() {
        let l = Lintasan::baru([1000.0, 2000.0, 300.0], &[(0.0, -60.0, 90.0), (50.0, -55.0, 100.0), (100.0, -50.0, 110.0)], false);
        let dekat = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        assert!(dekat(l.posisi(50.0), [1026.6578871402794, 1997.5065899000356, 257.8130797951835]), "{:?}", l.posisi(50.0));
        assert!(dekat(l.posisi(100.0), [1055.9259911344075, 1989.5078558988223, 218.12082270006653]), "{:?}", l.posisi(100.0));
        // di bawah stasiun terakhir lubang lurus
        let (a, b) = (l.posisi(100.0), l.posisi(110.0));
        let r = std::f64::consts::PI / 180.0;
        assert!(dekat(b, [a[0] + 10.0 * libm::cos(50.0 * r) * libm::sin(110.0 * r), a[1] + 10.0 * libm::cos(50.0 * r) * libm::cos(110.0 * r), a[2] - 10.0 * libm::sin(50.0 * r)]));
        // tanpa survey = tegak; dip positif ke bawah bila diminta
        assert!(dekat(Lintasan::baru([0.0; 3], &[], false).posisi(12.5), [0.0, 0.0, -12.5]));
        assert!(dekat(Lintasan::baru([0.0; 3], &[(0.0, 90.0, 0.0)], true).posisi(12.5), [0.0, 0.0, -12.5]));
        // azimut 350 → 10 lewat utara, bukan lewat selatan
        let u = Lintasan::baru([0.0; 3], &[(0.0, -45.0, 350.0), (100.0, -45.0, 10.0)], false).posisi(50.0);
        assert!(u[1] > 30.0, "{u:?}");
    }
    /// Lengkung 60 derajat dalam 100 m dibandingkan dengan rumus lingkaran: posisi = R (sin t, 1 - cos t) searah u dan tegak lurusnya.
    #[test]
    fn posisi_di_antara_stasiun_di_busur() {
        for (a, b) in [((-90.0, 0.0), (-30.0, 45.0)), ((-60.0, 90.0), (-60.0, 250.0)), ((-10.0, 350.0), (-5.0, 50.0))] {
            let l = Lintasan::baru([10.0, 20.0, 30.0], &[(0.0, a.0, a.1), (100.0, b.0, b.1)], false);
            let r = std::f64::consts::PI / 180.0;
            let arah = |(dip, az): (f64, f64)| [libm::cos(dip * r) * libm::sin(az * r), libm::cos(dip * r) * libm::cos(az * r), libm::sin(dip * r)];
            let (u, v) = (arah(a), arah(b));
            let c = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
            let (dl, s) = (libm::acos(c), libm::sqrt(1.0 - c * c));
            for d in [0.0, 12.5, 50.0, 87.0, 100.0] {
                let (t, jari) = (dl * d / 100.0, 100.0 / dl);
                let benar = [0, 1, 2].map(|k| [10.0, 20.0, 30.0][k] + jari * (libm::sin(t) * u[k] + (1.0 - libm::cos(t)) * (v[k] - c * u[k]) / s));
                let p = l.posisi(d);
                assert!((0..3).all(|k| (p[k] - benar[k]).abs() < 1e-9), "{a:?} {b:?} {d}: {p:?} {benar:?}");
            }
        }
    }
    fn data() -> DataBor {
        let mut b = DataBor::default();
        let c = tabel("Hole_ID,X,Y,Z,Depth\nA,100,200,50,10\nB,110,200,50,10");
        let a = tabel("Hole_ID,From,To,Ni,Lith\nA,0,1,1,LIM\nA,1,2,3,LIM\nA,2,2.5,5,LIM\nA,2.5,4,2,SAP\nA,4,5,-1,SAP\nA,5,6.2,4,SAP\nB,0,1,<0.02,LIM\nC,0,1,9,LIM");
        b.muat(&c, &PetaBor::tebak(&c), JenisBor::Collar).unwrap();
        b.muat(&a, &PetaBor::tebak(&a), JenisBor::Assay).unwrap();
        b
    }
    #[test]
    fn komposit_panjang_tetap_di_dalam_domain() {
        let b = data();
        assert_eq!((b.kolom_kadar.as_str(), b.ada_domain, b.di_bawah_deteksi, b.tanpa_kadar), ("Ni", true, 1, 1));
        let (k, cat, c) = komposit(&b, &[], &OpsiKomposit { panjang: 2.0, min_bagian: 0.5, domain: SumberDomain::Kolom, ..Default::default() }).unwrap();
        assert_eq!(c, CatatanBor { lubang: 2, tanpa_collar: 1, tanpa_survey: 2, di_luar: 0, tumpang: 0, sampel: 7 });
        assert_eq!((cat.baris, cat.tanpa_kadar, cat.di_bawah_deteksi), (8, 1, 1));
        let r: Vec<(&str, &str, f64, f64)> = k.iter().map(|k| (k.lubang.as_str(), k.domain.as_str(), k.p[2], k.kadar)).collect();
        // A-LIM 0-2,5: komposit 0-2 = (1+3)/2; sisa 0,5 m < 1 m digabung → 0-2,5 = (1+3+2,5)/2,5
        // A-SAP 2,5-6,2: 2,5-4,5 hanya 1,5 m ber-assay (kadar 2); 4,5-6,2 = 1,2 m ber-assay (kadar 4), 0,5 m tanpa assay
        assert_eq!(r.len(), 4);
        let dekat = |a: (&str, &str, f64, f64), b: (&str, &str, f64, f64)| a.0 == b.0 && a.1 == b.1 && (a.2 - b.2).abs() < 1e-9 && (a.3 - b.3).abs() < 1e-9;
        assert!(dekat(r[0], ("A", "LIM", 50.0 - 1.25, 6.5 / 2.5)), "{:?}", r[0]);
        assert!(dekat(r[1], ("A", "SAP", 50.0 - 3.5, 2.0)), "{:?}", r[1]);
        assert!(dekat(r[2], ("A", "SAP", 50.0 - 5.35, 4.0)), "{:?}", r[2]);
        assert!(dekat(r[3], ("B", "LIM", 50.0 - 0.5, 0.01)), "{:?}", r[3]);
        // tanpa domain, 1 m: 0-6,2 → 6 potong (sisa 0,2 m digabung), potong 4-5 tanpa assay tidak menjadi komposit
        let (k1, _, _) = komposit(&b, &[], &OpsiKomposit { panjang: 1.0, min_bagian: 0.5, domain: SumberDomain::Tanpa, ..Default::default() }).unwrap();
        assert_eq!(k1.iter().filter(|k| k.lubang == "A").map(|k| k.kadar).collect::<Vec<_>>(), [1.0, 3.0, 3.5, 2.0, 4.0]);
        assert!(k1.iter().all(|k| k.domain.is_empty()));
    }
    #[test]
    fn domain_dari_tabel_geologi() {
        let mut b = DataBor::default();
        let c = tabel("Hole_ID,X,Y,Z,Depth\nA,100,200,50,10");
        let a = tabel("Hole_ID,Sample_ID,From,To,Ni\nA,s1,0,1,1\nA,s2,1,2,3\nA,s3,2,3,5\nA,s4,3,4,7");
        let g = tabel("Hole_ID,Sample_ID,From,To,Lithology\nA,g1,0,1.6,LIM\nA,g2,1.6,3,SAP");
        for (t, j) in [(&c, JenisBor::Collar), (&a, JenisBor::Assay), (&g, JenisBor::Geologi)] {
            let m = PetaBor::tebak(t);
            assert_eq!(m.jenis(), Some(j));
            b.muat(t, &m, j).unwrap();
        }
        assert!(!b.ada_domain && b.punya_domain());
        let (k, _, _) = komposit(&b, &[], &OpsiKomposit { panjang: 2.0, min_bagian: 0.5, domain: SumberDomain::Kolom, ..Default::default() }).unwrap();
        // titik tengah sampel: 0,5 dan 1,5 di LIM; 2,5 di SAP; 3,5 di luar tabel geologi = domain kosong
        let r: Vec<(&str, f64)> = k.iter().map(|k| (k.domain.as_str(), k.kadar)).collect();
        assert_eq!(r, [("LIM", 2.0), ("SAP", 5.0), ("", 7.0)]);
        // LIM dan SAP digabung: 0-3 m satu domain, komposit 0-2 dan 2-3; nama kosong berarti tetap kodenya
        assert_eq!(b.kode(), [("LIM".to_string(), 1), ("SAP".to_string(), 1)]);
        let gabung = BTreeMap::from([("LIM".to_string(), "Bijih".to_string()), ("SAP".to_string(), " Bijih ".to_string())]);
        let (k, _, _) = komposit(&b, &[], &OpsiKomposit { panjang: 2.0, min_bagian: 0.5, domain: SumberDomain::Kolom, gabung }).unwrap();
        assert_eq!(k.iter().map(|k| (k.domain.as_str(), k.kadar)).collect::<Vec<_>>(), [("Bijih", 2.0), ("Bijih", 5.0), ("", 7.0)]);
        let gabung = BTreeMap::from([("LIM".to_string(), String::new())]);
        let (k, _, _) = komposit(&b, &[], &OpsiKomposit { panjang: 2.0, min_bagian: 0.5, domain: SumberDomain::Kolom, gabung }).unwrap();
        assert_eq!(k.iter().map(|k| k.domain.as_str()).collect::<Vec<_>>(), ["LIM", "SAP", ""]);
    }
    #[test]
    fn domain_dari_wireframe() {
        let b = data();
        // balok memuat RL 47,6 – 49,9 di sekitar lubang A saja
        let mut w = Padat::baru(&crate::padat::balok([95.0, 195.0, 47.6], [105.0, 205.0, 49.9]));
        w.nama = "ZONA".into();
        assert!(komposit(&b, &[], &OpsiKomposit { domain: SumberDomain::Wireframe, ..Default::default() }).is_err());
        let (k, _, c) = komposit(&b, &[w], &OpsiKomposit { panjang: 5.0, min_bagian: 0.5, domain: SumberDomain::Wireframe, ..Default::default() }).unwrap();
        // titik tengah sampel A di dalam: 0,5 dan 1,5 (RL 49,5 dan 48,5) serta 2,25 (RL 47,75); sisanya dan lubang B di luar
        assert_eq!((k.len(), c.di_luar), (1, 4));
        assert!(k[0].domain == "ZONA" && (k[0].kadar - 6.5 / 2.5).abs() < 1e-9 && (k[0].p[2] - 48.75).abs() < 1e-9);
    }
}
