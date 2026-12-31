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
    /// Paling banyak `n` titik terdekat, dari yang paling dekat; bila sama jauh, indeks terkecil dulu.
    pub fn terdekat_n(&self, q: [f64; 3], n: usize) -> Vec<usize> {
        fn cari(p: &[([f64; 3], u32)], d: usize, q: &[f64; 3], n: usize, b: &mut Vec<(f64, u32)>) {
            if p.is_empty() {
                return;
            }
            let m = p.len() / 2;
            let (x, i) = &p[m];
            let j = ((0..3).map(|k| (x[k] - q[k]) * (x[k] - q[k])).sum::<f64>(), *i);
            let di = b.partition_point(|a| *a < j);
            if di < n {
                b.truncate(n - 1);
                b.insert(di, j);
            }
            let s = q[d] - x[d];
            let (dekat, jauh) = if s < 0.0 { (&p[..m], &p[m + 1..]) } else { (&p[m + 1..], &p[..m]) };
            cari(dekat, (d + 1) % 3, q, n, b);
            if b.len() < n || s * s <= b[n - 1].0 {
                cari(jauh, (d + 1) % 3, q, n, b);
            }
        }
        let mut b = Vec::with_capacity(n + 1);
        if n > 0 {
            cari(&self.p, 0, &q, n, &mut b);
        }
        b.into_iter().map(|x| x.1 as usize).collect()
    }
}

/// Pohon atas titik yang nomornya = urutan kunjungan, untuk mencari yang terdekat di antara titik yang lebih dulu.
pub struct PohonUrut {
    pohon: Pohon,
    /// nomor terkecil di cabang yang akarnya di letak yang sama
    min: Vec<u32>,
}
impl PohonUrut {
    pub fn baru(p: impl Iterator<Item = [f64; 3]>) -> PohonUrut {
        fn isi(p: &[([f64; 3], u32)], o: &mut [u32]) -> u32 {
            if p.is_empty() {
                return u32::MAX;
            }
            let m = p.len() / 2;
            let (a, b) = o.split_at_mut(m);
            let k = isi(&p[..m], a).min(isi(&p[m + 1..], &mut b[1..])).min(p[m].1);
            b[0] = k;
            k
        }
        let pohon = Pohon::baru(p);
        let mut min = vec![0; pohon.p.len()];
        isi(&pohon.p, &mut min);
        PohonUrut { pohon, min }
    }
    /// Seperti `terdekat_n`, hanya titik bernomor kurang dari `batas`.
    pub fn sebelum(&self, q: [f64; 3], batas: usize, n: usize) -> Vec<usize> {
        struct Cari<'a> {
            q: &'a [f64; 3],
            batas: u32,
            n: usize,
            b: Vec<(f64, u32)>,
        }
        fn cari(p: &[([f64; 3], u32)], min: &[u32], d: usize, c: &mut Cari) {
            let m = p.len() / 2;
            if p.is_empty() || min[m] >= c.batas {
                return;
            }
            let (x, i) = &p[m];
            if *i < c.batas {
                let j = ((0..3).map(|k| (x[k] - c.q[k]) * (x[k] - c.q[k])).sum::<f64>(), *i);
                let di = c.b.partition_point(|a| *a < j);
                if di < c.n {
                    c.b.truncate(c.n - 1);
                    c.b.insert(di, j);
                }
            }
            let s = c.q[d] - x[d];
            let (kiri, kanan) = ((&p[..m], &min[..m]), (&p[m + 1..], &min[m + 1..]));
            let (dekat, jauh) = if s < 0.0 { (kiri, kanan) } else { (kanan, kiri) };
            cari(dekat.0, dekat.1, (d + 1) % 3, c);
            if c.b.len() < c.n || s * s <= c.b[c.n - 1].0 {
                cari(jauh.0, jauh.1, (d + 1) % 3, c);
            }
        }
        let mut c = Cari { q: &q, batas: batas as u32, n, b: Vec::with_capacity(n + 1) };
        cari(&self.pohon.p, &self.min, 0, &mut c);
        c.b.into_iter().map(|x| x.1 as usize).collect()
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
        let u = super::PohonUrut::baru(p.iter().copied());
        for _ in 0..500 {
            let q = [acak(), acak(), acak()];
            let j = |a: &[f64; 3]| (0..3).map(|k| (a[k] - q[k]).powi(2)).sum::<f64>();
            let kasar = (0..p.len()).min_by(|&a, &b| j(&p[a]).total_cmp(&j(&p[b]))).unwrap();
            assert_eq!(t.terdekat(q), Some(kasar));
            let mut urut: Vec<usize> = (0..p.len()).collect();
            urut.sort_by(|&a, &b| j(&p[a]).total_cmp(&j(&p[b])));
            assert_eq!(t.terdekat_n(q, 12), urut[..12]);
            for batas in [0, 5, 60, 500] {
                let dulu: Vec<usize> = urut.iter().copied().filter(|i| *i < batas).take(12).collect();
                assert_eq!(u.sebelum(q, batas, 12), dulu);
            }
        }
        assert_eq!(super::Pohon::baru(std::iter::empty()).terdekat([0.0; 3]), None);
    }
}
