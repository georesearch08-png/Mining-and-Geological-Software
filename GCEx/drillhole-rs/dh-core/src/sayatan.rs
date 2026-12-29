//! Bidang sayatan dan slab: port `secGeom` (mode H dan Slicer), `clipSeg`, dan rentang penggeser `updRange`.
use crate::jejak::P3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bidang {
    /// 0 sampai 90 derajat; di bawah 0,5 dianggap mendatar
    pub dip: f64,
    /// arah kemiringan (dip direction), derajat
    pub dip_az: f64,
    /// titik yang dilewati bidang bila `pos` = 0
    pub pusat: P3,
}
/// `u` mendatar sepanjang strike, `w` turun mengikuti kemiringan, `n` tegak lurus bidang.
#[derive(Debug, Clone, Copy)]
pub struct Rangka {
    pub u: P3,
    pub w: P3,
    pub n: P3,
    pub c: P3,
    pub datar: bool,
}
pub fn kali(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Rangka {
    /// Jarak bertanda dari titik `c` ke arah `a`.
    pub fn sepanjang(&self, a: P3, p: P3) -> f64 {
        kali(a, [p[0] - self.c[0], p[1] - self.c[1], p[2] - self.c[2]])
    }
    /// Koordinat gambar 2D: denah = E, N; penampang = jarak sepanjang strike, ketinggian di bidang.
    pub fn datar2(&self, p: P3) -> [f64; 2] {
        if self.datar { [p[0], p[1]] } else { [self.sepanjang(self.u, p), -self.sepanjang(self.w, p)] }
    }
}
impl Bidang {
    pub fn datar(&self) -> bool {
        self.dip < 0.5
    }
    pub fn rangka(&self) -> Rangka {
        if self.datar() {
            return Rangka { u: [0.0, 1.0, 0.0], w: [1.0, 0.0, 0.0], n: [0.0, 0.0, 1.0], c: [0.0; 3], datar: true };
        }
        let (a, d) = ((self.dip_az.rem_euclid(360.0) - 90.0).to_radians(), self.dip.min(90.0).to_radians());
        let (sa, ca, sd, cd) = (a.sin(), a.cos(), d.sin(), d.cos());
        Rangka { u: [sa, ca, 0.0], w: [ca * cd, -sa * cd, -sd], n: [ca * sd, -sa * sd, cd], c: self.pusat, datar: false }
    }
    /// Posisi terjauh yang masih menyentuh data (elevasi untuk bidang mendatar, selain itu jarak dari pusat).
    pub fn rentang(&self, g: &[f64; 6]) -> [f64; 2] {
        let r = self.rangka();
        if r.datar {
            return [g[4].floor(), g[5].ceil()];
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for i in 0..8 {
            let d = r.sepanjang(r.n, [g[i & 1], g[2 + (i >> 1 & 1)], g[4 + (i >> 2)]]);
            (lo, hi) = (lo.min(d), hi.max(d));
        }
        [lo.floor() - 10.0, hi.ceil() + 10.0]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Slab {
    pub r: Rangka,
    pub bawah: f64,
    pub atas: f64,
}
impl Slab {
    pub fn baru(b: &Bidang, pos: f64, tebal: f64) -> Slab {
        let t = tebal.max(0.1) / 2.0;
        Slab { r: b.rangka(), bawah: pos - t, atas: pos + t }
    }
    /// Bagian ruas yang berada di dalam slab.
    pub fn potong(&self, a: P3, b: P3) -> Option<[P3; 2]> {
        let (d1, d2) = (self.r.sepanjang(self.r.n, a), self.r.sepanjang(self.r.n, b));
        let dd = d2 - d1;
        if dd.abs() < 1e-9 {
            return (self.bawah..=self.atas).contains(&d1).then_some([a, b]);
        }
        let (p, q) = ((self.bawah - d1) / dd, (self.atas - d1) / dd);
        let (t0, t1) = (p.min(q).max(0.0), p.max(q).min(1.0));
        (t0 < t1).then(|| [t0, t1].map(|t| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)))
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn rangka_saling_tegak_lurus() {
        for (dip, dip_az) in [(90.0, 0.0), (60.0, 135.0), (30.0, 300.0)] {
            let r = Bidang { dip, dip_az, pusat: [5.0, 6.0, 7.0] }.rangka();
            for (a, b, h) in [(r.u, r.w, 0.0), (r.u, r.n, 0.0), (r.w, r.n, 0.0), (r.u, r.u, 1.0), (r.n, r.n, 1.0), (r.w, r.w, 1.0)] {
                assert!((kali(a, b) - h).abs() < 1e-12);
            }
            // w turun ke arah dip direction
            let a = dip_az.to_radians();
            assert!(r.w[2] < 0.0 && r.w[0] * a.sin() + r.w[1] * a.cos() > -1e-12);
        }
    }

    #[test]
    fn ruas_dipotong_slab() {
        let s = Slab::baru(&Bidang { dip: 0.0, dip_az: 0.0, pusat: [0.0; 3] }, 100.0, 10.0);
        assert_eq!(s.potong([0.0, 0.0, 110.0], [0.0, 10.0, 90.0]), Some([[0.0, 2.5, 105.0], [0.0, 7.5, 95.0]]));
        assert_eq!(s.potong([0.0, 0.0, 120.0], [0.0, 0.0, 106.0]), None);
        assert_eq!(s.potong([0.0, 0.0, 105.0], [9.0, 0.0, 105.0]), Some([[0.0, 0.0, 105.0], [9.0, 0.0, 105.0]]));
    }
}
