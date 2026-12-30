//! Geostatistik di sayatan: komposit, statistik, top-cut, variogram eksperimental, model sferis, dan penilaian hasilnya.
//! Port dari bagian `GS` / `GSR` / `GSG` versi HTML; angkanya harus sama persis.
use crate::bor::Bor;
use crate::domain::Gm;
use crate::jejak::P3;
use crate::js::{self, to_fixed};
use crate::krige::Elips;
use crate::sayatan::{Bidang, Rangka, Slab, kali};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

/// Angka dengan `d` desimal, "-" bila tidak ada (`fx`).
pub fn fx(v: f64, d: usize) -> String {
    if v.is_finite() { to_fixed(v, d) } else { "-".into() }
}
/// `Math.round`
pub fn bulat(v: f64) -> f64 {
    (v + 0.5).floor()
}
/// Persentil dari larik yang sudah urut.
pub fn persentil(s: &[f64], p: f64) -> f64 {
    if s.is_empty() {
        return f64::NAN;
    }
    let r = p * (s.len() - 1) as f64;
    let i = r.floor() as usize;
    s.get(i + 1).map_or(s[i], |b| s[i] + (b - s[i]) * (r - i as f64))
}
/// Kebalikan sebaran normal baku (Acklam).
pub fn norm_inv(p: f64) -> f64 {
    if p <= 0.0 {
        return -8.0;
    }
    if p >= 1.0 {
        return 8.0;
    }
    const A: [f64; 6] = [-39.69683028665376, 220.9460984245205, -275.9285104469687, 138.357751867269, -30.66479806614716, 2.506628277459239];
    const B: [f64; 6] = [-54.47609879822406, 161.5858368580409, -155.6989798598866, 66.80131188771972, -13.28068155288572, 1.0];
    const C: [f64; 6] = [-0.007784894002430293, -0.3223964580411365, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    const D: [f64; 5] = [0.007784695709041462, 0.3224671290700398, 2.445134137142996, 3.754408661907416, 1.0];
    let h = |a: &[f64], x: f64| a.iter().fold(0.0, |s, c| s * x + c);
    if p < 0.02425 {
        let q = (-2.0 * p.ln()).sqrt();
        return h(&C, q) / h(&D, q);
    }
    if p > 1.0 - 0.02425 {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        return -h(&C, q) / h(&D, q);
    }
    let q = p - 0.5;
    h(&A, q * q) * q / h(&B, q * q)
}
/// Arah pada bidang sayatan: `pitch` 0 = searah strike, 90 = searah kemiringan.
pub fn arah(r: &Rangka, pitch: f64) -> P3 {
    let a = pitch * PI / 180.0;
    [0, 1, 2].map(|i| r.u[i] * a.cos() + r.w[i] * a.sin())
}
/// Azimuth dan plunge ke bawah, satu desimal.
pub fn az_plunge(v: P3) -> [f64; 2] {
    let [x, y, z] = if v[2] > 1e-12 { v.map(|c| -c) } else { v };
    let l = (x * x + y * y + z * z).sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    let mut az = x.atan2(y) * 180.0 / PI;
    if az < 0.0 {
        az += 360.0;
    }
    if (z / l).abs() > 0.99999 {
        az = 0.0;
    }
    [bulat(az * 10.0) / 10.0, bulat((-z / l).min(1.0).asin() * 1800.0 / PI) / 10.0]
}
pub fn silang(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn satuan(a: P3) -> P3 {
    let l = kali(a, a).sqrt();
    a.map(|v| v / if l == 0.0 { 1.0 } else { l })
}
/// `normAz`
fn norm_az(a: f64) -> f64 {
    bulat(a.rem_euclid(360.0) * 10.0) / 10.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trans {
    Raw,
    Log,
    Ns,
}
impl Trans {
    pub const SEMUA: [Trans; 3] = [Trans::Raw, Trans::Log, Trans::Ns];
    pub fn kode(self) -> &'static str {
        ["raw", "log", "ns"][self as usize]
    }
    pub fn nama(self) -> &'static str {
        ["Nilai asli", "Logaritma", "Normal score"][self as usize]
    }
}

/// Isian panel; `None` = otomatis.
#[derive(Debug, Clone, PartialEq)]
pub struct Atur {
    pub unsur: usize,
    pub komposit: Option<f64>,
    pub topcut: Option<f64>,
    pub trans: Trans,
    pub lag: Option<f64>,
    pub nl: Option<usize>,
    pub tol_lag: f64,
    pub tol_sudut: f64,
    pub lebar: Option<f64>,
    pub min_pasang: f64,
    /// 0 = otomatis, 1, atau 2 struktur
    pub struktur: u8,
    pub sel: Option<f64>,
    pub minor: Option<f64>,
}
impl Default for Atur {
    fn default() -> Atur {
        Atur { unsur: 0, komposit: None, topcut: None, trans: Trans::Raw, lag: None, nl: None, tol_lag: 0.5, tol_sudut: 22.5, lebar: None, min_pasang: 10.0, struktur: 0, sel: None, minor: None }
    }
}

#[derive(Debug, Clone)]
pub struct Komposit {
    pub lubang: usize,
    pub dari: f64,
    pub ke: f64,
    pub tengah: f64,
    pub panjang: f64,
    pub v: f64,
    pub p: P3,
    /// sepanjang strike dan searah kemiringan
    pub s: f64,
    pub w: f64,
}
/// Sampel yang ikut: semua, atau hanya di dalam domain tertentu.
#[derive(Clone, Copy)]
pub struct Saring<'a> {
    pub gm: &'a Gm,
    /// domain aktif; domain mandiri membawa cabangnya
    pub dom: Option<&'a str>,
}
impl Saring<'_> {
    fn set(&self) -> Option<HashSet<usize>> {
        let d = self.gm.cari(self.dom?)?;
        let l = if self.gm.induk(d).is_some() { vec![d.id.clone()] } else { self.gm.grup(&d.id) };
        Some(l.iter().filter_map(|i| self.gm.urut(i)).collect())
    }
}
/// Panjang sampel tengah (median), dua desimal.
pub fn panjang_tengah(b: &Bor, e: usize) -> f64 {
    let mut l: Vec<f64> = b.lubang.iter().flat_map(|l| &l.assay).filter(|a| !a.kadar[e].is_nan() && a.ke > a.dari).map(|a| a.ke - a.dari).collect();
    l.sort_by(f64::total_cmp);
    if l.is_empty() { 1.0 } else { bulat(persentil(&l, 0.5) * 100.0) / 100.0 }
}
/// Komposit sepanjang `l` m (0 = sampel asli); `slab` = hanya yang titik tengahnya di dalam sayatan.
pub fn komposit(b: &Bor, e: usize, l: f64, slab: Option<&Slab>, saring: Saring) -> Vec<Komposit> {
    let set = saring.set();
    let mut o = vec![];
    for (no, q) in b.lubang.iter().enumerate() {
        let mut a: Vec<_> = q.assay.iter().filter(|a| !a.kadar[e].is_nan() && a.ke > a.dari).filter(|a| set.as_ref().is_none_or(|s| saring.gm.di(&q.id, (a.dari + a.ke) / 2.0).is_some_and(|i| s.contains(&i)))).collect();
        a.sort_by(|p, q| p.dari.total_cmp(&q.dari));
        let (Some(awal), Some(akhir)) = (a.first(), a.last()) else { continue };
        let mut tambah = |dari: f64, ke: f64, panjang: f64, v: f64| {
            let tengah = (dari + ke) / 2.0;
            let p = q.titik(tengah);
            let (mut s, mut w) = (p[1], p[0]);
            if let Some(k) = slab {
                if !(k.bawah..=k.atas).contains(&k.r.sepanjang(k.r.n, p)) {
                    return;
                }
                (s, w) = (k.r.sepanjang(k.r.u, p), k.r.sepanjang(k.r.w, p));
            }
            o.push(Komposit { lubang: no, dari, ke, tengah, panjang, v, p, s, w });
        };
        if l <= 0.0 {
            a.iter().for_each(|a| tambah(a.dari, a.ke, a.ke - a.dari, a.kadar[e]));
            continue;
        }
        let mut f = (awal.dari / l).floor() * l;
        while f < akhir.ke - 1e-9 {
            let t = f + l;
            let (mut sl, mut sv) = (0.0, 0.0);
            for a in a.iter().take_while(|a| a.dari < t) {
                let o = t.min(a.ke) - f.max(a.dari);
                if o > 0.0 {
                    sl += o;
                    sv += o * a.kadar[e];
                }
            }
            if sl >= 0.5 * l {
                tambah(bulat(f * 1000.0) / 1000.0, bulat(t * 1000.0) / 1000.0, sl, sv / sl);
            }
            f += l;
        }
    }
    o
}

