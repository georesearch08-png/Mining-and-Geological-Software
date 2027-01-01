//! Uniform conditioning (UC) dan localised uniform conditioning (LUC, Abzalov 2006): kadar dan tonase SMU di dalam panel.
//!
//! Panel = kotak berisi beberapa SMU, dipotong domain: hanya blok berkadar di dalam domain yang dihitung, jadi panel yang terisi
//! sebagian memakai volume isinya. Panel ditaksir sendiri dengan ordinary kriging dari komposit terdekat. Pada discrete Gaussian model
//! kadar SMU = phi_r(Y) dengan Y | panel ~ N(m, 1 - (S/r)^2); S dari varians taksiran panel, dan m dicari supaya rata-rata SMU sama
//! dengan taksiran panel. Dengan information effect, r diganti koefisien taksiran grade control (`info.rs`). LUC membagi sebaran itu menurut tonase ke SMU di dalam panel, menurut urutan kadar krigingnya.
use crate::bm::Sumbu;
use crate::data::{Blok, Komposit};
use crate::dukungan::{Anam, cdf, rata_var};
use crate::hitung::{Hasil, Par, Tanda, Titik, dekat_blok, satuan};
use crate::kriging::{cholesky, maju, sejajar, titik_blok};
use crate::pohon::Pohon;
use crate::vario::Variogram;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParLuc {
    /// SMU per panel ke arah x, y, z; `None` = otomatis dari spasi bor
    pub panel: Option<[u32; 3]>,
    /// komposit terdekat untuk menaksir satu panel
    pub maks: usize,
}
impl Default for ParLuc {
    fn default() -> Self {
        ParLuc { panel: None, maks: 60 }
    }
}
pub const MAKS_KOMPOSIT: usize = 150;
/// SMU per panel yang dituju ukuran otomatis
const ISI: usize = 8;
/// kelas gaussian sebaran SMU
const KELAS: usize = 900;
const Y: f64 = 9.0;

#[derive(Debug, Clone)]
pub struct Panel {
    /// nomor domain di `HasilLuc::domain`
    pub domain: usize,
    /// titik berat isinya
    pub p: [f64; 3],
    pub ton: f64,
    /// taksiran panel
    pub kadar: f64,
    pub smu: usize,
    pub uc: Vec<Titik>,
}
#[derive(Debug, Clone)]
pub struct LucDomain {
    pub nama: String,
    pub panel: usize,
    /// median jumlah SMU per panel
    pub isi: usize,
    /// koefisien support SMU (dengan information effect bila dihitung) dan panel
    pub r: f64,
    pub s: f64,
    pub rata_panel: f64,
    pub rata_kriging: f64,
    pub uc: Vec<Titik>,
    pub luc: Vec<Titik>,
}
#[derive(Debug, Clone)]
pub struct HasilLuc {
    /// SMU per panel yang dipakai
    pub kali: [u32; 3],
    pub maks: usize,
    /// spasi grade control bila information effect dihitung
    pub info: Option<[f64; 3]>,
    pub cutoff: Vec<f64>,
    pub domain: Vec<LucDomain>,
    pub uc: Vec<Titik>,
    pub luc: Vec<Titik>,
    pub panel: Vec<Panel>,
    /// kadar LUC tiap blok; NaN = tidak dihitung
    pub blok: Vec<f32>,
    /// nomor panel tiap blok, mulai 1; 0 = tidak dihitung
    pub panel_blok: Vec<u32>,
    /// bagian volume dari blok yang lebih besar daripada SMU
    pub kasar: f64,
    pub lewat: Vec<(String, String)>,
}

impl HasilLuc {
    /// Nomor panel tiap blok sebagai atribut; NaN = tidak dihitung.
    pub fn nomor(&self) -> Vec<f64> {
        self.panel_blok.iter().map(|&n| if n == 0 { f64::NAN } else { n as f64 }).collect()
    }
}

