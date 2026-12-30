//! Wireframe tertutup: pemeriksaan, volume, dan titik di dalam.
use crate::mesh::Mesh;
use std::collections::HashMap;

pub struct Padat {
    pub nama: String,
    pub volume: f64,
    /// tepi yang tidak dipakai tepat dua segitiga; 0 = tertutup
    pub tepi_terbuka: usize,
    v: Vec<[f64; 3]>,
    t: Vec<[u32; 3]>,
    pub(crate) kotak: [[f64; 3]; 2],
    /// kisi XY: daftar segitiga per sel
    sel: Vec<Vec<u32>>,
    n: [usize; 2],
    uk: [f64; 2],
}

impl Padat {
    pub fn baru(m: &Mesh) -> Padat {
        // titik berhimpit (1 mm) dijadikan satu
        let mut no: HashMap<[i64; 3], u32> = HashMap::new();
        let mut v: Vec<[f64; 3]> = vec![];
        let peta: Vec<u32> = m
            .v
            .iter()
            .map(|p| {
                *no.entry(p.map(|x| libm::round(x * 1000.0) as i64)).or_insert_with(|| {
                    v.push(*p);
                    v.len() as u32 - 1
                })
            })
            .collect();
        let t: Vec<[u32; 3]> = m.t.iter().map(|s| s.map(|k| peta[k as usize])).filter(|s| s[0] != s[1] && s[1] != s[2] && s[0] != s[2]).collect();
        let mut tepi: HashMap<(u32, u32), u32> = HashMap::new();
        for s in &t {
            for (a, b) in [(s[0], s[1]), (s[1], s[2]), (s[2], s[0])] {
                *tepi.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        // Tepi terbuka = dipakai ganjil kali. Tepi yang dipakai 4 kali adalah jepitan: dua dinding solid bertemu
        // (tebal nol, lazim di ujung vein), permukaannya tetap tertutup.
        let mut k = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for p in t.iter().flatten().map(|&i| v[i as usize]) {
            for d in 0..3 {
                k[0][d] = k[0][d].min(p[d]);
                k[1][d] = k[1][d].max(p[d]);
            }
        }
        let o = k[0];
        let volume = t
            .iter()
            .map(|s| {
                let [a, b, c] = s.map(|i| [0, 1, 2].map(|d| v[i as usize][d] - o[d]));
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
            })
            .sum::<f64>()
            .abs();
        let sisi = (t.len() as f64).sqrt().ceil().clamp(1.0, 512.0) as usize;
        let n = [sisi, sisi];
        let uk = [0, 1].map(|d| ((k[1][d] - k[0][d]) / sisi as f64).max(1e-9));
        let mut sel = vec![vec![]; n[0] * n[1]];
        for (i, s) in t.iter().enumerate() {
            let r = [0, 1].map(|d| {
                let x = s.map(|j| v[j as usize][d]);
                let g = |x: f64| (((x - k[0][d]) / uk[d]) as usize).min(n[d] - 1);
                (g(x[0].min(x[1]).min(x[2])), g(x[0].max(x[1]).max(x[2])))
            });
            for y in r[1].0..=r[1].1 {
                for x in r[0].0..=r[0].1 {
                    sel[y * n[0] + x].push(i as u32);
                }
            }
        }
        Padat { nama: m.nama.clone(), volume, tepi_terbuka: tepi.values().filter(|&&c| c % 2 == 1).count(), v, t, kotak: k, sel, n, uk }
    }
    /// Dip direction, dip, dan pitch arah terpanjang wireframe ini (`vario::arah_titik` atas titik-titiknya).
    pub fn arah(&self) -> Option<(f64, f64, f64)> {
        crate::vario::arah_titik(&self.v)
    }
    /// Ketinggian permukaan di garis tegak (x, y), dari bawah ke atas.
    pub fn potong(&self, x: f64, y: f64, o: &mut Vec<f64>) {
        o.clear();
        if x < self.kotak[0][0] || x > self.kotak[1][0] || y < self.kotak[0][1] || y > self.kotak[1][1] {
            return;
        }
        // digeser sangat sedikit supaya sinar tidak tepat mengenai tepi segitiga
        let q = [x + 1.37e-6, y + 2.11e-6];
        let g = |d: usize| (((q[d] - self.kotak[0][d]) / self.uk[d]) as usize).min(self.n[d] - 1);
        for &i in &self.sel[g(1) * self.n[0] + g(0)] {
            let [a, b, c] = self.t[i as usize].map(|j| self.v[j as usize]);
            let s = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
            let (u, v, w) = (s(b, c), s(c, a), s(a, b));
            if (u > 0.0 && v > 0.0 && w > 0.0) || (u < 0.0 && v < 0.0 && w < 0.0) {
                o.push((u * a[2] + v * b[2] + w * c[2]) / (u + v + w));
            }
        }
        o.sort_by(f64::total_cmp);
    }
    /// Sinar tegak ke atas, dihitung ganjil / genap.
    pub fn memuat(&self, p: [f64; 3]) -> bool {
        if (0..3).any(|d| p[d] < self.kotak[0][d] || p[d] > self.kotak[1][d]) {
            return false;
        }
        let mut z = vec![];
        self.potong(p[0], p[1], &mut z);
        z.iter().filter(|z| **z > p[2]).count() % 2 == 1
    }
}

#[cfg(test)]
pub fn balok(a: [f64; 3], b: [f64; 3]) -> Mesh {
    let v = (0..8).map(|i| [0, 1, 2].map(|d| if i >> d & 1 == 1 { b[d] } else { a[d] })).collect();
    let t = vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]];
    Mesh { nama: "balok".into(), v, t, buang: 0 }
}

