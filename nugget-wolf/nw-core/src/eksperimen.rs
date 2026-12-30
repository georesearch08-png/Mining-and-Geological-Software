//! Variogram eksperimental dari komposit: segala arah, satu arah dengan toleransi sudut, atau sepanjang lubang.
use crate::data::Komposit;
use crate::vario::Variogram;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arah {
    Segala,
    /// pasangan di lubang yang sama saja (downhole): untuk membaca nugget
    Lubang,
    /// vektor satuan (timur, utara, atas) dan toleransi sudut dalam derajat
    Vektor([f64; 3], f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lag {
    /// jarak rata-rata pasangan di kelas ini
    pub h: f64,
    pub gamma: f64,
    pub pasang: usize,
}

/// Semivariogram klasik: gamma(h) = jumlah (z_i - z_j)^2 / (2 N). Kelas ke-k memuat jarak (k - 0,5) sampai (k + 0,5) kali `lag`;
/// kelas 0 memuat jarak di bawah setengah lag. Kelas tanpa pasangan tidak dikembalikan.
pub fn variogram(k: &[&Komposit], arah: Arah, lag: f64, n_lag: usize) -> Vec<Lag> {
    if !(lag > 0.0) || n_lag == 0 {
        return vec![];
    }
    let maks = (n_lag as f64 + 0.5) * lag;
    let cos_tol = match arah {
        Arah::Vektor(_, t) => libm::cos(t.clamp(0.0, 90.0) * std::f64::consts::PI / 180.0),
        _ => 0.0,
    };
    let mut s = vec![(0.0, 0.0, 0usize); n_lag + 1];
    for (i, a) in k.iter().enumerate() {
        for b in &k[i + 1..] {
            if arah == Arah::Lubang && (a.lubang.is_empty() || a.lubang != b.lubang) {
                continue;
            }
            let d = [b.p[0] - a.p[0], b.p[1] - a.p[1], b.p[2] - a.p[2]];
            let h = libm::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            if h <= 0.0 || h >= maks {
                continue;
            }
            if let Arah::Vektor(u, _) = arah {
                if ((d[0] * u[0] + d[1] * u[1] + d[2] * u[2]) / h).abs() < cos_tol - 1e-12 {
                    continue;
                }
            }
            let c = &mut s[libm::round(h / lag) as usize];
            let e = a.kadar - b.kadar;
            *c = (c.0 + h, c.1 + e * e, c.2 + 1);
        }
    }
    s.into_iter().filter(|c| c.2 > 0).map(|c| Lag { h: c.0 / c.2 as f64, gamma: c.1 / (2.0 * c.2 as f64), pasang: c.2 }).collect()
}

/// Nilai model pada jarak `h` searah vektor satuan `u`.
pub fn model(v: &Variogram, u: [f64; 3], h: f64) -> f64 {
    if h <= 0.0 { 0.0 } else { v.sill() - v.kovarians([u[0] * h, u[1] * h, u[2] * h], &v.sumbu()) }
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::vario::{Jenis, Struktur};
    fn k(l: &str, p: [f64; 3], z: f64) -> Komposit {
        Komposit { p, kadar: z, domain: String::new(), lubang: l.into() }
    }
    #[test]
    fn variogram_dihitung_tangan() {
        // lubang A tegak: 1, 3, 2 tiap 1 m; lubang B 10 m di timur: 5
        let d = [k("A", [0.0, 0.0, 0.0], 1.0), k("A", [0.0, 0.0, -1.0], 3.0), k("A", [0.0, 0.0, -2.0], 2.0), k("B", [10.0, 0.0, 0.0], 5.0)];
        let r: Vec<&Komposit> = d.iter().collect();
        // sepanjang lubang: lag 1 = (4 + 1) / (2 x 2) = 1,25; lag 2 = 1 / 2
        assert_eq!(variogram(&r, Arah::Lubang, 1.0, 5), [Lag { h: 1.0, gamma: 1.25, pasang: 2 }, Lag { h: 2.0, gamma: 0.5, pasang: 1 }]);
        // tegak dengan toleransi 10 derajat = sama; pasangan ke lubang B tidak ikut
        assert_eq!(variogram(&r, Arah::Vektor([0.0, 0.0, 1.0], 10.0), 1.0, 5), variogram(&r, Arah::Lubang, 1.0, 5));
        // timur-barat toleransi 10 derajat, lag 10: A(0)–B (jarak 10) dan A(-1)–B (jarak 10,05; sudut 5,7); A(-2)–B bersudut 11,3
        let t = variogram(&r, Arah::Vektor([1.0, 0.0, 0.0], 10.0), 10.0, 2);
        assert_eq!((t.len(), t[0].pasang), (1, 2));
        assert!((t[0].gamma - (16.0 + 4.0) / 4.0).abs() < 1e-12 && (t[0].h - (10.0 + libm::sqrt(101.0)) / 2.0).abs() < 1e-12);
        // segala arah: enam pasangan seluruhnya
        assert_eq!(variogram(&r, Arah::Segala, 1.0, 20).iter().map(|l| l.pasang).sum::<usize>(), 6);
        assert!(variogram(&r, Arah::Segala, 0.0, 5).is_empty());
    }
    #[test]
    fn model_searah_sumbu() {
        let v = Variogram { nugget: 0.2, struktur: vec![Struktur { jenis: Jenis::Spherical, sill: 0.8, range: [100.0, 50.0, 10.0] }], dip_dir: 90.0, dip: 0.0, pitch: 0.0 };
        let s = v.sumbu();
        // di range dan sesudahnya = sill; setengah range spherical = nugget + 0,8 x (0,75 - 0,0625)
        assert!((model(&v, s[0], 100.0) - 1.0).abs() < 1e-12 && (model(&v, s[2], 10.0) - 1.0).abs() < 1e-12 && (model(&v, s[1], 80.0) - 1.0).abs() < 1e-12);
        assert!((model(&v, s[0], 50.0) - (0.2 + 0.8 * 0.6875)).abs() < 1e-12);
        assert_eq!(model(&v, s[0], 0.0), 0.0);
    }
}
