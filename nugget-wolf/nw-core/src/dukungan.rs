//! Change of support dengan discrete Gaussian model (DGM). Anamorfosis blok dihitung langsung:
//! phi_v(y) = E[phi(r y + sqrt(1 - r^2) U)], setara deret Hermite tetapi tetap monoton.

pub fn cdf(x: f64) -> f64 {
    0.5 * libm::erfc(-x * std::f64::consts::FRAC_1_SQRT_2)
}
fn pdf(x: f64) -> f64 {
    libm::exp(-0.5 * x * x) * 0.3989422804014327
}
/// Kebalikan `cdf` (biseksi).
pub fn kuantil(p: f64) -> f64 {
    let (mut a, mut b) = (-9.0, 9.0);
    for _ in 0..60 {
        let m = 0.5 * (a + b);
        if cdf(m) < p { a = m } else { b = m }
    }
    0.5 * (a + b)
}

/// Rata-rata dan varians berbobot.
pub fn rata_var(z: impl Iterator<Item = (f64, f64)> + Clone) -> (f64, f64) {
    let w: f64 = z.clone().map(|x| x.1).sum();
    let m = z.clone().map(|x| x.0 * x.1).sum::<f64>() / w;
    (m, z.map(|x| x.1 * (x.0 - m) * (x.0 - m)).sum::<f64>() / w)
}

/// Batas jumlah kelas histogram; komposit bernilai berdekatan digabung dengan rata-rata tetap.
const KELAS: usize = 800;
const TITIK: usize = 1600;
const Y: f64 = 6.0;

/// Distribusi kadar pada ukuran blok.
#[derive(Debug, Clone)]
pub struct Blok {
    pub r: f64,
    pub rata: f64,
    /// (y, kadar blok, proporsi di atasnya, metal di atasnya) menurut y naik
    tabel: Vec<[f64; 4]>,
}

pub(crate) struct Anam {
    /// kadar kelas naik dan batas atas gaussian-nya
    z: Vec<f64>,
    y: Vec<f64>,
}
impl Anam {
    pub(crate) fn baru(data: &[(f64, f64)]) -> Anam {
        let mut d: Vec<(f64, f64)> = data.iter().copied().filter(|x| x.1 > 0.0).collect();
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tot: f64 = d.iter().map(|x| x.1).sum();
        let (mut z, mut y): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        let (mut cum, mut w, mut s) = (0.0, 0.0, 0.0);
        for i in 0..d.len() {
            w += d[i].1;
            s += d[i].0 * d[i].1;
            let sama = d.get(i + 1).is_some_and(|n| n.0 == d[i].0);
            if i + 1 == d.len() || (!sama && (d.len() <= KELAS || w >= tot / KELAS as f64)) {
                cum += w;
                z.push(s / w);
                y.push(if i + 1 == d.len() { f64::INFINITY } else { kuantil(cum / tot) });
                (w, s) = (0.0, 0.0);
            }
        }
        Anam { z, y }
    }
    pub(crate) fn blok(&self, y: f64, r: f64) -> f64 {
        self.rata(r * y, (1.0 - r * r).max(1e-12).sqrt())
    }
    /// Harapan kadar bila gaussian-nya N(m, s^2).
    pub(crate) fn rata(&self, m: f64, s: f64) -> f64 {
        let n = self.z.len();
        let mut o = self.z[n - 1];
        for i in 0..n - 1 {
            o -= (self.z[i + 1] - self.z[i]) * cdf((self.y[i] - m) / s);
        }
        o
    }
    fn kisi(&self, r: f64, n: usize) -> Vec<(f64, f64, f64)> {
        let h = 2.0 * Y / n as f64;
        (0..n).map(|i| -Y + (i as f64 + 0.5) * h).map(|y| (y, self.blok(y, r), pdf(y) * h)).collect()
    }
    pub(crate) fn var(&self, r: f64) -> f64 {
        rata_var(self.kisi(r, 160).into_iter().map(|k| (k.1, k.2))).1
    }
    /// Koefisien support yang memberi varians `sasaran`.
    pub(crate) fn koefisien(&self, sasaran: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..26 {
            let m = 0.5 * (lo + hi);
            if self.var(m) < sasaran { lo = m } else { hi = m }
        }
        0.5 * (lo + hi)
    }
}

