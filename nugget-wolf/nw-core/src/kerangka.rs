//! Kerangka block model: blok induk di dalam area of interest, dipecah menjadi sub-blok di batas wireframe dan topografi.
//!
//! Aturannya sama dengan M1 di `GCEx/spesifikasi/03_BATAS_PERMUKAAN.md`: tiap sub-blok minimum dinilai dari titik pusatnya; delapan
//! sub-blok yang domainnya sama digabung lagi, jadi hanya blok di batas yang terpecah.
use crate::bm::{Sumbu, putar};
use crate::data::Blok;
use crate::kriging::sejajar;
use crate::padat::Padat;

/// tingkat sub-blok paling dalam: induk dibagi 8
pub const MAKS_SUB: u8 = 3;
const MAKS_INDUK: f64 = 2e7;
const MAKS_BLOK: usize = 4_000_000;

pub struct Kerangka<'a> {
    pub asal: [f64; 3],
    /// ukuran blok induk
    pub blok: [f64; 3],
    /// 0 = tanpa sub-blok, 1 = induk dibagi 2, 2 = dibagi 4, 3 = dibagi 8
    pub sub: u8,
    /// x min, x maks, y min, y maks, z min, z maks; dibulatkan ke luar ke tepi blok induk
    pub aoi: Option<[f64; 6]>,
    /// poligon tertutup (x, y); blok induk yang pusatnya di dalam yang dipakai. Kosong = tanpa poligon
    pub batas: &'a [Vec<[f64; 2]>],
    /// titik asal dan arah sumbu model: wireframe sudah di koordinat model, AOI, poligon dan topografi tetap di lapangan. Blok induk
    /// yang pusatnya di dalam AOI yang dipakai, tanpa pembulatan ke tepi blok
    pub lapangan: Option<([f64; 3], Option<Sumbu>)>,
}
/// Titik di dalam kotak AOI dan (bila ada) di dalam poligon.
pub fn di_aoi(aoi: Option<[f64; 6]>, batas: &[Vec<[f64; 2]>], p: [f64; 3]) -> bool {
    aoi.is_none_or(|a| (0..3).all(|k| p[k] >= a[2 * k] && p[k] <= a[2 * k + 1])) && (batas.is_empty() || di_dalam(batas, p[0], p[1]))
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatatanKerangka {
    /// volume di dalam wireframe yang tidak dibuatkan blok karena di luar AOI
    pub luar_aoi: f64,
    /// ... karena di atas topografi, dan di luar jangkauan topografi
    pub atas_topo: f64,
    pub luar_topo: f64,
}

/// Aturan ganjil / genap; beberapa poligon digabung.
pub fn di_dalam(l: &[Vec<[f64; 2]>], x: f64, y: f64) -> bool {
    l.iter().any(|p| {
        let mut d = false;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                d = !d;
            }
        }
        d
    })
}

const LUAR: u16 = u16::MAX;
const LUAR_AOI: u16 = u16::MAX - 1;
const ATAS: u16 = u16::MAX - 2;
const TANPA_TOPO: u16 = u16::MAX - 3;

