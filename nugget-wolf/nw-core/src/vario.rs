//! Model variogram dan faktor f (perbandingan varians blok terhadap varians komposit).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Jenis {
    Spherical,
    /// range = range praktis (95% sill)
    Exponential,
    /// range = range praktis (95% sill)
    Gaussian,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Struktur {
    pub jenis: Jenis,
    pub sill: f64,
    /// major, semi-major, minor (m)
    pub range: [f64; 3],
}

/// `dip_dir` dan `dip` = arah dan kemiringan bidang vein; `pitch` = sudut sumbu major di bidang itu,
/// diukur dari strike (dip_dir - 90) ke arah bawah.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variogram {
    pub nugget: f64,
    pub struktur: Vec<Struktur>,
    pub dip_dir: f64,
    pub dip: f64,
    pub pitch: f64,
}

impl Default for Variogram {
    fn default() -> Self {
        Variogram { nugget: 0.0, struktur: vec![Struktur { jenis: Jenis::Spherical, sill: 0.0, range: [0.0; 3] }], dip_dir: 90.0, dip: 0.0, pitch: 0.0 }
    }
}

impl Variogram {
    pub fn sill(&self) -> f64 {
        self.nugget + self.struktur.iter().map(|s| s.sill).sum::<f64>()
    }
    pub fn periksa(&self) -> Result<(), String> {
        if !self.nugget.is_finite() || self.nugget < 0.0 || self.struktur.iter().any(|s| !s.sill.is_finite() || s.sill < 0.0) {
            return Err("nugget dan sill tidak boleh negatif".into());
        }
        if self.sill() <= 0.0 {
            return Err("variogram belum diisi".into());
        }
        if self.struktur.iter().any(|s| s.sill > 0.0 && s.range.iter().any(|a| !a.is_finite() || *a <= 0.0)) {
            return Err("range harus lebih dari 0".into());
        }
        Ok(())
    }
    /// Vektor satuan major, semi-major, minor (timur, utara, atas).
    pub fn sumbu(&self) -> [[f64; 3]; 3] {
        let r = |d: f64| d * std::f64::consts::PI / 180.0;
        let (sa, ca) = libm::sincos(r(self.dip_dir));
        let (sd, cd) = libm::sincos(r(self.dip));
        let (sp, cp) = libm::sincos(r(self.pitch));
        let strike = [-ca, sa, 0.0];
        let turun = [sa * cd, ca * cd, -sd];
        let normal = [sa * sd, ca * sd, cd];
        let g = |a: f64, b: f64| [0, 1, 2].map(|k| a * strike[k] + b * turun[k]);
        [g(cp, sp), g(-sp, cp), normal]
    }
    /// Kovarians struktur (tanpa nugget) pada vektor jarak `h`.
    pub fn kovarians(&self, h: [f64; 3], sumbu: &[[f64; 3]; 3]) -> f64 {
        let u = sumbu.map(|s| s[0] * h[0] + s[1] * h[1] + s[2] * h[2]);
        self.struktur
            .iter()
            .filter(|s| s.sill > 0.0)
            .map(|s| {
                let d = ((u[0] / s.range[0]).powi(2) + (u[1] / s.range[1]).powi(2) + (u[2] / s.range[2]).powi(2)).sqrt();
                s.sill
                    * match s.jenis {
                        Jenis::Spherical if d >= 1.0 => 0.0,
                        Jenis::Spherical => 1.0 - 1.5 * d + 0.5 * d * d * d,
                        Jenis::Exponential => libm::exp(-3.0 * d),
                        Jenis::Gaussian => libm::exp(-3.0 * d * d),
                    }
            })
            .sum()
    }
    /// f = (sill - gamma_bar(V,V)) / sill untuk blok `ukuran` (x, y, z sejajar timur, utara, atas).
    /// Nugget habis terata-rata di dalam blok. Integral atas selisih dua titik acak di blok, berbobot segitiga.
    pub fn faktor_f(&self, ukuran: [f64; 3]) -> f64 {
        const N: usize = 32;
        let sumbu = self.sumbu();
        // titik tengah kelas pada [-1, 1], bobot (1 - |t|)
        let t: Vec<(f64, f64)> = (0..N).map(|i| (2.0 * (i as f64 + 0.5) / N as f64 - 1.0, 0.0)).map(|(t, _)| (t, 1.0 - t.abs())).collect();
        let jml: f64 = t.iter().map(|x| x.1).sum();
        let mut s = 0.0;
        // C(h) = C(-h): cukup separuh sumbu z
        for &(z, wz) in &t[N / 2..] {
            for &(y, wy) in &t {
                for &(x, wx) in &t {
                    s += wx * wy * wz * self.kovarians([x * ukuran[0], y * ukuran[1], z * ukuran[2]], &sumbu);
                }
            }
        }
        2.0 * s / (jml * jml * jml) / self.sill()
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    fn sph(nugget: f64, sill: f64, range: [f64; 3]) -> Variogram {
        Variogram { nugget, struktur: vec![Struktur { jenis: Jenis::Spherical, sill, range }], ..Default::default() }
    }
    #[test]
    fn f_batas() {
        // blok sangat kecil: hanya nugget yang hilang; nugget murni: f = 0
        assert!((sph(0.3, 0.7, [100.0; 3]).faktor_f([0.001; 3]) - 0.7).abs() < 1e-4);
        assert_eq!(sph(1.0, 0.0, [1.0; 3]).faktor_f([5.0; 3]), 0.0);
        // makin besar blok makin kecil f
        let v = sph(0.2, 0.8, [60.0, 40.0, 10.0]);
        let f: Vec<f64> = [2.0, 5.0, 10.0, 20.0].iter().map(|&l| v.faktor_f([l; 3])).collect();
        assert!(f.windows(2).all(|w| w[1] < w[0]), "{f:?}");
    }
    /// Garis 1D, spherical, L <= a: gamma_bar = C (L/2a - L^3 / 20a^3) (Journel & Huijbregts, fungsi F).
    #[test]
    fn f_sama_dengan_rumus_garis() {
        for (l, a) in [(10.0, 40.0), (30.0, 40.0), (40.0, 40.0)] {
            let g: f64 = l / (2.0 * a) - (l / a as f64).powi(3) / 20.0;
            let f = sph(0.0, 1.0, [a; 3]).faktor_f([l, 1e-9, 1e-9]);
            assert!((f - (1.0 - g)).abs() < 1e-3, "L={l}: {f} lawan {}", 1.0 - g);
        }
    }
    #[test]
    fn sumbu_vein() {
        // vein dip 90 ke timur: strike utara, sumbu minor menunjuk timur
        let v = Variogram { dip_dir: 90.0, dip: 90.0, pitch: 0.0, ..Default::default() };
        let s = v.sumbu();
        let dekat = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12);
        assert!(dekat(s[0], [0.0, 1.0, 0.0]) && dekat(s[1], [0.0, 0.0, -1.0]) && dekat(s[2], [1.0, 0.0, 0.0]), "{s:?}");
        // pitch 5: major menukik 5 derajat ke utara
        let s = Variogram { pitch: 5.0, ..v }.sumbu();
        assert!(s[0][1] > 0.99 && (s[0][2] + libm::sin(5f64.to_radians())).abs() < 1e-12);
    }
}