#[derive(Debug, Clone, Default)]
pub struct Stat {
    pub n: usize,
    pub panjang: f64,
    /// min, P10, Q1, median, Q3, P90, P95, P97,5, P99, maks
    pub kuantil: [f64; 10],
    pub mean: f64,
    pub mean_panjang: f64,
    pub varian: f64,
    pub sd: f64,
    pub cv: f64,
    pub skew: f64,
    pub kurt: f64,
    pub mean_geo: f64,
    pub mean_ln: f64,
    pub var_ln: f64,
    pub mean_logn: f64,
    pub urut: Vec<f64>,
}
impl Stat {
    pub fn hitung(v: &[f64], len: &[f64]) -> Stat {
        let n = v.len() as f64;
        let mut urut = v.to_vec();
        urut.sort_by(f64::total_cmp);
        let m = v.iter().sum::<f64>() / n;
        let (sl, sv) = v.iter().zip(len).fold((0.0, 0.0), |(a, b), (v, l)| (a + l, b + v * l));
        let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
        for d in v.iter().map(|v| v - m) {
            m2 += d * d;
            m3 += d * d * d;
            m4 += d * d * d * d;
        }
        let varian = if v.len() > 1 { m2 / (n - 1.0) } else { 0.0 };
        let (sd, pv) = (varian.sqrt(), m2 / n);
        let lg: Vec<f64> = v.iter().filter(|v| **v > 0.0).map(|v| v.ln()).collect();
        let lm = if lg.is_empty() { f64::NAN } else { lg.iter().sum::<f64>() / lg.len() as f64 };
        let lv = if lg.len() > 1 { lg.iter().map(|x| (x - lm) * (x - lm)).sum::<f64>() / (lg.len() - 1) as f64 } else { f64::NAN };
        let k = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.975, 0.99, 1.0].map(|p| persentil(&urut, p));
        Stat {
            n: v.len(), panjang: sl, kuantil: k, mean: m, mean_panjang: if sl != 0.0 { sv / sl } else { f64::NAN }, varian, sd,
            cv: if m != 0.0 { sd / m } else { f64::NAN },
            skew: if pv > 0.0 { m3 / n / pv.powf(1.5) } else { f64::NAN },
            kurt: if pv > 0.0 { m4 / n / (pv * pv) - 3.0 } else { f64::NAN },
            mean_geo: lm.exp(), mean_ln: lm, var_ln: lv, mean_logn: (lm + lv / 2.0).exp(), urut,
        }
    }
}
/// Mean berbobot kebalikan jumlah komposit per sel.
fn declus(c: &[Komposit], v: &[f64], sel: f64) -> f64 {
    let k = |c: &Komposit| ((c.s / sel).floor() as i64, (c.w / sel).floor() as i64);
    let mut n: HashMap<_, f64> = HashMap::new();
    c.iter().for_each(|c| *n.entry(k(c)).or_default() += 1.0);
    let (sw, sv) = c.iter().zip(v).fold((0.0, 0.0), |(a, b), (c, v)| { let w = 1.0 / n[&k(c)]; (a + w, b + w * v) });
    sv / sw
}
/// Rata-rata jarak tiap lubang ke lubang terdekatnya di bidang sayatan.
fn spasi(c: &[Komposit]) -> f64 {
    let mut h: indexmap::IndexMap<usize, [f64; 3]> = Default::default();
    for c in c {
        let e = h.entry(c.lubang).or_default();
        *e = [e[0] + c.s, e[1] + c.w, e[2] + 1.0];
    }
    let p: Vec<[f64; 2]> = h.values().map(|h| [h[0] / h[2], h[1] / h[2]]).collect();
    if p.len() < 2 {
        return f64::NAN;
    }
    p.iter().enumerate().map(|(i, a)| p.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()).fold(1e18, f64::min)).sum::<f64>() / p.len() as f64
}
pub fn transformasi(v: &[f64], t: Trans) -> Vec<f64> {
    match t {
        Trans::Raw => v.to_vec(),
        Trans::Log => {
            let m = v.iter().copied().filter(|v| *v > 0.0).fold(1e18, f64::min);
            let c = if m < 1e18 { m / 2.0 } else { 1e-3 };
            v.iter().map(|v| v.max(c).ln()).collect()
        }
        Trans::Ns => {
            let n = v.len();
            let mut ix: Vec<usize> = (0..n).collect();
            ix.sort_by(|a, b| v[*a].total_cmp(&v[*b]));
            let mut z = vec![0.0; n];
            let mut i = 0;
            while i < n {
                let mut j = i;
                while j + 1 < n && v[ix[j + 1]] == v[ix[i]] {
                    j += 1;
                }
                let r = (i + j) as f64 / 2.0 + 1.0;
                ix[i..=j].iter().for_each(|k| z[*k] = norm_inv((r - 0.5) / n as f64));
                i = j + 1;
            }
            z
        }
    }
}

