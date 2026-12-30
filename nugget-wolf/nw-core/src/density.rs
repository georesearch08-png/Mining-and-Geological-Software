//! Density per blok dari pengukuran: inverse distance kuadrat di dalam domain yang sama.
use crate::data::{Blok, Komposit};
use crate::hitung::{Par, ParDomain, Tanda, satuan, tandai};
use crate::kriging::sejajar;
use crate::padat::Padat;
use crate::pohon::Pohon;

const TERDEKAT: usize = 12;

/// `d` = pengukuran (`kadar` = density). Pencarian memakai arah dan range variogram domain, sejauh radius pass terbesar; tanpa
/// variogram, jarak biasa tanpa batas. `None` = di luar jangkauan pengukuran: density domain yang dipakai.
pub fn per_blok(d: &[Komposit], b: &[Blok], t: &Tanda, w: &[Padat], par: &Par) -> Vec<Option<f64>> {
    let mut o = vec![None; b.len()];
    let td = tandai(d, &[], w, par.dari_wireframe);
    for (no, nama) in t.nama.iter().enumerate() {
        // tanpa kolom domain, satu-satunya domain bernama "Semua"
        let milik = |i: usize| td.komposit[i].is_some_and(|k| td.nama[k as usize] == *nama);
        let l: Vec<&Komposit> = d.iter().enumerate().filter(|(i, _)| milik(*i)).map(|x| x.1).collect();
        if l.is_empty() {
            continue;
        }
        let bawaan = ParDomain::default();
        let p = par.domain.get(nama).unwrap_or(&bawaan);
        let ada = p.vario.periksa().is_ok();
        let s = p.vario.sumbu();
        let q = |x: [f64; 3]| if ada { satuan(&p.vario, &s, x) } else { x };
        let maks = if ada { p.pas.iter().map(|p| p.radius).fold(0.0, f64::max) } else { f64::INFINITY };
        let titik: Vec<[f64; 3]> = l.iter().map(|k| q(k.p)).collect();
        let pohon = Pohon::baru(titik.iter().copied());
        let ib: Vec<usize> = (0..b.len()).filter(|&i| t.blok[i] == Some(no as u16)).collect();
        let hasil = sejajar(&ib, |i| {
            let x = q(b[i].p);
            let (mut a, mut w) = (0.0, 0.0);
            for j in pohon.terdekat_n(x, TERDEKAT) {
                let h2 = (0..3).map(|k| (titik[j][k] - x[k]) * (titik[j][k] - x[k])).sum::<f64>();
                if h2.sqrt() > maks {
                    break;
                }
                let u = 1.0 / h2.max(1e-6);
                (a, w) = (a + u * l[j].kadar, w + u);
            }
            (w > 0.0).then(|| a / w)
        });
        ib.into_iter().zip(hasil).for_each(|(i, v)| o[i] = v);
    }
    o
}

#[cfg(test)]
mod uji {
    use super::*;
    fn k(x: f64, v: f64, d: &str) -> Komposit {
        Komposit { p: [x, 0.0, 0.0], kadar: v, domain: d.into(), lubang: String::new() }
    }
    #[test]
    fn hanya_dari_domain_yang_sama_dan_dalam_jangkauan() {
        let b: Vec<Blok> = [(5.0, "A"), (5.0, "B"), (900.0, "A"), (5.0, "C")].map(|(x, d)| Blok { p: [x, 0.0, 0.0], uk: [1.0; 3], kadar: None, domain: d.into(), pas: String::new(), density: None }).into();
        let d = [k(0.0, 2.0, "A"), k(10.0, 3.0, "A"), k(5.0, 1.6, "B")];
        let t = tandai(&d, &b, &[], false);
        let mut par = Par::default();
        // tanpa variogram: tanpa batas jarak
        let o = per_blok(&d, &b, &t, &[], &par);
        assert!((o[0].unwrap() - 2.5).abs() < 1e-12 && o[1] == Some(1.6) && o[2].is_some() && o[3].is_none());
        let p = par.domain.entry("A".into()).or_default();
        p.vario.struktur[0].sill = 1.0;
        p.vario.struktur[0].range = [50.0; 3];
        // radius pass terbesar 3 x 50 m: blok di 900 m memakai density domain
        assert_eq!(per_blok(&d, &b, &t, &[], &par)[2], None);
    }
}
