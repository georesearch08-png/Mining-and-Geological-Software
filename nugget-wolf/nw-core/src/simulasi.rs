//! Simulasi bersyarat kadar blok dengan turning bands atau Sequential Gaussian Simulation (`sgs`), untuk rentang P10 / P50 / P90 grade-tonase.
//!
//! Komposit (sesudah top-cut dan decluster) diubah ke normal score, medan gaussian disimulasikan di titik-titik di dalam blok dan
//! dikondisikan ke komposit dengan simple kriging, lalu dikembalikan ke kadar dan dirata-ratakan. Nugget di dalam blok
//! dirata-ratakan tepat (nilai harapan), sama dengan anggapan di `faktor_f`.
//! Variogram dan volume domain dianggap pasti, jadi rentang P10-P90 agak terlalu sempit: pada 40 endapan buatan (dua vein, 145 lubang)
//! tonase dan metal sebenarnya berada di dalamnya 71 %, bukan 80 %.
use crate::data::{Blok, Komposit};
use crate::dukungan::{Anam, kuantil, rata_var};
use crate::hitung::{Hasil, Par, ParDomain, Tanda, Titik, dekat_blok, satuan};
use crate::kriging::{cholesky, maju, sejajar, titik_blok};
use crate::pohon::Pohon;
use crate::sgs::{self, Sgs};
use crate::vario::{Jenis, Variogram};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CaraSim {
    #[default]
    TurningBands,
    Sgs,
}
impl CaraSim {
    pub const SEMUA: [CaraSim; 2] = [CaraSim::TurningBands, CaraSim::Sgs];
    pub fn nama(self) -> &'static str {
        match self {
            CaraSim::TurningBands => "Turning Bands",
            CaraSim::Sgs => "Sequential Gaussian",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParSim {
    pub realisasi: usize,
    pub benih: u64,
    #[serde(default)]
    pub cara: CaraSim,
}
impl Default for ParSim {
    fn default() -> Self {
        ParSim { realisasi: 100, benih: 1, cara: CaraSim::TurningBands }
    }
}
pub const MIN_REALISASI: usize = 20;
pub const MAKS_REALISASI: usize = 500;

/// garis turning bands per struktur variogram, per realisasi
const GARIS: usize = 100;
/// komposit terdekat untuk pengondisian
const TETANGGA: usize = 40;
/// titik per sisi blok
const SISI: usize = 3;

/// SplitMix64
#[derive(Clone)]
pub(crate) struct Acak(pub(crate) u64);
impl Acak {
    pub(crate) fn bulat(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// (0, 1)
    fn u(&mut self) -> f64 {
        ((self.bulat() >> 12) as f64 + 0.5) / (1u64 << 52) as f64
    }
    pub(crate) fn n(&mut self) -> f64 {
        libm::sqrt(-2.0 * libm::log(self.u())) * libm::cos(std::f64::consts::TAU * self.u())
    }
}

/// Satu garis: proses acak 1D sepanjang `k . p`.
struct Garis {
    k: [f64; 3],
    geser: f64,
    amp: f64,
    /// None = gelombang kosinus (struktur Gaussian)
    benih: Option<u64>,
}
impl Garis {
    fn di(&self, p: [f64; 3]) -> f64 {
        let x = self.k[0] * p[0] + self.k[1] * p[1] + self.k[2] * p[2] + self.geser;
        match self.benih {
            // ruas sepanjang satu satuan, isinya garis miring bertanda acak: kovarians 1 - 3h + 2h^3,
            // yaitu proyeksi 1D dari spherical 3D. Pergeseran besar menjaga x > 0, jadi pemotongan = floor
            Some(b) => {
                let i = x as i64;
                let v = self.amp * (x - i as f64 - 0.5);
                if ((i as u64 ^ b).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 63 == 0 { v } else { -v }
            }
            None => self.amp * libm::cos(x),
        }
    }
}
/// Garis untuk seluruh struktur `v` (tanpa nugget).
fn garis(a: &mut Acak, v: &Variogram) -> Vec<Garis> {
    let s = v.sumbu();
    let mut o = vec![];
    for t in v.struktur.iter().filter(|t| t.sill > 0.0) {
        for _ in 0..GARIS {
            let g = [a.n(), a.n(), a.n()];
            let (skala, amp, geser, benih) = match t.jenis {
                Jenis::Gaussian => (libm::sqrt(6.0), 2f64.sqrt(), std::f64::consts::TAU * a.u(), None),
                j => {
                    // exp(-r) = campuran spherical dengan range berbobot (a exp(-a) + a^2 exp(-a)) / 3
                    let r = if j == Jenis::Exponential {
                        let k = if a.u() < 1.0 / 3.0 { 2 } else { 3 };
                        -(0..k).map(|_| libm::log(a.u())).sum::<f64>() / 3.0
                    } else {
                        1.0
                    };
                    let n = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
                    (1.0 / (n * r), 12f64.sqrt(), 1e6 + a.u(), Some(a.bulat()))
                }
            };
            let k = [0, 1, 2].map(|d| skala * (0..3).map(|i| s[i][d] * g[i] / t.range[i]).sum::<f64>());
            o.push(Garis { k, geser, amp: amp * (t.sill / GARIS as f64).sqrt(), benih });
        }
    }
    o
}

/// Kebalikan fungsi naik `f(x[i]) = y[i]` dengan interpolasi linear.
fn sisip(x: &[f64], y: &[f64], q: f64) -> f64 {
    let i = x.partition_point(|a| *a < q).clamp(1, x.len() - 1);
    let u = ((q - x[i - 1]) / (x[i] - x[i - 1]).max(1e-300)).clamp(0.0, 1.0);
    y[i - 1] + (y[i] - y[i - 1]) * u
}
/// Variogram normal score (sill 1) yang sesudah transformasi balik menghasilkan variogram kadar `v`.
/// Bentuk struktur dipertahankan; nugget dan satu faktor range dicocokkan.
fn vario_gauss(an: &Anam, v: &Variogram) -> Variogram {
    const N: usize = 32;
    let r: Vec<f64> = (0..=N).map(|i| i as f64 / N as f64).collect();
    // korelasi kadar untuk korelasi gaussian r
    let mut g: Vec<f64> = r.iter().map(|r| an.var(r.sqrt())).collect();
    let penuh = g[N];
    g.iter_mut().for_each(|g| *g /= penuh);
    let struktur: f64 = v.struktur.iter().map(|s| s.sill).sum();
    let c0 = struktur / v.sill();
    let r0 = sisip(&g, &r, c0);
    let sumbu = v.sumbu();
    let maks = v.struktur.iter().filter(|s| s.sill > 0.0).map(|s| s.range[0]).fold(0.0, f64::max);
    let c = |h: f64| v.kovarians(sumbu[0].map(|a| a * h), &sumbu) / struktur;
    let salah = |l: f64| (0..40).map(|i| maks * (i as f64 + 0.5) / 40.0).map(|h| (sisip(&r, &g, r0 * c(h / l)) - c0 * c(h)).powi(2)).sum::<f64>();
    let l = (50..=250).map(|i| i as f64 / 100.0).min_by(|a, b| salah(*a).total_cmp(&salah(*b))).unwrap_or(1.0);
    let mut o = v.clone();
    o.nugget = 1.0 - r0;
    for s in &mut o.struktur {
        s.sill *= r0 / struktur;
        s.range = s.range.map(|a| a * l);
    }
    o
}

/// Tabel E[kadar | bagian berstruktur = s], nugget sudah dirata-ratakan.
struct Balik {
    lo: f64,
    per: f64,
    z: Vec<f64>,
}
impl Balik {
    fn baru(an: &Anam, r0: f64) -> Balik {
        const N: usize = 2048;
        let r = r0.sqrt();
        let lo = -6.0 * r;
        let per = N as f64 / (12.0 * r);
        Balik { lo, per, z: (0..=N).map(|i| an.blok(-6.0 + 12.0 * i as f64 / N as f64, r)).collect() }
    }
    fn di(&self, s: f64) -> f64 {
        let x = ((s - self.lo) * self.per).clamp(0.0, (self.z.len() - 1) as f64 - 1e-9);
        let i = x as usize;
        self.z[i] + (self.z[i + 1] - self.z[i]) * (x - i as f64)
    }
}

/// Normal score berbobot; nilai kembar diurutkan acak supaya tetap normal.
fn skor(a: &mut Acak, z: &[(f64, f64)]) -> Vec<f64> {
    let mut u: Vec<(f64, u64, usize)> = z.iter().enumerate().map(|(i, z)| (z.0, a.bulat(), i)).collect();
    u.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let tot: f64 = z.iter().map(|z| z.1).sum();
    let tepi = 0.5 / z.len() as f64;
    let (mut c, mut y) = (0.0, vec![0.0; z.len()]);
    for (_, _, i) in u {
        y[i] = kuantil(((c + 0.5 * z[i].1) / tot).clamp(tepi, 1.0 - tepi));
        c += z[i].1;
    }
    y
}

/// b <- K^-1 b, `l` = faktor Cholesky K.
pub(crate) fn selesaikan(l: &[f64], m: usize, b: &mut [f64]) {
    maju(l, m, b);
    for i in (0..m).rev() {
        b[i] = (b[i] - (i + 1..m).map(|k| l[k * m + i] * b[k]).sum::<f64>()) / l[i * m + i];
    }
}

struct Domain {
    nama: String,
    asal: [f64; 3],
    putar: Option<crate::bm::Sumbu>,
    v: Variogram,
    sumbu: [[f64; 3]; 3],
    data: Vec<[f64; 3]>,
    pohon: Pohon,
    balik: Balik,
    garis: Vec<Vec<Garis>>,
    /// rata-rata dan simpangan baku tiap realisasi di lokasi komposit, lihat `baru`
    baku: Vec<(f64, f64)>,
    /// normal score dikurangi simulasi tak bersyarat di komposit: [komposit * realisasi + r]
    sisa: Vec<f64>,
    /// Sequential Gaussian; `None` = turning bands. `sisa` lalu berisi normal score komposit saja.
    sgs: Option<Sgs>,
    blok: Vec<(usize, [f64; 3], [f64; 3], f64)>,
    f: f64,
    var: f64,
    /// ton, metal per realisasi dan cut-off
    kurva: Vec<Vec<Titik>>,
    /// volume, jumlah, kuadrat per realisasi
    momen: Vec<[f64; 3]>,
}
impl Domain {
    fn baru(nama: &str, p: &ParDomain, z: Vec<(f64, f64)>, data: Vec<[f64; 3]>, blok: Vec<(usize, [f64; 3], [f64; 3], f64)>, par: &Par, n_cut: usize, a: &mut Acak) -> Result<Domain, String> {
        if p.vario.struktur.iter().all(|s| s.sill <= 0.0) {
            return Err("variogram nugget murni tidak bisa disimulasikan".into());
        }
        let an = Anam::baru(&z);
        let v = vario_gauss(&an, &p.vario);
        let nr = par.simulasi.realisasi;
        let asal = blok[0].1;
        let geser = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] - asal[i]);
        let data: Vec<_> = data.into_iter().map(geser).collect();
        let y = skor(a, &z);
        let mut garis: Vec<Vec<Garis>> = (0..nr).map(|_| garis(a, &v)).collect();
        let en = v.nugget.max(0.0).sqrt();
        let mut sisa = vec![0.0; data.len() * nr];
        for (i, p) in data.iter().enumerate() {
            for (r, g) in garis.iter().enumerate() {
                sisa[i * nr + r] = g.iter().map(|g| g.di(*p)).sum::<f64>() + en * a.n();
            }
        }
        // Histogram komposit sendiri tidak pasti: lubang bor lain memberi rata-rata lain. Normal score selalu punya rata-rata 0 dan
        // varians 1 di lokasi komposit, jadi tiap realisasi dibakukan di lokasi yang sama; selisihnya terbawa ke seluruh domain.
        let baku: Vec<(f64, f64)> = (0..nr).map(|r| rata_var(z.iter().enumerate().map(|(i, z)| (sisa[i * nr + r], z.1)))).map(|(m, v)| (m, v.sqrt())).collect();
        let mut sgs = None;
        if par.simulasi.cara == CaraSim::Sgs {
            let s = v.sumbu();
            let titik = blok.iter().flat_map(|b| titik_blok(geser(b.1), b.2, sgs::SISI, &par.putar)).collect();
            sgs = Some(Sgs::baru(titik, |p| satuan(&v, &s, p), &baku, a.clone())?);
            garis = vec![];
        }
        for (i, y) in y.iter().enumerate().filter(|_| sgs.is_none()) {
            for (r, (m, q)) in baku.iter().enumerate() {
                sisa[i * nr + r] = y - (sisa[i * nr + r] - m) / q;
            }
        }
        if sgs.is_some() {
            sisa = y;
        }
        // tiap ukuran blok punya f sendiri; dibobot volume, sama seperti nisbah varians yang dibandingkan dengannya
        let mut volume: Vec<([f64; 3], f64)> = vec![];
        for (_, _, uk, _) in &blok {
            let vol = uk[0] * uk[1] * uk[2];
            match volume.iter_mut().find(|x| (0..3).all(|k| (x.0[k] - uk[k]).abs() <= 1e-6 * uk[k])) {
                Some(x) => x.1 += vol,
                None => volume.push((*uk, vol)),
            }
        }
        let f = match volume[..] {
            [(uk, _)] => p.vario.faktor_f(uk),
            _ => volume.iter().map(|(uk, v)| p.vario.faktor_f(*uk) * v).sum::<f64>() / volume.iter().map(|x| x.1).sum::<f64>(),
        };
        let sumbu = v.sumbu();
        Ok(Domain {
            nama: nama.into(),
            asal,
            putar: par.putar,
            pohon: Pohon::baru(data.iter().map(|p| satuan(&v, &sumbu, *p))),
            balik: Balik::baru(&an, 1.0 - v.nugget),
            f,
            var: rata_var(z.iter().copied()).1,
            kurva: vec![vec![Titik::default(); n_cut]; nr],
            momen: vec![[0.0; 3]; nr],
            v,
            sumbu,
            data,
            garis,
            baku,
            sisa,
            sgs,
            blok,
        })
    }
    /// Kadar satu blok di semua realisasi.
    fn blok(&self, n: usize) -> Vec<f32> {
        if let Some(s) = &self.sgs {
            return (0..self.baku.len()).map(|r| ((0..sgs::PER_BLOK).map(|q| self.balik.di(s.di(n, q, r))).sum::<f64>() / sgs::PER_BLOK as f64) as f32).collect();
        }
        let (_, p, uk, _) = self.blok[n];
        let p = [0, 1, 2].map(|i| p[i] - self.asal[i]);
        let l = self.pohon.terdekat_n(satuan(&self.v, &self.sumbu, p), TETANGGA);
        let m = l.len();
        let kov = |a: [f64; 3], b: [f64; 3]| self.v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], &self.sumbu);
        let mut k = vec![0.0; m * m];
        for i in 0..m {
            for j in 0..=i {
                k[i * m + j] = kov(self.data[l[i]], self.data[l[j]]);
            }
            k[i * m + i] += self.v.nugget + 1e-9;
        }
        cholesky(&mut k, m);
        let titik = titik_blok(p, uk, SISI, &self.putar);
        let bobot: Vec<Vec<f64>> = titik
            .iter()
            .map(|t| {
                let mut b: Vec<f64> = l.iter().map(|&i| kov(*t, self.data[i])).collect();
                selesaikan(&k, m, &mut b);
                b
            })
            .collect();
        let nr = self.garis.len();
        (0..nr)
            .map(|r| {
                let (rata, baku) = self.baku[r];
                let z: f64 = titik.iter().zip(&bobot).map(|(t, w)| self.balik.di((self.garis[r].iter().map(|g| g.di(*t)).sum::<f64>() - rata) / baku + w.iter().zip(&l).map(|(w, &i)| w * self.sisa[i * nr + r]).sum::<f64>())).sum();
                (z / titik.len() as f64) as f32
            })
            .collect()
    }
}

