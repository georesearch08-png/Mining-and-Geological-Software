//! RBF spheroidal lokal pada grid dan marching tetrahedra: port `OGENG` (Ore Geometry HTML).
use crate::jejak::P3;
use crate::mesh::Mesh;
use std::collections::HashMap;

/// Titik berdimensi `D` di ruang isotropik (range = 1), dikelompokkan per sel.
struct Indeks<'a, const D: usize> {
    p: &'a [[f64; D]],
    sel: HashMap<[i64; D], Vec<u32>>,
}
impl<const D: usize> Indeks<'_, D> {
    fn baru(p: &[[f64; D]]) -> Indeks<'_, D> {
        let mut sel: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, q) in p.iter().enumerate() {
            sel.entry(q.map(|v| v.floor() as i64)).or_default().push(i as u32);
        }
        Indeks { p, sel }
    }
    /// Titik yang jaraknya di bawah 1, urutan selnya sama dengan HTML.
    fn cari(&self, q: [f64; D], o: &mut Vec<(f64, u32)>) {
        o.clear();
        let c = q.map(|v| v.floor() as i64);
        for k in 0..3usize.pow(D as u32) {
            let mut s = c;
            for (j, s) in s.iter_mut().enumerate() {
                *s += (k / 3usize.pow((D - 1 - j) as u32) % 3) as i64 - 1;
            }
            for &i in self.sel.get(&s).into_iter().flatten() {
                let r = jarak2(&self.p[i as usize], &q);
                if r < 1.0 && o.len() < 4000 {
                    o.push((r, i));
                }
            }
        }
    }
}
fn jarak2<const D: usize>(a: &[f64; D], b: &[f64; D]) -> f64 {
    (0..D).map(|i| (a[i] - b[i]).powi(2)).sum()
}
/// `E.solve`
fn selesaikan(a: &mut [f64], b: &mut [f64], m: usize) -> bool {
    for c in 0..m {
        let (mut p, mut mx) = (c, a[c * m + c].abs());
        for r in c + 1..m {
            if a[r * m + c].abs() > mx {
                (p, mx) = (r, a[r * m + c].abs());
            }
        }
        if mx < 1e-12 {
            return false;
        }
        if p != c {
            (0..m).for_each(|k| a.swap(c * m + k, p * m + k));
            b.swap(c, p);
        }
        let (atas, bawah) = a.split_at_mut((c + 1) * m);
        let rk = &atas[c * m + c..];
        for (i, r) in bawah.chunks_exact_mut(m).enumerate() {
            let f = r[c] / rk[0];
            if f != 0.0 {
                r[c..].iter_mut().zip(rk).for_each(|(x, y)| *x -= f * y);
                b[c + 1 + i] -= f * b[c];
            }
        }
    }
    for c in (0..m).rev() {
        let s = b[c] - (c + 1..m).map(|k| a[c * m + k] * b[k]).sum::<f64>();
        b[c] = s / a[c * m + c];
    }
    true
}