/// Model sferis.
pub fn sferis(h: f64, a: f64) -> f64 {
    if a <= 0.0 || h >= a {
        return 1.0;
    }
    let r = h / a;
    1.5 * r - 0.5 * r * r * r
}
pub fn gamma(h: f64, c0: f64, cs: &[f64], a: &[f64]) -> f64 {
    if h <= 0.0 { 0.0 } else { cs.iter().zip(a).fold(c0, |g, (c, a)| g + c * sferis(h, *a)) }
}
/// Satu titik variogram eksperimental.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lag {
    pub h: f64,
    pub g: f64,
    pub n: f64,
}
#[derive(Debug, Clone, Default)]
pub struct Eksperimen {
    /// 36 arah, tiap 5° pitch
    pub d: Vec<Vec<Lag>>,
    pub omni: Vec<Lag>,
    pub bor: Vec<Lag>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Setel {
    pub lag: f64,
    pub nl: usize,
    pub tol_lag: f64,
    pub tol_sudut: f64,
    pub lebar: f64,
    pub lag_bor: f64,
    pub nl_bor: usize,
    pub min_pasang: f64,
    pub trans: Trans,
    pub struktur: u8,
    /// rentang pencarian range: bidang dan searah lubang
    pub b: [f64; 2],
    pub bd: [f64; 2],
}
pub fn variogram(c: &[Komposit], z: &[f64], r: &Rangka, p: &Setel) -> Eksperimen {
    #[derive(Clone)]
    struct T {
        g: Vec<f64>,
        h: Vec<f64>,
        n: Vec<f64>,
    }
    impl T {
        fn baru(m: usize) -> T {
            T { g: vec![0.0; m + 1], h: vec![0.0; m + 1], n: vec![0.0; m + 1] }
        }
        fn isi(&mut self, k: usize, h: f64, g: f64) {
            self.g[k] += g;
            self.h[k] += h;
            self.n[k] += 1.0;
        }
        fn jadi(&self) -> Vec<Lag> {
            (1..self.n.len()).filter(|q| self.n[*q] > 0.0).map(|q| Lag { h: self.h[q] / self.n[q], g: self.g[q] / (2.0 * self.n[q]), n: self.n[q] }).collect()
        }
    }
    let (mut d, mut o, mut dh) = (vec![T::baru(p.nl); 36], T::baru(p.nl), T::baru(p.nl_bor));
    for i in 0..c.len() {
        for j in i + 1..c.len() {
            let e = [0, 1, 2].map(|k| c[j].p[k] - c[i].p[k]);
            let g = (z[i] - z[j]) * (z[i] - z[j]);
            if c[i].lubang == c[j].lubang {
                let dd = (c[i].tengah - c[j].tengah).abs();
                let k = bulat(dd / p.lag_bor);
                if k >= 1.0 && k <= p.nl_bor as f64 && (dd - k * p.lag_bor).abs() <= p.tol_lag * p.lag_bor {
                    dh.isi(k as usize, dd, g);
                }
            }
            let (hu, hw) = (kali(e, r.u), kali(e, r.w));
            let hd = (hu * hu + hw * hw).sqrt();
            if hd < 1e-6 {
                continue;
            }
            let k = bulat(hd / p.lag);
            if k < 1.0 || k > p.nl as f64 || (hd - k * p.lag).abs() > p.tol_lag * p.lag {
                continue;
            }
            let k = k as usize;
            o.isi(k, hd, g);
            let mut th = hw.atan2(hu) * 180.0 / PI;
            if th < 0.0 {
                th += 180.0;
            }
            if th >= 180.0 {
                th -= 180.0;
            }
            let (jl, jh) = (((th - p.tol_sudut) / 5.0).ceil() as i64, ((th + p.tol_sudut) / 5.0).floor() as i64);
            for q in jl..=jh {
                let da = (th - q as f64 * 5.0).abs() * PI / 180.0;
                if hd * da.sin() <= p.lebar {
                    d[q.rem_euclid(36) as usize].isi(k, hd, g);
                }
            }
        }
    }
    Eksperimen { d: d.iter().map(T::jadi).collect(), omni: o.jadi(), bor: dh.jadi() }
}

fn grid_log(b: [f64; 2], m: usize) -> Vec<f64> {
    (0..m).map(|i| b[0] * (b[1] / b[0]).powf(i as f64 / (m - 1) as f64)).collect()
}
fn sse(e: &[Lag], c0: f64, cs: &[f64], a: &[f64], min: f64) -> f64 {
    e.iter().filter(|e| e.n >= min).map(|e| {
        let m = gamma(e.h, c0, cs, a);
        e.n * (e.g - m) * (e.g - m) / (m * m).max(1e-12)
    }).sum()
}
pub fn sah(e: &[Lag], min: f64) -> usize {
    e.iter().filter(|e| e.n >= min).count()
}
fn h_awal(e: &[Lag], min: f64) -> f64 {
    e.iter().find(|e| e.n >= min).map_or(f64::NAN, |e| e.h)
}
fn fit_range(e: &[Lag], c0: f64, cs: &[f64], min: f64, b: [f64; 2]) -> Option<[f64; 2]> {
    if sah(e, min) < 2 {
        return None;
    }
    let (g, hf) = (grid_log(b, 36), h_awal(e, min));
    let (mut baik, mut o) = (1e300, None);
    let mut coba = |s: f64, a: [f64; 2]| {
        if s < baik {
            (baik, o) = (s, Some(a));
        }
    };
    if cs.len() == 1 || cs[1] <= 0.0 {
        g.iter().for_each(|&a| coba(sse(e, c0, &cs[..1], &[a], min), [a, a]));
    } else {
        for i in 0..g.len() {
            for j in i..g.len() {
                coba(sse(e, c0, cs, &[g[i], g[j]], min), [g[i], g[j]]);
            }
        }
    }
    o.map(|a| a.map(|a| if a < hf { hf } else { a }))
}
fn fit_nugget(e: &[Lag], sill: f64, min: f64, b: [f64; 2]) -> Option<f64> {
    if sah(e, min) < 3 {
        return None;
    }
    let g = grid_log(b, 40);
    let (mut baik, mut o, mut f) = (1e300, None, 0.0);
    while f <= 0.951 {
        for &a in &g {
            let s = sse(e, f * sill, &[sill - f * sill], &[a], min);
            if s < baik {
                (baik, o) = (s, Some(f * sill));
            }
        }
        f += 0.025;
    }
    o
}
/// Dua struktur: sill, range, dan galatnya.
fn fit_dua(e: &[Lag], c0: f64, sill: f64, min: f64, b: [f64; 2]) -> Option<([f64; 2], [f64; 2], f64)> {
    if sah(e, min) < 4 {
        return None;
    }
    let (r, g) = (sill - c0, grid_log(b, 26));
    let (mut baik, mut o, mut f) = (1e300, None, 0.1);
    while f <= 0.901 {
        for i in 0..g.len() {
            for j in i + 1..g.len() {
                let (cs, a) = ([f * r, (1.0 - f) * r], [g[i], g[j]]);
                let s = sse(e, c0, &cs, &a, min);
                if s < baik {
                    (baik, o) = (s, Some((cs, a, s)));
                }
            }
        }
        f += 0.05;
    }
    o
}
/// Nugget paling kecil: garis lurus dua lag pertama searah lubang ditarik ke jarak nol.
fn nugget_bor(e: &[Lag], min: f64) -> Option<f64> {
    let mut l = e.iter().filter(|e| e.g.is_finite() && e.n >= min && e.h > 0.0);
    let (a, b) = (l.next()?, l.next()?);
    (b.h > a.h).then(|| a.g.min(a.g - (b.g - a.g) * a.h / (b.h - a.h)).max(0.0))
}
/// Range di 36 arah, dan arah terpanjang setelah dihaluskan.
fn kipas(e: &Eksperimen, c0: f64, sill: f64, p: &Setel) -> (Vec<Option<f64>>, Option<usize>) {
    let k: Vec<Option<f64>> = e.d.iter().map(|d| fit_range(d, c0, &[sill - c0], p.min_pasang, p.b).map(|r| r[0])).collect();
    let (mut baik, mut jm) = (-1.0, None);
    for j in 0..36 {
        let Some(a) = k[j] else { continue };
        let s = (a * 2.0 + k[(j + 35) % 36].unwrap_or(a) + k[(j + 1) % 36].unwrap_or(a)) / 4.0;
        if s > baik {
            (baik, jm) = (s, Some(j));
        }
    }
    (k, jm)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// kelipatan 5°, dari strike pada bidang sayatan
    pub pitch: f64,
    pub c0: f64,
    /// sill struktur 1 dan 2; struktur 2 = 0 bila hanya satu
    pub c: [f64; 2],
    /// range major, semi-major, dan searah lubang
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub d: [f64; 2],
    /// range searah lubang diisi sendiri, jadi dipakai sebagai minor
    pub d_diisi: bool,
    pub minor: Option<f64>,
}
impl Model {
    pub fn ns(&self) -> usize {
        1 + (self.c[1] > 0.0) as usize
    }
    pub fn sill(&self) -> f64 {
        self.c0 + self.c[0] + if self.c[1] > 0.0 { self.c[1] } else { 0.0 }
    }
    pub fn terjauh(&self, r: &[f64; 2]) -> f64 {
        if self.ns() > 1 { r[0].max(r[1]) } else { r[0] }
    }
}

#[derive(Debug, Clone)]
pub struct Analisis {
    pub label: String,
    pub bidang: Bidang,
    pub tebal: f64,
    pub r: Rangka,
    pub unsur: usize,
    pub el: String,
    /// panjang komposit; 0 = sampel asli
    pub l: f64,
    pub c: Vec<Komposit>,
    pub tc: Option<f64>,
    pub nh: usize,
    /// ada mulai dua komposit
    pub isi: Option<Isi>,
}
#[derive(Debug, Clone)]
pub struct Isi {
    /// kadar setelah top-cut
    pub vc: Vec<f64>,
    pub st: Stat,
    pub stc: Option<Stat>,
    pub spasi: f64,
    pub sel: f64,
    pub dec: f64,
    /// bentang data di bidang
    pub bentang: f64,
    pub p: Setel,
    /// jumlah komposit yang dipakai variogram bila dijarangkan
    pub jarang: Option<usize>,
    pub sill: f64,
    pub e: Eksperimen,
    pub kipas: Vec<Option<f64>>,
    pub nugget_bor: Option<f64>,
    pub m: Model,
}
impl Isi {
    pub fn stat(&self) -> &Stat {
        self.stc.as_ref().unwrap_or(&self.st)
    }
}
/// Paling banyak `maks` komposit, berjarak rata.
fn jarangkan<T: Clone>(l: &[T], maks: usize) -> Vec<T> {
    let st = l.len() as f64 / maks as f64;
    if l.len() > maks { (0..maks).map(|q| l[(q as f64 * st).floor() as usize].clone()).collect() } else { l.to_vec() }
}
fn varian(z: &[f64]) -> f64 {
    let m = z.iter().sum::<f64>() / z.len() as f64;
    z.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (z.len() - 1).max(1) as f64
}
pub fn label(b: &Bidang, pos: f64) -> String {
    if b.datar() {
        return format!("Horizontal Z {} m", js::angka(pos));
    }
    format!("Strike {}\u{b0} Dip {}\u{b0} offset {} m", js::angka(norm_az(b.dip_az - 90.0)), js::angka(b.dip), js::angka(pos))
}
/// `gsRun`
pub fn analisis(b: &Bor, saring: Saring, bidang: &Bidang, pos: f64, tebal: f64, o: &Atur) -> Analisis {
    let slab = Slab::baru(bidang, pos, tebal);
    let l = o.komposit.unwrap_or_else(|| panjang_tengah(b, o.unsur)).max(0.0);
    let c = komposit(b, o.unsur, l, Some(&slab), saring);
    let tc = o.topcut.filter(|t| *t > 0.0);
    let nh = c.iter().map(|c| c.lubang).collect::<HashSet<_>>().len();
    let mut a = Analisis { label: label(bidang, pos), bidang: *bidang, tebal, r: slab.r, unsur: o.unsur, el: b.unsur[o.unsur].clone(), l, c, tc, nh, isi: None };
    if a.c.len() < 2 {
        return a;
    }
    let c = &a.c;
    let v: Vec<f64> = c.iter().map(|c| c.v).collect();
    let len: Vec<f64> = c.iter().map(|c| c.panjang).collect();
    let vc: Vec<f64> = v.iter().map(|v| tc.map_or(*v, |t| v.min(t))).collect();
    let spasi = spasi(c);
    let sel = o.sel.filter(|s| *s > 0.0).unwrap_or(if spasi.is_finite() { bulat(spasi).max(1.0) } else { 10.0 });
    let r = |f: fn(&Komposit) -> f64| c.iter().map(f).fold([1e18, -1e18], |r: [f64; 2], v| [r[0].min(v), r[1].max(v)]);
    let (s, w) = (r(|c| c.s), r(|c| c.w));
    let bentang = ((s[1] - s[0]) * (s[1] - s[0]) + (w[1] - w[0]) * (w[1] - w[0])).sqrt();
    let lag = o.lag.filter(|l| *l > 0.0).unwrap_or_else(|| if l > 0.0 { l } else { 1.0 }.max(if spasi.is_finite() { bulat(spasi * 5.0) / 10.0 } else { 5.0 }).max(1.0));
    let nl = o.nl.filter(|n| *n > 0).unwrap_or_else(|| (bentang * 0.5 / lag).ceil().clamp(4.0, 25.0) as usize).max(3);
    let lag_bor = if l > 0.0 { l } else { panjang_tengah(b, o.unsur) };
    let mut sp: HashMap<usize, [f64; 2]> = HashMap::new();
    for c in c {
        let q = sp.entry(c.lubang).or_insert([1e18, -1e18]);
        *q = [q[0].min(c.tengah), q[1].max(c.tengah)];
    }
    let jauh = sp.values().map(|q| q[1] - q[0]).fold(0.0, f64::max);
    let nl_bor = bulat(jauh * 0.6 / lag_bor).clamp(5.0, 40.0) as usize;
    let nol = |v: f64, d: f64| if v == 0.0 || v.is_nan() { d } else { v };
    let p = Setel {
        lag, nl, tol_lag: nol(o.tol_lag, 0.5), tol_sudut: nol(o.tol_sudut, 22.5), lebar: o.lebar.filter(|w| *w != 0.0).unwrap_or(2.0 * lag), lag_bor, nl_bor,
        min_pasang: nol(o.min_pasang, 10.0).max(1.0), trans: o.trans, struktur: o.struktur, b: [lag * 0.25, lag * nl as f64 * 1.2], bd: [lag_bor * 0.5, lag_bor * nl_bor as f64 * 1.2],
    };
    const MAKS: usize = 5000;
    let z = jarangkan(&transformasi(&vc, p.trans), MAKS);
    let e = variogram(&jarangkan(c, MAKS), &z, &a.r, &p);
    let sill = varian(&z);
    let (kipas, nugget_bor, m) = pasangkan(&e, sill, &p, o.minor);
    let isi = Isi { st: Stat::hitung(&v, &len), stc: tc.map(|_| Stat::hitung(&vc, &len)), dec: declus(c, &vc, sel), vc, spasi, sel, bentang, p, jarang: (c.len() > MAKS).then_some(MAKS), sill, e, kipas, nugget_bor, m };
    a.isi = Some(isi);
    a
}
/// `gsFitAuto`
fn pasangkan(e: &Eksperimen, sill: f64, p: &Setel, minor: Option<f64>) -> (Vec<Option<f64>>, Option<f64>, Model) {
    let min = p.min_pasang;
    let mut c0 = fit_nugget(&e.bor, sill, min, p.bd).or_else(|| fit_nugget(&e.omni, sill, min, p.b)).unwrap_or(0.2 * sill);
    let nb = nugget_bor(&e.bor, min);
    if let Some(x) = nb.filter(|x| *x > c0) {
        c0 = x.min(0.95 * sill);
    }
    let (kipas, jm) = kipas(e, c0, sill, p);
    let jm = jm.unwrap_or(0);
    let a1 = kipas[jm].unwrap_or(p.b[1]);
    let mut m = Model { pitch: jm as f64 * 5.0, c0, c: [sill - c0, 0.0], a: [a1, a1], b: [0.0; 2], d: [0.0; 2], d_diisi: false, minor };
    if p.struktur != 1
        && let Some((c, a, s)) = fit_dua(&e.d[jm], c0, sill, min, p.b)
        && (p.struktur == 2 || s < 0.8 * sse(&e.d[jm], c0, &[sill - c0], &[a1], min))
    {
        (m.c, m.a) = (c, a);
    }
    let cs = m.c[..m.ns()].to_vec();
    m.b = fit_range(&e.d[(jm + 18) % 36], c0, &cs, min, p.b).unwrap_or(m.a);
    m.d = fit_range(&e.bor, c0, &cs, min, p.bd).unwrap_or(m.b);
    // major harus yang terpanjang: arahnya diputar 90° bila terbalik
    let w = |r: &[f64; 2]| cs.iter().zip(r).map(|(c, r)| c * r).sum::<f64>();
    if w(&m.b) > w(&m.a) * 1.0001 {
        m.pitch = (m.pitch + 90.0) % 180.0;
        (m.a, m.b) = (m.b, m.a);
    }
    for q in 0..2 {
        (m.a[q], m.b[q]) = (m.a[q].max(m.b[q]), m.a[q].min(m.b[q]));
    }
    (kipas, nb, m)
}
impl Isi {
    /// Pitch diganti dari panel: range major dan semi dipasangkan lagi di arah baru.
    pub fn putar(&mut self, pitch: f64) {
        self.m.pitch = (bulat(pitch / 5.0) * 5.0).rem_euclid(180.0);
        let (j, cs, p) = (self.arah_major(), self.m.c[..self.m.ns()].to_vec(), &self.p);
        let fit = |j: usize| fit_range(&self.e.d[j], self.m.c0, &cs, p.min_pasang, p.b);
        let (a, b) = (fit(j), fit((j + 18) % 36));
        self.m.a = a.unwrap_or(self.m.a);
        self.m.b = b.unwrap_or(self.m.b);
    }
    pub fn arah_major(&self) -> usize {
        (self.m.pitch / 5.0) as usize % 36
    }
}

/// Catatan bila range menempel batas pencarian: 1 = di lag pertama, 2 = di batas atas.
fn ujung(a: f64, b: [f64; 2], e: &[Lag], min: f64) -> (u8, f64) {
    let hf = h_awal(e, min);
    let k = if !a.is_finite() { 0 } else if a <= b[0] * 1.06 || (hf.is_finite() && a <= hf * 1.001) { 1 } else if a >= b[1] * 0.94 { 2 } else { 0 };
    (k, hf)
}
fn catatan(a: f64, b: [f64; 2], e: &[Lag], min: f64) -> String {
    match ujung(a, b, e, min) {
        (1, hf) => format!(" [<= lag pertama{}: range sebenarnya bisa lebih pendek, butuh data lebih rapat]", if hf.is_finite() { format!(" {} m", fx(hf, 1)) } else { String::new() }),
        (2, _) => " [>= batas atas: range melebihi jarak lag maksimum]".into(),
        _ => String::new(),
    }
}

/// Sumbu elipsoid (azimuth, plunge) dan putaran semi-major gaya Surpac.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sumbu {
    pub major: [f64; 2],
    pub semi: [f64; 2],
    pub minor: [f64; 2],
    pub putar: f64,
}
pub fn sumbu(r: &Rangka, pitch: f64) -> Sumbu {
    let (m, s) = (arah(r, pitch), arah(r, pitch + 90.0));
    let acu = if m[2].abs() > 0.99999 { [1.0, 0.0, 0.0] } else { satuan([m[1], -m[0], 0.0]) };
    let mz = if m[2] > 0.0 { m.map(|v| -v) } else { m };
    let mut a = kali(silang(acu, s), mz).atan2(kali(acu, s)) * 180.0 / PI;
    if a > 90.0 {
        a -= 180.0;
    }
    if a < -90.0 {
        a += 180.0;
    }
    Sumbu { major: az_plunge(m), semi: az_plunge(s), minor: az_plunge(r.n), putar: bulat(a * 10.0) / 10.0 }
}

