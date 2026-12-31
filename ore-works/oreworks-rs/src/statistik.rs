//! Statistik deskriptif dashboard: kelompok berwarna, garis acuan Q-Q plot, kumis box plot, korelasi Pearson, dan
//! peringatan data. Statistik dasarnya tetap `geokimia::stat` (sama dengan HTML).
use crate::geokimia::{self as gk, gd_f, DataGd, Stat};

/// (nilai, bobot, indeks sampel), seperti `geokimia::nilai`
pub type V = (f64, f64, usize);

/// satu kelompok sampel (domain, litologi, vein, …)
#[derive(Clone, Debug)]
pub struct Kel {
    pub nama: String,
    /// bukan kelompok sebenarnya (di luar domain, kosong, gabungan sisa): digambar abu-abu
    pub sisa: bool,
    pub v: Vec<V>,
}

pub const LAINNYA: &str = "Lainnya";

fn bukan_kelompok(n: &str) -> bool {
    matches!(n, "Di luar domain" | "(kosong)" | "Tanpa data" | LAINNYA)
}

/// Kelompok terurut dari yang terbanyak, sisa di belakang; lebih dari `maks` digabung menjadi "Lainnya".
pub fn kelompok(c: &DataGd, v: &[V], k: &str, maks: usize) -> Vec<Kel> {
    let mut out: Vec<Kel> = Vec::new();
    for q in v {
        let nama = gk::grp_val(&c.s[q.2], k, c);
        match out.iter_mut().find(|x| x.nama == nama) {
            Some(x) => x.v.push(*q),
            None => out.push(Kel { sisa: bukan_kelompok(&nama), nama, v: vec![*q] }),
        }
    }
    out.sort_by(|a, b| a.sisa.cmp(&b.sisa).then(b.v.len().cmp(&a.v.len())));
    let n = out.iter().filter(|x| !x.sisa).count();
    if n > maks {
        let lebih: Vec<Kel> = out.drain(maks - 1..n).collect();
        out.push(Kel { nama: LAINNYA.into(), sisa: true, v: lebih.into_iter().flat_map(|x| x.v).collect() });
    }
    out
}

/// Rata-rata dan simpangan baku berbobot (dari ln nilai bila `log`): garis acuan Q-Q plot `y = rata + sd · z`.
pub fn garis_qq(v: &[V], log: bool) -> Option<(f64, f64)> {
    let a: Vec<(f64, f64)> = v.iter().map(|q| (if log { q.0.ln() } else { q.0 }, q.1)).filter(|q| q.0.is_finite()).collect();
    (a.len() >= 3).then(|| gk::stat(&a)).flatten().map(|s| (s.mean, s.sd))
}

/// Kumis box plot: nilai terjauh yang masih dalam 1,5 × rentang antarkuartil (dalam skala log bila `log`), dan pencilannya.
pub fn kumis(v: &[V], s: &Stat, log: bool) -> (f64, f64, Vec<f64>) {
    let f = |x: f64| if log { x.ln() } else { x };
    let (a, b) = (f(s.p25), f(s.p75));
    let d = 1.5 * (b - a);
    let (mut lo, mut hi, mut luar) = (s.p25, s.p75, Vec::new());
    for q in v {
        let y = f(q.0);
        if y < a - d || y > b + d {
            luar.push(q.0);
        } else {
            lo = lo.min(q.0);
            hi = hi.max(q.0);
        }
    }
    (lo, hi, luar)
}

/// Korelasi Pearson, aturan pasangan sama dengan `geokimia::spearman` (minimal 8 pasangan) → (r, n)
pub fn pearson(c: &DataGd, r: &[usize], a: usize, b: usize, tanpa_dl: bool) -> (f64, usize) {
    let (da, db) = if tanpa_dl { (c.dlc[a], c.dlc[b]) } else { (f64::NEG_INFINITY, f64::NEG_INFINITY) };
    let p: Vec<(f64, f64)> = r.iter().map(|&i| (c.s[i].v[a], c.s[i].v[b])).filter(|q| q.0.is_finite() && q.1.is_finite() && q.0 > da && q.1 > db).collect();
    let n = p.len();
    if n < 8 {
        return (f64::NAN, n);
    }
    let (mx, my) = (p.iter().map(|q| q.0).sum::<f64>() / n as f64, p.iter().map(|q| q.1).sum::<f64>() / n as f64);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in p {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx) * (x - mx);
        syy += (y - my) * (y - my);
    }
    let d = (sxx * syy).sqrt();
    (if d > 0.0 { sxy / d } else { f64::NAN }, n)
}

