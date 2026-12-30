//! Pembaruan block model: perbandingan sebelum lawan sesudah, dan jangkauan data baru di luar boundary.
use crate::data::{Blok, Komposit};
use crate::hitung::{Par, Tanda, Titik, satuan};
use crate::kelas::Kelas;
use crate::lapor::petik;
use crate::pohon::Pohon;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Blok yang tidak diestimasi (`kena` = false) tetapi masih dalam radius pass pertama dari komposit di dalam boundary. Bila komposit itu
/// data baru, kadar blok-blok ini sebenarnya ikut berubah.
pub fn terjangkau(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, dalam: impl Fn([f64; 3]) -> bool, kena: &[bool]) -> usize {
    let mut n = 0;
    for (d, nama) in t.nama.iter().enumerate() {
        let Some(p) = par.domain.get(nama).filter(|p| p.vario.periksa().is_ok()) else { continue };
        let Some(r) = p.pas.first().map(|p| p.radius) else { continue };
        let s = p.vario.sumbu();
        let titik: Vec<[f64; 3]> = k.iter().zip(&t.komposit).filter(|(k, t)| **t == Some(d as u16) && dalam(k.p)).map(|x| satuan(&p.vario, &s, x.0.p)).collect();
        if titik.is_empty() {
            continue;
        }
        let pohon = Pohon::baru(titik.iter().copied());
        n += (0..b.len()).filter(|&i| t.blok[i] == Some(d as u16) && !kena[i]).filter(|&i| {
            let q = satuan(&p.vario, &s, b[i].p);
            pohon.terdekat(q).is_some_and(|j| (0..3).map(|k| (titik[j][k] - q[k]) * (titik[j][k] - q[k])).sum::<f64>() <= r * r)
        }).count();
    }
    n
}