/// Persentil dari nilai terurut.
fn persentil(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let x = p * (v.len() - 1) as f64;
    let i = x as usize;
    v[i] + (v.get(i + 1).unwrap_or(&v[i]) - v[i]) * (x - i as f64)
}
/// P10, P50, P90: P10 = nilai rendah, hanya 10 % realisasi di bawahnya.
fn p3(mut v: Vec<f64>) -> [f64; 3] {
    v.retain(|x| x.is_finite());
    v.sort_by(f64::total_cmp);
    [0.1, 0.5, 0.9].map(|p| persentil(&v, p))
}

/// P10, P50, P90 di atas satu cut-off; setiap besaran diurutkan sendiri.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rentang {
    pub ton: [f64; 3],
    pub kadar: [f64; 3],
    pub metal: [f64; 3],
}
#[derive(Debug, Clone)]
pub struct SimDomain {
    pub nama: String,
    /// varians blok dalam simulasi / varians komposit (rata-rata semua realisasi), untuk diperiksa terhadap `f`
    pub nisbah: f64,
    /// target f pada ukuran blok yang disimulasikan
    pub f: f64,
    pub rentang: Vec<Rentang>,
}
#[derive(Debug, Clone)]
pub struct HasilSim {
    pub par: ParSim,
    pub cutoff: Vec<f64>,
    pub domain: Vec<SimDomain>,
    pub total: Vec<Rentang>,
    /// rata-rata, P10, P50, P90 per blok; NaN = tidak disimulasikan
    pub blok: Vec<[f32; 4]>,
    pub lewat: Vec<(String, String)>,
}

