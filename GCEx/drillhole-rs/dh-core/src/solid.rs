//! Solid vein HW/FW satu domain: port `imPts`, `imBuild`, `wfInside`, `topoZ`, dan ekspornya dari versi HTML.
//! Permukaan HW dan FW dimodelkan terpisah dengan thin-plate spline di bidang vein, lalu ditutup menjadi satu mesh.
use crate::bor::Bor;
use crate::domain::{Domain, Gm, eigen, interval, sebaran};
use crate::jejak::P3;
use crate::js;
use crate::mesh::Mesh;
use crate::sayatan::kali;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// Elevasi topografi aktif: interpolasi linear di segitiganya (`TINZ`); di luar itu rata-rata titik sekitar (`topoZ` lama). Koordinat lokal.
pub struct Topo {
    p: Vec<P3>,
    sel: HashMap<(i64, i64), Vec<u32>>,
    v: Vec<P3>,
    t: Vec<[u32; 3]>,
    cs: f64,
    sel_t: HashMap<(i64, i64), Vec<u32>>,
}
impl Topo {
    /// Titik lepas tanpa segitiga: hanya rata-rata titik sekitar. Koordinat lokal.
    pub fn titik(p: Vec<P3>) -> Topo {
        let mut sel: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, q) in p.iter().enumerate() {
            sel.entry(kisi(q[0], q[1], 10.0)).or_default().push(i as u32);
        }
        Topo { p, sel, v: vec![], t: vec![], cs: 1.0, sel_t: Default::default() }
    }
    /// Topografi aktif dari data proyek; `None` bila belum ada.
    pub fn dari(d: &Value, off: [f64; 2]) -> Option<Topo> {
        let mut g = crate::spasial::dari_json(&d["topoData"]);
        g.iter_mut().flatten().for_each(|p| (0..2).for_each(|i| p[i] -= off[i]));
        let p: Vec<P3> = g.iter().flatten().filter(|p| p.iter().all(|v| v.is_finite())).copied().collect();
        let mut sel: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, q) in p.iter().enumerate() {
            sel.entry(kisi(q[0], q[1], 10.0)).or_default().push(i as u32);
        }
        let (v, t) = match crate::spasial::segitiga_asli(&g) {
            Some((x, y, z, t)) => ((0..x.len()).map(|i| [x[i], y[i], z[i]]).collect(), t.as_chunks().0.to_vec()),
            None => segitiga(&p),
        };
        let r = |i: usize| v.iter().fold([1e18, -1e18], |r, q: &P3| luaskan(r, q[i]));
        let (x, y) = (r(0), r(1));
        let cs = (((x[1] - x[0]) * (y[1] - y[0])).max(1.0) / t.len().max(1) as f64).sqrt().max(0.5) * 1.5;
        let mut sel_t: HashMap<_, Vec<u32>> = HashMap::new();
        for (k, s) in t.iter().enumerate() {
            let q = s.map(|i| v[i as usize]);
            let r = |i: usize| q.iter().fold([1e18, -1e18], |r, q| luaskan(r, q[i]));
            let (x, y) = (r(0), r(1));
            let ((a, c), (b, d)) = (kisi(x[0], y[0], cs), kisi(x[1], y[1], cs));
            for i in a..=b {
                for j in c..=d {
                    sel_t.entry((i, j)).or_default().push(k as u32);
                }
            }
        }
        (!p.is_empty()).then_some(Topo { p, sel, v, t, cs, sel_t })
    }
    pub fn z(&self, x: f64, y: f64) -> Option<f64> {
        self.di_segitiga(x, y).or_else(|| self.sekitar(x, y))
    }
    /// Hanya di dalam cakupan segitiganya.
    pub fn di_segitiga(&self, x: f64, y: f64) -> Option<f64> { self.sel_t.get(&kisi(x, y, self.cs)).into_iter().flatten().find_map(|&k| {
            let [a, b, c] = self.t[k as usize].map(|i| self.v[i as usize]);
            let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            let wa = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / den;
            let wb = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / den;
            let wc = 1.0 - wa - wb;
            (den.abs() >= 1e-12 && [wa, wb, wc].iter().all(|w| *w >= -1e-9)).then(|| wa * a[2] + wb * b[2] + wc * c[2])
        })
    }
    /// Rata-rata berbobot 1/jarak² dari titik dalam 10, 20, lalu 30 m.
    fn sekitar(&self, x: f64, y: f64) -> Option<f64> {
        let (cx, cy) = kisi(x, y, 10.0);
        for r in 1..=3 {
            let (mut w, mut z, mut n) = (0.0, 0.0, 0);
            for i in cx - r..=cx + r {
                for j in cy - r..=cy + r {
                    for &q in self.sel.get(&(i, j)).into_iter().flatten() {
                        let q = self.p[q as usize];
                        let d = (q[0] - x).powi(2) + (q[1] - y).powi(2);
                        if d > (r * r * 100) as f64 {
                            continue;
                        }
                        if d < 1e-4 {
                            return Some(q[2]);
                        }
                        (w, z, n) = (w + 1.0 / d, z + q[2] / d, n + 1);
                    }
                }
            }
            if n >= 3 {
                return Some(z / w);
            }
        }
        None
    }
}
/// Triangulasi titik; titik berimpit (1 mm) dirata-rata, segitiga bersisi lebih dari 8 kali median dibuang.
fn segitiga(p: &[P3]) -> (Vec<P3>, Vec<[u32; 3]>) {
    let mut m: indexmap::IndexMap<[i64; 2], (P3, f64)> = Default::default();
    for q in p {
        let e = m.entry([0, 1].map(|i| (q[i] * 1000.0 + 0.5).floor() as i64)).or_insert(([q[0], q[1], 0.0], 0.0));
        e.0[2] += q[2];
        e.1 += 1.0;
    }
    let v: Vec<P3> = m.values().map(|(q, n)| [q[0], q[1], q[2] / n]).collect();
    if v.len() < 3 {
        return (v, vec![]);
    }
    let o = v[0];
    let Some(d) = crate::tin::delaunay(&v.iter().flat_map(|q| [q[0] - o[0], q[1] - o[1]]).collect::<Vec<_>>()) else { return (v, vec![]) };
    let t: Vec<[u32; 3]> = d.triangles.as_chunks().0.to_vec();
    let sisi = |a: u32, b: u32| (v[a as usize][0] - v[b as usize][0]).hypot(v[a as usize][1] - v[b as usize][1]);
    let l: Vec<f64> = t.iter().map(|t| sisi(t[0], t[1]).max(sisi(t[1], t[2])).max(sisi(t[2], t[0]))).collect();
    let mut u = l.clone();
    u.sort_by(f64::total_cmp);
    let maks = u.get(u.len() / 2).map_or(0.0, |m| m * 8.0);
    let t = t.into_iter().zip(l).filter(|x| x.1 <= maks).map(|x| x.0).collect();
    (v, t)
}
fn kisi(x: f64, y: f64, s: f64) -> (i64, i64) {
    ((x / s).floor() as i64, (y / s).floor() as i64)
}