/// Satu keadaan block model: ton, domain dan kelas tiap blok, dan kadar satu unsur.
pub struct Keadaan<'a> {
    pub volume: Vec<f64>,
    pub ton: Vec<f64>,
    /// kosong = tanpa domain
    pub domain: Vec<&'a str>,
    pub kelas: &'a [Option<Kelas>],
    pub kadar: Vec<Option<f64>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kelompok {
    Total,
    Domain,
    Kelas,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Banding {
    pub kelompok: Kelompok,
    pub nama: String,
    /// sebelum dan sesudah: volume blok berkadar, dan ton serta metal di atas cut-off
    pub volume: [f64; 2],
    pub titik: [Titik; 2],
}
/// Blok yang kadarnya paling sedikit `cutoff`, digabung total, per domain, dan per kelas.
pub fn banding(lama: &Keadaan, baru: &Keadaan, cutoff: f64) -> Vec<Banding> {
    let mut o: BTreeMap<(Kelompok, u8, String), Banding> = BTreeMap::new();
    for (j, x) in [lama, baru].into_iter().enumerate() {
        for (i, k) in x.kadar.iter().enumerate() {
            let Some(k) = k.filter(|k| *k >= cutoff) else { continue };
            let kelas = x.kelas.get(i).copied().flatten();
            let domain = if x.domain[i].is_empty() { "(tanpa domain)" } else { x.domain[i] };
            for (g, urut, n) in [(Kelompok::Total, 0, "Total"), (Kelompok::Domain, 0, domain), (Kelompok::Kelas, kelas.map_or(9, |k| k as u8), kelas.map_or("(tanpa kelas)", Kelas::nama))] {
                let r = o.entry((g, urut, n.into())).or_insert_with(|| Banding { kelompok: g, nama: n.into(), volume: [0.0; 2], titik: [Titik::default(); 2] });
                r.volume[j] += x.volume[i];
                r.titik[j].ton += x.ton[i];
                r.titik[j].metal += x.ton[i] * k;
            }
        }
    }
    o.into_values().collect()
}
/// Laporan sebelum lawan sesudah semua unsur (nama, persen, keadaan lama, keadaan baru) di setiap cut-off unsurnya, lalu volume blok
/// lawan volume wireframe per domain. `catatan` = baris keterangan di kepala laporan.
pub fn laporan(catatan: &[String], unsur: &[(&str, bool, &[f64], Keadaan, Keadaan)], wireframe: &[(&str, f64)]) -> String {
    let mut o = format!("Nugget Wolf {}\nBahan pertimbangan Competent Person, bukan pernyataan Mineral Resource (JORC / KCMI)\n", env!("CARGO_PKG_VERSION"));
    catatan.iter().for_each(|c| { let _ = writeln!(o, "{}", petik(c)); });
    o.push_str("\nUnsur,Cut-off,Satuan kadar,Satuan metal,Kelompok,Nama,Volume sebelum (m3),Volume sesudah (m3),Ton sebelum,Ton sesudah,Selisih ton (%),Kadar sebelum,Kadar sesudah,Selisih kadar (%),Metal sebelum,Metal sesudah,Selisih metal (%)\n");
    let isi = |v: f64| if v.is_finite() { v.to_string() } else { String::new() };
    let beda = |a: f64, b: f64| if a > 0.0 { isi(100.0 * (b / a - 1.0)) } else { String::new() };
    for (u, persen, cutoff, lama, baru) in unsur {
        let bagi = if *persen { 100.0 } else { 1.0 };
        for c in *cutoff {
            for r in banding(lama, baru, *c) {
                let [a, b] = r.titik;
                let _ = writeln!(o, "{},{c},{},{:?},{},{},{},{},{},{},{},{},{},{},{},{}", petik(u), if *persen { "%,t" } else { "g/t,g" }, r.kelompok, petik(&r.nama), r.volume[0], r.volume[1], a.ton, b.ton, beda(a.ton, b.ton), isi(a.kadar()), isi(b.kadar()), beda(a.kadar(), b.kadar()), a.metal / bagi, b.metal / bagi, beda(a.metal, b.metal));
            }
        }
    }
    if let Some((_, _, _, lama, baru)) = unsur.first().filter(|_| !wireframe.is_empty()) {
        o.push_str("\nVOLUME SEMUA BLOK (m3)\nDomain,Wireframe,Blok sebelum,Selisih (%),Blok sesudah,Selisih (%)\n");
        for (n, v) in wireframe {
            let blok = |x: &Keadaan| x.domain.iter().zip(&x.volume).filter(|x| x.0 == n).fold(0.0, |a, x| a + x.1);
            let (a, b) = (blok(lama), blok(baru));
            let _ = writeln!(o, "{},{v},{a},{},{b},{}", petik(n), beda(*v, a), beda(*v, b));
        }
    }
    o
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::vario::{Struktur, Variogram};

    #[test]
    fn banding_total_domain_kelas() {
        let kelas = [Some(Kelas::Indicated), None, Some(Kelas::Inferred)];
        let x = |kadar: Vec<Option<f64>>, d: Vec<&'static str>| Keadaan { volume: vec![10.0; kadar.len()], ton: vec![25.0; kadar.len()], domain: d, kelas: &kelas, kadar };
        let (a, b) = (x(vec![Some(1.0), None], vec!["A", ""]), x(vec![Some(3.0), Some(1.0), Some(0.2)], vec!["A", "", "B"]));
        let r = banding(&a, &b, 0.5);
        let n: Vec<(&str, [f64; 2], [f64; 2])> = r.iter().map(|r| (r.nama.as_str(), r.titik.map(|t| t.ton), r.titik.map(|t| t.metal))).collect();
        assert_eq!(n, [
            ("Total", [25.0, 50.0], [25.0, 100.0]),
            ("(tanpa domain)", [0.0, 25.0], [0.0, 25.0]),
            ("A", [25.0, 25.0], [25.0, 75.0]),
            ("Indicated", [25.0, 25.0], [25.0, 75.0]),
            ("(tanpa kelas)", [0.0, 25.0], [0.0, 25.0]),
        ]);
        let t = laporan(&["Uji, satu".into()], &[("Au", false, &[0.5], a, b)], &[("B", 12.5)]);
        assert!(t.contains("\"Uji, satu\"") && t.contains("Au,0.5,g/t,g,Total,Total,10,20,25,50,100,1,2,100,25,100,300\n") && t.contains("\nB,12.5,0,-100,10,-"), "{t}");
    }

    #[test]
    fn blok_luar_dalam_radius_pass_satu() {
        let mut par = Par::default();
        let d = par.domain.entry("A".into()).or_default();
        d.vario = Variogram { nugget: 0.1, struktur: vec![Struktur { sill: 0.9, range: [40.0; 3], ..Variogram::default().struktur[0] }], ..Default::default() };
        d.pas[0].radius = 0.5;
        let k = [Komposit { p: [0.0; 3], kadar: 1.0, domain: "A".into(), lubang: String::new() }, Komposit { p: [100.0, 0.0, 0.0], kadar: 1.0, domain: "A".into(), lubang: String::new() }];
        let b: Vec<Blok> = (0..12).map(|i| Blok { p: [i as f64 * 10.0, 0.0, 0.0], uk: [10.0; 3], kadar: None, domain: "A".into(), pas: String::new(), density: None }).collect();
        let t = crate::hitung::tandai(&k, &b, &[], false);
        // boundary x <= 5: hanya komposit pertama; blok x = 10 dan 20 di luar tetapi dalam 0,5 x 40 m
        let kena: Vec<bool> = b.iter().map(|b| b.p[0] <= 5.0).collect();
        assert_eq!(terjangkau(&k, &b, &t, &par, |p| p[0] <= 5.0, &kena), 2);
    }
}
