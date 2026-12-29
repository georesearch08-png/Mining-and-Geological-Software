//! Pohon k-d untuk mencari titik terdekat.
pub struct Pohon {
    p: Vec<([f64; 3], u32)>,
}
impl Pohon {
    pub fn baru(p: impl Iterator<Item = [f64; 3]>) -> Pohon {
        let mut p: Vec<_> = p.enumerate().map(|(i, x)| (x, i as u32)).collect();
        fn susun(p: &mut [([f64; 3], u32)], d: usize) {
            if p.len() > 1 {
                let m = p.len() / 2;
                p.select_nth_unstable_by(m, |a, b| a.0[d].total_cmp(&b.0[d]).then(a.1.cmp(&b.1)));
                let (a, b) = p.split_at_mut(m);
                susun(a, (d + 1) % 3);
                susun(&mut b[1..], (d + 1) % 3);
            }
        }
        susun(&mut p, 0);
        Pohon { p }
    }
    /// Indeks titik terdekat; bila sama jauh, indeks terkecil.
    pub fn terdekat(&self, q: [f64; 3]) -> Option<usize> {
        fn cari(p: &[([f64; 3], u32)], d: usize, q: &[f64; 3], b: &mut (f64, u32)) {
            if p.is_empty() {
                return;
            }
            let m = p.len() / 2;
            let (x, i) = &p[m];
            let j = (0..3).map(|k| (x[k] - q[k]) * (x[k] - q[k])).sum::<f64>();
            if j < b.0 || (j == b.0 && *i < b.1) {
                *b = (j, *i);
            }
            let s = q[d] - x[d];
            let (dekat, jauh) = if s < 0.0 { (&p[..m], &p[m + 1..]) } else { (&p[m + 1..], &p[..m]) };
            cari(dekat, (d + 1) % 3, q, b);
            if s * s <= b.0 {
                cari(jauh, (d + 1) % 3, q, b);
            }
        }
        let mut b = (f64::INFINITY, u32::MAX);
        cari(&self.p, 0, &q, &mut b);
        (b.1 != u32::MAX).then_some(b.1 as usize)
    }
}

#[cfg(test)]
mod uji {
    #[test]
    fn sama_dengan_cara_kasar() {
        let mut s = 7u64;
        let mut acak = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 40) as f64 / 65536.0
        };
        let p: Vec<[f64; 3]> = (0..500).map(|_| [acak(), acak(), acak().floor()]).collect();
        let t = super::Pohon::baru(p.iter().copied());
        for _ in 0..500 {
            let q = [acak(), acak(), acak()];
            let j = |a: &[f64; 3]| (0..3).map(|k| (a[k] - q[k]).powi(2)).sum::<f64>();
            let kasar = (0..p.len()).min_by(|&a, &b| j(&p[a]).total_cmp(&j(&p[b]))).unwrap();
            assert_eq!(t.terdekat(q), Some(kasar));
        }
        assert_eq!(super::Pohon::baru(std::iter::empty()).terdekat([0.0; 3]), None);
    }
}
