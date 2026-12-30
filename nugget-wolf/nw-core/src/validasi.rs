//! Validasi: swath plot dan ringkasan validasi silang.
use crate::data::{Blok, Komposit};
use crate::hitung::{Par, Tanda};
use crate::kriging::Duga;
use std::collections::BTreeMap;

/// Satu irisan swath; `None` = tidak ada data di irisan itu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swath {
    /// tengah irisan
    pub s: f64,
    pub kriging: Option<f64>,
    pub nn: Option<f64>,
    pub komposit: Option<f64>,
    pub volume: f64,
    pub n_komposit: usize,
}
/// Rata-rata per irisan tegak lurus `sumbu` (0 timur, 1 utara, 2 elevasi), selebar `lebar`, berbobot volume blok.
/// `domain` = `None` untuk semua domain. Komposit sudah dikenai top-cut domainnya. `nn` = `Hasil::nn`.
pub fn swath(k: &[Komposit], b: &[Blok], t: &Tanda, nn: &[f32], par: &Par, domain: Option<usize>, sumbu: usize, lebar: f64) -> Vec<Swath> {
    if !(lebar > 0.0) {
        return vec![];
    }
    let ikut = |d: Option<u16>| d.is_some_and(|d| domain.is_none_or(|x| x == d as usize));
    // jumlah kadar x bobot dan jumlah bobot: kriging, nn, komposit
    let mut o: BTreeMap<i64, ([[f64; 2]; 3], f64)> = BTreeMap::new();
    let no = |p: [f64; 3]| libm::floor(p[sumbu] / lebar) as i64;
    let tambah = |x: &mut [f64; 2], v: f64, w: f64| (x[0], x[1]) = (x[0] + v * w, x[1] + w);
    for (i, b) in b.iter().enumerate().filter(|(i, b)| ikut(t.blok[*i]) && b.kadar.is_some()) {
        let v = b.uk[0] * b.uk[1] * b.uk[2];
        let e = o.entry(no(b.p)).or_default();
        e.1 += v;
        tambah(&mut e.0[0], b.kadar.unwrap(), v);
        if let Some(n) = nn.get(i).filter(|n| n.is_finite()) {
            tambah(&mut e.0[1], *n as f64, v);
        }
    }
    for (i, k) in k.iter().enumerate().filter(|(i, _)| ikut(t.komposit[*i])) {
        let c = par.domain.get(&t.nama[t.komposit[i].unwrap() as usize]).and_then(|d| d.top_cut).unwrap_or(f64::INFINITY);
        tambah(&mut o.entry(no(k.p)).or_default().0[2], k.kadar.min(c), 1.0);
    }
    let r = |x: [f64; 2]| (x[1] > 0.0).then(|| x[0] / x[1]);
    o.into_iter().map(|(i, (x, v))| Swath { s: (i as f64 + 0.5) * lebar, kriging: r(x[0]), nn: r(x[1]), komposit: r(x[2]), volume: v, n_komposit: x[2][1] as usize }).collect()
}

/// Ringkasan validasi silang.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingkasSilang {
    pub n: usize,
    /// komposit yang bisa ditaksir
    pub tertaksir: usize,
    pub rata_benar: f64,
    pub rata_taksir: f64,
    /// akar rata-rata kuadrat kesalahan
    pub rmse: f64,
    /// koefisien korelasi
    pub r: f64,
    /// kemiringan regresi kadar sebenarnya terhadap taksiran; 1 = tanpa bias bersyarat
    pub regresi: f64,
    /// rata-rata kuadrat (kesalahan / simpangan baku kriging); 1 = varians kriging sesuai dengan kesalahannya
    pub baku: f64,
}
impl RingkasSilang {
    /// Selisih rata-rata taksiran terhadap sebenarnya (0,05 = 5 %).
    pub fn bias(&self) -> f64 {
        self.rata_taksir / self.rata_benar - 1.0
    }
}
pub fn ringkas<'a>(d: impl Iterator<Item = &'a Duga>) -> Option<RingkasSilang> {
    let (mut n, mut l) = (0, vec![]);
    for d in d {
        n += 1;
        l.extend(d.taksir.map(|t| (d.benar, t, d.kv)));
    }
    if l.len() < 2 {
        return None;
    }
    let m = l.len() as f64;
    let (ra, rt) = (l.iter().map(|x| x.0).sum::<f64>() / m, l.iter().map(|x| x.1).sum::<f64>() / m);
    let jml = |f: &dyn Fn(&(f64, f64, f64)) -> f64| l.iter().map(f).sum::<f64>();
    let (aa, tt, at) = (jml(&|x| (x.0 - ra) * (x.0 - ra)), jml(&|x| (x.1 - rt) * (x.1 - rt)), jml(&|x| (x.0 - ra) * (x.1 - rt)));
    let galat = |x: &(f64, f64, f64)| (x.1 - x.0) * (x.1 - x.0);
    Some(RingkasSilang { n, tertaksir: l.len(), rata_benar: ra, rata_taksir: rt, rmse: (jml(&galat) / m).sqrt(), r: at / (aa * tt).sqrt(), regresi: at / tt, baku: jml(&|x| galat(x) / x.2) / m })
}