#[cfg(test)]
mod uji {
    use super::*;
    /// Pasangan Surpac teks: .str berurutan Y, X, Z; .dtm merujuk nomor titik.
    #[test]
    fn surpac_str_dan_dtm() {
        let m = balok([100.0, 2000.0, 0.0], [110.0, 2020.0, 5.0]);
        let mut str = String::from("vein,29-Dec-26,,\n0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000\n");
        m.v.iter().for_each(|p| str += &format!("1, {:.3}, {:.3}, {:.3},\n", p[1], p[0], p[2]));
        str += "0, 0.000, 0.000, 0.000,\n0, 0.000, 0.000, 0.000, END\n";
        let mut dtm = String::from("vein.str,\n0, 0.000, 0.000, 0.000, END\nOBJECT, 1,\nTRISOLATION, 1, neighbours=no,validated=true,closed=yes\n");
        m.t.iter().enumerate().for_each(|(i, t)| dtm += &format!("{}, {}, {}, {}, 0, 0, 0,\n", i + 1, t[0] + 1, t[1] + 1, t[2] + 1));
        let (b, lewat) = crate::mesh::baca(&[("vein.dtm".into(), dtm.into_bytes()), ("vein.str".into(), str.into_bytes())], true).unwrap();
        assert!(lewat.is_empty() && b.len() == 1);
        let p = Padat::baru(&b[0]);
        assert_eq!((p.nama.as_str(), p.tepi_terbuka), ("vein", 0));
        assert!((p.volume - 1000.0).abs() < 1e-9 && p.memuat([105.0, 2015.0, 2.0]) && !p.memuat([2015.0, 105.0, 2.0]));
    }
    #[test]
    fn balok_tertutup() {
        let mut m = balok([500000.0, 9000000.0, -10.0], [500010.0, 9000020.0, 20.0]);
        let p = Padat::baru(&m);
        assert_eq!(p.tepi_terbuka, 0);
        assert!((p.volume - 6000.0).abs() < 1e-6);
        // tepat di garis diagonal segitiga pun benar
        assert!(p.memuat([500005.0, 9000010.0, 0.0]) && p.memuat([500001.0, 9000019.0, 19.9]));
        assert!(!p.memuat([500005.0, 9000010.0, 21.0]) && !p.memuat([500011.0, 9000010.0, 0.0]) && !p.memuat([500005.0, 9000010.0, -11.0]));
        m.t.pop();
        assert_eq!(Padat::baru(&m).tepi_terbuka, 3);
    }
    /// Dua balok yang bersentuhan pada satu rusuk (tebal nol di sana) tetap solid tertutup, bukan "tepi terbuka".
    #[test]
    fn jepitan_bukan_tepi_terbuka() {
        let mut m = balok([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let b = balok([1.0, 1.0, 0.0], [2.0, 2.0, 1.0]);
        m.t.extend(b.t.iter().map(|t| t.map(|i| i + 8)));
        m.v.extend(b.v);
        let p = Padat::baru(&m);
        assert_eq!(p.tepi_terbuka, 0);
        assert!((p.volume - 2.0).abs() < 1e-12 && p.memuat([0.5, 0.5, 0.5]) && p.memuat([1.5, 1.5, 0.5]) && !p.memuat([1.5, 0.5, 0.5]));
    }
}