/// `wfInside`: titik di dalam mesh dengan sinar tegak ke atas. Koordinat titik lokal.
pub struct Dalam {
    v: Vec<P3>,
    t: Vec<[u32; 3]>,
    x0: f64,
    y0: f64,
    cs: f64,
    n: [usize; 2],
    sel: Vec<Vec<u32>>,
    /// sisi yang tidak dipakai tepat dua segitiga, dan jumlah sisi
    pub terbuka: usize,
    pub sisi: usize,
}
impl Dalam {
    pub fn baru(m: &Mesh, off: [f64; 2]) -> Dalam {
        let v: Vec<P3> = m.v.iter().map(|p| [p[0] - off[0], p[1] - off[1], p[2]]).collect();
        let r = |i: usize| (v.iter().map(|p| p[i]).fold(1e18, f64::min), v.iter().map(|p| p[i]).fold(-1e18, f64::max));
        let ((x0, x1), (y0, y1)) = (r(0), r(1));
        let mut cs = ((x1 - x0) * (y1 - y0) / (m.t.len() as f64 / 3.0).max(1.0)).sqrt().max(0.5);
        let jml = |cs: f64| [((x1 - x0) / cs).ceil().max(1.0) as usize, ((y1 - y0) / cs).ceil().max(1.0) as usize];
        while (jml(cs)[0] * jml(cs)[1]) as f64 > 2e6 {
            cs *= 1.5;
        }
        let n = jml(cs);
        let mut sel = vec![vec![]; n[0] * n[1]];
        let mut e: HashMap<(u32, u32), u32> = HashMap::new();
        for (k, t) in m.t.iter().enumerate() {
            let p = t.map(|i| v[i as usize]);
            let b = |i: usize, o: f64, n: usize| {
                let (lo, hi) = (p[0][i].min(p[1][i]).min(p[2][i]), p[0][i].max(p[1][i]).max(p[2][i]));
                (((lo - o) / cs).floor().max(0.0) as usize, (((hi - o) / cs).floor() as usize).min(n - 1))
            };
            let ((a, z), (c, d)) = (b(0, x0, n[0]), b(1, y0, n[1]));
            for y in c..=d {
                for x in a..=z {
                    sel[y * n[0] + x].push(k as u32);
                }
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *e.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        Dalam { t: m.t.clone(), v, x0, y0, cs, n, sel, terbuka: e.values().filter(|n| **n != 2).count(), sisi: e.len() }
    }
    pub fn di(&self, p: P3) -> bool {
        let (px, py) = (p[0] + 1.37e-6, p[1] + 2.71e-6);
        let (x, y) = (((px - self.x0) / self.cs).floor(), ((py - self.y0) / self.cs).floor());
        if x < 0.0 || y < 0.0 || x as usize >= self.n[0] || y as usize >= self.n[1] {
            return false;
        }
        self.sel[y as usize * self.n[0] + x as usize].iter().filter(|&&k| {
            let [a, b, c] = self.t[k as usize].map(|i| self.v[i as usize]);
            let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if den.abs() < 1e-12 {
                return false;
            }
            let l1 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) / den;
            let l2 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) / den;
            let l3 = 1.0 - l1 - l2;
            l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0 && l1 * a[2] + l2 * b[2] + l3 * c[2] > p[2]
        }).count() % 2 == 1
    }
}
/// Volume bertanda dari segitiga yang menghadap ke luar.
pub fn volume(m: &Mesh) -> f64 {
    let Some(c) = m.v.first() else { return 0.0 };
    m.t.iter().map(|t| {
        let [a, b, d] = t.map(|i| [0, 1, 2].map(|k| m.v[i as usize][k] - c[k]));
        (a[0] * (b[1] * d[2] - b[2] * d[1]) - a[1] * (b[0] * d[2] - b[2] * d[0]) + a[2] * (b[0] * d[1] - b[1] * d[0])) / 6.0
    }).sum()
}

/// `imPar` dalam bentuk angka.
struct Par {
    min_t: f64,
    pin: f64,
    aoi: f64,
    res: f64,
    smo: usize,
    rob: bool,
    kontak: bool,
    string: bool,
    topo: bool,
    arah: Option<[f64; 2]>,
    a: [f64; 2],
    pitch: f64,
    pin_e: bool,
    pin_r: f64,
    sambung: Option<f64>,
    t_cap: Option<f64>,
    adp: Option<f64>,
}
impl Par {
    fn dari(p: &Map<String, Value>) -> Par {
        let v = Value::Object(p.clone());
        let f = |k: &str, d: f64| match &v[k] {
            Value::Null => d,
            x => x.as_f64().or_else(|| x.as_str().map(js::number)).filter(|v| v.is_finite()).unwrap_or(0.0),
        };
        let nol = |x: f64, d: f64| if x == 0.0 { d } else { x };
        Par {
            min_t: f("minT", 1.0).max(0.0),
            pin: f("pinD", 15.0).max(0.0),
            aoi: f("aoi", 15.0).max(0.0),
            res: nol(f("res", 2.0), 2.0).max(0.5),
            smo: f("smo", 1.0).clamp(0.0, 3.0) as usize,
            rob: v["rob"] != false,
            kontak: v["src"] != "str",
            string: v["src"] != "con",
            topo: v["top"] == "topo",
            arah: (v["ori"] == "man").then(|| [f("dip", 60.0), f("ddir", 0.0)]),
            a: [nol(f("aS", 50.0), 1.0).max(0.1), nol(f("aD", 50.0), 1.0).max(0.1)],
            pitch: f("pitch", 0.0).to_radians(),
            pin_e: v["pinE"] != false,
            pin_r: f("pinR", 0.0),
            sambung: (v["join"] != false).then(|| f("joinD", 30.0).max(0.0)),
            t_cap: v["tCap"].as_f64(),
            adp: (v["adp"] == true).then(|| nol(f("adpK", 4.0), 4.0).max(1.0)),
        }
    }
    /// `imAniso`
    fn putar(&self, s: f64, d: f64) -> [f64; 2] {
        putar(self.a, self.pitch, s, d)
    }
}
fn putar([a, b]: [f64; 2], pitch: f64, s: f64, d: f64) -> [f64; 2] {
    if (a - b).abs() < 1e-9 {
        return [s, d];
    }
    let (g, c, n) = ((a * b).sqrt(), pitch.cos(), pitch.sin());
    [(c * s + n * d) * g / a, (-n * s + c * d) * g / b]
}

