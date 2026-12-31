//! Statistik deskriptif assay mentah atau komposit, mengikuti Dashboard geokimia Ore Works: berbobot panjang sampel, persentil dari
//! bobot kumulatif, dan korelasi Spearman.
use crate::bor::{DataBor, Lintasan, Sampel};
use crate::data::{Komposit, unsur_satuan};
use crate::hitung::Tanda;
use crate::lapor::petik;
use crate::padat::Padat;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub struct Baris {
    pub lubang: String,
    pub panjang: f64,
    pub z: f64,
    /// wireframe atau domain komposit; kosong = di luar semuanya
    pub domain: String,
    pub litologi: String,
    /// kadar per unsur; NaN = tidak ada
    pub v: Vec<f64>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Data {
    /// nama, satuan persen
    pub unsur: Vec<(String, bool)>,
    pub baris: Vec<Baris>,
    /// interval yang lubangnya tidak ada di collar
    pub tanpa_collar: usize,
}
impl Data {
    /// Interval assay dengan elevasi titik tengahnya. `utama` = unsur untuk kolom kadar yang judulnya tidak menyebut unsur.
    pub fn assay(b: &DataBor, w: &[Padat], utama: (&str, bool)) -> Data {
        let mut unsur = vec![unsur_satuan(&b.kolom_kadar).unwrap_or((utama.0.into(), utama.1))];
        unsur.extend(b.lain.iter().map(|l| unsur_satuan(&l.kolom_kadar).unwrap_or((l.kolom_kadar.clone(), false))));
        let mut survey: HashMap<&str, Vec<(f64, f64, f64)>> = HashMap::new();
        b.survey.iter().for_each(|s| survey.entry(s.id.as_str()).or_default().push((s.d, s.dip, s.az)));
        let turun = !b.survey.is_empty() && b.survey.iter().all(|s| s.dip >= 0.0);
        let lintas: HashMap<&str, Lintasan> = b.collar.iter().map(|c| (c.id.as_str(), Lintasan::baru(c.p, survey.get(c.id.as_str()).map_or(&[][..], |v| v), turun))).collect();
        let mut geo: HashMap<&str, Vec<&Sampel>> = HashMap::new();
        b.geo.iter().for_each(|g| geo.entry(g.id.as_str()).or_default().push(g));
        let mut o = Data { unsur, ..Default::default() };
        for (i, s) in b.assay.iter().enumerate() {
            let Some(l) = lintas.get(s.id.as_str()) else {
                o.tanpa_collar += 1;
                continue;
            };
            let t = (s.dari + s.sampai) / 2.0;
            let p = l.posisi(t);
            o.baris.push(Baris {
                lubang: s.id.clone(),
                panjang: s.sampai - s.dari,
                z: p[2],
                domain: w.iter().find(|w| w.memuat(p)).map_or(String::new(), |w| w.nama.clone()),
                litologi: if b.ada_domain { s.domain.clone() } else { geo.get(s.id.as_str()).and_then(|g| g.iter().find(|g| g.dari <= t && t < g.sampai)).map_or(String::new(), |g| g.domain.clone()) },
                // semua unsur dibaca dari baris tabel yang sama
                v: std::iter::once(s.kadar).chain(b.lain.iter().map(|l| l.assay[i].kadar)).map(|k| k.unwrap_or(f64::NAN)).collect(),
            });
        }
        o
    }
    /// Komposit semua unsur; komposit di lubang dan titik yang sama menjadi satu baris. Panjangnya dianggap sama.
    pub fn komposit(l: &[(&str, bool, &[Komposit], &Tanda)]) -> Data {
        let mut o = Data { unsur: l.iter().map(|l| (l.0.to_string(), l.1)).collect(), ..Default::default() };
        let mut ada: HashMap<(&str, [u64; 3]), usize> = HashMap::new();
        for (u, (_, _, k, t)) in l.iter().enumerate() {
            for (i, k) in k.iter().enumerate() {
                let kunci = (k.lubang.as_str(), k.p.map(f64::to_bits));
                // titik kembar di unsur yang sama tetap baris sendiri
                let n = match ada.get(&kunci) {
                    Some(&n) if o.baris[n].v[u].is_nan() => n,
                    _ => {
                        let domain = t.komposit.get(i).copied().flatten().map_or(String::new(), |d| t.nama[d as usize].clone());
                        o.baris.push(Baris { lubang: k.lubang.clone(), panjang: 1.0, z: k.p[2], domain, litologi: k.domain.clone(), v: vec![f64::NAN; l.len()] });
                        ada.insert(kunci, o.baris.len() - 1);
                        o.baris.len() - 1
                    }
                };
                o.baris[n].v[u] = k.kadar;
            }
        }
        o
    }
    /// (kadar, bobot) satu unsur dari baris terpilih.
    pub fn nilai(&self, r: &[usize], u: usize, bobot: bool) -> Vec<(f64, f64)> {
        r.iter().map(|&i| &self.baris[i]).filter(|b| b.v[u].is_finite()).map(|b| (b.v[u], if bobot { b.panjang } else { 1.0 })).collect()
    }
    /// Baris terpilih per domain atau litologi, urut nama.
    pub fn kelompok(&self, r: &[usize], litologi: bool) -> Vec<(String, Vec<usize>)> {
        let mut m: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        r.iter().for_each(|&i| m.entry(if litologi { &self.baris[i].litologi } else { &self.baris[i].domain }).or_default().push(i));
        m.into_iter().map(|(n, r)| (n.to_string(), r)).collect()
    }
    /// Per bench setinggi `h` dari atas ke bawah: elevasi dasar dan statistiknya.
    pub fn bench(&self, r: &[usize], u: usize, bobot: bool, h: f64) -> Vec<(f64, Stat)> {
        let mut m: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        r.iter().filter(|&&i| self.baris[i].z.is_finite()).for_each(|&i| m.entry(libm::floor(self.baris[i].z / h) as i64).or_default().push(i));
        m.into_iter().rev().filter_map(|(k, r)| Some((k as f64 * h, stat(&self.nilai(&r, u, bobot))?))).collect()
    }
    /// Korelasi dan jumlah pasangannya: Pearson dari kadar, atau Spearman dari peringkatnya. NaN bila kurang dari 8 pasang.
    pub fn korelasi(&self, r: &[usize], a: usize, b: usize, pearson: bool) -> (f64, usize) {
        let (x, y): (Vec<f64>, Vec<f64>) = r.iter().map(|&i| (self.baris[i].v[a], self.baris[i].v[b])).filter(|p| p.0.is_finite() && p.1.is_finite()).unzip();
        let n = x.len();
        if n < 8 {
            return (f64::NAN, n);
        }
        let pusat = |v: Vec<f64>| { let m = v.iter().sum::<f64>() / n as f64; v.into_iter().map(|v| v - m).collect::<Vec<_>>() };
        let (x, y) = if pearson { (pusat(x), pusat(y)) } else { (pusat(peringkat(&x)), pusat(peringkat(&y))) };
        let k = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        (k(&x, &y) / libm::sqrt(k(&x, &x) * k(&y, &y)), n)
    }
}
/// Q-Q plot terhadap normal (`log`: lognormal, sumbu y log10): titik (kuantil normal baku, nilai) menaik, lalu rata-rata dan simpangan
/// baku untuk garis acuannya. Tiap sampel dihitung sama.
pub fn qq(v: &[f64], log: bool) -> (Vec<[f64; 2]>, f64, f64) {
    let mut d: Vec<f64> = v.iter().copied().filter(|x| !log || *x > 0.0).map(|x| if log { libm::log10(x) } else { x }).collect();
    d.sort_by(f64::total_cmp);
    let n = d.len() as f64;
    let (m, s2) = crate::dukungan::rata_var(d.iter().map(|x| (*x, 1.0)));
    (d.iter().enumerate().map(|(i, x)| [crate::dukungan::kuantil((i as f64 + 0.5) / n), *x]).collect(), m, libm::sqrt(s2))
}
/// Whisker Tukey: data terjauh yang masih dalam 1,5 x (P75 - P25) dari kotak, dan nilai di luarnya. `log`: jarak diukur di log10.
pub fn whisker(v: &[f64], p25: f64, p75: f64, log: bool) -> ([f64; 2], Vec<f64>) {
    let f = |x: f64| if log { libm::log10(x) } else { x };
    let (a, b) = (f(p25), f(p75));
    let batas = 1.5 * (b - a) + 1e-9;
    let (dalam, luar): (Vec<f64>, Vec<f64>) = v.iter().copied().filter(|x| !log || *x > 0.0).partition(|x| f(*x) >= a - batas && f(*x) <= b + batas);
    (dalam.iter().fold([p25, p75], |w, x| [w[0].min(*x), w[1].max(*x)]), luar)
}
/// Peringkat dari nol; nilai kembar mendapat rata-ratanya.
fn peringkat(v: &[f64]) -> Vec<f64> {
    let mut u: Vec<usize> = (0..v.len()).collect();
    u.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut o = vec![0.0; v.len()];
    let mut i = 0;
    while i < u.len() {
        let j = u[i..].iter().take_while(|&&k| v[k] == v[u[i]]).count() + i;
        u[i..j].iter().for_each(|&k| o[k] = (i + j - 1) as f64 / 2.0);
        i = j;
    }
    o
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stat {
    pub n: usize,
    /// jumlah bobot; panjang (m) bila dibobot panjang
    pub bobot: f64,
    pub min: f64,
    pub maks: f64,
    pub rata: f64,
    pub sd: f64,
    /// P2,5, P25, median, P75, P97,5
    pub p: [f64; 5],
}
impl Stat {
    pub fn cv(&self) -> f64 {
        if self.rata != 0.0 { self.sd / self.rata } else { f64::NAN }
    }
}
/// `v` = (nilai, bobot). Persentil = nilai pertama yang bobot kumulatifnya mencapai bagian itu.
pub fn stat(v: &[(f64, f64)]) -> Option<Stat> {
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let w: f64 = v.iter().map(|v| v.1).sum();
    if !(w > 0.0) {
        return None;
    }
    let rata = v.iter().map(|v| v.0 * v.1).sum::<f64>() / w;
    let sd = libm::sqrt(v.iter().map(|v| v.1 * (v.0 - rata) * (v.0 - rata)).sum::<f64>() / w);
    let mut c = 0.0;
    let kum: Vec<f64> = v.iter().map(|v| { c += v.1; c / w }).collect();
    let p = [0.025, 0.25, 0.5, 0.75, 0.975].map(|q| v[kum.partition_point(|k| *k < q - 1e-12).min(v.len() - 1)].0);
    Some(Stat { n: v.len(), bobot: w, min: v[0].0, maks: v[v.len() - 1].0, rata, sd, p })
}

/// Tabel statistik semua unsur: seluruh baris terpilih, lalu per kelompok.
pub fn csv(d: &Data, r: &[usize], bobot: bool, litologi: bool) -> String {
    let mut o = format!("{},Unsur,Satuan,n,{},Min,P2.5,P25,Median,Rata-rata,P75,P97.5,Maks,SD,CV\n", if litologi { "Litologi" } else { "Domain" }, if bobot { "Panjang (m)" } else { "Jumlah bobot" });
    for (n, r) in std::iter::once(("SEMUA".to_string(), r.to_vec())).chain(d.kelompok(r, litologi)) {
        for (u, (nama, persen)) in d.unsur.iter().enumerate() {
            let Some(s) = stat(&d.nilai(&r, u, bobot)) else { continue };
            let [a, b, c, e, f] = s.p;
            let _ = writeln!(o, "{},{},{},{},{},{},{a},{b},{c},{},{e},{f},{},{},{}", if n.is_empty() { if litologi { "Tanpa kode" } else { "Di luar domain" }.into() } else { petik(&n) }, petik(nama), if *persen { "%" } else { "g/t" }, s.n, s.bobot, s.min, s.rata, s.maks, s.sd, s.cv());
        }
    }
    o
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::bor::{AssayLain, Collar};

    #[test]
    fn berbobot_dihitung_tangan() {
        let s = stat(&[(4.0, 1.0), (1.0, 2.0), (2.0, 1.0)]).unwrap();
        // rata (4 + 2 + 2) / 4 = 2; varians (4 + 2 + 0) / 4
        assert_eq!((s.n, s.bobot, s.min, s.maks, s.rata), (3, 4.0, 1.0, 4.0, 2.0));
        assert!((s.sd - libm::sqrt(1.5)).abs() < 1e-12);
        assert_eq!(s.p, [1.0, 1.0, 1.0, 2.0, 4.0]);
        // bobot sama: peringkat ke ceil(p n), seperti Ore Works
        let v: Vec<(f64, f64)> = (1..=40).map(|i| (i as f64, 1.5)).collect();
        assert_eq!(stat(&v).unwrap().p, [1.0, 10.0, 20.0, 30.0, 39.0]);
        assert!(stat(&[]).is_none());
    }
    #[test]
    fn assay_kelompok_bench_dan_korelasi() {
        let s = |i: usize, v: Option<f64>| Sampel { id: if i < 10 { "A" } else { "B" }.into(), dari: (i % 10) as f64, sampai: (i % 10) as f64 + 1.0, kadar: v, domain: if i % 10 < 5 { "LIM" } else { "SAP" }.into() };
        let b = DataBor {
            collar: vec![Collar { id: "A".into(), p: [0.0, 0.0, 100.0] }],
            assay: (0..20).map(|i| s(i, (i != 3).then_some(i as f64 + 1.0))).collect(),
            kolom_kadar: "Ni".into(),
            ada_domain: true,
            lain: vec![AssayLain { kolom_kadar: "Fe".into(), assay: (0..20).map(|i| s(i, Some(50.0 - (i * i) as f64))).collect(), ..Default::default() }],
            ..Default::default()
        };
        let d = Data::assay(&b, &[Padat::baru(&crate::padat::balok([-1.0, -1.0, 96.0], [1.0, 1.0, 101.0]))], ("Au", false));
        // lubang B tanpa collar
        assert_eq!((d.baris.len(), d.tanpa_collar, d.unsur.clone()), (10, 10, vec![("Ni".into(), true), ("Fe".into(), true)]));
        let r: Vec<usize> = (0..10).collect();
        assert_eq!(d.baris[0].z, 99.5);
        assert_eq!(d.kelompok(&r, true).iter().map(|k| (k.0.as_str(), k.1.len())).collect::<Vec<_>>(), [("LIM", 5), ("SAP", 5)]);
        // wireframe memuat z 96 sampai 101 = empat sampel teratas
        assert_eq!(d.kelompok(&r, false).iter().map(|k| k.1.len()).collect::<Vec<_>>(), [6, 4]);
        let (k, n) = d.korelasi(&r, 0, 1, false);
        assert!((k + 1.0).abs() < 1e-12 && n == 9);
        assert!(d.korelasi(&r[..5], 0, 1, false).0.is_nan());
        // Ni = i + 1 tanpa i = 3, Fe = 50 - i^2: Pearson -0,9635 dihitung terpisah di Python
        assert!((d.korelasi(&r, 0, 1, true).0 + 0.963479410850).abs() < 1e-9);
        let q = d.bench(&r, 0, true, 5.0);
        assert_eq!(q.iter().map(|q| (q.0, q.1.n, q.1.rata)).collect::<Vec<_>>(), [(95.0, 4, 11.0 / 4.0), (90.0, 5, 8.0)]);
        assert_eq!(csv(&d, &r, true, true).lines().count(), 1 + 3 * 2);
    }
    #[test]
    fn qq_dan_whisker() {
        // sampel dari kuantil normal: titik tepat di garis acuannya
        let v: Vec<f64> = (0..200).rev().map(|i| libm::pow(10.0, 0.3 + 0.5 * crate::dukungan::kuantil((i as f64 + 0.5) / 200.0))).collect();
        let (t, m, s) = qq(&v, true);
        assert!((m - 0.3).abs() < 1e-9 && (s - 0.5).abs() < 0.01 && t.iter().all(|t| (t[1] - 0.3 - 0.5 * t[0]).abs() < 1e-9));
        assert_eq!(qq(&[0.0, 1.0, 10.0], true).0.len(), 2);
        // kotak 2 sampai 4: batas -1 sampai 7; di log batasnya 0,707 sampai 11,3
        let v = [0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 20.0];
        assert_eq!(whisker(&v, 2.0, 4.0, false), ([0.5, 6.0], vec![8.0, 20.0]));
        assert_eq!(whisker(&v, 2.0, 4.0, true), ([1.0, 8.0], vec![0.5, 20.0]));
    }
    #[test]
    fn komposit_dua_unsur_digabung_per_titik() {
        let k = |z: f64, v: f64| Komposit { p: [0.0, 0.0, z], kadar: v, domain: "ORE".into(), lubang: "A".into() };
        let (a, b) = ([k(1.0, 5.0), k(2.0, 6.0)], [k(2.0, 60.0)]);
        let t = |n: usize| Tanda { nama: vec!["ORE".into()], komposit: vec![Some(0); n], ..Default::default() };
        let d = Data::komposit(&[("Au", false, &a, &t(2)), ("Ag", false, &b, &t(1))]);
        assert_eq!(d.baris.len(), 2);
        assert!(d.baris[0].v[1].is_nan() && d.baris[1].v == [6.0, 60.0] && d.baris[1].domain == "ORE");
        // peringkat kembar
        assert_eq!(peringkat(&[3.0, 1.0, 3.0]), [1.5, 0.0, 1.5]);
    }
}