/// Satu sayatan yang disimpan untuk dibandingkan dan digabung menjadi elipsoid 3D.
#[derive(Debug, Clone)]
pub struct Tersimpan {
    pub label: String,
    pub el: String,
    pub trans: Trans,
    pub n: usize,
    pub mean: f64,
    pub cv: f64,
    pub tc: Option<f64>,
    /// persen dari sill
    pub nugget: f64,
    pub sill: f64,
    pub pitch: f64,
    /// range major, semi-major, searah lubang
    pub r: [f64; 3],
    pub sumbu: Sumbu,
    /// arah major, semi-major, dan normal bidang
    pub v: [P3; 3],
    pub rapi: u8,
    pub bidang: Bidang,
    pub pos: f64,
    pub tebal: f64,
}
/// Acuan dan pasangan tegak lurusnya: (nomor acuan, nomor pasangan, range minor).
pub fn gabung(l: &[Tersimpan]) -> Option<(usize, Option<(usize, f64)>)> {
    if l.len() < 2 {
        return None;
    }
    let baik = l.iter().any(|r| r.rapi >= 40);
    let p = (0..l.len()).filter(|i| !baik || l[*i].rapi >= 40).fold(None, |p: Option<usize>, i| if p.is_none_or(|p| l[i].r[0] > l[p].r[0]) { Some(i) } else { p })?;
    let mut o: Option<(usize, f64, f64)> = None;
    for (i, r) in l.iter().enumerate().filter(|(i, r)| *i != p && kali(r.v[2], l[p].v[2]).abs() <= 0.6) {
        let (a, b) = (kali(r.v[0], l[p].v[2]).abs(), kali(r.v[1], l[p].v[2]).abs());
        let s = a.max(b);
        if s > 0.6 && o.is_none_or(|o| s > o.1) {
            o = Some((i, s, if a >= b { r.r[0] } else { r.r[1] }));
        }
    }
    Some((p, o.map(|o| (o.0, o.2.min(l[p].r[1])))))
}