/// `data` = (kadar komposit, bobot); `f` = varians blok / varians komposit.
pub fn dgm(data: &[(f64, f64)], f: f64) -> Result<Blok, String> {
    let a = Anam::baru(data);
    if a.z.len() < 2 {
        return Err("kadar komposit tidak bervariasi".into());
    }
    let (rata, var) = rata_var(data.iter().copied().filter(|x| x.1 > 0.0));
    let r = a.koefisien(f.clamp(0.0, 1.0) * var);
    let k = a.kisi(r, TITIK);
    let h = Y / TITIK as f64;
    let (mut t, mut q) = (0.0, 0.0);
    let mut tabel: Vec<[f64; 4]> = k
        .iter()
        .rev()
        .map(|&(y, z, w)| {
            t += w;
            q += w * z;
            [y - h, z, t, q]
        })
        .collect();
    tabel.reverse();
    // sisa ekor (|y| > 6) kurang dari 1e-8: dinormalkan ke proporsi 1 dan rata-rata yang tepat
    let (t0, q0) = (tabel[0][2], tabel[0][3]);
    tabel.iter_mut().for_each(|x| {
        x[2] /= t0;
        x[3] *= rata / q0;
    });
    Ok(Blok { r, rata, tabel })
}

impl Blok {
    /// (proporsi tonase, metal per satuan tonase total) di atas cut-off.
    pub fn di_atas(&self, zc: f64) -> (f64, f64) {
        let i = self.tabel.partition_point(|x| x[1] < zc);
        if i == 0 {
            return (1.0, self.rata);
        }
        let Some(b) = self.tabel.get(i) else { return (0.0, 0.0) };
        let a = self.tabel[i - 1];
        // z berada di tengah kelas, T dan Q di tepi bawahnya
        let u = ((zc - a[1]) / (b[1] - a[1]).max(1e-300)).clamp(0.0, 1.0);
        let tepi = |k: usize, i: usize| {
            let x = self.tabel[i][k];
            0.5 * (x + self.tabel.get(i + 1).map_or(0.0, |n| n[k]))
        };
        let l = |k: usize| tepi(k, i - 1) * (1.0 - u) + tepi(k, i) * u;
        (l(2), l(3))
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn normal() {
        assert!((cdf(1.959963984540054) - 0.975).abs() < 1e-12);
        assert!((kuantil(0.9) - 1.2815515655446004).abs() < 1e-9);
    }
    /// Lognormal: blok DGM juga lognormal, jadi tonase dan metalnya punya rumus tepat.
    #[test]
    fn dgm_sama_dengan_lognormal_teoretis() {
        let (m, s) = (1.5f64, 0.9f64);
        let n = 20000;
        let d: Vec<(f64, f64)> = (0..n).map(|i| (m * libm::exp(s * kuantil((i as f64 + 0.5) / n as f64) - 0.5 * s * s), 1.0)).collect();
        let f = 0.35;
        let b = dgm(&d, f).unwrap();
        let sv = libm::sqrt(libm::log(1.0 + f * (libm::exp(s * s) - 1.0)));
        assert!((b.r - sv / s).abs() < 0.004, "r {} lawan {}", b.r, sv / s);
        for zc in [0.3, 0.8, 1.5, 3.0, 5.0] {
            let k = libm::log(zc / m) / sv;
            let (t, q) = (cdf(-k - sv / 2.0), m * cdf(-k + sv / 2.0));
            let (a, b) = b.di_atas(zc);
            assert!((a - t).abs() < 0.004 && (b - q).abs() < 0.006 * m, "zc {zc}: T {a} lawan {t}, Q {b} lawan {q}");
        }
    }
    #[test]
    fn f_satu_kembali_ke_komposit() {
        let d: Vec<(f64, f64)> = (1..=200).map(|i| (i as f64 / 10.0, 1.0)).collect();
        let b = dgm(&d, 1.0).unwrap();
        let (t, q) = b.di_atas(10.05);
        assert!((t - 0.5).abs() < 0.01 && (q / t - 15.05).abs() < 0.1, "{t} {q}");
        assert_eq!(b.di_atas(-1.0).0, 1.0);
        assert_eq!(b.di_atas(99.0), (0.0, 0.0));
        assert!(dgm(&[(1.0, 1.0), (1.0, 2.0)], 0.5).is_err());
    }
}