/// Titik masukan: 0 = string, 1 = kontak bor, 2 = titik sambung ke induk.
type Titik = (P3, u8);
/// `imDespike`: buang titik bersudut lancip (garis maju-mundur).
fn halus(p: &[P3]) -> Vec<P3> {
    p.iter().enumerate().filter(|(i, v)| {
        if *i == 0 || *i == p.len() - 1 {
            return true;
        }
        let e = |q: P3| [0, 1, 2].map(|k| q[k] - v[k]);
        let (u, w) = (e(p[i - 1]), e(p[i + 1]));
        let l = kali(u, u).sqrt() * kali(w, w).sqrt();
        !(kali(u, u).sqrt() > 1e-6 && kali(w, w).sqrt() > 1e-6 && kali(u, w) / l > 0.5)
    }).map(|x| *x.1).collect()
}
struct Masukan {
    h: Vec<Titik>,
    w: Vec<Titik>,
    kontak: usize,
    sambung: usize,
}
fn masukan(b: &Bor, gm: &Gm, d: &Domain, p: &Par) -> Masukan {
    let (mut h, mut w): (Vec<Titik>, Vec<Titik>) = (vec![], vec![]);
    for s in gm.untai.iter().filter(|s| p.string && s.dom == d.id && s.tampak && !s.titik.is_empty()) {
        let l = if s.hw { &mut h } else { &mut w };
        let q = if p.rob { halus(&s.titik) } else { s.titik.clone() };
        l.push((q[0], 0));
        for g in q.windows(2) {
            let e = [0, 1, 2].map(|i| g[1][i] - g[0][i]);
            let n = (kali(e, e).sqrt() / p.res).ceil().max(1.0) as usize;
            l.extend((1..=n).map(|j| ([0, 1, 2].map(|i| g[0][i] + e[i] * j as f64 / n as f64), 0)));
        }
    }
    let k = if p.kontak { gm.kontak(b, &d.id) } else { vec![] };
    h.extend(k.iter().map(|k| (k.hw, 1)));
    w.extend(k.iter().map(|k| (k.fw, 1)));
    let mut sambung = 0;
    if let (Some(maks), Some(induk), false) = (p.sambung, gm.induk(d), h.is_empty()) {
        // kontak induk di lubang yang tidak menembus cabang, terdekat dulu, paling banyak sejumlah kontak cabang
        let mut c: Vec<(f64, P3)> = gm.kontak(b, &induk.id).iter().filter(|k| !gm.flag.get(&b.lubang[k.lubang].id).into_iter().flatten().any(|f| f.2 == d.id)).filter_map(|k| {
            let m = [0, 1, 2].map(|i| (k.hw[i] + k.fw[i]) / 2.0);
            let j = h.iter().chain(&w).map(|q| (0..3).map(|i| (q.0[i] - m[i]).powi(2)).sum::<f64>()).fold(1e18, f64::min).sqrt();
            (j <= maks).then_some((j, m))
        }).collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, m) in c.into_iter().take(k.len().max(3)) {
            h.push((m, 2));
            w.push((m, 2));
            sambung += 1;
        }
    }
    Masukan { h, w, kontak: k.len(), sambung }
}

/// Kerangka vein: `u` strike, `v` naik searah dip, `n` ke arah hanging wall.
#[derive(Debug, Clone, Copy)]
pub struct Kerangka {
    pub c: P3,
    pub u: P3,
    pub v: P3,
    pub n: P3,
}
impl Kerangka {
    /// `imFrame`
    fn baru(h: &[Titik], w: &[Titik], arah: Option<[f64; 2]>) -> Kerangka {
        let n = (h.len() + w.len()) as f64;
        let (c, m) = sebaran(h.iter().chain(w).map(|q| (q.0, 1.0)));
        let (nilai, vek) = eigen(m);
        let rata = |v: P3, l: &[Titik]| l.iter().map(|q| kali(v, [0, 1, 2].map(|i| q.0[i] - c[i]))).sum::<f64>() / l.len() as f64;
        let balik = |v: P3, on: bool| if on { v } else { v.map(|x| -x) };
        let (mut baik, mut nr) = (-1.0, vek[0]);
        for k in 0..3 {
            let s = rata(vek[k], h) - rata(vek[k], w);
            let q = s.abs() / (nilai[k] / n).max(1e-6).sqrt();
            if q > baik {
                (baik, nr) = (q, balik(vek[k], s >= 0.0));
            }
        }
        if let Some([dip, az]) = arah {
            let (d, a) = (dip.clamp(0.5, 90.0).to_radians(), az.to_radians());
            let m = [d.sin() * a.sin(), d.sin() * a.cos(), d.cos()];
            nr = balik(m, rata(m, h) - rata(m, w) >= 0.0);
        }
        let l = kali(nr, nr).sqrt();
        let nr = nr.map(|x| x / l);
        let l = nr[0].hypot(nr[1]);
        let u = if l < 1e-6 { [1.0, 0.0, 0.0] } else { [-nr[1] / l, nr[0] / l, 0.0] };
        let v = [nr[1] * u[2] - nr[2] * u[1], nr[2] * u[0] - nr[0] * u[2], nr[0] * u[1] - nr[1] * u[0]];
        if v[2] < 0.0 { Kerangka { c, n: nr, u: u.map(|x| -x), v: v.map(|x| -x) } } else { Kerangka { c, n: nr, u, v } }
    }
    pub fn lokal(&self, p: P3) -> P3 {
        let e = [0, 1, 2].map(|i| p[i] - self.c[i]);
        [kali(self.u, e), kali(self.v, e), kali(self.n, e)]
    }
    pub fn titik(&self, s: f64, d: f64, w: f64) -> P3 {
        [0, 1, 2].map(|i| self.c[i] + self.u[i] * s + self.v[i] * d + self.n[i] * w)
    }
    /// dip dan dip azimuth
    pub fn arah(&self) -> [f64; 2] {
        let a = self.n[0].atan2(self.n[1]).to_degrees() + if self.n[2] < 0.0 { 180.0 } else { 0.0 };
        [self.n[2].abs().min(1.0).acos().to_degrees(), (a + 360.0) % 360.0]
    }
}