pub struct Rbf<'a, const D: usize> {
    pub titik: &'a [[f64; D]],
    pub nilai: &'a [f64],
    /// posisi dunia dikurangi `pusat`, lalu dikali matriks ini = ruang isotropik
    pub putar: [[f64; D]; D],
    pub pusat: [f64; D],
    pub asal: [f64; D],
    pub n: [usize; D],
    pub res: f64,
    /// tetangga paling banyak
    pub k: usize,
    pub alpha: f64,
    pub nugget: f64,
    pub jepit: Option<[f64; 2]>,
}
impl<const D: usize> Rbf<'_, D> {
    pub fn jumlah(&self) -> usize {
        self.n.iter().product()
    }
    fn sudut(&self, mut g: usize) -> [usize; D] {
        self.n.map(|n| {
            let i = g % n;
            g /= n;
            i
        })
    }
    fn hitung(&self, x: &Indeks<D>, i: [usize; D], cari: &mut Vec<(f64, u32)>) -> f64 {
        let e: [f64; D] = std::array::from_fn(|j| self.asal[j] + i[j] as f64 * self.res - self.pusat[j]);
        let q: [f64; D] = std::array::from_fn(|a| (0..D).map(|j| self.putar[a][j] * e[j]).sum());
        x.cari(q, cari);
        if cari.is_empty() {
            return f64::NAN;
        }
        let k = self.k.max(4);
        if cari.len() > k {
            cari.sort_by(|a, b| a.0.total_cmp(&b.0));
            cari.truncate(k);
        }
        let v = |i: usize| self.nilai[cari[i].1 as usize];
        let n = cari.len();
        let mut est = if n == 1 {
            v(0)
        } else {
            let nug = self.nugget.clamp(0.0, 0.95);
            let sill = 1.0 - nug;
            // kovarians 0,04 tepat di range
            let kap = 0.04f64.powf(-2.0 / self.alpha) - 1.0;
            let cov = |r2: f64| (1.0 + kap * r2).powf(-self.alpha / 2.0) * sill;
            let m = n + 1;
            let (mut a, mut b) = (vec![0.0; m * m], vec![1.0; m]);
            for i in 0..n {
                let p = &x.p[cari[i].1 as usize];
                a[i * m + i] = sill + nug + 1e-9;
                for j in i + 1..n {
                    let c = cov(jarak2(p, &x.p[cari[j].1 as usize]));
                    (a[i * m + j], a[j * m + i]) = (c, c);
                }
                (a[i * m + n], a[n * m + i]) = (1.0, 1.0);
                b[i] = cov(cari[i].0);
            }
            if selesaikan(&mut a, &mut b, m) { (0..n).map(|i| b[i] * v(i)).sum() } else { (0..n).map(v).sum::<f64>() / n as f64 }
        };
        if let Some([lo, hi]) = self.jepit {
            est = est.max(lo).min(hi);
        }
        est
    }
    /// Nilai di simpul `daftar`, dibagi ke semua inti.
    fn banyak(&self, x: &Indeks<D>, daftar: &[usize]) -> Vec<f32> {
        let bagian = daftar.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get())).max(1);
        std::thread::scope(|s| {
            let l: Vec<_> = daftar.chunks(bagian).map(|c| s.spawn(move || { let mut t = vec![]; c.iter().map(|&g| self.hitung(x, self.sudut(g), &mut t) as f32).collect::<Vec<_>>() })).collect();
            l.into_iter().flat_map(|h| h.join().unwrap()).collect()
        })
    }
    /// Semua simpul; NaN = tanpa sampel dalam range.
    pub fn penuh(&self) -> Vec<f32> {
        self.banyak(&Indeks::baru(self.titik), &(0..self.jumlah()).collect::<Vec<_>>())
    }
}
impl Rbf<'_, 3> {
    /// Hanya simpul di sekitar permukaan `ambang` dan di sekitar benih yang dihitung penuh; sisanya dari grid kasar.
    /// Hasil: nilai dan jumlah simpul yang dihitung.
    pub fn dekat_permukaan(&self, ambang: &[f64], benih: &[P3]) -> (Vec<f32>, usize) {
        let n = self.jumlah();
        if n < 150_000 {
            return (self.penuh(), n);
        }
        let sf = if n >= 1_000_000 { 4 } else { 2 };
        let x = Indeks::baru(self.titik);
        let nn = self.n;
        let id = |i: usize, j: usize, k: usize| i + nn[0] * (j + nn[1] * k);
        let cn = nn.map(|n| (n - 1).div_ceil(sf) + 1);
        let fi = |a: usize, s: usize| (a * sf).min(nn[s] - 1);
        let nc = cn[0] * cn[1] * cn[2];
        let kasar: Vec<usize> = (0..nc).map(|g| id(fi(g % cn[0], 0), fi(g / cn[0] % cn[1], 1), fi(g / cn[0] / cn[1], 2))).collect();
        let cv = self.banyak(&x, &kasar);
        let ci = |a: usize, b: usize, c: usize| a + cn[0] * (b + cn[1] * c);
        let nb = cn.map(|n| n - 1);
        let bi = |a: usize, b: usize, c: usize| a + nb[0] * (b + nb[1] * c);
        let blok = || (0..nb[2]).flat_map(move |c| (0..nb[1]).flat_map(move |b| (0..nb[0]).map(move |a| [a, b, c])));
        let mut tanda = vec![false; nb[0] * nb[1] * nb[2]];
        for [a, b, c] in blok() {
            let w: [f64; 8] = std::array::from_fn(|u| cv[ci(a + (u & 1), b + (u >> 1 & 1), c + (u >> 2))] as f64);
            let kosong = w.iter().filter(|w| w.is_nan()).count();
            let (lo, hi) = w.iter().fold((1e300, -1e300), |(a, b): (f64, f64), w| (a.min(*w), b.max(*w)));
            tanda[bi(a, b, c)] = (1..8).contains(&kosong) || (kosong == 0 && ambang.iter().any(|t| lo < *t && hi >= *t));
        }
        let tmin = ambang.iter().copied().fold(f64::INFINITY, f64::min);
        for (p, _) in benih.iter().zip(self.nilai).filter(|x| *x.1 >= tmin) {
            let b = [0, 1, 2].map(|t| (((p[t] - self.asal[t]) / self.res / sf as f64).floor().max(0.0) as usize).min(nb[t] - 1));
            tanda[bi(b[0], b[1], b[2])] = true;
        }
        let mut perlu = vec![false; n];
        for [a, b, c] in blok().filter(|b| tanda[bi(b[0], b[1], b[2])]) {
            // blok bertanda beserta tetangganya
            let r = |v: usize, s: usize| fi(v.saturating_sub(1), s)..=fi((v + 2).min(nb[s]), s);
            for k in r(c, 2) {
                for j in r(b, 1) {
                    for i in r(a, 0) {
                        perlu[id(i, j, k)] = true;
                    }
                }
            }
        }
        let daftar: Vec<usize> = (0..n).filter(|g| perlu[*g]).collect();
        let isi = self.banyak(&x, &daftar);
        let mut o = vec![f32::NAN; n];
        daftar.iter().zip(isi).for_each(|(g, v)| o[*g] = v);
        for g in (0..n).filter(|g| !perlu[*g]) {
            let i = self.sudut(g);
            let b = [0, 1, 2].map(|s| (i[s] / sf).min(nb[s] - 1));
            let t = [0, 1, 2].map(|s| { let (a, z) = (fi(b[s], s), fi(b[s] + 1, s)); if z > a { (i[s] - a) as f64 / (z - a) as f64 } else { 0.0 } });
            o[g] = (0..8).map(|u| {
                let d = [u & 1, u >> 1 & 1, u >> 2];
                cv[ci(b[0] + d[0], b[1] + d[1], b[2] + d[2])] as f64 * (0..3).map(|s| if d[s] == 1 { t[s] } else { 1.0 - t[s] }).product::<f64>()
            }).sum::<f64>() as f32;
        }
        (o, nc + daftar.len())
    }
    /// Nilai trilinear di satu titik; `luar` untuk simpul kosong dan di luar grid.
    pub fn di(&self, v: &[f32], p: P3, luar: f64) -> f64 {
        let f = [0, 1, 2].map(|s| (p[s] - self.asal[s]) / self.res);
        if (0..3).any(|s| f[s] < 0.0 || f[s].floor() as usize >= self.n[s] - 1) {
            return luar;
        }
        let i = f.map(|f| f.floor() as usize);
        (0..8).map(|u| {
            let d = [u & 1, u >> 1 & 1, u >> 2];
            let w = v[i[0] + d[0] + self.n[0] * (i[1] + d[1] + self.n[1] * (i[2] + d[2]))] as f64;
            (if w.is_nan() { luar } else { w }) * (0..3).map(|s| { let t = f[s] - i[s] as f64; if d[s] == 1 { t } else { 1.0 - t } }).product::<f64>()
        }).sum()
    }
    /// `E.mt`: permukaan nilai = `t`, segitiga menghadap ke luar. Hasil kedua: jumlah simpul di dalam.
    pub fn permukaan(&self, v: &[f32], t: f64, luar: f64) -> (Mesh, usize) {
        const TET: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
        let [nx, ny, nz] = self.n;
        let val = |g: usize| if v[g].is_nan() { luar } else { v[g] as f64 };
        let pos = |g: usize| -> P3 { let i = self.sudut(g); [0, 1, 2].map(|s| self.asal[s] + i[s] as f64 * self.res) };
        let mut m = Mesh::default();
        let mut no: HashMap<(usize, usize), u32> = HashMap::new();
        let geser = [0, 1, 1 + nx, nx, nx * ny, 1 + nx * ny, 1 + nx + nx * ny, nx + nx * ny];
        for k in 0..nz - 1 {
            for j in 0..ny - 1 {
                for i in 0..nx - 1 {
                    let g = i + nx * (j + ny * k);
                    let cg = geser.map(|o| g + o);
                    let cv = cg.map(val);
                    if cv.iter().all(|v| *v >= t) || cv.iter().all(|v| *v < t) {
                        continue;
                    }
                    for q in TET {
                        let (a, b): (Vec<usize>, Vec<usize>) = q.into_iter().partition(|u| cv[*u] >= t);
                        let mut titik = |x: usize, y: usize| -> u32 {
                            let (a, b) = (cg[x], cg[y]);
                            *no.entry((a.min(b), a.max(b))).or_insert_with(|| {
                                let s = ((t - val(a)) / (val(b) - val(a))).clamp(0.0, 1.0);
                                let (p, q) = (pos(a), pos(b));
                                m.v.push([0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * s));
                                m.v.len() as u32 - 1
                            })
                        };
                        let s: Vec<[u32; 3]> = match (&a[..], &b[..]) {
                            ([a], [x, y, z]) => vec![[titik(*a, *x), titik(*a, *y), titik(*a, *z)]],
                            ([x, y, z], [b]) => vec![[titik(*b, *x), titik(*b, *y), titik(*b, *z)]],
                            ([a, c], [x, y]) => {
                                let p = [titik(*a, *x), titik(*a, *y), titik(*c, *y), titik(*c, *x)];
                                vec![[p[0], p[1], p[2]], [p[0], p[2], p[3]]]
                            }
                            _ => continue,
                        };
                        let (pi, po) = (pos(cg[a[0]]), pos(cg[b[0]]));
                        for mut s in s {
                            let q = s.map(|i| m.v[i as usize]);
                            let (u, w) = ([0, 1, 2].map(|i| q[1][i] - q[0][i]), [0, 1, 2].map(|i| q[2][i] - q[0][i]));
                            let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                            if n == [0.0; 3] {
                                continue;
                            }
                            if (0..3).map(|i| n[i] * (po[i] - pi[i])).sum::<f64>() < 0.0 {
                                s.swap(1, 2);
                            }
                            m.t.push(s);
                        }
                    }
                }
            }
        }
        (m, (0..v.len()).filter(|g| v[*g] as f64 >= t).count())
    }
}
