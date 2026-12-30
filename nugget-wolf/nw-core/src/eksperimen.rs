//! Variogram eksperimental dari komposit: segala arah, satu arah dengan toleransi sudut, atau sepanjang lubang.
use crate::data::Komposit;
use crate::vario::{Jenis, Variogram};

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

/// Hasil pas otomatis.
#[derive(Debug, Clone, PartialEq)]
pub struct Pas {
    pub nugget: f64,
    pub sill: f64,
    /// major, semi-major, minor
    pub range: [f64; 3],
    /// sumbu yang range-nya diambil dari variogram segala arah karena kelasnya kurang dari 3
    pub dari_segala: [bool; 3],
    /// akar rata-rata kuadrat selisih berbobot, dibagi varians
    pub galat: f64,
}

fn bentuk(j: Jenis, r: f64) -> f64 {
    match j {
        Jenis::Spherical => if r >= 1.0 { 1.0 } else { 1.5 * r - 0.5 * r * r * r },
        Jenis::Exponential => 1.0 - libm::exp(-3.0 * r),
        Jenis::Gaussian => 1.0 - libm::exp(-3.0 * r * r),
    }
}

/// Pas otomatis satu struktur: sill total = varians komposit `var`, nugget sama untuk semua arah, range dicari per arah.
/// Kuadrat terkecil berbobot jumlah pasangan / h^2 (Cressie 1985), dengan pencarian kisi: nugget 0 sampai 90 % varians tiap 1 %,
/// range 120 nilai berjarak log dari setengah jarak terpendek sampai dua kali jarak terjauh. `arah` = major, semi-major, minor;
/// `bantu` = variogram lain yang ikut menentukan nugget (segala arah, sepanjang lubang), range-nya bebas.
/// Kelas dengan kurang dari `min_pasang` pasangan tidak dipakai. `None` = tidak ada kelas yang bisa dipakai.
pub fn pas(jenis: Jenis, var: f64, arah: [&[Lag]; 3], segala: &[Lag], bantu: &[&[Lag]], min_pasang: usize) -> Option<Pas> {
    if !(var > 0.0) {
        return None;
    }
    let pakai = |l: &[Lag]| l.iter().filter(|l| l.pasang >= min_pasang && l.h > 0.0).copied().collect::<Vec<_>>();
    let a: Vec<Vec<Lag>> = arah.iter().map(|l| pakai(l)).collect();
    let dari_segala = [0, 1, 2].map(|i| a[i].len() < 3);
    let s = pakai(segala);
    let mut semua: Vec<&Vec<Lag>> = (0..3).filter(|&i| !dari_segala[i]).map(|i| &a[i]).collect();
    let n_arah = semua.len();
    let lain: Vec<Vec<Lag>> = bantu.iter().map(|l| pakai(l)).collect();
    semua.push(&s);
    semua.extend(lain.iter());
    let semua: Vec<&Vec<Lag>> = semua.into_iter().filter(|l| !l.is_empty()).collect();
    if semua.is_empty() || (n_arah == 0 && s.len() < 3) {
        return None;
    }
    // galat terkecil dan range terbaik satu variogram pada nugget tertentu
    let terbaik = |l: &[Lag], nugget: f64| {
        let (h0, h1) = l.iter().fold((f64::INFINITY, 0.0f64), |m, l| (m.0.min(l.h), m.1.max(l.h)));
        let (lo, hi) = (libm::log(h0 / 2.0), libm::log(h1 * 2.0));
        (0..120).map(|i| libm::exp(lo + (hi - lo) * i as f64 / 119.0)).map(|r| (l.iter().map(|l| { let e = l.gamma - nugget - (var - nugget) * bentuk(jenis, l.h / r); l.pasang as f64 / (l.h * l.h) * e * e }).sum::<f64>(), r)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
    };
    let (mut galat, mut nugget) = (f64::INFINITY, 0.0);
    for i in 0..=90 {
        let n = var * i as f64 / 100.0;
        let g: f64 = semua.iter().map(|l| terbaik(l, n).0).sum();
        if g < galat {
            (galat, nugget) = (g, n);
        }
    }
    let r_segala = if s.len() >= 3 { Some(terbaik(&s, nugget).1) } else { None };
    let r: Vec<Option<f64>> = (0..3).map(|i| if dari_segala[i] { r_segala } else { Some(terbaik(&a[i], nugget).1) }).collect();
    let cadangan = r.iter().flatten().copied().fold(0.0, f64::max);
    let bobot: f64 = semua.iter().flat_map(|l| l.iter()).map(|l| l.pasang as f64 / (l.h * l.h)).sum();
    Some(Pas { nugget, sill: var - nugget, range: [0, 1, 2].map(|i| r[i].unwrap_or(cadangan)), dari_segala, galat: libm::sqrt(galat / bobot) / var })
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
    #[test]
    fn pas_menemukan_model_asal() {
        // kelas dibuat tepat dari model yang diketahui: nugget 0,2, sill 0,8, range 100 / 50 / 10
        let v = Variogram { nugget: 0.2, struktur: vec![Struktur { jenis: Jenis::Spherical, sill: 0.8, range: [100.0, 50.0, 10.0] }], dip_dir: 90.0, dip: 0.0, pitch: 0.0 };
        let s = v.sumbu();
        let kelas = |u: [f64; 3], h: &[f64]| h.iter().map(|&h| Lag { h, gamma: model(&v, u, h), pasang: 200 }).collect::<Vec<_>>();
        let (a, b, c) = (kelas(s[0], &[10.0, 20.0, 40.0, 60.0, 80.0, 100.0, 120.0, 140.0]), kelas(s[1], &[10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0]), kelas(s[2], &[1.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0]));
        let p = pas(Jenis::Spherical, 1.0, [&a, &b, &c], &[], &[], 30).unwrap();
        assert!((p.nugget - 0.2).abs() < 0.011 && (p.sill + p.nugget - 1.0).abs() < 1e-12, "{p:?}");
        for (r, t) in p.range.iter().zip([100.0, 50.0, 10.0]) {
            assert!((r / t - 1.0).abs() < 0.05, "{p:?}");
        }
        assert!(p.dari_segala == [false; 3] && p.galat < 0.01, "{p:?}");
        // minor hanya punya dua kelas: range-nya diambil dari segala arah; kelas berpasangan sedikit diabaikan
        let mut sedikit = a.clone();
        sedikit.push(Lag { h: 5.0, gamma: 9.0, pasang: 3 });
        let p = pas(Jenis::Spherical, 1.0, [&sedikit, &b, &c[..2]], &a, &[], 30).unwrap();
        assert!(p.dari_segala == [false, false, true] && (p.range[2] / 100.0 - 1.0).abs() < 0.05 && (p.nugget - 0.2).abs() < 0.011, "{p:?}");
        assert!(pas(Jenis::Spherical, 1.0, [&[], &[], &[]], &a[..2], &[], 30).is_none());
        assert!(pas(Jenis::Spherical, 0.0, [&a, &b, &c], &[], &[], 30).is_none());
    }
}