/// Titik di bidang vein: strike, dip, jarak dari bidang, jenis.
type Lok = (P3, u8);
/// `imNearC`: titik string dalam jarak `rc` dari kontak bor dibuang.
fn dekat_kontak(q: Vec<Lok>, rc: f64) -> Vec<Lok> {
    let mut g: HashMap<_, Vec<P3>> = HashMap::new();
    q.iter().filter(|q| q.1 > 0).for_each(|q| g.entry(kisi(q.0[0], q.0[1], rc)).or_default().push(q.0));
    q.into_iter().filter(|q| {
        let (x, y) = kisi(q.0[0], q.0[1], rc);
        q.1 > 0 || !(-1..=1).any(|a| (-1..=1).any(|b| g.get(&(x + a, y + b)).is_some_and(|l| l.iter().any(|c| (c[0] - q.0[0]).hypot(c[1] - q.0[1]) < rc))))
    }).collect()
}
/// `imThin`: rata-rata per sel; kontak bor menang atas string di sel yang sama.
fn tipiskan(q: &[Lok], mut cs: f64) -> Vec<Lok> {
    let mut o = vec![];
    for _ in 0..30 {
        let mut m: indexmap::IndexMap<(i64, i64), [[f64; 4]; 2]> = Default::default();
        for (p, j) in q {
            let e = &mut m.entry(kisi(p[0], p[1], cs)).or_default()[(*j > 0) as usize];
            (0..3).for_each(|i| e[i] += p[i]);
            e[3] += 1.0;
        }
        o = m.values().map(|e| {
            let k = (e[1][3] > 0.0) as usize;
            ([0, 1, 2].map(|i| e[k][i] / e[k][3]), k as u8)
        }).collect();
        if o.len() <= 650 {
            break;
        }
        cs *= 1.35;
    }
    o
}
/// `imSolve`: eliminasi Gauss dengan pivot baris.
fn selesaikan(a: &mut [f64], b: &mut [f64], m: usize) -> Option<Vec<f64>> {
    for k in 0..m {
        let (mut p, mut mx) = (k, a[k * m + k].abs());
        for i in k + 1..m {
            if a[i * m + k].abs() > mx {
                (p, mx) = (i, a[i * m + k].abs());
            }
        }
        if mx < 1e-10 {
            return None;
        }
        if p != k {
            for j in k..m {
                a.swap(k * m + j, p * m + j);
            }
            b.swap(k, p);
        }
        let (atas, bawah) = a.split_at_mut((k + 1) * m);
        let rk = &atas[k * m + k..];
        for (i, r) in bawah.chunks_exact_mut(m).enumerate() {
            let f = r[k] / rk[0];
            if f != 0.0 {
                r[k..].iter_mut().zip(rk).for_each(|(x, y)| *x -= f * y);
                b[k + 1 + i] -= f * b[k];
            }
        }
    }
    let mut x = vec![0.0; m];
    for k in (0..m).rev() {
        let s: f64 = b[k] - (k + 1..m).map(|j| a[k * m + j] * x[j]).sum::<f64>();
        x[k] = s / a[k * m + k];
    }
    Some(x)
}
fn inti(r2: f64) -> f64 {
    if r2 > 0.0 { 0.5 * r2 * r2.ln() } else { 0.0 }
}
/// `imTpsR`: thin-plate spline teregularisasi di koordinat ternormalisasi; kontak bor 100 kali lebih ketat dari string.
#[derive(Debug)]
struct Tps {
    x: Vec<[f64; 2]>,
    w: Vec<f64>,
    c: [f64; 2],
    l: f64,
    miring: [bool; 2],
}
impl Tps {
    fn baru(p: &[Lok], smo: usize) -> Option<Tps> {
        let r = |i: usize| p.iter().fold((1e18, -1e18), |(a, b): (f64, f64), q| (a.min(q.0[i]), b.max(q.0[i])));
        let ((s0, s1), (d0, d1)) = (r(0), r(1));
        let (c, l) = ([(s0 + s1) / 2.0, (d0 + d1) / 2.0], (s1 - s0).max(d1 - d0).max(1.0));
        let x: Vec<[f64; 2]> = p.iter().map(|q| [(q.0[0] - c[0]) / l, (q.0[1] - c[1]) / l]).collect();
        let miring = [0, 1].map(|i| {
            let (a, b) = x.iter().fold((1e18, -1e18), |(a, b): (f64, f64), q| (a.min(q[i]), b.max(q[i])));
            b - a > 1e-3 * (b.abs() + a.abs() + 1e-9) && b - a > 1e-6
        });
        let n = p.len();
        let m = n + 1 + miring[0] as usize + miring[1] as usize;
        let (mut a, mut b) = (vec![0.0; m * m], vec![0.0; m]);
        let lam = [0.0, 3e-4, 2e-3, 1e-2][smo];
        for i in 0..n {
            b[i] = p[i].0[2];
            for j in i + 1..n {
                let k = inti((x[i][0] - x[j][0]).powi(2) + (x[i][1] - x[j][1]).powi(2));
                (a[i * m + j], a[j * m + i]) = (k, k);
            }
            a[i * m + i] = if p[i].1 > 0 { lam * 0.01 } else { lam };
            let suku = std::iter::once(1.0).chain((0..2).filter(|k| miring[*k]).map(|k| x[i][k]));
            for (k, v) in suku.enumerate() {
                (a[i * m + n + k], a[(n + k) * m + i]) = (v, v);
            }
        }
        Some(Tps { w: selesaikan(&mut a, &mut b, m)?, x, c, l, miring })
    }
    fn di(&self, s: f64, d: f64) -> f64 {
        let q = [(s - self.c[0]) / self.l, (d - self.c[1]) / self.l];
        let n = self.x.len();
        let mut o = self.w[n];
        let mut k = n + 1;
        for i in 0..2 {
            if self.miring[i] {
                o += self.w[k] * q[i];
                k += 1;
            }
        }
        o + self.x.iter().zip(&self.w).map(|(x, w)| w * inti((q[0] - x[0]).powi(2) + (q[1] - x[1]).powi(2))).sum::<f64>()
    }
}