/// Usulan top-cut: nilai, persentil, dan persen logam yang hilang.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Topcut {
    pub tc: f64,
    pub q: f64,
    pub hilang: f64,
}
/// Persen logam yang hilang bila dipotong di `tc`.
pub fn hilang(c: &[Komposit], tc: f64) -> f64 {
    let (a, b) = c.iter().fold((0.0, 0.0), |(a, b), c| (a + c.v * c.panjang, b + c.v.min(tc) * c.panjang));
    if a != 0.0 { 100.0 * (a - b) / a } else { 0.0 }
}
pub fn usul_topcut(a: &Analisis) -> Option<Topcut> {
    let st = &a.isi.as_ref()?.st;
    if st.cv <= 1.5 || st.cv.is_nan() {
        return None;
    }
    let q: &[f64] = if st.cv > 2.5 { &[0.975, 0.99, 0.995] } else { &[0.99, 0.995] };
    let mut o = None;
    for &q in q {
        let t = persentil(&st.urut, q);
        if t > 0.0 {
            let h = hilang(&a.c, t);
            o = Some(Topcut { tc: js::r_precision(t, 3), q, hilang: h });
            if h <= 10.0 {
                break;
            }
        }
    }
    o
}
/// Kecocokan model dengan titik variogram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cocok {
    pub skor: f64,
    pub sah: usize,
    pub ok: bool,
}
impl Cocok {
    /// 0 sampai 100
    pub fn rapi(&self) -> u8 {
        if self.ok { bulat(100.0 * (1.0 - self.skor / 1.5)).clamp(0.0, 100.0) as u8 } else { 0 }
    }
}
pub fn cocok(e: &Eksperimen, p: &Setel, sill: f64) -> Option<Cocok> {
    if sill <= 0.0 || sill.is_nan() {
        return None;
    }
    let min = p.min_pasang;
    let c0 = fit_nugget(&e.bor, sill, min, p.bd).or_else(|| fit_nugget(&e.omni, sill, min, p.b)).unwrap_or(0.2 * sill);
    let (k, jm) = kipas(e, c0, sill, p);
    let Some(jm) = jm else { return Some(Cocok { skor: 9.0, sah: sah(&e.omni, min), ok: false }) };
    let galat = |e: &[Lag], a: f64| {
        let n: f64 = e.iter().filter(|e| e.n >= min).map(|e| e.n).sum();
        if a > 0.0 && n > 0.0 { (sse(e, c0, &[sill - c0], &[a], min) / n).sqrt() } else { 1.0 }
    };
    let a = k[jm].unwrap();
    let nv = sah(&e.d[jm], min);
    let batas = ujung(a, p.b, &e.d[jm], min).0 > 0;
    let js = (jm + 18) % 36;
    let skor = galat(&e.d[jm], a) + 0.5 * galat(&e.d[js], k[js].unwrap_or(a)) + if nv < 5 { 0.35 * (5 - nv) as f64 } else { 0.0 } + if batas { 0.5 } else { 0.0 } + 0.04 * (p.tol_sudut - 22.5) / 7.5;
    Some(Cocok { skor, sah: nv, ok: true })
}
/// `gsrAuto`: coba lima lag dan tiga toleransi sudut, pilih variogram yang paling rapi. Hasil: isian baru dan kerapian sebelum, sesudah.
pub fn cari_terbaik(a: &Analisis, o: &Atur) -> Option<(Atur, [u8; 2])> {
    let i = a.isi.as_ref()?;
    let tc = a.tc.or(usul_topcut(a).map(|t| t.tc));
    let trans = if i.st.cv > 1.0 { Trans::Ns } else { o.trans };
    let n = a.c.len();
    let min = if n < 60 { 5.0 } else if n < 200 { 10.0 } else { 20.0 };
    let v: Vec<f64> = a.c.iter().map(|c| tc.map_or(c.v, |t| c.v.min(t))).collect();
    let (c, z) = (jarangkan(&a.c, 1500), jarangkan(&transformasi(&v, trans), 1500));
    let sill = varian(&z);
    let sp = if i.spasi.is_finite() && i.spasi > 0.0 { i.spasi } else { (i.bentang / 10.0).max(2.0) };
    let mut lag: Vec<f64> = vec![];
    for f in [0.5, 0.75, 1.0, 1.25, 1.5] {
        let l = (bulat(sp * f * 2.0) / 2.0).max(a.l).max(1.0);
        if !lag.contains(&l) {
            lag.push(l);
        }
    }
    let coba: Vec<Setel> = lag.iter().flat_map(|&l| [22.5, 30.0, 45.0].map(|t| (l, t))).map(|(lag, t)| {
        let nl = (i.bentang * 0.5 / lag).ceil().clamp(5.0, 20.0) as usize;
        Setel { lag, nl, tol_lag: 0.5, tol_sudut: t, lebar: 2.0 * lag, min_pasang: min, trans, struktur: 0, b: [lag * 0.25, lag * nl as f64 * 1.2], ..i.p.clone() }
    }).collect();
    let skor: Vec<Option<Cocok>> = std::thread::scope(|s| {
        let l: Vec<_> = coba.iter().map(|p| s.spawn(|| cocok(&variogram(&c, &z, &a.r, p), p, sill))).collect();
        l.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (p, k) = coba.iter().zip(skor).filter_map(|(p, k)| Some((p, k?))).min_by(|a, b| a.1.skor.total_cmp(&b.1.skor))?;
    let lama = cocok(&i.e, &i.p, i.sill).map_or(0, |c| c.rapi());
    Some((Atur { lag: Some(p.lag), nl: Some(p.nl), tol_lag: 0.5, tol_sudut: p.tol_sudut, lebar: None, min_pasang: min, trans, topcut: tc, struktur: 0, ..o.clone() }, [lama, k.rapi()]))
}

/// Usulan irisan bila data kurang: (tebal, sampel, lubang) dan (posisi, sampel, lubang).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UsulIrisan {
    pub tebal: Option<(f64, usize, usize)>,
    pub pos: Option<(f64, usize, usize)>,
}
fn cukup(n: usize, nh: usize) -> bool {
    n >= 30 && nh >= 5
}
/// `gsgScan`
pub fn usul_irisan(b: &Bor, saring: Saring, a: &Analisis, pos: f64) -> UsulIrisan {
    let kini = (a.c.len(), a.nh);
    let mut o = UsulIrisan::default();
    if kini.0 >= 80 && kini.1 >= 5 {
        return o;
    }
    let c = komposit(b, a.unsur, a.l, None, saring);
    let jarak: Vec<(f64, usize)> = c.iter().map(|c| (a.r.sepanjang(a.r.n, c.p), c.lubang)).collect();
    let hitung = |t: f64, p: f64| {
        let l: Vec<usize> = jarak.iter().filter(|q| (q.0 - p).abs() <= t / 2.0).map(|q| q.1).collect();
        (l.len(), l.iter().collect::<HashSet<_>>().len())
    };
    let th = a.tebal.max(0.5);
    let (mut baik, mut cukup1, mut bagus): (Option<(f64, usize, usize)>, _, _) = (None, None, None);
    for f in [1.5, 2.0, 3.0, 4.0, 6.0, 8.0] {
        let t = (th * 4.0).max(40.0).min(bulat(th * f * 2.0) / 2.0);
        if bagus.is_some() || t <= th || baik.is_some_and(|b| b.0 == t) {
            continue;
        }
        let (n, nh) = hitung(t, pos);
        let q = (t, n, nh);
        if baik.is_none_or(|b| n > b.1) {
            baik = Some(q);
        }
        if cukup1.is_none() && cukup(n, nh) {
            cukup1 = Some(q);
        }
        if n >= 80 && nh >= 5 && cukup1.is_none_or(|c: (f64, _, _)| t <= (2.5 * c.0).max(c.0 + 10.0)) {
            bagus = Some(q);
        }
    }
    let pilih = if cukup(kini.0, kini.1) && bagus.is_none() { None } else { bagus.or(cukup1).or(baik) };
    o.tebal = pilih.filter(|p| p.1 > kini.0);
    let [lo, hi] = a.bidang.rentang(&b.batas);
    let st = (th / 2.0).max((hi - lo) / 40.0);
    let mut p = lo;
    let mut terpadat: Option<(f64, usize, usize)> = None;
    while p <= hi {
        let (n, nh) = hitung(th, p);
        if terpadat.is_none_or(|t| n > t.1) {
            terpadat = Some((bulat(p * 2.0) / 2.0, n, nh));
        }
        p += st;
    }
    o.pos = terpadat.filter(|t| t.1 as f64 > (kini.0 as f64 * 1.3).max(kini.0 as f64 + 5.0));
    o
}

/// Perbaikan sekali klik di panduan.
#[derive(Debug, Clone, PartialEq)]
pub enum Saran {
    Tebal(f64),
    Pos(f64),
    Topcut(f64),
    TanpaTopcut,
    NormalScore,
    /// lag baru; jumlah lag kembali otomatis
    Lag(f64),
    Sudut45,
    JumlahLag(usize),
    CariTerbaik,
}
/// Satu langkah panduan: 0 = baik, 1 = perlu perhatian, 2 = belum layak.
#[derive(Debug, Clone, Default)]
pub struct Langkah {
    pub lv: u8,
    pub judul: String,
    pub isi: Vec<String>,
    pub saran: Vec<(Saran, String)>,
}
/// Langkah 1 sampai 4: data, nilai ekstrem, pola, hasil.
pub fn panduan(a: &Analisis, u: &UsulIrisan, ada_domain: bool) -> Vec<Langkah> {
    let id = |v: f64, d: usize| fx(v, d).replace('.', ",");
    let (n, nh) = (a.c.len(), a.nh);
    let lv = if !cukup(n, nh) { 2 } else { (n < 80) as u8 };
    let mut s1 = Langkah { lv, judul: ["Data memadai", "Data cukup, masih sedikit", "Data belum cukup"][lv as usize].into(), ..Default::default() };
    s1.isi.push(format!("Di dalam irisan setebal {} m ada {n} komposit dari {nh} lubang bor. Paling sedikit 30 komposit dari 5 lubang; lebih baik di atas 80.", id(a.tebal, 0)));
    if let Some((t, n, nh)) = u.tebal {
        s1.saran.push((Saran::Tebal(t), format!("Pertebal irisan ke {} m ({n} komposit, {nh} lubang)", id(t, 0))));
    }
    if let Some((p, n, nh)) = u.pos {
        s1.saran.push((Saran::Pos(p), format!("Geser ke posisi terpadat {} m ({n} komposit, {nh} lubang)", id(p, 1))));
    }
    if !ada_domain {
        s1.isi.push("Sampel di dalam dan di luar vein masih tercampur. Bila kadarnya sangat acak, pilih satu domain.".into());
    }
    let Some(i) = &a.isi else { return vec![s1] };
    let st = &i.st;
    let mut s2 = Langkah::default();
    if let Some(tc) = a.tc {
        let cv = i.stat().cv;
        s2.lv = (cv > 2.5) as u8;
        s2.judul = format!("Top-cut {} aktif", js::angka(tc));
        s2.isi.push(format!("{} komposit dipotong. Keragaman (CV) turun dari {} menjadi {}.", a.c.iter().filter(|c| c.v > tc).count(), id(st.cv, 2), id(cv, 2)));
        if cv > 2.5 {
            s2.isi.push("CV masih tinggi, mungkin sampel di dalam dan di luar vein tercampur. Pilih satu domain.".into());
        }
        s2.saran.push((Saran::TanpaTopcut, "Hapus top-cut".into()));
    } else {
        let u = usul_topcut(a);
        s2.lv = if u.is_none() { 0 } else if st.cv > 2.5 { 2 } else { 1 };
        s2.judul = if u.is_none() { "Sebaran kadar wajar" } else { "Ada nilai sangat tinggi" }.into();
        s2.isi.push(format!("Rata-rata {}, tertinggi {}, keragaman (CV) {}. CV di bawah 1,5 tergolong wajar.", id(st.mean, 3), id(st.kuantil[9], 3), id(st.cv, 2)));
        if let Some(u) = u {
            s2.isi.push(format!("Nilai di atas {} (persentil {}) sebaiknya dipotong. Logam yang hilang {}%{}.", id(u.tc, 2), id(u.q * 100.0, 1), id(u.hilang, 1), if u.hilang > 10.0 { ", cukup besar, jadi periksa dulu apakah domainnya tercampur" } else { "" }));
            s2.saran.push((Saran::Topcut(u.tc), format!("Terapkan top-cut {}", js::angka(u.tc).replace('.', ","))));
        }
    }
    let q = cocok(&i.e, &i.p, i.sill).filter(|c| c.ok).map(|c| c.rapi());
    let (m, p) = (&i.m, &i.p);
    let major = &i.e.d[i.arah_major()];
    let rm = m.terjauh(&m.a);
    let batas = ujung(rm, p.b, major, p.min_pasang).0;
    let mut s3 = Langkah { lv: 2, judul: "Pola belum terbaca".into(), ..Default::default() };
    match q {
        None => s3.isi.push("Belum ada pola yang bisa dihitung dari data ini. Selesaikan langkah 1 dulu.".into()),
        Some(q) => {
            s3.lv = if q >= 65 { 0 } else if q >= 40 { 1 } else { 2 };
            s3.judul = format!("Pola {} (skor {q}/100)", ["rapi", "cukup", "berantakan"][s3.lv as usize]);
            if p.trans == Trans::Raw && st.cv > 1.0 {
                s3.isi.push("Nilai asli membuat variogram emas berisik.".into());
                s3.saran.push((Saran::NormalScore, "Pakai Normal score".into()));
            }
            if i.spasi.is_finite() && p.lag < 0.4 * i.spasi {
                let l = bulat(i.spasi * 0.75 * 2.0) / 2.0;
                s3.isi.push(format!("Lag {} m jauh lebih kecil dari spasi bor sekitar {} m.", id(p.lag, 1), id(i.spasi, 0)));
                s3.saran.push((Saran::Lag(l), format!("Ubah lag ke {} m", id(l, 1))));
            }
            let nv = sah(major, p.min_pasang);
            if nv < 4 {
                s3.isi.push(format!("Hanya {nv} titik yang sah di arah utama."));
                s3.saran.push((Saran::Sudut45, "Lebarkan toleransi sudut ke 45°".into()));
            }
            if batas == 1 {
                let l = (bulat(p.lag * 0.6 * 2.0) / 2.0).max(0.5);
                s3.isi.push("Kurva sudah mendatar di titik pertama; range sebenarnya lebih pendek dari lag.".into());
                s3.saran.push((Saran::Lag(l), format!("Perkecil lag ke {} m", id(l, 1))));
            } else if batas == 2 {
                let n = (p.nl + 6).min(30);
                s3.isi.push("Kurva belum mendatar sampai titik terakhir.".into());
                s3.saran.push((Saran::JumlahLag(n), format!("Tambah jumlah lag ke {n}")));
            }
            if s3.isi.is_empty() {
                s3.isi.push("Titik variogram mengikuti model dengan baik.".into());
            }
        }
    }
    s3.saran.push((Saran::CariTerbaik, "Cari pengaturan terbaik".into()));
    let (nug, ax) = (m.c0 / m.sill(), sumbu(&a.r, m.pitch));
    let mut lv = if nug > 0.6 { 2 } else { (nug > 0.35) as u8 };
    let mut isi = vec![
        format!("Kadar paling menerus ke arah {}°, menunjam {}°. Range {} m di arah itu dan {} m di arah tegak lurusnya.", id(ax.major[0], 0), id(ax.major[1], 0), id(rm, 0), id(m.terjauh(&m.b), 0)),
        format!("Nugget {}%: {}.", id(100.0 * nug, 0), ["kadar menerus antar sampel", "keacakan sedang, wajar untuk emas", "kadar sulit ditebak dari bor tetangga, estimasi akan sangat merata"][lv as usize]),
    ];
    if i.spasi.is_finite() {
        let sp = id(i.spasi, 0);
        isi.push(if rm < i.spasi {
            lv = 2;
            format!("Range lebih pendek dari spasi bor {sp} m, jadi bor tetangga tidak saling mendukung. Rapatkan bor, atau periksa arah sayatan.")
        } else if rm < 1.5 * i.spasi {
            lv = lv.max(1);
            format!("Range hanya sedikit lebih panjang dari spasi bor {sp} m.")
        } else {
            format!("Range jauh lebih panjang dari spasi bor {sp} m, jadi bor tetangga saling mendukung.")
        });
    }
    if s3.lv == 2 {
        lv = 2;
        isi.insert(0, "Pola di langkah 3 masih berantakan, jadi angka ini belum bisa dipercaya.".into());
    } else if batas > 0 {
        lv = lv.max(1);
        isi.insert(0, "Range belum pasti; anggap sebagai perkiraan.".into());
    }
    let s4 = Langkah { lv, judul: ["Hasil dapat dipakai", "Dapat dipakai dengan catatan", "Belum dapat dipercaya"][lv as usize].into(), isi, saran: vec![] };
    vec![s1, s2, s3, s4]
}

impl Analisis {
    /// Model untuk kriging; sill relatif = 1 (`okModel`).
    pub fn elips(&self) -> Option<Elips> {
        let m = &self.isi.as_ref()?.m;
        let (n, sill) = (m.ns(), m.sill());
        if sill <= 0.0 || sill.is_nan() {
            return None;
        }
        let b = m.b[..n].to_vec();
        let bm = b.iter().copied().fold(f64::MIN, f64::max);
        let minor = m.minor.filter(|v| *v > 0.0);
        let cn = match minor {
            None if m.d_diisi => b.iter().zip(m.d).map(|(b, d)| if d.is_finite() && d > 0.0 { d.min(*b) } else { *b }.max(0.01)).collect(),
            _ => b.iter().map(|b| (b * minor.map_or(1.0, |v| v / bm)).max(0.01)).collect(),
        };
        let v = [satuan(arah(&self.r, m.pitch)), satuan(arah(&self.r, m.pitch + 90.0)), satuan(self.r.n)];
        Some(Elips::baru(v, m.c0 / sill, m.c[..n].iter().map(|c| c / sill).collect(), m.a[..n].to_vec(), b, cn))
    }
    pub fn simpan(&self, pos: f64) -> Option<Tersimpan> {
        let i = self.isi.as_ref()?;
        let (m, st) = (&i.m, i.stat());
        Some(Tersimpan {
            label: self.label.clone(), el: self.el.clone(), trans: i.p.trans, n: i.st.n, mean: st.mean, cv: st.cv, tc: self.tc, nugget: 100.0 * m.c0 / m.sill(), sill: m.sill(), pitch: m.pitch,
            r: [m.terjauh(&m.a), m.terjauh(&m.b), m.terjauh(&m.d)], sumbu: sumbu(&self.r, m.pitch), v: [arah(&self.r, m.pitch), arah(&self.r, m.pitch + 90.0), self.r.n],
            rapi: cocok(&i.e, &i.p, i.sill).map_or(0, |c| c.rapi()), bidang: self.bidang, pos, tebal: self.tebal,
        })
    }
    /// `gsParamText`
    pub fn teks(&self) -> String {
        let Some(i) = &self.isi else { return String::new() };
        let (m, p, st, n) = (&i.m, &i.p, i.stat(), i.m.ns());
        let f = |v: f64| fx(v, 3);
        let a = js::angka;
        let (sill, ax) = (m.sill(), sumbu(&self.r, m.pitch));
        let nug = if sill > 0.0 { m.c0 / sill } else { f64::NAN };
        let (rm, rs, rn) = (m.terjauh(&m.a), m.terjauh(&m.b), m.minor.filter(|v| *v != 0.0));
        let mut o = vec!["=== PARAMETER ESTIMASI ORDINARY KRIGING (dari sayatan) ===".to_string(), format!("Sayatan    : {} | slab +/-{} m", self.label, a(self.tebal / 2.0))];
        if !self.r.datar {
            o.push(format!("Bidang     : strike {} / dip {} ke {}", a(norm_az(self.bidang.dip_az - 90.0)), a(self.bidang.dip), a(norm_az(self.bidang.dip_az))));
        }
        o.push(format!("Unsur      : {} | komposit {} | n = {} dari {} hole", self.el, if self.l > 0.0 { format!("{} m", a(self.l)) } else { "raw".into() }, i.st.n, self.nh));
        o.push(format!("Top-cut    : {} | mean {} | declustered {} | CV {}", self.tc.map_or("tidak ada".into(), a), f(st.mean), f(i.dec), fx(st.cv, 2)));
        o.push(String::new());
        o.push(format!("--- MODEL VARIOGRAM ({}, sill eksperimen = {}) ---", p.trans.kode(), f(i.sill)));
        o.push(format!("Nugget C0  : {}  ({}% dari sill)", f(m.c0), fx(100.0 * nug, 1)));
        let j = i.arah_major();
        for q in 0..n {
            o.push(format!("Struktur {} : sferis C{} = {}", q + 1, q + 1, f(m.c[q])));
            o.push(format!("   range major    {} m{}", fx(m.a[q], 1), catatan(m.a[q], p.b, &i.e.d[j], p.min_pasang)));
            o.push(format!("   range semi     {} m{}", fx(m.b[q], 1), catatan(m.b[q], p.b, &i.e.d[(j + 18) % 36], p.min_pasang)));
            o.push(format!("   range downhole {} m{}", fx(m.d[q], 1), catatan(m.d[q], p.bd, &i.e.bor, p.min_pasang)));
        }
        o.push(format!("Sill total : {}", f(sill)));
        if p.trans != Trans::Raw {
            let v = st.varian;
            o.push(format!("Skala raw  : (proporsi x variance raw top-cut {})", f(v)));
            o.push(format!("             C0 = {} | C1 = {}{}", f(nug * v), f(m.c[0] / sill * v), if n > 1 { format!(" | C2 = {}", f(m.c[1] / sill * v)) } else { String::new() }));
            o.push("             catatan: rasio nugget normal score/log cenderung lebih kecil dari raw; ranges dapat dipakai.".into());
        }
        let ap = |v: [f64; 2]| format!("{} / {}", a(v[0]), a(v[1]));
        o.push(String::new());
        o.push("--- ORIENTASI ELIPSOID (azimuth / plunge ke bawah) ---".into());
        o.push(format!("Major      : {}   (pitch {} dari strike pada bidang)", ap(ax.major), a(m.pitch)));
        o.push(format!("Semi-major : {}", ap(ax.semi)));
        o.push(format!("Minor      : {}   (normal bidang sayatan)", ap(ax.minor)));
        o.push(format!("Rotasi semi-major di sekitar major: {} deg (bearing/plunge/dip gaya Surpac: {} / {}; cek konvensi tanda di software)", a(ax.putar), ap(ax.major), a(ax.putar)));
        o.push(format!("Range      : major {} m | semi {} m | minor {}", fx(rm, 1), fx(rs, 1), rn.map_or("? (isi dari sayatan ortogonal)".into(), |r| format!("{} m", fx(r, 1)))));
        o.push(format!("Anisotropi : major/semi = {}{}", fx(rm / rs, 2), rn.map_or(String::new(), |r| format!(" | major/minor = {}", fx(rm / r, 2)))));
        o.push(String::new());
        o.push("--- SARAN NEIGHBOURHOOD (rule of thumb, validasi dengan KNA) ---".into());
        let sc = |k: f64| format!("{} x {} x {} m", fx(rm * k, 0), fx(rs * k, 0), rn.map_or("?".into(), |r| fx(r * k, 0)));
        o.push(format!("Pass 1     : {} | min 6, max 16 sampel, maks 4 per hole", sc(1.0)));
        o.push(format!("Pass 2     : {} | min 4, max 16 sampel, maks 4 per hole", sc(1.5)));
        o.push(format!("Pass 3     : {} | min 2, max 12 sampel (blok inferred)", sc(2.5)));
        if i.spasi.is_finite() {
            o.push(format!("Ukuran blok: ~{} - {} m di bidang (1/3 - 1/2 spasi bor ~{} m); tinggi = tinggi bench. Diskretisasi 4x4x2.", fx(i.spasi / 3.0, 1), fx(i.spasi / 2.0, 1), fx(i.spasi, 1)));
        }
        o.push(if nug < 0.25 { "Nugget rendah (<25%): struktur spasial baik, OK akan responsif terhadap data terdekat." } else if nug < 0.5 { "Nugget sedang (25-50%): gunakan cukup banyak sampel (12-24) untuk menstabilkan estimasi." } else { "Nugget tinggi (>50%): OK akan sangat smoothing; pertimbangkan max sampel lebih besar, cek top-cut & domain." }.into());
        if m.minor.is_none() {
            o.push("Range minor belum ada: simpan sayatan ini, lalu buat sayatan ortogonal (strike/dip berbeda) dan bandingkan di tab Perbandingan.".into());
        }
        o.join("\n")
    }
    pub fn csv_komposit(&self, b: &Bor) -> String {
        let mut o = vec![format!("HOLE_ID,FROM,TO,LENGTH,EAST,NORTH,RL,S_ALONG_STRIKE,T_DOWNDIP,{}{}", self.el, if self.tc.is_some() { format!(",{}_TC", self.el) } else { String::new() })];
        for c in &self.c {
            let tc = self.tc.map_or(String::new(), |t| format!(",{}", js::angka(c.v.min(t))));
            o.push(format!("{},{},{},{},{},{},{},{},{},{}{tc}", b.lubang[c.lubang].id, js::angka(c.dari), js::angka(c.ke), fx(c.panjang, 3), fx(c.p[0] + b.offset[0], 2), fx(c.p[1] + b.offset[1], 2), fx(c.p[2], 2), fx(c.s, 2), fx(c.w, 2), js::angka(c.v)));
        }
        o.join("\n")
    }
    pub fn csv_variogram(&self) -> String {
        let mut o = vec!["ARAH,PITCH,AZIMUTH,PLUNGE,LAG_H,GAMMA,PAIRS".to_string()];
        let Some(i) = &self.isi else { return o.remove(0) };
        let mut tambah = |n: &str, e: &[Lag]| o.extend(e.iter().map(|e| format!("{n},{},{},{}", fx(e.h, 3), fx(e.g, 6), js::angka(e.n))));
        for (j, d) in i.e.d.iter().enumerate() {
            let p = az_plunge(arah(&self.r, j as f64 * 5.0));
            tambah(&format!("DIR,{},{},{}", j * 5, js::angka(p[0]), js::angka(p[1])), d);
        }
        tambah("OMNI,,,", &i.e.omni);
        tambah("DOWNHOLE,,,", &i.e.bor);
        o.join("\n")
    }
}
/// `gsCsvCmp`
pub fn csv_sayatan(l: &[Tersimpan]) -> String {
    let mut o = vec!["NO,SAYATAN,UNSUR,TRANSFORM,N,MEAN,CV,TOPCUT,NUGGET_PCT,SILL,PITCH,RANGE_MAJOR,RANGE_SEMI,RANGE_DH,MAJOR_AZ_PL,SEMI_AZ_PL,NORMAL_AZ_PL".to_string()];
    let ap = |v: [f64; 2]| format!("{}/{}", js::angka(v[0]), js::angka(v[1]));
    for (i, r) in l.iter().enumerate() {
        o.push([(i + 1).to_string(), r.label.clone(), r.el.clone(), r.trans.kode().into(), r.n.to_string(), fx(r.mean, 3), fx(r.cv, 3), r.tc.map_or(String::new(), js::angka), fx(r.nugget, 1), fx(r.sill, 4), js::angka(r.pitch), fx(r.r[0], 1), fx(r.r[1], 1), fx(r.r[2], 1), ap(r.sumbu.major), ap(r.sumbu.semi), ap(r.sumbu.minor)].join(","));
    }
    o.join("\n")
}