/// Simulasi bertahap, supaya layar tetap hidup selama berjalan.
pub struct Simulasi {
    par: ParSim,
    cutoff: Vec<f64>,
    domain: Vec<Domain>,
    lewat: Vec<(String, String)>,
    blok: Vec<[f32; 4]>,
    /// domain dan blok berikutnya
    kini: (usize, usize),
}
impl Simulasi {
    /// `h` = hasil `hitung` dari data dan parameter yang sama.
    pub fn siapkan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, h: &Hasil) -> Result<Simulasi, String> {
        if !(MIN_REALISASI..=MAKS_REALISASI).contains(&par.simulasi.realisasi) {
            return Err(format!("jumlah realisasi harus {MIN_REALISASI} sampai {MAKS_REALISASI}"));
        }
        let mut s = Simulasi { par: par.simulasi, cutoff: h.cutoff.clone(), domain: vec![], lewat: vec![], blok: vec![[f32::NAN; 4]; b.len()], kini: (0, 0) };
        for d in &h.domain {
            let no = t.nama.iter().position(|n| *n == d.nama).ok_or("domain berubah sejak Hitung")?;
            let p = &par.domain[&d.nama];
            let c = dekat_blok(k, b, t, no as u16, p, true);
            let blok = c.blok.iter().map(|&i| (i, b[i].p, b[i].uk, b[i].uk[0] * b[i].uk[1] * b[i].uk[2] * b[i].density.unwrap_or(p.density))).collect();
            let mut a = Acak(par.simulasi.benih.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(no as u64));
            match Domain::baru(&d.nama, p, c.bobot(b), c.titik, blok, par, h.cutoff.len(), &mut a) {
                Ok(x) => s.domain.push(x),
                Err(e) => s.lewat.push((d.nama.clone(), e)),
            }
        }
        if s.domain.is_empty() {
            return Err(s.lewat.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("; "));
        }
        Ok(s)
    }
    /// 0 sampai 1.
    pub fn kemajuan(&self) -> f64 {
        let n: usize = self.domain.iter().map(|d| d.blok.len()).sum();
        // pada SGS hampir seluruh waktunya untuk titik, bukan untuk merata-ratakan blok
        let kini = self.domain.get(self.kini.0).map_or(0.0, |d| match &d.sgs {
            Some(s) => 0.95 * s.bagian() * d.blok.len() as f64 + 0.05 * self.kini.1 as f64,
            None => self.kini.1 as f64,
        });
        (self.domain[..self.kini.0].iter().map(|d| d.blok.len()).sum::<usize>() as f64 + kini) / n as f64
    }
    /// Mengerjakan paling banyak `n` blok berikutnya; benar bila semuanya selesai. Hasil tidak bergantung pada `n` atau jumlah thread.
    pub fn jalan(&mut self, n: usize) -> bool {
        let Some(d) = self.domain.get_mut(self.kini.0) else { return true };
        if let Some(s) = &mut d.sgs
            && s.bagian() < 1.0
        {
            s.jalan(n * sgs::PER_BLOK, &d.v, &d.sumbu, &d.data, &d.sisa, &d.pohon, |p| satuan(&d.v, &d.sumbu, p));
            return false;
        }
        let ini: Vec<usize> = (self.kini.1..(self.kini.1 + n).min(d.blok.len())).collect();
        for (&i, z) in ini.iter().zip(sejajar(&ini, |i| d.blok(i))) {
            let (no, _, uk, ton) = d.blok[i];
            let vol = uk[0] * uk[1] * uk[2];
            for (r, z) in z.iter().map(|z| *z as f64).enumerate() {
                for (c, t) in self.cutoff.iter().zip(&mut d.kurva[r]) {
                    if z >= *c {
                        t.ton += ton;
                        t.metal += ton * z;
                    }
                }
                let m = &mut d.momen[r];
                (m[0], m[1], m[2]) = (m[0] + vol, m[1] + vol * z, m[2] + vol * z * z);
            }
            let rata = z.iter().map(|z| *z as f64).sum::<f64>() / z.len() as f64;
            let p = p3(z.iter().map(|z| *z as f64).collect());
            self.blok[no] = [rata, p[0], p[1], p[2]].map(|x| x as f32);
        }
        self.kini.1 += ini.len();
        if self.kini.1 == d.blok.len() {
            d.sgs = None;
            self.kini = (self.kini.0 + 1, 0);
        }
        self.kini.0 == self.domain.len()
    }
    pub fn hasil(self) -> HasilSim {
        let nr = self.par.realisasi;
        let rentang = |k: &dyn Fn(usize, usize) -> Titik| -> Vec<Rentang> {
            (0..self.cutoff.len())
                .map(|c| {
                    let t: Vec<Titik> = (0..nr).map(|r| k(r, c)).collect();
                    let g = |f: &dyn Fn(&Titik) -> f64| p3(t.iter().map(f).collect());
                    Rentang { ton: g(&|t| t.ton), kadar: g(&|t| t.kadar()), metal: g(&|t| t.metal) }
                })
                .collect()
        };
        let total = rentang(&|r, c| {
            let mut o = Titik::default();
            for d in &self.domain {
                o.ton += d.kurva[r][c].ton;
                o.metal += d.kurva[r][c].metal;
            }
            o
        });
        let domain = self
            .domain
            .iter()
            .map(|d| SimDomain {
                nama: d.nama.clone(),
                nisbah: d.momen.iter().map(|m| m[2] / m[0] - (m[1] / m[0]) * (m[1] / m[0])).sum::<f64>() / nr as f64 / d.var,
                f: d.f,
                rentang: rentang(&|r, c| d.kurva[r][c]),
            })
            .collect();
        HasilSim { par: self.par, domain, total, blok: self.blok, lewat: self.lewat, cutoff: self.cutoff }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::vario::Struktur;

    fn model(jenis: Jenis, nugget: f64) -> Variogram {
        Variogram { nugget, struktur: vec![Struktur { jenis, sill: 1.0 - nugget, range: [40.0, 25.0, 8.0] }], dip_dir: 270.0, dip: 70.0, pitch: 30.0 }
    }
    /// Kovarians medan tak bersyarat = model, di tiga arah, untuk ketiga jenis struktur.
    #[test]
    fn kovarians_sama_dengan_model() {
        for jenis in [Jenis::Spherical, Jenis::Exponential, Jenis::Gaussian] {
            let v = model(jenis, 0.3);
            let s = v.sumbu();
            let mut a = Acak(5);
            const N: usize = 3000;
            let h: Vec<[f64; 3]> = (0..3).flat_map(|d| [0.0, 0.15, 0.4, 0.8].map(|u| s[d].map(|x| x * u * v.struktur[0].range[d]))).collect();
            let mut c = vec![0.0; h.len()];
            for _ in 0..N {
                let g = garis(&mut a, &v);
                let di = |p: [f64; 3]| g.iter().map(|g| g.di(p)).sum::<f64>();
                let p = [a.u() * 500.0, a.u() * 500.0, a.u() * 200.0];
                let z = di(p);
                h.iter().zip(&mut c).for_each(|(h, c)| *c += z * di([p[0] + h[0], p[1] + h[1], p[2] + h[2]]) / N as f64);
            }
            for (h, c) in h.iter().zip(c) {
                assert!((c - v.kovarians(*h, &s)).abs() < 0.05, "{jenis:?} {h:?}: {c} lawan {}", v.kovarians(*h, &s));
            }
        }
    }
    /// Lognormal punya rumus tepat: C_Z(h) / Var = (exp(s^2 rho) - 1) / (exp(s^2) - 1).
    #[test]
    fn variogram_gauss_sama_dengan_lognormal() {
        let s2 = 0.8f64;
        let d: Vec<(f64, f64)> = (0..5000).map(|i| (libm::exp(s2.sqrt() * kuantil((i as f64 + 0.5) / 5000.0)), 1.0)).collect();
        let v = model(Jenis::Spherical, 0.45);
        let g = vario_gauss(&Anam::baru(&d), &v);
        let n = 1.0 - (1.0 + 0.55 * (s2.exp() - 1.0)).ln() / s2;
        assert!((g.nugget - n).abs() < 0.01 && (g.sill() - 1.0).abs() < 1e-9, "{} lawan {n}", g.nugget);
        let sumbu = v.sumbu();
        for u in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let h = sumbu[1].map(|x| x * u * 25.0);
            let z = ((s2 * g.kovarians(h, &sumbu)).exp() - 1.0) / (s2.exp() - 1.0);
            assert!((z - v.kovarians(h, &sumbu)).abs() < 0.03, "h {u}: {z} lawan {}", v.kovarians(h, &sumbu));
        }
    }
}