/// `imHull`: selubung cembung di bidang (strike, dip).
fn selubung(q: &[Lok]) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = q.iter().map(|q| [q.0[0], q.0[1]]).collect();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    if p.len() < 3 {
        return p;
    }
    let sisi = |it: &mut dyn Iterator<Item = &[f64; 2]>| {
        let mut l: Vec<[f64; 2]> = vec![];
        for p in it {
            while let [.., o, a] = l[..] {
                if (a[0] - o[0]) * (p[1] - o[1]) - (a[1] - o[1]) * (p[0] - o[0]) > 0.0 {
                    break;
                }
                l.pop();
            }
            l.push(*p);
        }
        l.pop();
        l
    };
    [sisi(&mut p.iter()), sisi(&mut p.iter().rev())].concat()
}
fn luaskan(r: [f64; 2], d: f64) -> [f64; 2] {
    [r[0].min(d), r[1].max(d)]
}
/// `imHullD`: rentang dip selubung pada strike `s`.
fn rentang_di(h: &[[f64; 2]], s: f64) -> [f64; 2] {
    let (lo, hi) = h.iter().fold((1e18, -1e18), |(a, b): (f64, f64), p| (a.min(p[0]), b.max(p[0])));
    let s = s.min(hi).max(lo);
    let mut r = [1e18, -1e18];
    for (i, a) in h.iter().enumerate() {
        let b = h[(i + 1) % h.len()];
        if (a[0] - s).abs() < 1e-6 {
            r = luaskan(r, a[1]);
        }
        if (a[0] - s) * (b[0] - s) < 0.0 {
            r = luaskan(r, a[1] + (b[1] - a[1]) * (s - a[0]) / (b[0] - a[0]));
        }
    }
    if r[0] > r[1] { h.iter().fold(r, |r, p| luaskan(r, p[1])) } else { r }
}
/// `imHullW`: rentang dip dalam jendela strike `s` ± `r`.
fn rentang_jendela(h: &[[f64; 2]], s: f64, r: f64) -> [f64; 2] {
    let tepi = [rentang_di(h, s), rentang_di(h, s - r), rentang_di(h, s + r)];
    let isi = h.iter().filter(|p| p[0] >= s - r && p[0] <= s + r).map(|p| p[1]);
    tepi.into_iter().flatten().chain(isi).fold([1e18, -1e18], luaskan)
}
struct Kolom {
    s: f64,
    e: [f64; 2],
    da: f64,
    db: f64,
    topo: bool,
}
/// `imEnvSmooth`: tepi dihaluskan antar kolom tanpa menyempit ke dalam data.
fn haluskan_tepi(c: &mut [Kolom], r: usize) {
    if c.len() < 3 || r < 1 {
        return;
    }
    let (r, n) = (r as i64, c.len() as i64);
    let sg = r as f64 / 2.0;
    let w: Vec<f64> = (-r..=r).map(|k| (-((k * k) as f64) / (2.0 * sg * sg)).exp()).collect();
    let g = |f: fn(&Kolom) -> f64| -> Vec<f64> { (0..n).map(|i| (-r..=r).map(|k| w[(k + r) as usize] * f(&c[(i + k).clamp(0, n - 1) as usize])).sum::<f64>() / w.iter().sum::<f64>()).collect() };
    let (lo, hi) = (g(|c| c.da), g(|c| c.db));
    for (i, c) in c.iter_mut().enumerate() {
        c.da = c.da.min(lo[i]);
        if !c.topo {
            c.db = c.db.max(hi[i]);
        }
    }
}
/// `imAdpNodes`: simpul rapat di dekat data, sampai `k` kali lebih jarang bila jauh.
fn simpul(a0: f64, a1: f64, d: &[f64], h0: f64, k: f64) -> Vec<f64> {
    let dekat = |x: f64| {
        let i = d.partition_point(|v| *v < x);
        [i.wrapping_sub(1), i].iter().filter_map(|i| d.get(*i)).map(|v| (x - v).abs()).fold(1e9, f64::min)
    };
    let (mut o, mut x) = (vec![a0], a0);
    while x < a1 - 1e-9 && o.len() < 200_000 {
        let h = h0 * k.min(1.0 + dekat(x) / (3.0 * h0));
        x += h;
        if x > a1 - 0.3 * h {
            x = a1;
        }
        o.push(x);
    }
    if o[o.len() - 1] != a1 {
        o.push(a1);
    }
    while o.len() < 3 {
        o = o.windows(2).flat_map(|w| [w[0], (w[0] + w[1]) / 2.0]).chain([a1]).collect();
    }
    o
}
/// `imSmax`: maksimum lembut agar tebal tidak patah di tebal minimum.
fn maks_lembut(t: f64, mn: f64) -> f64 {
    let x = (t - mn) / 0.25;
    mn + if x > 30.0 { t - mn } else { 0.25 * x.exp().ln_1p() }
}

#[derive(Debug, Clone, Default)]
pub struct Ringkasan {
    pub volume: f64,
    pub luas: f64,
    /// tebal rata-rata, terkecil, terbesar di dalam data
    pub tebal: [f64; 3],
    pub titik: [usize; 2],
    pub kontak: usize,
    pub sambung: usize,
    /// selisih RMS dan terbesar model terhadap kontak bor
    pub rms: f64,
    pub emaks: f64,
    /// interval flag: jumlah, di dalam solid, di atas topografi; beserta panjangnya
    pub flag: [usize; 3],
    pub panjang: [f64; 3],
    /// bagian volume lebih dari 15 m dan 30 m dari kontak bor
    pub jauh: [f64; 2],
    pub dip: f64,
    pub ddir: f64,
    pub batas_tebal: Option<f64>,
    /// lubang tanpa vein yang menipiskan solid, dan radiusnya
    pub kosong: usize,
    pub radius: f64,
    pub terbuka: usize,
    pub res: f64,
    pub kelompok: usize,
}
#[derive(Debug, Clone)]
pub struct Solid {
    /// koordinat asli, segitiga menghadap ke luar
    pub m: Mesh,
    /// akhir segitiga permukaan HW dan FW; sisanya dinding ujung
    pub bagian: [usize; 2],
    pub r: Ringkasan,
    /// permukaan HW dan FW; tidak ada bila batasnya wireframe impor
    pub muka: Option<Arc<Muka>>,
}
/// Permukaan HW dan FW yang bisa dihitung di mana saja pada bidang vein.
#[derive(Debug)]
pub struct Muka {
    pub fr: Kerangka,
    h: Tps,
    w: Tps,
    a: [f64; 2],
    pitch: f64,
    pub res: f64,
}
impl Muka {
    /// Jarak bidang tengah vein dari bidang kerangka.
    pub fn tengah(&self, s: f64, d: f64) -> f64 {
        let [x, y] = putar(self.a, self.pitch, s, d);
        (self.h.di(x, y) + self.w.di(x, y)) / 2.0
    }
}
/// `frameMesh`: pusat dan sumbu utama titik-titik mesh, untuk solid dari wireframe impor.
pub fn kerangka_mesh(m: &Mesh, off: [f64; 2]) -> Kerangka {
    let (c, s) = sebaran(m.v.iter().map(|p| ([p[0] - off[0], p[1] - off[1], p[2]], 1.0)));
    let norm = |v: P3| { let l = kali(v, v).sqrt(); v.map(|x| x / if l == 0.0 { 1.0 } else { l }) };
    let daya = |v: P3| (0..40).fold(v, |v, _| norm(s.map(|b| kali(b, v))));
    let tegak = |v: P3, u: P3| { let k = kali(v, u); norm([0, 1, 2].map(|i| v[i] - u[i] * k)) };
    let u = daya([1.0, 0.3, 0.1]);
    let v = tegak(daya(tegak([0.2, 1.0, 0.4], u)), u);
    Kerangka { c, u, v, n: norm([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]) }
}