/// tingkat CV untuk keterangan angka kunci
pub fn tingkat_cv(cv: f64) -> &'static str {
    match cv {
        x if !x.is_finite() => "–",
        x if x < 0.5 => "rendah",
        x if x < 1.0 => "sedang",
        x if x < 2.0 => "tinggi",
        _ => "sangat tinggi",
    }
}

/// satu baris peringatan; `nama` (kelompok / unsur) dipisah supaya kalimatnya bisa diterjemahkan
#[derive(Clone, Debug, PartialEq)]
pub struct Peringatan {
    pub awas: bool,
    pub nama: String,
    pub judul: String,
    pub ket: String,
}

/// Peringatan data, paling banyak tiga, yang terpenting dulu. `r` = sampel tersaring, `v` = nilai unsur `e`.
pub fn peringatan(c: &DataGd, r: &[usize], e: usize, v: &[V], kel: &[Kel]) -> Vec<Peringatan> {
    let mut out = Vec::new();
    let mut tambah = |awas: bool, nama: &str, judul: String, ket: String| out.push(Peringatan { awas, nama: nama.into(), judul: judul.replace("  ", " "), ket: ket.replace(" ,", ",") });
    let u = gk::satuan(&c.nama[e]);
    let f = |x: f64| gd_f(x, None);
    let bulat = |n: usize| crate::analisis::ogf(n as f64, 0);
    // kadar tinggi di luar domain: sekelas median di dalam domain
    let (dalam, luar): (Vec<V>, Vec<V>) = v.iter().partition(|q| !c.s[q.2].dom.is_empty());
    if let Some(s) = gk::stat_v(&dalam) {
        let t: Vec<&V> = luar.iter().filter(|q| q.0 >= s.med && s.med > 0.0).collect();
        if let Some(m) = t.iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
            tambah(true, "", format!("{} sampel ≥ {} {u} di luar domain", bulat(t.len()), f(s.med)), format!("batas = median di dalam domain · tertinggi {} {u}, RL {} m", f(m.0), gd_f(c.s[m.2].z, Some(0))));
        }
    }
    if v.len() < 30 {
        tambah(true, "", format!("Hanya {} sampel", v.len()), "statistik belum stabil".into());
    }
    // unsur yang jarang dianalisis
    let n = r.len();
    let kosong = r.iter().filter(|&&i| !c.s[i].v[e].is_finite()).count();
    if kosong * 2 > n {
        tambah(true, &c.nama[e], format!("hanya ada di {} % interval", gd_f((n - kosong) as f64 / n as f64 * 100.0, Some(0))), format!("{} dari {} interval", bulat(n - kosong), bulat(n)));
    }
    // kelompok paling bervariasi
    let cv = kel.iter().filter(|k| !k.sisa && k.v.len() >= 10).filter_map(|k| gk::stat_v(&k.v).map(|s| (k, s))).filter(|x| x.1.cv.is_finite()).max_by(|a, b| a.1.cv.total_cmp(&b.1.cv));
    if let Some((k, s)) = cv {
        let mut m: Vec<f64> = k.v.iter().map(|q| q.0 * q.1).collect();
        let tot: f64 = m.iter().sum();
        m.sort_by(|a, b| b.total_cmp(a));
        let p = gd_f(m.iter().take(5).sum::<f64>() / tot * 100.0, Some(0));
        if s.cv >= 2.0 {
            tambah(true, &k.nama, format!("CV {}, dipengaruhi kadar ekstrem", f(s.cv)), format!("5 sampel tertinggi = {p} % metal kelompok ini"));
        } else {
            tambah(false, &k.nama, format!("CV {}, variasi terbesar", f(s.cv)), format!("5 sampel tertinggi = {p} % metal kelompok ini"));
        }
    }
    let dl = v.iter().filter(|q| q.0 <= c.dlc[e]).count();
    if dl * 10 >= v.len() && dl > 0 {
        tambah(true, "", format!("{} % sampel di batas deteksi", gd_f(dl as f64 / v.len() as f64 * 100.0, Some(0))), "median dan CV terpengaruh".into());
    }
    if kosong > 0 && kosong * 2 <= n {
        tambah(false, "", format!("{} interval tanpa assay", bulat(kosong)), "tidak ikut dihitung".into());
    }
    out.sort_by_key(|p| !p.awas);
    out.truncate(3);
    out
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::geokimia::Sampel;

    /// (nilai Au, nilai Ag, domain)
    fn data(x: &[(f64, f64, &str)]) -> DataGd {
        let s = x
            .iter()
            .map(|q| Sampel { id: "L1".into(), src: "GC", f: 0.0, t: 1.0, l: 1.0, e: 0.0, n: 0.0, z: 100.0, dt: 0.0, v: vec![q.0, q.1], g: vec![], dom: q.2.into(), bench: None, ox: "", oxz: false })
            .collect();
        DataGd { s, nama: vec!["Au".into(), "Ag".into()], el: vec![0, 1], dl: vec![0.0; 2], dlc: vec![f64::NEG_INFINITY; 2], ..Default::default() }
    }
    fn v(x: &[f64]) -> Vec<V> {
        x.iter().enumerate().map(|(i, x)| (*x, 1.0, i)).collect()
    }

    #[test]
    fn pearson_acuan_python() {
        // Python: statistics.correlation([1..8], [2,1,4,3,7,8,6,9]) = 0.8964214570007952
        let y = [2.0, 1.0, 4.0, 3.0, 7.0, 8.0, 6.0, 9.0];
        let d: Vec<(f64, f64, &str)> = y.iter().enumerate().map(|(i, y)| (i as f64 + 1.0, *y, "")).collect();
        let r: Vec<usize> = (0..8).collect();
        let (p, n) = pearson(&data(&d), &r, 0, 1, false);
        assert_eq!(n, 8);
        assert!((p - ACUAN).abs() < 1e-12, "{p}");
        assert!(pearson(&data(&d), &r[..7], 0, 1, false).0.is_nan(), "kurang dari 8 pasangan");
    }
    const ACUAN: f64 = 0.8964214570007952;

    #[test]
    fn kumis_dan_pencilan() {
        // P25 = 2, P75 = 4, batas −1 … 7
        let a = v(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 100.0]);
        let mut s = gk::stat_v(&a).unwrap();
        (s.p25, s.p75) = (2.0, 4.0);
        assert_eq!(kumis(&a, &s, false), (1.0, 6.0, vec![100.0]));
        // skala log: batas 2/2^1,5 = 0,71 … 4·2^1,5 = 11,3
        assert_eq!(kumis(&a, &s, true), (1.0, 6.0, vec![100.0]));
    }

    #[test]
    fn garis_qq_lognormal() {
        let e = std::f64::consts::E;
        let (m, s) = garis_qq(&v(&[1.0, e, e * e]), true).unwrap();
        assert!((m - 1.0).abs() < 1e-12 && (s - (2.0f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!(garis_qq(&v(&[1.0, 2.0]), true).is_none());
    }

    #[test]
    fn kelompok_digabung_dan_sisa_di_belakang() {
        let d = data(&[(1.0, 1.0, ""), (1.0, 1.0, ""), (1.0, 1.0, ""), (1.0, 1.0, "A"), (1.0, 1.0, "B"), (1.0, 1.0, "B"), (1.0, 1.0, "C")]);
        let k = kelompok(&d, &v(&[1.0; 7]), "dom", 6);
        assert_eq!(k.iter().map(|x| (x.nama.as_str(), x.v.len())).collect::<Vec<_>>(), [("B", 2), ("A", 1), ("C", 1), ("Di luar domain", 3)]);
        let k = kelompok(&d, &v(&[1.0; 7]), "dom", 2);
        assert_eq!(k.iter().map(|x| (x.nama.as_str(), x.v.len())).collect::<Vec<_>>(), [("B", 2), ("Di luar domain", 3), (LAINNYA, 2)]);
        assert_eq!(k.iter().map(|x| x.v.len()).sum::<usize>(), 7, "tidak ada sampel hilang");
    }

    #[test]
    fn peringatan_luar_domain_dan_cv() {
        let mut x: Vec<(f64, f64, &str)> = vec![(2.0, f64::NAN, "V1"); 39];
        x.push((500.0, 1.0, "V1"));
        x.extend([(0.1, f64::NAN, ""), (3.0, f64::NAN, ""), (9.0, f64::NAN, "")]);
        let d = data(&x);
        let r: Vec<usize> = (0..x.len()).collect();
        let vv = v(&x.iter().map(|q| q.0).collect::<Vec<_>>());
        let p = peringatan(&d, &r, 0, &vv, &kelompok(&d, &vv, "dom", 6));
        assert_eq!(p[0].judul, "2 sampel ≥ 2 g/t di luar domain");
        assert!(p[0].ket.contains("tertinggi 9 g/t, RL 100 m"), "{}", p[0].ket);
        assert_eq!((p[1].nama.as_str(), p[1].awas), ("V1", true));
        assert_eq!(p.len(), 2);
        // Ag hanya ada di 1 dari 43 interval
        let p = peringatan(&d, &r, 1, &[(1.0, 1.0, 39)], &[]);
        assert!(p.iter().any(|q| q.nama == "Ag" && q.judul == "hanya ada di 2 % interval"), "{p:?}");
        assert!(p.iter().any(|q| q.judul == "Hanya 1 sampel"));
    }
}
