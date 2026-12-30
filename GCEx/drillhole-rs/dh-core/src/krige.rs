//! Ordinary Kriging blok dan titik, uji estimasi di seluruh domain, dan KNA. Port `okModel`, `okSearch`, `okKrige`, `okRun`, `knaRun` HTML.
use crate::bor::Bor;
use crate::geostat::{Analisis, Saring, komposit};
use crate::jejak::P3;
use crate::js::{angka, to_fixed};
use crate::sayatan::{Slab, kali};
use crate::solid::Topo;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Model variogram sferis pada elipsoid 3D; total sill = 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Elips {
    /// arah major, semi-major, minor
    pub v: [P3; 3],
    pub c0: f64,
    pub cs: Vec<f64>,
    pub a: Vec<f64>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    /// radius pencarian pass 1
    pub r: [f64; 3],
}
impl Elips {
    pub fn baru(v: [P3; 3], c0: f64, cs: Vec<f64>, a: Vec<f64>, b: Vec<f64>, c: Vec<f64>) -> Elips {
        let m = |l: &[f64]| l.iter().copied().fold(f64::MIN, f64::max);
        let r = [m(&a), m(&b), m(&c)];
        Elips { v, c0, cs, a, b, c, r }
    }
    pub fn kov(&self, d: P3) -> f64 {
        if d == [0.0; 3] {
            return 1.0;
        }
        let q = self.v.map(|v| kali(d, v));
        let mut s = 0.0;
        for i in 0..self.cs.len() {
            let (a, b, c) = (q[0] / self.a[i], q[1] / self.b[i], q[2] / self.c[i]);
            let h = (a * a + b * b + c * c).sqrt();
            if h < 1.0 {
                s += self.cs[i] * (1.0 - 1.5 * h + 0.5 * h * h * h);
            }
        }
        s
    }
    /// Kuadrat jarak ternormalisasi terhadap elipsoid pencarian × `kali`.
    pub fn jarak2(&self, d: P3, faktor: f64) -> f64 {
        (0..3).map(|i| kali(d, self.v[i]) / (self.r[i] * faktor)).map(|p| p * p).sum()
    }
}
pub fn selisih(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// Titik diskretisasi blok terhadap pusatnya.
pub fn diskret(bs: [f64; 3], nd: [usize; 3]) -> Vec<P3> {
    let t = |i: usize, k: usize| ((i as f64 + 0.5) / nd[k] as f64 - 0.5) * bs[k];
    let mut o = vec![];
    for i in 0..nd[0] {
        for j in 0..nd[1] {
            o.extend((0..nd[2]).map(|k| [t(i, 0), t(j, 1), t(k, 2)]));
        }
    }
    o
}
/// Kovarians rata-rata di dalam blok.
pub fn kov_blok(m: &Elips, d: &[P3]) -> f64 {
    d.iter().flat_map(|a| d.iter().map(|b| m.kov(selisih(*a, *b)))).sum::<f64>() / (d.len() * d.len()) as f64
}

/// Sampel siap kriging: letak, lubang, dan sel pencarinya.
pub struct Sampel {
    pub p: Vec<P3>,
    pub lubang: Vec<usize>,
    pub z: Vec<f64>,
    sel: f64,
    m: HashMap<[i32; 3], Vec<u32>>,
}
impl Sampel {
    pub fn baru(p: Vec<P3>, lubang: Vec<usize>, z: Vec<f64>, sel: f64) -> Sampel {
        let mut m: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, q) in p.iter().enumerate() {
            m.entry(q.map(|v| (v / sel).floor() as i32)).or_default().push(i as u32);
        }
        Sampel { p, lubang, z, sel, m }
    }
    /// Nomor sampel di dalam elipsoid, terdekat dulu, paling banyak `maks` dan `mph` per lubang (0 = bebas).
    pub fn cari(&self, m: &Elips, x: P3, faktor: f64, maks: usize, mph: usize) -> Vec<usize> {
        let r = m.r.map(|r| r * faktor);
        let e = [0, 1, 2].map(|k| ((r[0] * m.v[0][k]).powi(2) + (r[1] * m.v[1][k]).powi(2) + (r[2] * m.v[2][k]).powi(2)).sqrt());
        let lo = [0, 1, 2].map(|k| ((x[k] - e[k]) / self.sel).floor() as i32);
        let hi = [0, 1, 2].map(|k| ((x[k] + e[k]) / self.sel).floor() as i32);
        let mut c: Vec<(f64, u32)> = vec![];
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                for k in lo[2]..=hi[2] {
                    for &t in self.m.get(&[i, j, k]).into_iter().flatten() {
                        let d = m.jarak2(selisih(self.p[t as usize], x), faktor);
                        if d <= 1.0 {
                            c.push((d, t));
                        }
                    }
                }
            }
        }
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut o: Vec<usize> = Vec::with_capacity(maks);
        let mut n: Vec<(usize, usize)> = vec![];
        for (_, t) in c {
            if o.len() >= maks {
                break;
            }
            if mph > 0 {
                let l = self.lubang[t as usize];
                match n.iter_mut().find(|q| q.0 == l) {
                    Some(q) if q.1 >= mph => continue,
                    Some(q) => q.1 += 1,
                    None => n.push((l, 1)),
                }
            }
            o.push(t as usize);
        }
        o
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hasil {
    pub est: f64,
    /// variance kriging relatif terhadap sill 1
    pub kv: f64,
    /// slope of regression
    pub sor: f64,
    /// kriging efficiency
    pub ke: f64,
    /// jumlah bobot negatif
    pub neg: f64,
    pub w: Vec<f64>,
}
/// Eliminasi Gauss dengan pivot sebagian.
fn selesaikan(a: &mut [f64], b: &mut [f64]) -> bool {
    let n = b.len();
    for c in 0..n {
        let (mut p, mut mx) = (c, a[c * n + c].abs());
        for r in c + 1..n {
            let v = a[r * n + c].abs();
            if v > mx {
                (p, mx) = (r, v);
            }
        }
        if mx < 1e-12 {
            return false;
        }
        if p != c {
            (0..n).for_each(|k| a.swap(c * n + k, p * n + k));
            b.swap(c, p);
        }
        for r in c + 1..n {
            let f = a[r * n + c] / a[c * n + c];
            if f != 0.0 {
                (c..n).for_each(|k| a[r * n + k] -= f * a[c * n + k]);
                b[r] -= f * b[c];
            }
        }
    }
    for i in (0..n).rev() {
        let s = (i + 1..n).fold(b[i], |s, j| s - a[i * n + j] * b[j]);
        b[i] = s / a[i * n + i];
    }
    true
}
pub fn krige(m: &Elips, s: &Sampel, pilih: &[usize], x: P3, d: &[P3], cbb: f64) -> Option<Hasil> {
    let n = pilih.len();
    let t = n + 1;
    let (mut a, mut b) = (vec![0.0; t * t], vec![0.0; t]);
    for i in 0..n {
        let p = s.p[pilih[i]];
        for j in i..n {
            let v = m.kov(selisih(p, s.p[pilih[j]]));
            (a[i * t + j], a[j * t + i]) = (v, v);
        }
        (a[i * t + n], a[n * t + i]) = (1.0, 1.0);
        b[i] = d.iter().map(|d| m.kov([p[0] - (x[0] + d[0]), p[1] - (x[1] + d[1]), p[2] - (x[2] + d[2]) + 1e-9])).sum::<f64>() / d.len() as f64;
    }
    b[n] = 1.0;
    let r = b.clone();
    if !selesaikan(&mut a, &mut b) {
        return None;
    }
    let (mut est, mut sl, mut neg) = (0.0, 0.0, 0.0);
    for i in 0..n {
        est += b[i] * s.z[pilih[i]];
        sl += b[i] * r[i];
        neg += b[i].min(0.0);
    }
    let mu = b.pop().unwrap();
    let (kv, am) = (cbb - sl - mu, mu.abs());
    Some(Hasil { est, kv, sor: (cbb - kv + am) / (cbb - kv + 2.0 * am), ke: (cbb - kv) / cbb, neg: -neg, w: b })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    /// pengali radius pencarian
    pub faktor: f64,
    pub min: usize,
    pub maks: usize,
    /// paling banyak per lubang; 0 = bebas
    pub mph: usize,
}
pub const PASS_BAWAAN: [Pass; 3] = [Pass { faktor: 1.0, min: 6, maks: 16, mph: 4 }, Pass { faktor: 1.5, min: 4, maks: 16, mph: 4 }, Pass { faktor: 2.5, min: 2, maks: 12, mph: 0 }];

