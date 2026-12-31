//! Sequential Gaussian Simulation di titik-titik dalam blok satu domain.
//!
//! Titik dikunjungi dengan urutan acak. Di tiap titik, simple kriging dari normal score komposit dan titik yang sudah disimulasikan
//! memberi rata-rata dan simpangan baku bersyarat, lalu nilainya diundi. Urutannya sama untuk semua realisasi, sehingga bobot cukup
//! dihitung sekali; hanya undiannya yang berbeda.
use crate::kriging::{cholesky, maju, sejajar};
use crate::pohon::{Pohon, PohonUrut};
use crate::simulasi::{Acak, selesaikan};
use crate::vario::Variogram;

/// titik per sisi blok
pub(crate) const SISI: usize = 2;
pub(crate) const PER_BLOK: usize = SISI * SISI * SISI;
/// komposit dan titik tersimulasi terdekat yang dipakai
const KOMPOSIT: usize = 20;
const TITIK: usize = 20;
/// nilai gaussian disimpan sebagai i16
const SKALA: f64 = 4000.0;
/// batas memori hasil titik satu domain
const MAKS_BYTE: usize = 1_500_000_000;

pub(crate) struct Sgs {
    nr: usize,
    /// titik menurut urutan kunjungan, dan nomor aslinya (blok * PER_BLOK + q)
    titik: Vec<[f64; 3]>,
    asli: Vec<u32>,
    pohon: PohonUrut,
    /// menurut urutan kunjungan: [t * nr + r]
    nilai: Vec<i16>,
    /// letak titik asli di urutan kunjungan
    letak: Vec<u32>,
    selesai: usize,
    acak: Acak,
    /// rata-rata dan pengali simpangan baku tiap realisasi
    baku: Vec<(f64, f64)>,
}
/// Bobot simple kriging satu titik.
struct Bobot {
    komposit: Vec<(usize, f64)>,
    titik: Vec<(usize, f64)>,
    /// 1 - jumlah bobot
    rata: f64,
    simpangan: f64,
}
impl Sgs {
    /// `titik` = semua titik blok, PER_BLOK per blok. `baku` = rata-rata dan simpangan baku medan tak bersyarat di lokasi komposit.
    pub(crate) fn baru(titik: Vec<[f64; 3]>, satuan: impl Fn([f64; 3]) -> [f64; 3], baku: &[(f64, f64)], mut acak: Acak) -> Result<Sgs, String> {
        let (n, nr) = (titik.len(), baku.len());
        if n * nr * 2 > MAKS_BYTE {
            return Err(format!("{} blok x {nr} realisasi terlalu besar untuk Sequential Gaussian; kurangi realisasi atau pakai Turning Bands", n / PER_BLOK));
        }
        let mut asli: Vec<u32> = (0..n as u32).collect();
        for i in (1..n).rev() {
            asli.swap(i, (acak.bulat() % (i as u64 + 1)) as usize);
        }
        let mut letak = vec![0; n];
        asli.iter().enumerate().for_each(|(t, i)| letak[*i as usize] = t as u32);
        let titik: Vec<_> = asli.iter().map(|i| titik[*i as usize]).collect();
        // simple kriging dengan rata-rata -m/q dan sisaan dibagi q: sama dengan pembakuan realisasi di turning bands
        let baku = baku.iter().map(|(m, q)| (-m / q, 1.0 / q)).collect();
        Ok(Sgs { nr, pohon: PohonUrut::baru(titik.iter().map(|p| satuan(*p))), titik, asli, nilai: vec![0; n * nr], letak, selesai: 0, acak, baku })
    }
    pub(crate) fn bagian(&self) -> f64 {
        self.selesai as f64 / self.asli.len() as f64
    }
    fn bobot(&self, t: usize, v: &Variogram, sumbu: &[[f64; 3]; 3], data: &[[f64; 3]], pohon: &Pohon, satuan: &impl Fn([f64; 3]) -> [f64; 3]) -> Bobot {
        let p = self.titik[t];
        let q = satuan(p);
        let k = pohon.terdekat_n(q, KOMPOSIT);
        let s = self.pohon.sebelum(q, t, TITIK);
        let nk = k.len();
        let l: Vec<[f64; 3]> = k.iter().map(|&i| data[i]).chain(s.iter().map(|&i| self.titik[i])).collect();
        let m = l.len();
        let kov = |a: [f64; 3], b: [f64; 3]| v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], sumbu);
        let mut a = vec![0.0; m * m];
        for i in 0..m {
            for j in 0..=i {
                a[i * m + j] = kov(l[i], l[j]);
            }
            // titik menyimpan bagian berstruktur saja; komposit membawa nugget
            a[i * m + i] += if i < nk { v.nugget + 1e-9 } else { 1e-6 };
        }
        cholesky(&mut a, m);
        let c: Vec<f64> = l.iter().map(|x| kov(p, *x)).collect();
        let mut u = c.clone();
        maju(&a, m, &mut u);
        let var = kov(p, p) - u.iter().map(|u| u * u).sum::<f64>();
        let mut w = c;
        selesaikan(&a, m, &mut w);
        let rata = 1.0 - w.iter().sum::<f64>();
        Bobot { titik: s.into_iter().zip(w[nk..].iter().copied()).collect(), komposit: k.into_iter().zip(w).collect(), rata, simpangan: var.max(0.0).sqrt() }
    }
    /// Paling banyak `n` titik berikutnya; benar bila semua titik sudah disimulasikan. `y` = normal score komposit.
    pub(crate) fn jalan(&mut self, n: usize, v: &Variogram, sumbu: &[[f64; 3]; 3], data: &[[f64; 3]], y: &[f64], pohon: &Pohon, satuan: impl Fn([f64; 3]) -> [f64; 3] + Sync) -> bool {
        let ini: Vec<usize> = (self.selesai..(self.selesai + n).min(self.titik.len())).collect();
        // bobot hanya bergantung pada letak dan urutan, jadi boleh dihitung bersamaan; nilainya diundi berurutan
        let w = sejajar(&ini, |t| self.bobot(t, v, sumbu, data, pohon, &satuan));
        let nr = self.nr;
        let mut z = vec![0.0; nr];
        for (&t, w) in ini.iter().zip(&w) {
            let tetap: f64 = w.komposit.iter().map(|(i, w)| w * y[*i]).sum();
            z.iter_mut().zip(&self.baku).for_each(|(z, b)| *z = tetap + w.rata * b.0);
            for (i, w) in &w.titik {
                let w = w / SKALA;
                z.iter_mut().zip(&self.nilai[i * nr..(i + 1) * nr]).for_each(|(z, s)| *z += w * *s as f64);
            }
            for (r, o) in self.nilai[t * nr..(t + 1) * nr].iter_mut().enumerate() {
                *o = ((z[r] + w.simpangan * self.baku[r].1 * self.acak.n()) * SKALA) as i16;
            }
        }
        self.selesai += ini.len();
        self.selesai == self.titik.len()
    }
    /// Nilai gaussian titik ke-`q` blok ke-`b` di realisasi `r`.
    pub(crate) fn di(&self, b: usize, q: usize, r: usize) -> f64 {
        self.nilai[self.letak[b * PER_BLOK + q] as usize * self.nr + r] as f64 / SKALA
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::hitung::satuan;
    use crate::vario::{Jenis, Struktur};
    /// Tanpa komposit di dekatnya, medan hasil SGS harus punya rata-rata 0 dan kovarians model.
    #[test]
    fn kovarians_sama_dengan_model() {
        for jenis in [Jenis::Spherical, Jenis::Exponential, Jenis::Gaussian] {
            let v = Variogram { nugget: 0.3, struktur: vec![Struktur { jenis, sill: 0.7, range: [40.0, 25.0, 10.0] }], dip_dir: 270.0, dip: 70.0, pitch: 30.0 };
            let s = v.sumbu();
            let (nx, ny, nz) = (24, 24, 8);
            let p: Vec<[f64; 3]> = (0..nx * ny * nz).map(|i| [(i % nx) as f64 * 4.0, (i / nx % ny) as f64 * 4.0, (i / nx / ny) as f64 * 4.0]).collect();
            let ke = |p: [f64; 3]| satuan(&v, &s, p);
            let nr = 200;
            let mut g = Sgs::baru(p.clone(), ke, &vec![(0.0, 1.0); nr], Acak(3)).unwrap();
            let (data, y) = (vec![[1e6; 3]], vec![0.0]);
            let pohon = Pohon::baru(data.iter().map(|p| ke(*p)));
            while !g.jalan(1000, &v, &s, &data, &y, &pohon, ke) {}
            let di = |i: usize, r: usize| g.di(i / PER_BLOK, i % PER_BLOK, r);
            for (dx, dy, dz) in [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1), (3, 0, 0), (0, 3, 0), (0, 0, 3), (2, 2, 2), (0, 7, 0)] {
                let (mut c, mut n) = (0.0, 0.0);
                for i in 0..p.len() {
                    let (x, yy, z) = (i % nx, i / nx % ny, i / nx / ny);
                    if x + dx < nx && yy + dy < ny && z + dz < nz {
                        let j = i + dx + dy * nx + dz * nx * ny;
                        (0..nr).step_by(4).for_each(|r| c += di(i, r) * di(j, r));
                        n += (nr / 4) as f64;
                    }
                }
                let m = v.kovarians([dx as f64 * 4.0, dy as f64 * 4.0, dz as f64 * 4.0], &s);
                assert!((c / n - m).abs() < 0.05, "{jenis:?} {dx} {dy} {dz}: {} lawan {m}", c / n);
            }
        }
    }
}