/// `imEmpty`: lubang tanpa vein yang menembus bidang tengah vein: letak dan radius penipisannya.
fn bor_kosong(b: &Bor, gm: &Gm, d: &Domain, p: &Par, fr: &Kerangka, tengah: &dyn Fn(f64, f64) -> f64, q: &[Lok]) -> (Vec<P3>, f64) {
    let keras: Vec<P3> = q.iter().filter(|q| q.1 == 1).map(|q| q.0).collect();
    if !p.pin_e || keras.is_empty() {
        return (vec![], 0.0);
    }
    let mg = (if p.aoi == 0.0 { 15.0 } else { p.aoi }).max(if p.pin == 0.0 { 15.0 } else { p.pin }) + 5.0;
    let r = |i: usize| q.iter().fold((1e18, -1e18), |(a, b): (f64, f64), q| (a.min(q.0[i]), b.max(q.0[i])));
    let k = [r(0), r(1)].map(|r| (r.0 - mg, r.1 + mg));
    let j2 = |a: &P3, s: f64, d: f64| (a[0] - s).powi(2) + (a[1] - d).powi(2);
    let mut rp = p.pin_r;
    if rp <= 0.0 {
        let mut nn: Vec<f64> = keras.iter().step_by((keras.len() / 300).max(1)).map(|a| keras.iter().map(|b| j2(b, a[0], a[1])).filter(|e| *e > 0.25).fold(1e18, f64::min)).filter(|m| *m < 1e18).map(f64::sqrt).collect();
        nn.sort_by(f64::total_cmp);
        rp = nn.get(nn.len() / 2).map_or(10.0, |v| v * 0.5).clamp(5.0, 30.0);
    }
    let grup = gm.grup(&d.id);
    let mut o = vec![];
    for l in b.lubang.iter().filter(|l| l.dasar > 0.0 && !gm.flag.get(&l.id).into_iter().flatten().any(|f| grup.contains(&f.2))) {
        let iv = interval(l);
        let st = (l.dasar / 200.0).clamp(0.5, 1.0);
        let mut lalu: Option<(f64, f64, P3)> = None;
        let mut m = 0.0;
        while m <= l.dasar + 1e-9 {
            let dalam = f64::min(m, l.dasar);
            m += st;
            let q = fr.lokal(l.titik(dalam));
            if (0..2).any(|i| q[i] < k[i].0 || q[i] > k[i].1) {
                lalu = None;
                continue;
            }
            let v = q[2] - tengah(q[0], q[1]);
            if let Some((v0, m0, q0)) = lalu
                && (v == 0.0 || (v > 0.0) != (v0 > 0.0))
            {
                let t = v0 / (v0 - v);
                let (mm, s, d) = (m0 + (dalam - m0) * t, q0[0] + (q[0] - q0[0]) * t, q0[1] + (q[1] - q0[1]) * t);
                if iv.iter().any(|a| a[0] - 1e-6 <= mm && mm <= a[1] + 1e-6) {
                    let r = rp.min(0.8 * keras.iter().map(|a| j2(a, s, d)).fold(1e18, f64::min).sqrt());
                    if r >= 1.0 {
                        o.push([s, d, r]);
                    }
                }
                break;
            }
            lalu = Some((v, dalam, q));
        }
    }
    (o, rp)
}