/// Kemajuan pekerjaan latar; `batal` dibaca di antara blok.
#[derive(Debug, Default)]
pub struct Maju {
    pub jadi: AtomicUsize,
    pub total: AtomicUsize,
    pub batal: AtomicBool,
}
impl Maju {
    pub fn bagian(&self) -> f32 {
        let t = self.total.load(Relaxed);
        if t == 0 { 0.0 } else { self.jadi.load(Relaxed) as f32 / t as f32 }
    }
}
/// Kerjakan `n` butir di semua inti prosesor; urutannya tetap. `None` = dibatalkan.
pub fn paralel<T: Send>(n: usize, maju: &Maju, f: impl Fn(usize) -> T + Sync) -> Option<Vec<T>> {
    maju.total.store(n, Relaxed);
    maju.jadi.store(0, Relaxed);
    let (ke, inti) = (AtomicUsize::new(0), std::thread::available_parallelism().map_or(4, |n| n.get()));
    const PETAK: usize = 64;
    let mut l: Vec<(usize, Vec<T>)> = std::thread::scope(|s| {
        let h: Vec<_> = (0..inti).map(|_| s.spawn(|| {
            let mut o = vec![];
            loop {
                let a = ke.fetch_add(PETAK, Relaxed);
                if a >= n || maju.batal.load(Relaxed) {
                    return o;
                }
                let z = (a + PETAK).min(n);
                o.push((a, (a..z).map(&f).collect()));
                maju.jadi.fetch_add(z - a, Relaxed);
            }
        })).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    if maju.batal.load(Relaxed) {
        return None;
    }
    l.sort_by_key(|x| x.0);
    Some(l.into_iter().flat_map(|x| x.1).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct AturUji {
    pub bs: [f64; 3],
    pub nd: [usize; 3],
    pub pass: Vec<Pass>,
    /// hanya blok yang pusatnya di dalam irisan
    pub slab: bool,
    pub topo: bool,
}
/// Block model sementara dari uji estimasi (koordinat lokal).
#[derive(Debug, Clone)]
pub struct Uji {
    pub atur: AturUji,
    pub el: String,
    pub p: Vec<P3>,
    pub h: Vec<Hasil>,
    pub ns: Vec<usize>,
    pub pass: Vec<u8>,
    pub kandidat: usize,
    pub cnt: Vec<usize>,
    pub cbb: f64,
    pub mean_komposit: f64,
    pub r: [f64; 3],
}
fn sampel(b: &Bor, saring: Saring, a: &Analisis, sel: impl Fn(&Elips) -> f64) -> Result<(Elips, Sampel), String> {
    let m = a.elips().ok_or("Hitung variogramnya dulu.")?;
    let c = komposit(b, a.unsur, a.l, None, saring);
    if c.len() < 3 {
        return Err("Komposit terlalu sedikit.".into());
    }
    let s = sel(&m);
    Ok((m, Sampel::baru(c.iter().map(|c| c.p).collect(), c.iter().map(|c| c.lubang).collect(), c.iter().map(|c| a.tc.map_or(c.v, |t| c.v.min(t))).collect(), s)))
}
/// `okRun`; `None` = dibatalkan.
pub fn uji(b: &Bor, saring: Saring, a: &Analisis, o: &AturUji, slab: &Slab, topo: Option<&Topo>, maju: &Maju) -> Result<Option<Uji>, String> {
    let bs = o.bs;
    if o.pass.is_empty() || bs.iter().any(|b| *b <= 0.0 || b.is_nan()) {
        return Err("Ukuran blok dan paling sedikit satu pass harus diisi.".into());
    }
    let maks = bs[0].max(bs[1]).max(bs[2]);
    let (m, s) = sampel(b, saring, a, |m| maks.max(m.r[0] * o.pass[0].faktor / 2.0))?;
    let k = [0, 1, 2].map(|i| s.p.iter().fold([1e18, -1e18], |r: [f64; 2], p| [r[0].min(p[i]), r[1].max(p[i])]));
    let off = [b.offset[0], b.offset[1], 0.0];
    let asal = [0, 1, 2].map(|i| ((k[i][0] - bs[i] + off[i]) / bs[i]).floor() * bs[i] - off[i]);
    let n = [0, 1, 2].map(|i| ((k[i][1] + bs[i] - asal[i]) / bs[i]).ceil() as usize);
    if n.iter().product::<usize>() > 4_000_000 {
        return Err("Lebih dari 4 juta blok. Perbesar ukuran blok, atau pakai blok di dalam irisan saja.".into());
    }
    let mut l = vec![];
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let p = [asal[0] + (x as f64 + 0.5) * bs[0], asal[1] + (y as f64 + 0.5) * bs[1], asal[2] + (z as f64 + 0.5) * bs[2]];
                if !o.slab || (slab.bawah..=slab.atas).contains(&slab.r.sepanjang(slab.r.n, p)) {
                    l.push(p);
                }
            }
        }
    }
    let topo = topo.filter(|_| o.topo);
    let d = diskret(bs, o.nd);
    let cbb = kov_blok(&m, &d);
    let Some(r) = paralel(l.len(), maju, |i| {
        let x = l[i];
        if topo.and_then(|t| t.z(x[0], x[1])).is_some_and(|z| x[2] > z) {
            return None;
        }
        o.pass.iter().enumerate().find_map(|(p, q)| {
            let v = s.cari(&m, x, q.faktor, q.maks, q.mph);
            (v.len() >= q.min).then(|| krige(&m, &s, &v, x, &d, cbb)).flatten().map(|h| (h, v.len(), p))
        })
    }) else { return Ok(None) };
    let mut u = Uji { atur: o.clone(), el: a.el.clone(), p: vec![], h: vec![], ns: vec![], pass: vec![], kandidat: l.len(), cnt: vec![0; o.pass.len()], cbb, mean_komposit: s.z.iter().sum::<f64>() / s.z.len() as f64, r: m.r };
    for (x, r) in l.into_iter().zip(r) {
        let Some((mut h, ns, p)) = r else { continue };
        h.w = vec![];
        u.p.push(x);
        u.h.push(h);
        u.ns.push(ns);
        u.pass.push(p as u8 + 1);
        u.cnt[p] += 1;
    }
    Ok(Some(u))
}
impl Uji {
    pub fn rata(&self, f: impl Fn(&Hasil) -> f64) -> f64 {
        self.h.iter().map(f).sum::<f64>() / self.h.len() as f64
    }
    /// `bmCsv`
    pub fn csv(&self, off: [f64; 2]) -> String {
        let mut o = vec![format!("# Block size {} m; koordinat = centroid blok", self.atur.bs.map(angka).join("x")), format!("XC,YC,ZC,{}_OK,KV,SOR,KE,NSAMP,PASS,NEGW", self.el)];
        let t = to_fixed;
        o.extend((0..self.p.len()).map(|i| {
            let (p, h) = (self.p[i], &self.h[i]);
            format!("{},{},{},{},{},{},{},{},{},{}", t(p[0] + off[0], 2), t(p[1] + off[1], 2), t(p[2], 2), t(h.est, 4), t(h.kv, 4), t(h.sor, 3), t(h.ke, 3), self.ns[i], self.pass[i], t(h.neg, 4))
        }));
        o.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AturKna {
    pub n: usize,
    pub min: usize,
    pub mph: usize,
    pub maks: Vec<usize>,
    pub radius: Vec<f64>,
    pub blok: Vec<f64>,
}
impl Default for AturKna {
    fn default() -> AturKna {
        AturKna { n: 8, min: 4, mph: 4, maks: vec![4, 8, 12, 16, 24, 32], radius: vec![0.75, 1.0, 1.5], blok: vec![0.5, 1.0, 2.0] }
    }
}
/// Rata-rata satu susunan di semua blok uji.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Susunan {
    pub radius: f64,
    pub maks: usize,
    pub sor: f64,
    pub ke: f64,
    pub neg: f64,
    pub n: f64,
    pub kv: f64,
    pub blok: usize,
}
#[derive(Debug, Clone)]
pub struct Kna {
    pub blok: Vec<P3>,
    pub hasil: Vec<Susunan>,
    pub usul: Option<usize>,
    /// pengali ukuran blok, ukuran, dan hasilnya memakai susunan usulan
    pub ukuran: Vec<(f64, [f64; 3], Susunan)>,
    pub atur: AturKna,
}
/// `knaRun`: susunan pencarian terbaik pada beberapa blok contoh.
pub fn kna(b: &Bor, saring: Saring, a: &Analisis, bs: [f64; 3], nd: [usize; 3], o: &AturKna) -> Result<Kna, String> {
    let maks = bs[0].max(bs[1]).max(bs[2]);
    let (m, s) = sampel(b, saring, a, |m| maks.max(m.r[0] / 2.0))?;
    if s.p.len() < 10 {
        return Err("Komposit terlalu sedikit.".into());
    }
    let mut o = o.clone();
    o.maks.sort();
    let mut benih = 12345f64;
    let mut acak = || {
        benih = (benih * 1103515245.0 + 12345.0) % 2147483648.0;
        benih / 2147483648.0
    };
    let sp = a.isi.as_ref().map(|i| i.spasi).filter(|s| s.is_finite()).unwrap_or(bs[0].max(bs[1]) * 2.0);
    let sn = |v: f64, b: f64, o: f64| (((v + o) / b).floor() + 0.5) * b - o;
    let mut tb: Vec<P3> = vec![];
    for _ in 0..o.n * 40 {
        if tb.len() >= o.n {
            break;
        }
        let c = s.p[(acak() * s.p.len() as f64).floor() as usize];
        let x = [sn(c[0] + (acak() - 0.5) * sp, bs[0], b.offset[0]), sn(c[1] + (acak() - 0.5) * sp, bs[1], b.offset[1]), sn(c[2] + (acak() - 0.5) * bs[2], bs[2], 0.0)];
        if !tb.contains(&x) && s.cari(&m, x, 1.0, o.min, 0).len() >= o.min {
            tb.push(x);
        }
    }
    let nilai = |radius: f64, maks: usize, bs: [f64; 3]| {
        let d = diskret(bs, nd);
        let cbb = kov_blok(&m, &d);
        let mut r = Susunan { radius, maks, ..Default::default() };
        for x in &tb {
            let v = s.cari(&m, *x, radius, maks, o.mph);
            let Some(h) = (v.len() >= o.min).then(|| krige(&m, &s, &v, *x, &d, cbb)).flatten() else { continue };
            (r.sor, r.ke, r.neg, r.kv, r.n, r.blok) = (r.sor + h.sor, r.ke + h.ke, r.neg + h.neg, r.kv + h.kv, r.n + v.len() as f64, r.blok + 1);
        }
        if r.blok > 0 {
            [&mut r.sor, &mut r.ke, &mut r.neg, &mut r.n, &mut r.kv].into_iter().for_each(|v| *v /= r.blok as f64);
        }
        r
    };
    let l: Vec<(f64, usize)> = o.radius.iter().flat_map(|r| o.maks.iter().map(|n| (*r, *n))).collect();
    let hasil = paralel(l.len(), &Maju::default(), |i| nilai(l[i].0, l[i].1, bs)).unwrap();
    let ada = || hasil.iter().enumerate().filter(|a| a.1.blok > 0);
    let tinggi = ada().map(|a| a.1.sor).fold(0.0, f64::max);
    let usul = ada().filter(|a| a.1.sor >= (tinggi - 0.02).max(0.9)).min_by(|a, b| a.1.maks.cmp(&b.1.maks).then(a.1.radius.total_cmp(&b.1.radius))).or_else(|| {
        let skor = |a: &Susunan| a.sor + 0.5 * a.ke - 0.002 * a.maks as f64 - 0.01 * a.radius;
        ada().fold(None, |p: Option<(usize, &Susunan)>, a| if p.is_none_or(|p| skor(a.1) > skor(p.1)) { Some(a) } else { p })
    }).map(|a| a.0);
    let ukuran = usul.map_or(vec![], |u| o.blok.iter().map(|&f| { let b = [bs[0] * f, bs[1] * f, bs[2]]; (f, b, nilai(hasil[u].radius, hasil[u].maks, b)) }).collect());
    Ok(Kna { blok: tb, hasil, usul, ukuran, atur: o })
}