pub fn bangun(w: &[Padat], topo: Option<&Padat>, o: &Kerangka) -> Result<(Vec<Blok>, CatatanKerangka), String> {
    if w.is_empty() {
        return Err("belum ada wireframe".into());
    }
    if o.blok.iter().any(|x| !x.is_finite() || *x <= 0.0) {
        return Err("ukuran blok harus lebih dari 0".into());
    }
    if o.aoi.is_some_and(|a| (0..3).any(|k| !(a[2 * k + 1] > a[2 * k]))) {
        return Err("batas AOI: nilai maksimum harus lebih besar dari minimum".into());
    }
    let s = 1usize << o.sub.min(MAKS_SUB);
    let (uk, asal) = (o.blok, o.asal);
    let kisi = |k: usize, v: f64| (v - asal[k]) / uk[k];
    let a = [0, 1, 2].map(|k| w.iter().map(|w| kisi(k, w.kotak[0][k]).floor()).fold(f64::INFINITY, f64::min));
    let z = [0, 1, 2].map(|k| w.iter().map(|w| kisi(k, w.kotak[1][k]).ceil()).fold(f64::NEG_INFINITY, f64::max));
    let n = [0, 1, 2].map(|k| (z[k] - a[k]).max(1.0));
    // dihitung per wireframe: dua vein kecil yang berjauhan tidak boleh ditolak
    if w.iter().map(|w| (0..3).map(|k| kisi(k, w.kotak[1][k]).ceil() - kisi(k, w.kotak[0][k]).floor()).product::<f64>()).fold(0.0, f64::max) > MAKS_INDUK || n[0] * n[1] > MAKS_INDUK {
        return Err("blok terlalu kecil untuk wireframe sebesar ini".into());
    }
    // AOI dalam nomor blok induk
    let ke_lapangan = |p: [f64; 3]| o.lapangan.map(|(a, r)| { let g = putar(&r, p); [0, 1, 2].map(|k| a[k] + g[k]) });
    let aoi = o.aoi.filter(|_| o.lapangan.is_none()).map(|b| [0, 1, 2].map(|k| ((kisi(k, b[2 * k]) + 1e-9).floor() as i64, (kisi(k, b[2 * k + 1]) - 1e-9).ceil() as i64)));
    let nz = n[2] as usize;
    let halus = |k: usize, i: i64, q: usize| asal[k] + (i as f64 + (q as f64 + 0.5) / s as f64) * uk[k];
    let kolom: Vec<usize> = (0..n[0] as usize * n[1] as usize).collect();
    let hasil = sejajar(&kolom, |c| {
        let ij = [a[0] as i64 + (c % n[0] as usize) as i64, a[1] as i64 + (c / n[0] as usize) as i64];
        let (x0, x1, y0, y1) = (asal[0] + ij[0] as f64 * uk[0], asal[0] + (ij[0] + 1) as f64 * uk[0], asal[1] + ij[1] as f64 * uk[1], asal[1] + (ij[1] + 1) as f64 * uk[1]);
        let kena: Vec<(u16, &Padat)> = w.iter().enumerate().filter(|(_, w)| w.kotak[0][0] <= x1 && w.kotak[1][0] >= x0 && w.kotak[0][1] <= y1 && w.kotak[1][1] >= y0).map(|(i, w)| (i as u16, w)).collect();
        let (mut l, mut buang): (Vec<(u16, i64, Blok)>, [usize; 3]) = (vec![], [0; 3]);
        if kena.is_empty() {
            return (l, buang);
        }
        let dalam = aoi.is_none_or(|g| (0..2).all(|k| (g[k].0..g[k].1).contains(&ij[k]))) && (o.lapangan.is_some() || o.batas.is_empty() || di_dalam(o.batas, halus(0, ij[0], 0) + (0.5 - 0.5 / s as f64) * uk[0], halus(1, ij[1], 0) + (0.5 - 0.5 / s as f64) * uk[1]));
        // model yang dibuka: AOI dinilai di pusat tiap blok induk
        let luar: Vec<bool> = if o.lapangan.is_some() { (0..nz).map(|h| !di_aoi(o.aoi, o.batas, ke_lapangan([0, 1, 2].map(|k| asal[k] + ([ij[0], ij[1], a[2] as i64 + h as i64][k] as f64 + 0.5) * uk[k])).unwrap())).collect() } else { vec![] };
        let mut sel = vec![LUAR; s * s * s * nz];
        let (mut pot, mut tp) = (vec![], vec![]);
        for q in 0..s * s {
            let (x, y) = (halus(0, ij[0], q % s), halus(1, ij[1], q / s));
            let atas = topo.filter(|_| o.lapangan.is_none()).map(|t| { t.potong(x, y, &mut pot); pot.last().copied() });
            // yang terakhir ditulis menang, jadi wireframe pertama ditulis paling akhir
            for (d, w) in kena.iter().rev() {
                w.potong(x, y, &mut pot);
                if pot.is_empty() {
                    continue;
                }
                let (dari, sampai) = (((kisi(2, w.kotak[0][2]) - a[2]).max(0.0) * s as f64) as usize, (((kisi(2, w.kotak[1][2]) - a[2]) * s as f64).ceil() as usize).min(nz * s));
                for h in dari.saturating_sub(1)..sampai {
                    let z = halus(2, a[2] as i64 + (h / s) as i64, h % s);
                    if z < w.kotak[0][2] || z > w.kotak[1][2] || pot.iter().filter(|p| **p > z).count() % 2 == 0 {
                        continue;
                    }
                    let atas = atas.or_else(|| {
                        let (p, t) = (ke_lapangan([x, y, z])?, topo?);
                        t.potong(p[0], p[1], &mut tp);
                        // tinggi permukaan terhadap titik ini, supaya sumbu Z model yang miring tetap benar
                        Some(tp.last().map(|t| z + t - p[2]))
                    });
                    sel[h * s * s + q] = match atas {
                        _ if luar.get(h / s) == Some(&true) || !dalam || aoi.is_some_and(|g| !(g[2].0..g[2].1).contains(&(a[2] as i64 + (h / s) as i64))) => LUAR_AOI,
                        Some(None) => TANPA_TOPO,
                        Some(Some(t)) if z > t => ATAS,
                        _ => *d,
                    };
                }
            }
        }
        for v in &sel {
            match *v {
                LUAR_AOI => buang[0] += 1,
                ATAS => buang[1] += 1,
                TANPA_TOPO => buang[2] += 1,
                _ => {}
            }
        }
        // kubus sel halus bersisi `m` mulai di (x, y, z): satu blok bila seragam, selain itu dipecah delapan
        fn pecah(sel: &[u16], s: usize, k: [usize; 3], m: usize, f: &mut impl FnMut(u16, [usize; 3], usize)) {
            let di = |x: usize, y: usize, z: usize| match sel[(k[2] + z) * s * s + (k[1] + y) * s + k[0] + x] { v if v >= TANPA_TOPO => LUAR, v => v };
            let v = di(0, 0, 0);
            if (0..m * m * m).all(|q| di(q % m, q / m % m, q / m / m) == v) {
                if v != LUAR {
                    f(v, k, m);
                }
                return;
            }
            let t = m / 2;
            (0..8).for_each(|q| pecah(sel, s, [k[0] + (q & 1) * t, k[1] + (q >> 1 & 1) * t, k[2] + (q >> 2) * t], t, f));
        }
        for h in 0..nz {
            let iz = a[2] as i64 + h as i64;
            pecah(&sel[h * s * s * s..(h + 1) * s * s * s], s, [0; 3], s, &mut |d, k, m| {
                let g = [ij[0], ij[1], iz];
                let bagi = m as f64 / s as f64;
                let p = [0, 1, 2].map(|i| asal[i] + (g[i] as f64 + k[i] as f64 / s as f64 + bagi / 2.0) * uk[i]);
                l.push((d, iz, Blok { p, uk: uk.map(|u| u * bagi), kadar: None, domain: w[d as usize].nama.clone(), pas: String::new(), density: None }));
            });
        }
        (l, buang)
    });
    let sel = uk[0] * uk[1] * uk[2] / (s * s * s) as f64;
    let jml = |i: usize| hasil.iter().map(|h| h.1[i]).sum::<usize>() as f64 * sel;
    let c = CatatanKerangka { luar_aoi: jml(0), atas_topo: jml(1), luar_topo: jml(2) };
    let mut l: Vec<(u16, i64, Blok)> = hasil.into_iter().flat_map(|h| h.0).collect();
    if l.len() > MAKS_BLOK {
        return Err(format!("{} blok terlalu banyak (paling banyak {}). Perbesar ukuran blok, kurangi tingkat sub-blok, atau perkecil AOI.", crate::js::ribuan(l.len()), crate::js::ribuan(MAKS_BLOK)));
    }
    if l.is_empty() && o.lapangan.is_none() {
        return Err(if c.luar_aoi > 0.0 { "semua wireframe berada di luar AOI" } else if c.atas_topo > 0.0 { "semua blok berada di atas topografi" } else if c.luar_topo > 0.0 { "wireframe berada di luar jangkauan topografi" } else { "tidak ada titik tengah blok di dalam wireframe; coba blok yang lebih kecil" }.into());
    }
    // per domain, dari bawah ke atas; di dalam satu elevasi urutan kolom tetap
    l.sort_by_key(|x| (x.0, x.1));
    Ok((l.into_iter().map(|x| x.2).collect(), c))
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::mesh::Mesh;
    use crate::padat::balok;

    fn vol(b: &[Blok]) -> f64 {
        b.iter().map(|b| b.uk[0] * b.uk[1] * b.uk[2]).sum()
    }
    fn k(blok: f64, sub: u8) -> Kerangka<'static> {
        Kerangka { asal: [0.0; 3], blok: [blok; 3], sub, aoi: None, batas: &[], lapangan: None }
    }
    /// Permukaan miring z = 2 + x / 4 di atas daerah luas.
    fn miring() -> Mesh {
        let v = [[-50.0, -50.0], [150.0, -50.0], [150.0, 150.0], [-50.0, 150.0]].map(|p| [p[0], p[1], 2.0 + p[0] / 4.0]).to_vec();
        Mesh { nama: "topo".into(), v, t: vec![[0, 1, 2], [0, 2, 3]], buang: 0 }
    }

    #[test]
    fn sub_blok_menepati_batas() {
        // balok 0..15 x 0..10 x 0..10 pada blok 10 m: satu blok utuh dan empat sub-blok 5 m
        let w = [Padat::baru(&balok([0.0; 3], [15.0, 10.0, 10.0]))];
        let (b, c) = bangun(&w, None, &k(10.0, 1)).unwrap();
        assert_eq!((b.len(), vol(&b), c), (5, 1500.0, CatatanKerangka::default()));
        assert_eq!(b.iter().filter(|b| b.uk == [10.0; 3]).count(), 1);
        // tanpa sub-blok, pusat blok kedua (x = 15) tepat di batas
        assert_ne!(vol(&bangun(&w, None, &k(10.0, 0)).unwrap().0), 1500.0);
        // setiap blok dan domain sama dengan penilaian titik pusat sub-blok minimum satu per satu
        let w = [Padat::baru(&Mesh { nama: "a".into(), ..balok([1.0, 2.0, 3.0], [33.0, 27.0, 21.0]) }), Padat::baru(&Mesh { nama: "b".into(), ..balok([20.0, 5.0, 0.0], [47.0, 40.0, 30.0]) })];
        let (b, _) = bangun(&w, None, &k(8.0, 2)).unwrap();
        for (i, d) in ["a", "b"].iter().enumerate() {
            let mut n = 0;
            for q in 0..40 * 40 * 40 {
                let p = [q % 40, q / 40 % 40, q / 1600].map(|v| (v as f64 + 0.5) * 2.0);
                n += (w[i].memuat(p) && (i == 0 || !w[0].memuat(p))) as usize;
            }
            assert_eq!(vol(&b.iter().filter(|b| b.domain == *d).cloned().collect::<Vec<_>>()), n as f64 * 8.0);
        }
    }
    #[test]
    fn topografi_memotong() {
        let w = [Padat::baru(&balok([0.0; 3], [40.0, 40.0, 20.0]))];
        let t = Padat::baru(&miring());
        // volume sebenarnya di bawah z = 2 + x / 4: 40 x (2 x 40 + 40^2 / 8) = 11.200
        let galat: Vec<f64> = (0..=3).map(|s| (vol(&bangun(&w, Some(&t), &k(10.0, s)).unwrap().0) / 11_200.0 - 1.0).abs()).collect();
        assert!(galat[3] < 0.02 && galat[3] < galat[0], "{galat:?}");
        let (b, c) = bangun(&w, Some(&t), &k(10.0, 2)).unwrap();
        assert!(b.iter().all(|b| b.p[2] <= 2.0 + b.p[0] / 4.0) && (vol(&b) + c.atas_topo - 32_000.0).abs() < 1e-6 && c.luar_topo == 0.0);
        // di luar jangkauan topografi tidak dibuatkan blok, dan dicatat
        let w = [Padat::baru(&balok([100.0, 0.0, 0.0], [200.0, 10.0, 10.0]))];
        let (b, c) = bangun(&w, Some(&t), &k(10.0, 0)).unwrap();
        assert_eq!((vol(&b), c.luar_topo), (5000.0, 5000.0));
    }
    #[test]
    fn aoi_dan_poligon() {
        let w = [Padat::baru(&balok([0.0; 3], [100.0, 100.0, 10.0]))];
        // AOI 12..58 dibulatkan ke luar ke tepi blok 10 m
        let (b, c) = bangun(&w, None, &Kerangka { aoi: Some([12.0, 58.0, 0.0, 100.0, -5.0, 30.0]), ..k(10.0, 1) }).unwrap();
        assert_eq!((vol(&b), c.luar_aoi), (50_000.0, 50_000.0));
        assert!(b.iter().all(|b| b.uk == [10.0; 3]));
        let p = [vec![[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]], vec![[80.0, 80.0], [100.0, 80.0], [100.0, 100.0], [80.0, 100.0]]];
        let (b, _) = bangun(&w, None, &Kerangka { batas: &p, ..k(10.0, 0) }).unwrap();
        assert_eq!(b.len(), 25 + 4);
        assert!(bangun(&w, None, &Kerangka { aoi: Some([200.0, 300.0, 0.0, 9.0, 0.0, 9.0]), ..k(10.0, 0) }).unwrap_err().contains("di luar AOI"));
        // titik asal menggeser kisi
        let (b, _) = bangun(&w, None, &Kerangka { asal: [3.0, 0.0, 0.0], ..k(10.0, 0) }).unwrap();
        assert!(b.iter().all(|b| ((b.p[0] - 8.0) / 10.0).fract().abs() < 1e-9));
    }
}