/// `imBuild`. `Err` = sebab solid tidak bisa dibangun.
pub fn bangun(b: &Bor, gm: &Gm, d: &Domain, topo: Option<&Topo>) -> Result<Solid, String> {
    let p = Par::dari(&d.par());
    let x = masukan(b, gm, d, &p);
    if x.h.len() < 3 || x.w.len() < 3 {
        return Err(format!("Titik kontak kurang: perlu paling sedikit 3 HW dan 3 FW, baru ada {} HW dan {} FW.", x.h.len(), x.w.len()));
    }
    let fr = Kerangka::baru(&x.h, &x.w, p.arah);
    let lok = |l: &[Titik]| -> Vec<Lok> { l.iter().map(|q| (fr.lokal(q.0), q.1)).collect() };
    let (mut qh, mut qw) = (lok(&x.h), lok(&x.w));
    if p.rob {
        let rc = (1.5 * p.res).max(3.0);
        (qh, qw) = (dekat_kontak(qh, rc), dekat_kontak(qw, rc));
    }
    let cs = (p.res * 0.75).max(0.5);
    let tps = |q: &[Lok]| {
        let t: Vec<Lok> = tipiskan(q, cs).into_iter().map(|(v, j)| { let a = p.putar(v[0], v[1]); ([a[0], a[1], v[2]], j) }).collect();
        Tps::baru(&t, p.smo).ok_or("Permukaan tidak bisa dihitung: titiknya segaris atau terlalu sedikit.")
    };
    let (gh, gw) = (tps(&qh)?, tps(&qw)?);
    let di = |g: &Tps, s: f64, d: f64| { let a = p.putar(s, d); g.di(a[0], a[1]) };
    let tengah = |s: f64, d: f64| (di(&gh, s, d) + di(&gw, s, d)) / 2.0;
    let semua: Vec<Lok> = [&qh[..], &qw[..]].concat();
    let (mut pin_b, mut pin_t) = (p.pin, p.pin);
    if x.sambung > 0 {
        let r = semua.iter().filter(|q| q.1 != 2).fold([1e18, -1e18], |r, q| luaskan(r, q.0[1]));
        for q in semua.iter().filter(|q| q.1 == 2) {
            if q.0[1] < r[0] - 1.0 {
                pin_b = 0.0;
            }
            if q.0[1] > r[1] + 1.0 {
                pin_t = 0.0;
            }
        }
    }
    let kontak = gm.kontak(b, &d.id);
    let teramati = kontak.iter().map(|k| (fr.lokal(k.hw)[2] - fr.lokal(k.fw)[2]).abs()).fold(0.0, f64::max);
    let batas_tebal = match p.t_cap {
        Some(t) if t > 0.0 => Some(t),
        Some(0.0) => None,
        _ => (kontak.len() >= 3).then(|| (1.5 * teramati).max(2.0 * p.min_t).max(2.0)),
    };
    let topo_ada = topo;
    let topo = topo.filter(|_| p.topo);
    let (kosong, radius) = bor_kosong(b, gm, d, &p, &fr, &tengah, &semua);
    let jepit = |q: P3| topo.and_then(|t| t.z(q[0], q[1])).filter(|z| q[2] > *z).map_or(q, |z| [q[0], q[1], z]);

    // kelompok sepanjang strike, diputus bila celahnya lebih dari dua kali radius
    let mut urut = semua.clone();
    urut.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let celah = 2.0 * p.aoi.max(p.res);
    let kel: Vec<&[Lok]> = urut.chunk_by(|a, b| b.0[0] - a.0[0] <= celah).collect();

    let (mut v, mut atas, mut bawah, mut dinding): (Vec<P3>, Vec<[u32; 3]>, Vec<[u32; 3]>, Vec<[u32; 3]>) = Default::default();
    let mut r = Ringkasan { titik: [x.h.len(), x.w.len()], kontak: x.kontak, sambung: x.sambung, batas_tebal, kosong: kosong.len(), radius, res: p.res, kelompok: kel.len(), tebal: [0.0, 1e18, 0.0], ..Default::default() };
    let (mut inti_n, mut jatah) = (0usize, vec![]);
    for g in kel {
        let hull = selubung(g);
        let (g0, g1) = (g[0].0[0], g[g.len() - 1].0[0]);
        let (mut s0, mut s1) = (g0 - p.aoi, g1 + p.aoi);
        if s1 - s0 < p.res {
            let m = (s0 + s1) / 2.0;
            (s0, s1) = (m - p.res / 2.0, m + p.res / 2.0);
        }
        let sumbu = |i: usize| { let mut l: Vec<f64> = g.iter().map(|q| q.0[i]).collect(); l.sort_by(f64::total_cmp); l };
        let (ds, dd) = (sumbu(0), sumbu(1));
        let puncak = |s: f64, hi: f64, res: f64| -> Option<f64> {
            let (t, vz, mut d, mut ok) = (topo?, fr.v[2].max(0.15), hi, false);
            for _ in 0..12 {
                let q = fr.titik(s, d, tengah(s, d));
                let Some(z) = t.z(q[0], q[1]) else { break };
                ok = true;
                if q[2] >= z {
                    break;
                }
                d += res.max((z - q[2]) / vz);
                if d - hi > 600.0 {
                    break;
                }
            }
            ok.then(|| hi.max(d) + res)
        };
        let mut res = p.res;
        // (kolom, letak simpul searah dip 0 sampai 1)
        let susun = |res: f64| -> (Vec<Kolom>, Vec<f64>) {
            let nu = ((s1 - s0) / res).ceil().max(2.0) as usize + 1;
            let sn: Vec<f64> = match p.adp {
                Some(k) => simpul(s0, s1, &ds, res, k),
                None => (0..nu).map(|i| s0 + (s1 - s0) * i as f64 / (nu - 1) as f64).collect(),
            };
            let mut dmx: f64 = 0.0;
            let mut c: Vec<Kolom> = sn.into_iter().map(|s| {
                let e = rentang_jendela(&hull, s, p.res.max(p.aoi.min(25.0)));
                let t = puncak(s, e[1], res);
                let (da, db) = (e[0] - pin_b, t.unwrap_or(e[1] + pin_t));
                dmx = dmx.max(db - da);
                Kolom { s, e, da, db, topo: t.is_some() }
            }).collect();
            let lebar = p.res.max(p.aoi.min(20.0)) / ((s1 - s0) / (c.len() - 1) as f64);
            haluskan_tepi(&mut c, (lebar + 0.5).floor().max(1.0) as usize);
            let un = match p.adp {
                Some(k) => {
                    let [a, z] = c.iter().fold([1e18, -1e18], |r, c| luaskan(luaskan(r, c.da), c.db));
                    let l = (z - a).max(1e-6);
                    simpul(a, z, &dd, res, k).into_iter().map(|v| (v - a) / l).collect()
                }
                None => {
                    let nv = (dmx / res).ceil().max(2.0) as usize + 1;
                    (0..nv).map(|j| j as f64 / (nv - 1) as f64).collect()
                }
            };
            (c, un)
        };
        let (mut kol, mut un) = susun(res);
        while kol.len() * un.len() > 60_000 {
            res *= 1.25;
            (kol, un) = susun(res);
        }
        r.res = res;
        let (nu, nv) = (kol.len(), un.len());
        let (mut ti, mut bi) = (vec![0u32; nu * nv], vec![0u32; nu * nv]);
        let lebar = |l: &dyn Fn(usize) -> f64, i: usize, n: usize| if p.adp.is_some() { (l((i + 1).min(n - 1)) - l(i.saturating_sub(1))) / 2.0 } else { (l(n - 1) - l(0)) / (n - 1) as f64 };
        for (i, c) in kol.iter().enumerate() {
            let dalam = c.s >= g0 - 1e-6 && c.s <= g1 + 1e-6;
            let ws = lebar(&|i| kol[i].s, i, nu);
            for (j, u) in un.iter().enumerate() {
                let d = c.da + (c.db - c.da) * u;
                let tepi = j == 0 || j == nv - 1;
                let luar = |x: f64, p: f64| if p > 0.0 { x / p } else { 1.0 };
                let ed = if d < c.e[0] - 1e-6 { luar(c.e[0] - d, pin_b) } else if !c.topo && d > c.e[1] + 1e-6 { luar(d - c.e[1], pin_t) } else { 0.0 };
                let mut f = if tepi || ed >= 1.0 { 0.0 } else { 1.0 - ed * ed };
                f *= kosong.iter().map(|k| { let x = (c.s - k[0]).hypot(d - k[1]) / k[2]; if x < 1.0 { x * x * (3.0 - 2.0 * x) } else { 1.0 } }).fold(1.0, f64::min);
                let (h, w) = (di(&gh, c.s, d), di(&gw, c.s, d));
                let (m, t) = ((h + w) / 2.0, maks_lembut(h - w, p.min_t).min(batas_tebal.unwrap_or(f64::INFINITY)) * f);
                let luas = ws * lebar(&|j| c.da + (c.db - c.da) * un[j], j, nv);
                if dalam && ed == 0.0 && !tepi && d <= c.e[1] + 1e-6 {
                    inti_n += 1;
                    r.tebal = [r.tebal[0] + t, r.tebal[1].min(t), r.tebal[2].max(t)];
                    r.luas += luas;
                }
                if !tepi && t > 0.0 {
                    jatah.push([c.s, d, t * luas]);
                }
                let k = i * nv + j;
                ti[k] = v.len() as u32;
                bi[k] = ti[k];
                v.push(jepit(fr.titik(c.s, d, m + t / 2.0)));
                if !tepi {
                    bi[k] = v.len() as u32;
                    v.push(jepit(fr.titik(c.s, d, m - t / 2.0)));
                }
            }
        }
        for i in 0..nu - 1 {
            for j in 0..nv - 1 {
                let (a, b, c, e) = (i * nv + j, (i + 1) * nv + j, (i + 1) * nv + j + 1, i * nv + j + 1);
                atas.extend([[ti[a], ti[b], ti[c]], [ti[a], ti[c], ti[e]]]);
                bawah.extend([[bi[a], bi[c], bi[b]], [bi[a], bi[e], bi[c]]]);
            }
        }
        for i in [0, nu - 1] {
            for j in 0..nv - 1 {
                let k = i * nv + j;
                let (t0, t1, b0, b1) = (ti[k], ti[k + 1], bi[k], bi[k + 1]);
                let f = if i == 0 { [[t0, t1, b1], [t0, b1, b0]] } else { [[t0, b1, t1], [t0, b0, b1]] };
                dinding.extend(f.into_iter().filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]));
            }
        }
    }
    let bagian = [atas.len(), atas.len() + bawah.len()];
    let o = b.offset;
    let v = v.into_iter().map(|q| [q[0] + o[0], q[1] + o[1], q[2]]).collect();
    let mut m = Mesh { nama: format!("{}_solid", d.nama), v, t: [atas, bawah, dinding].concat(), buang: 0 };
    r.volume = volume(&m);
    if r.volume < 0.0 {
        r.volume = -r.volume;
        m.t.iter_mut().for_each(|t| t.swap(1, 2));
    }
    r.tebal = if inti_n > 0 { [r.tebal[0] / inti_n as f64, r.tebal[1], r.tebal[2]] } else { [0.0; 3] };
    [r.dip, r.ddir] = fr.arah();
    let beda: Vec<f64> = [(&qh, &gh), (&qw, &gw)].iter().flat_map(|(q, g)| q.iter().filter(|q| q.1 > 0).map(|q| di(g, q.0[0], q.0[1]) - q.0[2])).collect();
    if !beda.is_empty() {
        r.rms = (beda.iter().map(|e| e * e).sum::<f64>() / beda.len() as f64).sqrt();
        r.emaks = beda.iter().fold(0.0, |a, e| a.max(e.abs()));
    }
    let w = Dalam::baru(&m, o);
    r.terbuka = w.terbuka;
    r.periksa(b, gm, d, &w, topo_ada);
    // ekstrapolasi: bagian volume yang jauh dari kontak bor
    let mut c: Vec<P3> = qh.iter().filter(|q| q.1 == 1).map(|q| q.0).collect();
    if c.is_empty() {
        c = qh.iter().map(|q| q.0).collect();
    }
    let total: f64 = jatah.iter().map(|q| q[2]).sum();
    if total > 0.0 {
        for q in &jatah {
            let j = c.iter().map(|c| (c[0] - q[0]).powi(2) + (c[1] - q[1]).powi(2)).fold(1e18, f64::min);
            for (k, b) in [225.0, 900.0].into_iter().enumerate() {
                r.jauh[k] += if j > b { q[2] / total } else { 0.0 };
            }
        }
    }
    let muka = Some(Arc::new(Muka { fr, h: gh, w: gw, a: p.a, pitch: p.pitch, res: r.res }));
    Ok(Solid { m, bagian, r, muka })
}
impl Ringkasan {
    /// Interval flag yang titik tengahnya di dalam solid atau di atas topografi.
    pub fn periksa(&mut self, b: &Bor, gm: &Gm, d: &Domain, w: &Dalam, topo: Option<&Topo>) {
        for l in &b.lubang {
            for f in gm.flag.get(&l.id).into_iter().flatten().filter(|f| f.2 == d.id) {
                let t = f.1.min(l.dasar);
                if t <= f.0 {
                    continue;
                }
                let p = l.titik((f.0 + t) / 2.0);
                let mut masuk = |k: usize| {
                    self.flag[k] += 1;
                    self.panjang[k] += t - f.0;
                };
                masuk(0);
                if w.di(p) {
                    masuk(1);
                } else if topo.and_then(|t| t.z(p[0], p[1])).is_some_and(|z| p[2] > z) {
                    masuk(2);
                }
            }
        }
    }
}

