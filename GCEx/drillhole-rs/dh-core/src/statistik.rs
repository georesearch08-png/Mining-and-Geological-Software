//! Kelas kadar dan statistik sampel: port bagian statistik `buildDH` (yang tampil di panel Data dan legenda).
use crate::bor::Bor;
use crate::sayatan::Slab;

/// Warna kelas dari kadar rendah ke tinggi.
pub const WARNA: [[u8; 3]; 7] = [[0x8f, 0x92, 0x99], [0x41, 0xb0, 0x6a], [0xe6, 0xc2, 0x3c], [0xf0, 0xa0, 0x30], [0xdc, 0x4a, 0x3c], [0x8e, 0x5b, 0xd0], [0x4a, 0x86, 0xdd]];

#[derive(Debug, Clone, PartialEq)]
pub struct Kelas {
    /// batas naik, paling banyak enam
    pub batas: Vec<f64>,
}
impl Default for Kelas {
    fn default() -> Self {
        Kelas { batas: vec![0.5, 1.0] }
    }
}
impl Kelas {
    /// Batas yang diketik pengguna: `0.5, 1` atau `0,5; 1`.
    pub fn baca(s: &str) -> Kelas {
        let koma = !s.contains(';');
        let mut b: Vec<f64> = s.split(|c: char| c == ';' || c.is_whitespace() || (koma && c == ',')).filter_map(|x| x.trim().replace(',', ".").parse().ok()).filter(|x: &f64| x.is_finite()).collect();
        b.sort_by(f64::total_cmp);
        b.dedup();
        b.truncate(6);
        Kelas { batas: b }
    }
    pub fn dari(&self, v: f64) -> usize {
        self.batas.iter().take_while(|b| v >= **b).count()
    }
    pub fn nama(&self, i: usize) -> String {
        match (i, self.batas.len()) {
            (_, 0) => "Semua".into(),
            (0, _) => format!("< {}", self.batas[0]),
            (i, n) if i == n => format!("≥ {}", self.batas[n - 1]),
            (i, _) => format!("{} – {}", self.batas[i - 1], self.batas[i]),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Jumlah {
    pub n: usize,
    pub panjang: f64,
    /// Σ kadar × panjang
    pub metal: f64,
}
impl Jumlah {
    fn tambah(&mut self, v: f64, l: f64) {
        self.n += 1;
        self.panjang += l;
        self.metal += v * l;
    }
    pub fn rerata(&self) -> Option<f64> {
        (self.panjang > 0.0).then(|| self.metal / self.panjang)
    }
}
#[derive(Debug, Clone, Default)]
pub struct Statistik {
    pub semua: Jumlah,
    pub kosong: usize,
    pub kelas: Vec<Jumlah>,
    pub nilai: Vec<f64>,
}
impl Statistik {
    /// Interval yang terpotong slab dihitung sepanjang bagian yang di dalam.
    pub fn hitung(b: &Bor, unsur: usize, k: &Kelas, slab: Option<&Slab>) -> Statistik {
        let mut s = Statistik { kelas: vec![Jumlah::default(); k.batas.len() + 1], ..Default::default() };
        if unsur >= b.unsur.len() {
            return s;
        }
        for a in b.lubang.iter().flat_map(|l| &l.assay) {
            let mut l = a.ke - a.dari;
            if let Some(q) = slab {
                let Some(p) = q.potong(a.p[0], a.p[1]) else { continue };
                l *= jarak(p) / jarak(a.p).max(1e-9);
            }
            let v = a.kadar[unsur];
            if v.is_nan() {
                s.kosong += 1;
                continue;
            }
            s.semua.tambah(v, l);
            s.kelas[k.dari(v)].tambah(v, l);
            s.nilai.push(v);
        }
        s.nilai.sort_by(f64::total_cmp);
        s
    }
    pub fn min_maks(&self) -> Option<[f64; 2]> {
        Some([*self.nilai.first()?, *self.nilai.last()?])
    }
    pub fn rata(&self) -> Option<f64> {
        (!self.nilai.is_empty()).then(|| self.nilai.iter().sum::<f64>() / self.nilai.len() as f64)
    }
    /// 20 batang dari nilai terkecil sampai persentil 98; sisanya masuk batang terakhir.
    pub fn histogram(&self) -> Option<([usize; 20], f64, f64)> {
        let (lo, hi) = (*self.nilai.first()?, self.nilai[(self.nilai.len() as f64 * 0.98) as usize]);
        if self.nilai.len() < 5 || hi <= lo {
            return None;
        }
        let mut b = [0; 20];
        for v in &self.nilai {
            b[(((v - lo) / (hi - lo) * 20.0) as usize).min(19)] += 1;
        }
        Some((b, lo, hi))
    }
}
fn jarak(p: [[f64; 3]; 2]) -> f64 {
    (0..3).map(|k| (p[1][k] - p[0][k]).powi(2)).sum::<f64>().sqrt()
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn batas_kelas() {
        assert_eq!(Kelas::baca("1, 0.5").batas, [0.5, 1.0]);
        assert_eq!(Kelas::baca("0,5; 1").batas, [0.5, 1.0]);
        assert_eq!(Kelas::baca("").nama(0), "Semua");
        let k = Kelas::default();
        assert_eq!([0.49, 0.5, 1.0, 9.0].map(|v| k.dari(v)), [0, 1, 2, 2]);
        assert_eq!([0, 1, 2].map(|i| k.nama(i)), ["< 0.5", "0.5 – 1", "≥ 1"]);
    }
}