/// Satu SMU (atau blok yang lebih besar): blok-bloknya, tonase, dan kadar kriging.
struct Smu {
    blok: Vec<usize>,
    ton: f64,
    kadar: f64,
}
struct Domain {
    nama: String,
    v: Variogram,
    sumbu: [[f64; 3]; 3],
    putar: Option<Sumbu>,
    data: Vec<[f64; 3]>,
    kadar: Vec<f64>,
    pohon: Pohon,
    anam: Anam,
    r: f64,
    panel: Vec<Vec<Smu>>,
}
/// Anamorfosis SMU pada kisi gaussian yang tetap.
struct Kisi {
    r: f64,
    z: Vec<f64>,
}
const H: f64 = 2.0 * Y / KELAS as f64;
impl Kisi {
    fn baru(a: &Anam, r: f64) -> Kisi {
        Kisi { r, z: (0..KELAS).map(|i| a.blok(-Y + (i as f64 + 0.5) * H, r)).collect() }
    }
    /// Sebaran SMU sebuah panel berkadar rata-rata `kadar`.
    fn sebaran<'a>(&'a self, a: &Anam, s: f64, kadar: f64) -> Sebaran<'a> {
        // E[phi_r(m + sd U)] = phi pada rata-rata r m dan varians 1 - s^2; naik terhadap m
        let (sd, luar) = ((1.0 - (s / self.r).powi(2)).max(1e-9).sqrt(), (1.0 - s * s).max(1e-12).sqrt());
        let (mut lo, mut hi) = (-Y, Y);
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            if a.rata(self.r * m, luar) < kadar { lo = m } else { hi = m }
        }
        let m = 0.5 * (lo + hi);
        // proporsi dan metal di bawah tepi atas tiap kelas
        let (mut p, mut q) = (vec![0.0; KELAS + 1], vec![0.0; KELAS + 1]);
        for i in 0..KELAS {
            p[i + 1] = if i + 1 == KELAS { 1.0 } else { cdf((-Y + (i + 1) as f64 * H - m) / sd) };
            q[i + 1] = q[i] + (p[i + 1] - p[i]) * self.z[i];
        }
        // sisa pembulatan, atau kadar panel di luar jangkauan data: rata-ratanya tetap kadar panel
        let g = if q[KELAS] > 0.0 { kadar / q[KELAS] } else { 1.0 };
        Sebaran { z: &self.z, g, p, q }
    }
}
struct Sebaran<'a> {
    z: &'a [f64],
    g: f64,
    p: Vec<f64>,
    q: Vec<f64>,
}
impl Sebaran<'_> {
    /// Metal per ton panel di bawah proporsi `p`.
    fn metal(&self, p: f64) -> f64 {
        let i = self.p.partition_point(|x| *x < p).clamp(1, KELAS);
        let (a, b) = (self.p[i - 1], self.p[i]);
        let u = if b > a { ((p - a) / (b - a)).clamp(0.0, 1.0) } else { 1.0 };
        self.g * (self.q[i - 1] + u * (self.q[i] - self.q[i - 1]))
    }
    /// (proporsi tonase, metal per ton panel) di atas cut-off.
    fn di_atas(&self, zc: f64) -> (f64, f64) {
        let c = zc / self.g;
        let i = self.z.partition_point(|x| *x < c);
        // kadar berada di tengah kelas, proporsi di tepinya
        let tengah = |i: usize| 0.5 * (self.p[i] + self.p[i + 1]);
        let p = if i == 0 {
            0.0
        } else if i == KELAS {
            1.0
        } else {
            let (a, b) = (self.z[i - 1], self.z[i]);
            tengah(i - 1) + (c - a) / (b - a) * (tengah(i) - tengah(i - 1))
        };
        (1.0 - p, (self.metal(1.0) - self.metal(p)).max(0.0))
    }
}