/// `imGrpStat`: volume induk beserta cabangnya: jumlah, tumpang tindih (kisi contoh), gabungan.
pub fn gabungan(l: &[(&Mesh, f64)], off: [f64; 2]) -> [f64; 3] {
    let isi: Vec<_> = l.iter().map(|(m, _)| {
        let w = Dalam::baru(m, off);
        let k: [[f64; 2]; 3] = [0, 1, 2].map(|i| w.v.iter().fold([1e18, -1e18], |r, p| luaskan(r, p[i])));
        (w, k)
    }).collect();
    let jumlah: f64 = l.iter().map(|x| x.1).sum();
    let mut tumpang = 0.0;
    for (i, (a, ka)) in isi.iter().enumerate() {
        for (b, kb) in &isi[i + 1..] {
            let k = [0, 1, 2].map(|j| [ka[j][0].max(kb[j][0]), ka[j][1].min(kb[j][1])]);
            if k.iter().any(|k| k[1] <= k[0]) {
                continue;
            }
            let v: f64 = k.iter().map(|k| k[1] - k[0]).product();
            let h = (v / 200_000.0).cbrt().clamp(0.5, 2.0);
            let sumbu = |j: usize| (0..).map(move |i| k[j][0] + h / 2.0 + i as f64 * h).take_while(move |x| *x < k[j][1]);
            let n = sumbu(0).flat_map(|x| sumbu(1).flat_map(move |y| sumbu(2).map(move |z| [x, y, z]))).filter(|p| a.di(*p) && b.di(*p)).count();
            tumpang += n as f64 * h * h * h;
        }
    }
    [jumlah, tumpang, (jumlah - tumpang).max(0.0)]
}
