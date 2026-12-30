//! Analisis top-cut: statistik, akibat sebuah nilai potong, histogram, dan log-probability plot.
use crate::dukungan::{kuantil, rata_var};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Statistik {
    pub n: usize,
    pub rata: f64,
    pub cv: f64,
    pub min: f64,
    pub maks: f64,
}
pub fn statistik(v: &[f64]) -> Statistik {
    if v.is_empty() {
        return Statistik::default();
    }
    let (m, s2) = rata_var(v.iter().map(|x| (*x, 1.0)));
    Statistik { n: v.len(), rata: m, cv: if m > 0.0 { libm::sqrt(s2) / m } else { f64::NAN }, min: v.iter().copied().fold(f64::MAX, f64::min), maks: v.iter().copied().fold(f64::MIN, f64::max) }
}

/// Persentil `p` (0–100) dengan sisipan lurus; `urut` sudah menaik.
pub fn persentil(urut: &[f64], p: f64) -> f64 {
    if urut.is_empty() {
        return f64::NAN;
    }
    let x = (p / 100.0).clamp(0.0, 1.0) * (urut.len() - 1) as f64;
    let i = x as usize;
    let j = (i + 1).min(urut.len() - 1);
    urut[i] + (x - i as f64) * (urut[j] - urut[i])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Potong {
    pub terpotong: usize,
    pub sesudah: Statistik,
    /// bagian logam (jumlah kadar, komposit sama panjang) yang hilang, 0–1
    pub metal_hilang: f64,
}
pub fn potong(v: &[f64], batas: f64) -> Potong {
    let c: Vec<f64> = v.iter().map(|x| x.min(batas)).collect();
    let (a, b): (f64, f64) = (v.iter().sum(), c.iter().sum());
    Potong { terpotong: v.iter().filter(|x| **x > batas).count(), sesudah: statistik(&c), metal_hilang: if a > 0.0 { 1.0 - b / a } else { 0.0 } }
}

/// `n` kelas sama lebar dari minimum ke maksimum (atau sama lebar dalam log10 untuk kadar positif): (batas bawah, batas atas, jumlah).
pub fn histogram(v: &[f64], n: usize, log: bool) -> Vec<(f64, f64, usize)> {
    let f = |x: f64| if log { libm::log10(x) } else { x };
    let d: Vec<f64> = v.iter().filter(|x| !log || **x > 0.0).map(|x| f(*x)).collect();
    if d.is_empty() || n == 0 {
        return vec![];
    }
    let (a, b) = (d.iter().copied().fold(f64::MAX, f64::min), d.iter().copied().fold(f64::MIN, f64::max));
    let l = if b > a { (b - a) / n as f64 } else { 1.0 };
    let mut h = vec![0usize; n];
    d.iter().for_each(|x| h[(((x - a) / l) as usize).min(n - 1)] += 1);
    let g = |x: f64| if log { libm::pow(10.0, x) } else { x };
    h.into_iter().enumerate().map(|(i, c)| (g(a + i as f64 * l), g(a + (i + 1) as f64 * l), c)).collect()
}

/// Titik log-probability plot kadar positif: (kuantil normal baku dari peringkat (i + 0,5) / n, log10 kadar), menaik.
/// Populasi lognormal tunggal membentuk garis lurus; patahan di ujung atas menandai calon top-cut.
pub fn log_prob(v: &[f64]) -> Vec<[f64; 2]> {
    let mut d: Vec<f64> = v.iter().copied().filter(|x| *x > 0.0).collect();
    d.sort_by(f64::total_cmp);
    let n = d.len() as f64;
    d.iter().enumerate().map(|(i, x)| [kuantil((i as f64 + 0.5) / n), libm::log10(*x)]).collect()
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn potong_dihitung_tangan() {
        let v = [1.0, 2.0, 3.0, 4.0, 40.0];
        let s = statistik(&v);
        assert_eq!((s.n, s.rata, s.min, s.maks), (5, 10.0, 1.0, 40.0));
        // varians populasi = (81 + 64 + 49 + 36 + 900) / 5 = 226
        assert!((s.cv - libm::sqrt(226.0) / 10.0).abs() < 1e-12);
        let p = potong(&v, 10.0);
        assert_eq!((p.terpotong, p.sesudah.rata, p.sesudah.maks), (1, 4.0, 10.0));
        assert!((p.metal_hilang - 0.6).abs() < 1e-12);
        assert_eq!(potong(&v, 100.0).metal_hilang, 0.0);
        assert_eq!((persentil(&v, 50.0), persentil(&v, 100.0), persentil(&v, 87.5)), (3.0, 40.0, 22.0));
    }
    #[test]
    fn histogram_dan_log_prob() {
        let v = [0.0, 1.0, 2.0, 3.0, 4.0, 10.0];
        assert_eq!(histogram(&v, 5, false), [(0.0, 2.0, 2), (2.0, 4.0, 2), (4.0, 6.0, 1), (6.0, 8.0, 0), (8.0, 10.0, 1)]);
        // log: nol dibuang; 1, 10, 100 → tiga kelas, satu-satu
        let h = histogram(&[0.0, 1.0, 10.0, 100.0], 3, true);
        assert_eq!(h.iter().map(|k| k.2).collect::<Vec<_>>(), [1, 1, 1]);
        assert!((h[0].0 - 1.0).abs() < 1e-9 && (h[2].1 - 100.0).abs() < 1e-9);
        let l = log_prob(&[0.0, 100.0, 1.0, 10.0]);
        assert_eq!(l.len(), 3);
        assert!(l[1][0].abs() < 1e-9 && l[1][1] == 1.0 && (l[0][0] + l[2][0]).abs() < 1e-9 && l[0][0] < 0.0 && l[2][1] == 2.0);
    }
}