/// Uniform conditioning bertahap, supaya layar tetap hidup selama berjalan.
pub struct Luc {
    par: ParLuc,
    cutoff: Vec<f64>,
    domain: Vec<Domain>,
    /// kadar panel domain yang sedang dikerjakan
    antre: Vec<f64>,
    /// domain dan panel berikutnya
    kini: (usize, usize),
    /// pusat dan ukuran tiap blok
    p: Vec<([f64; 3], [f64; 3])>,
    hasil: HasilLuc,
}
impl Luc {
    /// `h` = hasil `hitung` dari data dan parameter yang sama. `asal` = titik asal kisi blok; `None` = dari letak blok terbesar.
    /// `spasi` = spasi bor, untuk ukuran panel otomatis.
    pub fn siapkan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, h: &Hasil, asal: Option<[f64; 3]>, spasi: Option<f64>) -> Result<Luc, String> {
        if par.luc.maks < 5 || par.luc.maks > MAKS_KOMPOSIT || par.luc.panel.is_some_and(|p| p.contains(&0)) {
            return Err(format!("panel paling sedikit 1 SMU ke tiap arah, dan maksimum komposit 5 sampai {MAKS_KOMPOSIT}"));
        }
        let sumbu_model = par.putar;
        let ke_model = |p: [f64; 3]| sumbu_model.map_or(p, |r| [0, 1, 2].map(|k| r[0][k] * p[0] + r[1][k] * p[1] + r[2][k] * p[2]));
        let vol = |i: usize| b[i].uk[0] * b[i].uk[1] * b[i].uk[2];
        let berkadar = || (0..b.len()).filter(|&i| b[i].kadar.is_some() && t.blok[i].is_some());
        let acuan = match asal {
            Some(a) => ke_model(a),
            None => {
                let i = berkadar().max_by(|&i, &j| vol(i).total_cmp(&vol(j)).then(j.cmp(&i))).ok_or("tidak ada blok berkadar")?;
                let p = ke_model(b[i].p);
                [0, 1, 2].map(|k| p[k] - b[i].uk[k] / 2.0)
            }
        };
        let sel = |i: usize| { let p = ke_model(b[i].p); [0, 1, 2].map(|k| libm::floor((p[k] - acuan[k]) / par.smu[k] + 1e-9) as i64) };
        let min = berkadar().map(sel).fold([i64::MAX; 3], |a, c| [0, 1, 2].map(|k| a[k].min(c[k])));
        // SMU per domain; `sel` dihitung dari sudut terendah supaya panel mulai di tepi model
        let mut smu: Vec<BTreeMap<[i64; 3], Smu>> = (0..t.nama.len()).map(|_| BTreeMap::new()).collect();
        for i in berkadar() {
            let d = t.blok[i].unwrap() as usize;
            let c = sel(i);
            let density = b[i].density.unwrap_or_else(|| par.domain.get(&t.nama[d]).map_or(1.0, |p| p.density));
            let s = smu[d].entry([0, 1, 2].map(|k| c[k] - min[k])).or_insert(Smu { blok: vec![], ton: 0.0, kadar: 0.0 });
            let w = vol(i) * density;
            s.kadar = (s.kadar * s.ton + w * b[i].kadar.unwrap()) / (s.ton + w);
            s.ton += w;
            s.blok.push(i);
        }
        let panel_dari = |c: &[i64; 3], n: [u32; 3]| [0, 1, 2].map(|k| c[k] / n[k] as i64);
        let isi = |n: [u32; 3]| -> usize {
            let mut m: BTreeMap<(usize, [i64; 3]), usize> = BTreeMap::new();
            smu.iter().enumerate().flat_map(|(d, s)| s.keys().map(move |c| (d, c))).for_each(|(d, c)| *m.entry((d, panel_dari(c, n))).or_default() += 1);
            median(m.into_values().collect())
        };
        let kali = par.luc.panel.unwrap_or_else(|| {
            let n = |k: usize| spasi.map_or(4.0, |s| (s / par.smu[k]).round()).clamp(2.0, 100.0) as u32;
            let mut u = [n(0), n(1), 1];
            while u[2] < n(2) && isi(u) < ISI {
                u[2] += 1;
            }
            u
        });
        let kosong = vec![Titik::default(); h.cutoff.len()];
        let kasar = berkadar().filter(|&i| (0..3).any(|k| b[i].uk[k] > par.smu[k] * 1.001)).map(vol).sum::<f64>() / berkadar().map(vol).sum::<f64>() + 0.0;
        let hasil = HasilLuc { kali, maks: par.luc.maks, info: par.info, cutoff: h.cutoff.clone(), domain: vec![], uc: kosong.clone(), luc: kosong, panel: vec![], blok: vec![f32::NAN; b.len()], panel_blok: vec![0; b.len()], kasar, lewat: h.lewat.clone() };
        let mut o = Luc { par: par.luc, cutoff: h.cutoff.clone(), domain: vec![], antre: vec![], kini: (0, 0), p: b.iter().map(|b| (b.p, b.uk)).collect(), hasil };
        for d in &h.domain {
            let no = t.nama.iter().position(|n| *n == d.nama).ok_or("domain berubah sejak Hitung")?;
            let p = &par.domain[&d.nama];
            let c = dekat_blok(k, b, t, no as u16, p, true);
            let sumbu = p.vario.sumbu();
            let mut panel: BTreeMap<[i64; 3], Vec<Smu>> = BTreeMap::new();
            for (c, s) in std::mem::take(&mut smu[no]) {
                panel.entry(panel_dari(&c, kali)).or_default().push(s);
            }
            let anam = Anam::baru(&c.bobot(b));
            let pohon = Pohon::baru(c.titik.iter().map(|q| satuan(&p.vario, &sumbu, *q)));
            o.domain.push(Domain { nama: d.nama.clone(), v: p.vario.clone(), sumbu, putar: par.putar, data: c.titik, kadar: c.kadar, pohon, anam, r: d.info.map_or(d.r, |i| i.1), panel: panel.into_values().collect() });
        }
        Ok(o)
    }
    pub fn kemajuan(&self) -> f64 {
        let n: usize = self.domain.iter().map(|d| d.panel.len()).sum();
        (self.domain[..self.kini.0].iter().map(|d| d.panel.len()).sum::<usize>() + self.kini.1) as f64 / n.max(1) as f64
    }
    /// Mengerjakan paling banyak `n` panel berikutnya; benar bila semuanya selesai.
    pub fn jalan(&mut self, n: usize) -> bool {
        let Some(d) = self.domain.get(self.kini.0) else { return true };
        let ini: Vec<usize> = (self.kini.1..(self.kini.1 + n).min(d.panel.len())).collect();
        self.antre.extend(sejajar(&ini, |i| d.taksir(&d.panel[i], &self.p, self.par.maks)));
        self.kini.1 += ini.len();
        if self.kini.1 < d.panel.len() {
            return false;
        }
        let ton = |p: &[Smu]| p.iter().map(|s| s.ton).sum::<f64>();
        let kadar = std::mem::take(&mut self.antre);
        let (rata_panel, var) = rata_var(d.panel.iter().zip(&kadar).map(|(p, z)| (*z, ton(p))));
        // panel tidak bisa lebih beragam daripada SMU di dalamnya
        let s = d.anam.koefisien(var).min(0.999 * d.r);
        let kisi = Kisi::baru(&d.anam, d.r);
        let semua: Vec<usize> = (0..d.panel.len()).collect();
        let hasil = sejajar(&semua, |i| {
            let (p, w) = (&d.panel[i], ton(&d.panel[i]));
            let x = kisi.sebaran(&d.anam, s, kadar[i]);
            let uc: Vec<Titik> = self.cutoff.iter().map(|c| x.di_atas(*c)).map(|(t, q)| Titik { ton: t * w, metal: q * w }).collect();
            // SMU menurut kadar kriging naik; masing-masing mendapat rata-rata bagian sebaran selebar tonasenya
            let mut urut: Vec<usize> = (0..p.len()).collect();
            urut.sort_by(|a, b| p[*a].kadar.total_cmp(&p[*b].kadar));
            let (mut z, mut lalu, mut metal) = (vec![0.0; p.len()], 0.0, 0.0);
            for (n, j) in urut.iter().enumerate() {
                lalu += p[*j].ton / w;
                let q = x.metal(if n + 1 == p.len() { 1.0 } else { lalu });
                z[*j] = (q - metal) * w / p[*j].ton;
                metal = q;
            }
            (uc, z)
        });
        let h = &mut self.hasil;
        let kosong = vec![Titik::default(); self.cutoff.len()];
        let (mut uc, mut luc) = (kosong.clone(), kosong);
        let (mut mk, mut mt) = (0.0, 0.0);
        for ((p, z), (u, l)) in d.panel.iter().zip(&kadar).zip(hasil) {
            tambah(&mut uc, &u);
            let mut titik = [0.0; 3];
            for (s, l) in p.iter().zip(l) {
                for &i in &s.blok {
                    (h.blok[i], h.panel_blok[i]) = (l as f32, h.panel.len() as u32 + 1);
                    (0..3).for_each(|k| titik[k] += self.p[i].0[k] * s.ton / s.blok.len() as f64);
                }
                for (a, _) in luc.iter_mut().zip(&self.cutoff).filter(|x| l >= *x.1) {
                    a.ton += s.ton;
                    a.metal += s.ton * l;
                }
                (mk, mt) = (mk + s.ton * s.kadar, mt + s.ton);
            }
            h.panel.push(Panel { domain: h.domain.len(), p: titik.map(|x| x / ton(p)), ton: ton(p), kadar: *z, smu: p.len(), uc: u });
        }
        tambah(&mut h.uc, &uc);
        tambah(&mut h.luc, &luc);
        h.domain.push(LucDomain { nama: d.nama.clone(), panel: d.panel.len(), isi: median(d.panel.iter().map(|p| p.len()).collect()), r: d.r, s, rata_panel, rata_kriging: mk / mt, uc, luc });
        self.kini = (self.kini.0 + 1, 0);
        self.kini.0 == self.domain.len()
    }
    pub fn selesai(self) -> HasilLuc {
        self.hasil
    }
}
fn tambah(a: &mut [Titik], b: &[Titik]) {
    for (a, b) in a.iter_mut().zip(b) {
        a.ton += b.ton;
        a.metal += b.metal;
    }
}
fn median(mut v: Vec<usize>) -> usize {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}
impl Domain {
    /// Ordinary kriging rata-rata isi panel dari `maks` komposit terdekat.
    fn taksir(&self, panel: &[Smu], blok: &[([f64; 3], [f64; 3])], maks: usize) -> f64 {
        let l = || panel.iter().flat_map(|s| s.blok.iter().map(|&i| blok[i]));
        let n = l().count();
        let sisi = if n <= 8 { 3 } else if n <= 40 { 2 } else { 1 };
        let titik: Vec<([f64; 3], f64)> = l().flat_map(|(p, uk)| { let w = uk[0] * uk[1] * uk[2]; titik_blok(p, uk, sisi, &self.putar).into_iter().map(move |t| (t, w)) }).collect();
        let w: f64 = titik.iter().map(|t| t.1).sum();
        let pusat = [0, 1, 2].map(|k| titik.iter().map(|t| t.0[k] * t.1).sum::<f64>() / w);
        let l = self.pohon.terdekat_n(satuan(&self.v, &self.sumbu, pusat), maks);
        let m = l.len();
        let kov = |a: [f64; 3], b: [f64; 3]| self.v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], &self.sumbu);
        let mut k = vec![0.0; m * m];
        for i in 0..m {
            for j in 0..=i {
                k[i * m + j] = kov(self.data[l[i]], self.data[l[j]]);
            }
            k[i * m + i] += self.v.nugget + 1e-9 * self.v.sill();
        }
        cholesky(&mut k, m);
        let mut u: Vec<f64> = l.iter().map(|&i| titik.iter().map(|t| t.1 * kov(t.0, self.data[i])).sum::<f64>() / w).collect();
        let (mut v, mut z) = (vec![1.0; m], l.iter().map(|&i| self.kadar[i]).collect::<Vec<_>>());
        [&mut u, &mut v, &mut z].into_iter().for_each(|b| maju(&k, m, b));
        let kali = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        // bobot negatif bisa membuat kadar di bawah nol
        (kali(&u, &z) + kali(&v, &z) * (1.0 - kali(&u, &v)) / kali(&v, &v)).max(0.0)
    }
}
