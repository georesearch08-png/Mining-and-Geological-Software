//! Ore Geometry: port `web-src-dh/og_dh.js`. Intercept per bor, GT terhadap bidang vein acuan, long section, ore shoot, grade shell.
//! Hanya membaca data bor; tidak mengubah domain maupun estimasi.
use crate::bor::{Bor, Lubang};
use crate::domain::{eigen, sebaran, terkecil};
use crate::jejak::P3;
use crate::js;
use crate::mesh::Mesh;
use crate::rbf::Rbf;
use crate::sayatan::kali;

fn satuan(v: P3) -> P3 {
    let l = kali(v, v).sqrt();
    v.map(|x| x / if l == 0.0 { 1.0 } else { l })
}
fn silang(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn selisih(a: P3, b: P3) -> P3 {
    [0, 1, 2].map(|i| a[i] - b[i])
}

/// Bidang vein acuan: `s` searah strike, `t` searah dip ke bawah, `n` tegak lurus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vein {
    pub dip: f64,
    pub ddir: f64,
    pub c: P3,
    pub s: P3,
    pub t: P3,
    pub n: P3,
}
impl Vein {
    pub fn baru(dip: f64, ddir: f64, c: P3) -> Vein {
        let (d, a) = (dip.to_radians(), ddir.to_radians());
        let q = a - std::f64::consts::FRAC_PI_2;
        Vein { dip, ddir, c, s: [q.sin(), q.cos(), 0.0], t: [a.sin() * d.cos(), a.cos() * d.cos(), -d.sin()], n: [a.sin() * d.sin(), a.cos() * d.sin(), d.cos()] }
    }
    pub fn strike(&self) -> f64 {
        (self.ddir + 270.0) % 360.0
    }
    /// Sudut dari arah strike ke garis `l` di bidang vein, 0 sampai 180.
    pub fn pitch(&self, l: P3) -> f64 {
        kali(l, self.t).atan2(kali(l, self.s)).to_degrees().rem_euclid(180.0)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Aturan {
    pub unsur: usize,
    pub cut: f64,
    pub min: f64,
    pub dilusi: f64,
    /// jarak paling jauh dari bidang acuan untuk bor tanpa intercept
    pub toleransi: f64,
    /// dip dan dip azimuth bidang acuan; `None` = dicocokkan ke intercept
    pub bidang: Option<[f64; 2]>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Intercept {
    pub dari: f64,
    pub ke: f64,
    pub gt: f64,
    pub p: P3,
    /// kosinus sudut lubang terhadap normal vein: tebal sebenarnya = panjang × cos
    pub cos: f64,
}
#[derive(Debug, Clone)]
pub struct Tembus {
    pub lubang: usize,
    pub ic: Vec<Intercept>,
    /// GT semu dan sebenarnya
    pub gt_semu: f64,
    pub gt: f64,
    pub panjang: f64,
    pub tebal: f64,
    pub p: P3,
}
#[derive(Debug, Clone)]
pub struct Hasil {
    pub a: Aturan,
    pub v: Vein,
    pub h: Vec<Tembus>,
    /// bor tanpa intercept yang jauh dari bidang acuan: tidak dipakai
    pub lewat: usize,
}
impl Hasil {
    pub fn kena(&self) -> usize {
        self.h.iter().filter(|h| !h.ic.is_empty()).count()
    }
}
type Selang = (f64, f64, f64);
fn selang(l: &Lubang, u: usize) -> Vec<Selang> {
    let mut a: Vec<Selang> = l.assay.iter().filter(|a| a.ke > a.dari).map(|a| (a.dari, a.ke, a.kadar.get(u).copied().unwrap_or(f64::NAN))).collect();
    a.sort_by(|a, b| a.0.total_cmp(&b.0));
    a
}
/// `ogRuns`: dari, ke, GT.
fn runs(a: &[Selang], o: &Aturan) -> Vec<[f64; 3]> {
    let gt = |f: f64, t: f64| a.iter().filter(|a| a.1 > f && a.0 < t && !a.2.is_nan()).map(|a| a.2 * (t.min(a.1) - f.max(a.0))).sum::<f64>();
    let mut r: Vec<[f64; 2]> = vec![];
    let mut sambung = false;
    for a in a {
        if a.2 >= o.cut {
            match r.last_mut().filter(|c| sambung && a.0 - c[1] <= 0.05) {
                Some(c) => c[1] = a.1,
                None => r.push([a.0, a.1]),
            }
            sambung = true;
        } else {
            sambung = false;
        }
    }
    while let Some(i) = r.windows(2).position(|w| w[1][0] - w[0][1] <= o.dilusi && gt(w[0][0], w[1][1]) / (w[1][1] - w[0][0]) >= o.cut) {
        r[i][1] = r[i + 1][1];
        r.remove(i + 1);
    }
    r.into_iter().filter(|r| r[1] - r[0] >= o.min - 1e-9).map(|r| [r[0], r[1], gt(r[0], r[1])]).collect()
}
/// `ogIcpt`; `None` bila unsurnya tidak ada.
pub fn intercept(b: &Bor, o: &Aturan) -> Option<Hasil> {
    if o.unsur >= b.unsur.len() {
        return None;
    }
    let isi: Vec<(usize, Vec<Selang>, Vec<Intercept>)> = b.lubang.iter().enumerate().filter_map(|(i, l)| {
        let a = selang(l, o.unsur);
        a.iter().any(|a| !a.2.is_nan()).then(|| {
            let r = runs(&a, o).into_iter().map(|[f, t, g]| Intercept { dari: f, ke: t, gt: g, p: l.titik((f + t) / 2.0), cos: 0.0 }).collect();
            (i, a, r)
        })
    }).collect();
    let semua: Vec<(P3, f64)> = isi.iter().flat_map(|x| &x.2).map(|r| (r.p, r.gt.max(1e-3))).collect();
    let (mut arah, mut c) = ([70.0, 135.0], b.lubang.iter().fold([0.0; 3], |c, l| [0, 1, 2].map(|i| c[i] + l.collar[i] / b.lubang.len() as f64)));
    if !semua.is_empty() {
        let (p, m) = sebaran(semua.iter().copied());
        let (v, e) = eigen(m);
        let n = satuan(e[terkecil(&v)]);
        let n = if n[2] < 0.0 { n.map(|x| -x) } else { n };
        (arah, c) = ([n[2].min(1.0).acos().to_degrees(), (n[0].atan2(n[1]).to_degrees() + 360.0) % 360.0], p);
    }
    let [dip, ddir] = o.bidang.unwrap_or(arah);
    let v = Vein::baru(dip, ddir, c);
    let (mut h, mut lewat) = (vec![], 0);
    for (i, a, mut ic) in isi {
        let l = &b.lubang[i];
        if !ic.is_empty() {
            let mut t = Tembus { lubang: i, ic: vec![], gt_semu: 0.0, gt: 0.0, panjang: 0.0, tebal: 0.0, p: [0.0; 3] };
            let mut bobot = 0.0;
            for r in &mut ic {
                let m = (r.dari + r.ke) / 2.0;
                r.cos = kali(satuan(selisih(l.titik((m + 0.5).min(l.dasar)), l.titik((m - 0.5).max(0.0)))), v.n).abs();
                let (p, w) = (r.ke - r.dari, r.gt.max(1e-6));
                t.gt_semu += r.gt;
                t.gt += r.gt * r.cos;
                t.panjang += p;
                t.tebal += p * r.cos;
                (0..3).for_each(|k| t.p[k] += w * r.p[k]);
                bobot += w;
            }
            t.p = t.p.map(|x| x / bobot);
            t.ic = ic;
            h.push(t);
            continue;
        }
        // GT 0 di titik tembus bidang acuan, atau titik terdekat dalam toleransi
        let (mut baik, mut lalu): (Option<(P3, f64)>, Option<[f64; 3]>) = (None, None);
        for a in a.iter().filter(|a| !a.2.is_nan()) {
            let m = (a.0 + a.1) / 2.0;
            let p = l.titik(m);
            let s = kali(selisih(p, c), v.n);
            if let Some([s0, m0, p0]) = lalu
                && (s == 0.0 || (s > 0.0) != (s0 > 0.0))
                && m - m0 <= (a.1 - a.0 + p0 + 0.01).max(3.0)
            {
                baik = Some((l.titik(m0 + (m - m0) * s0 / (s0 - s)), 0.0));
            }
            if s.abs() <= o.toleransi && baik.is_none_or(|b| b.1 > 0.0 && s.abs() < b.1) {
                baik = Some((p, s.abs()));
            }
            lalu = Some([s, m, a.1 - a.0]);
        }
        match baik {
            Some((p, _)) => h.push(Tembus { lubang: i, ic: vec![], gt_semu: 0.0, gt: 0.0, panjang: 0.0, tebal: 0.0, p }),
            None => lewat += 1,
        }
    }
    Some(Hasil { a: o.clone(), v, h, lewat })
}

/// Bidang long section: mendatar searah azimuth, tegak = RL (vertikal) atau jarak naik-dip.
#[derive(Debug, Clone, Copy)]
pub struct Bingkai {
    pub az: f64,
    pub dip: f64,
    u: P3,
    v: P3,
    n: P3,
    c: P3,
    pub tegak: bool,
}
impl Bingkai {
    pub fn baru(vein: &Vein, az: f64, dip: f64) -> Bingkai {
        let q = Vein::baru(dip, (az + 90.0) % 360.0, vein.c);
        let v = q.t.map(|x| -x);
        Bingkai { az, dip, u: q.s, v, n: silang(q.s, v), c: vein.c, tegak: dip >= 89.999 }
    }
    pub fn ke(&self, p: P3) -> [f64; 2] {
        let e = selisih(p, self.c);
        [kali(e, self.u), if self.tegak { p[2] } else { kali(e, self.v) }]
    }
    pub fn dari(&self, q: [f64; 2]) -> P3 {
        if self.tegak {
            return [self.c[0] + q[0] * self.u[0], self.c[1] + q[0] * self.u[1], q[1]];
        }
        [0, 1, 2].map(|i| self.c[i] + q[0] * self.u[i] + q[1] * self.v[i])
    }
    /// Titik long section dijatuhkan ke bidang vein sepanjang normal long section.
    pub fn di_vein(&self, q: [f64; 2], v: &Vein) -> P3 {
        let (p, d) = (self.dari(q), kali(v.n, self.n));
        if d.abs() < 0.15 {
            return p;
        }
        let t = -kali(v.n, selisih(p, v.c)) / d;
        [0, 1, 2].map(|i| p[i] + t * self.n[i])
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AturanLs {
    /// azimuth dan dip bidang long section
    pub az: f64,
    pub dip: f64,
    /// range; 0 = otomatis dari jarak antar bor
    pub r: [f64; 2],
    pub sudut: f64,
    pub nugget: f64,
}
#[derive(Debug, Clone)]
pub struct Long {
    pub b: Bingkai,
    /// letak tiap `Hasil::h`
    pub p: Vec<[f64; 2]>,
    pub asal: [f64; 2],
    pub n: [usize; 2],
    pub res: f64,
    pub r: [f64; 2],
    /// GT per simpul, baris demi baris dari bawah; NaN = di luar jangkauan
    pub z: Vec<f64>,
}
/// Median jarak tetangga terdekat dari paling banyak `maks` contoh.
fn jarak_tengah(p: &[[f64; 2]], maks: usize) -> f64 {
    let mut o: Vec<f64> = (0..p.len()).step_by((p.len() / maks).max(1)).map(|i| p.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, q)| (p[i][0] - q[0]).hypot(p[i][1] - q[1])).filter(|d| *d > 0.01).fold(1e18, f64::min)).filter(|m| *m < 1e18).collect();
    o.sort_by(f64::total_cmp);
    o.get(o.len() / 2).copied().unwrap_or(10.0)
}
/// `ogLS`; `None` bila bornya kurang dari tiga.
pub fn long(h: &Hasil, a: &AturanLs) -> Option<Long> {
    let b = Bingkai::baru(&h.v, a.az, a.dip);
    let p: Vec<[f64; 2]> = h.h.iter().map(|h| b.ke(h.p)).collect();
    if p.len() < 3 {
        return None;
    }
    let med = jarak_tengah(&p, 400);
    let r1 = if a.r[0] > 0.0 { a.r[0] } else { (4.0 * med).max(10.0) };
    let r = [r1, if a.r[1] > 0.0 { a.r[1] } else { r1 }];
    let mg = r[0].min(r[1]) * 0.5;
    let k = [0, 1].map(|i| p.iter().fold([1e18, -1e18], |k: [f64; 2], q| [k[0].min(q[i]), k[1].max(q[i])])).map(|k| [k[0] - mg, k[1] + mg]);
    let mut res = (med / 3.0).max(0.5);
    while ((k[0][1] - k[0][0]) / res + 1.0) * ((k[1][1] - k[1][0]) / res + 1.0) > 250_000.0 {
        res *= 1.25;
    }
    let n = k.map(|k| ((k[1] - k[0]) / res).floor() as usize + 1);
    let (s, c) = a.sudut.to_radians().sin_cos();
    let putar = [[c / r[0], s / r[0]], [-s / r[1], c / r[1]]];
    let pusat = k.map(|k| (k[0] + k[1]) / 2.0);
    let iso: Vec<[f64; 2]> = p.iter().map(|q| putar.map(|m| m[0] * (q[0] - pusat[0]) + m[1] * (q[1] - pusat[1]))).collect();
    let nilai: Vec<f64> = h.h.iter().map(|h| (h.gt + 1.0).ln()).collect();
    let asal = k.map(|k| k[0]);
    let z = Rbf { titik: &iso, nilai: &nilai, putar, pusat, asal, n, res, k: 20, alpha: 3.0, nugget: a.nugget, jepit: None }.penuh();
    Some(Long { b, p, asal, n, res, r, z: z.into_iter().map(|v| (v as f64).exp() - 1.0).map(|v| if v < 0.0 { 0.0 } else { v }).collect() })
}
/// `ogIdx`: nilai GT menjadi indeks kelas kontinu; batas kelas tepat di bilangan bulat.
pub fn indeks_gt(v: f64, b: &[f64]) -> f64 {
    if v <= b[0] {
        return v / b[0];
    }
    match b.windows(2).position(|w| v <= w[1]) {
        Some(i) => 1.0 + i as f64 + (v - b[i]) / (b[i + 1] - b[i]),
        None => b.len() as f64 + ((v - b[b.len() - 1]) / b[b.len() - 1]).min(1.0),
    }
}
/// Warna `OGCS` untuk pecahan 0 sampai 1.
pub fn warna_gt(f: f64) -> [u8; 3] {
    const W: [(f64, [u8; 3]); 7] = [(0.0, [0x2b, 0x3a, 0x8c]), (0.2, [0x2c, 0x7b, 0xb6]), (0.4, [0xab, 0xd9, 0xe9]), (0.55, [0xff, 0xff, 0xbf]), (0.75, [0xfd, 0xae, 0x61]), (0.9, [0xe8, 0x59, 0x0c]), (1.0, [0xb2, 0x18, 0x2b])];
    let f = f.clamp(0.0, 1.0);
    let i = W.windows(2).position(|w| f <= w[1].0).unwrap_or(5);
    let t = (f - W[i].0) / (W[i + 1].0 - W[i].0);
    [0, 1, 2].map(|k| (W[i].1[k] as f64 + (W[i + 1].1[k] as f64 - W[i].1[k] as f64) * t).round() as u8)
}
/// Angka positif dari teks "0,5; 1; 2" atau "0.5, 1, 2", dari kecil ke besar.
pub fn daftar_angka(t: &str) -> Vec<f64> {
    // koma desimal hanya bila pemisahnya titik koma; selain itu koma = pemisah seperti di HTML
    let t = if t.contains(';') { t.replace(',', ".") } else { t.replace(',', " ") };
    let mut o: Vec<f64> = t.split(|c: char| c == ';' || c.is_whitespace()).filter_map(|x| x.parse().ok()).filter(|v: &f64| v.is_finite() && *v > 0.0).collect();
    o.sort_by(f64::total_cmp);
    o.dedup();
    o
}
/// `ogCls` tanpa kelas ketikan: batas kelas GT, paling banyak enam.
pub fn kelas_gt(maks: f64) -> Vec<f64> {
    let b: Vec<f64> = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0].into_iter().filter(|v| *v < maks).collect();
    if b.is_empty() { vec![maks / 2.0] } else { b[b.len().saturating_sub(6)..].to_vec() }
}

/// Sumbu ore shoot.
#[derive(Debug, Clone, PartialEq)]
pub struct Sumbu {
    pub plunge: f64,
    pub trend: f64,
    pub pitch: f64,
    pub p: [P3; 2],
}
impl Sumbu {
    pub fn panjang(&self) -> f64 {
        let e = selisih(self.p[1], self.p[0]);
        kali(e, e).sqrt()
    }
    fn arah(l: P3, v: &Vein) -> (P3, Sumbu) {
        let l = satuan(l);
        let l = if l[2] > 0.0 { l.map(|x| -x) } else { l };
        (l, Sumbu { plunge: (-l[2]).min(1.0).asin().to_degrees(), trend: (l[0].atan2(l[1]).to_degrees() + 360.0) % 360.0, pitch: v.pitch(l), p: [[0.0; 3]; 2] })
    }
    /// `ogAxisLS`: garis yang digambar di long section, arahnya di bidang vein.
    pub fn gambar(b: &Bingkai, v: &Vein, q: [[f64; 2]; 2]) -> Sumbu {
        let d = selisih(b.dari(q[1]), b.dari(q[0]));
        let l = silang(v.n, silang(d, b.n));
        let l = if kali(l, l) < 1e-18 { d } else { l };
        Sumbu { p: q.map(|q| b.di_vein(q, v)), ..Sumbu::arah(l, v).1 }
    }
}
/// `ogAuto`: arah kemenerusan GT terbaik di bidang vein. Hasil kedua = rasio anisotropi. `None` bila bor ber-GT kurang dari lima.
pub fn usul_sumbu(h: &Hasil) -> Option<(Sumbu, f64)> {
    let v = &h.v;
    if h.h.iter().filter(|h| h.gt > 0.0).count() < 5 {
        return None;
    }
    let mut p: Vec<([f64; 2], f64)> = h.h.iter().map(|h| { let e = selisih(h.p, v.c); ([kali(e, v.s), kali(e, v.t)], (h.gt + 1.0).ln()) }).collect();
    if p.len() > 1500 {
        let st = p.len() as f64 / 1500.0;
        p = (0..1500).map(|q| p[(q as f64 * st) as usize]).collect();
    }
    let med = jarak_tengah(&p.iter().map(|p| p.0).collect::<Vec<_>>(), 300);
    let (mut s, mut c) = ([0.0; 36], [0.0; 36]);
    for (i, a) in p.iter().enumerate() {
        for b in &p[i + 1..] {
            let (x, y) = (b.0[0] - a.0[0], b.0[1] - a.0[1]);
            let d = x.hypot(y);
            if d < 0.5 * med || d > 4.5 * med {
                continue;
            }
            let (az, g) = (y.atan2(x).to_degrees().rem_euclid(180.0), 0.5 * (a.1 - b.1).powi(2));
            for k in 0..36 {
                let q = (az - k as f64 * 5.0).abs();
                if q.min(180.0 - q) <= 12.5 {
                    s[k] += g;
                    c[k] += 1.0;
                }
            }
        }
    }
    let g: [Option<f64>; 36] = std::array::from_fn(|k| (c[k] >= 20.0).then(|| s[k] / c[k]));
    let g: [Option<f64>; 36] = std::array::from_fn(|k| {
        let l: Vec<f64> = [g[(k + 35) % 36], g[k], g[(k + 1) % 36]].into_iter().flatten().collect();
        (!l.is_empty()).then(|| l.iter().sum::<f64>() / l.len() as f64)
    });
    let mut baik: Option<usize> = None;
    for (k, x) in g.iter().enumerate() {
        if let Some(x) = x
            && baik.is_none_or(|b| *x < g[b].unwrap())
        {
            baik = Some(k);
        }
    }
    let k = baik?;
    let (sn, cs) = (k as f64 * 5.0).to_radians().sin_cos();
    let l = satuan([0, 1, 2].map(|i| cs * v.s[i] + sn * v.t[i]));
    // letak: pusat bor ber-GT seperempat teratas; panjang: sebarannya searah sumbu
    let mut gt: Vec<f64> = h.h.iter().map(|h| h.gt).filter(|g| *g > 0.0).collect();
    gt.sort_by(f64::total_cmp);
    let batas = gt[(gt.len() as f64 * 0.75) as usize];
    let atas: Vec<&Tembus> = h.h.iter().filter(|h| h.gt > 0.0 && h.gt >= batas).collect();
    let w: f64 = atas.iter().map(|h| h.gt).sum();
    let c = [0, 1, 2].map(|i| atas.iter().map(|h| h.gt * h.p[i]).sum::<f64>() / w);
    let r = atas.iter().map(|h| kali(selisih(h.p, c), l)).fold([1e18, -1e18], |r: [f64; 2], x| [r[0].min(x), r[1].max(x)]);
    let setengah = (r[1] - r[0]).max(20.0) / 2.0;
    let (l, u) = Sumbu::arah(l, v);
    let rasio = match (g[(k + 18) % 36], g[k]) {
        (Some(a), Some(b)) if b > 0.0 => a / b,
        _ => 1.0,
    };
    Some((Sumbu { p: [-setengah, setengah].map(|s| [0, 1, 2].map(|i| c[i] + l[i] * s)), ..u }, rasio))
}

#[derive(Debug, Clone, PartialEq)]
pub struct AturanShell {
    pub unsur: usize,
    pub cut: Vec<f64>,
    /// `true` = indikator dengan peluang `ambang`, `false` = kadar (log)
    pub indikator: bool,
    pub ambang: f64,
    pub komposit: f64,
    /// dip, dip azimuth, pitch sumbu terpanjang
    pub arah: [f64; 3],
    pub r: [f64; 3],
    pub nugget: f64,
    /// 0 = otomatis
    pub res: f64,
}
#[derive(Debug, Clone)]
pub struct Shell {
    pub cut: f64,
    /// koordinat asli
    pub m: Mesh,
    pub volume: f64,
    /// sampel ≥ cut-off, di antaranya di dalam; sampel di bawahnya, di antaranya di dalam
    pub cek: [usize; 4],
}
/// `ogGsPts`: komposit sepanjang `cl` meter dari assay.
pub fn komposit(b: &Bor, unsur: usize, cl: f64) -> Vec<(P3, f64)> {
    let mut o = vec![];
    // HTML mengurutkan lubang menurut assay terakhir lebih dulu; urutannya memengaruhi pilihan tetangga berjarak sama
    for l in b.lubang.iter().rev() {
        let a: Vec<Selang> = selang(l, unsur).into_iter().filter(|a| !a.2.is_nan()).collect();
        let Some(f0) = a.first().map(|a| a.0) else { continue };
        if cl <= 0.0 {
            o.extend(a.iter().map(|a| (l.titik((a.0 + a.1) / 2.0), a.2)));
            continue;
        }
        let (mut jml, mut pj, mut kini) = (0.0, 0.0, 0.0);
        let mut tutup = |k: f64, jml: f64, pj: f64| {
            if pj >= cl * 0.5 {
                o.push((l.titik((f0 + (k + 0.5) * cl).min(l.dasar)), jml / pj));
            }
        };
        for a in a {
            let mut f = a.0;
            while f < a.1 - 1e-9 {
                let k = ((f - f0) / cl + 1e-9).floor();
                let e = a.1.min(f0 + (k + 1.0) * cl);
                if k != kini {
                    tutup(kini, jml, pj);
                    (jml, pj, kini) = (0.0, 0.0, k);
                }
                jml += a.2 * (e - f);
                pj += e - f;
                f = e;
            }
        }
        tutup(kini, jml, pj);
    }
    o
}
/// `ogShell`. Hasil kedua: ukuran grid.
pub fn shell(b: &Bor, a: &AturanShell) -> Result<(Vec<Shell>, f64), String> {
    let p = komposit(b, a.unsur, a.komposit);
    if p.len() < 10 {
        return Err("Data assay unsur ini belum cukup untuk grade shell.".into());
    }
    let v = Vein::baru(a.arah[0], a.arah[1], [0.0; 3]);
    let (s, c) = a.arah[2].to_radians().sin_cos();
    let sumbu = [[0, 1, 2].map(|i| c * v.s[i] + s * v.t[i]), [0, 1, 2].map(|i| -s * v.s[i] + c * v.t[i]), v.n];
    let r = [a.r[0].max(0.5), a.r[1].max(0.5), a.r[2].max(0.2)];
    let putar = [0, 1, 2].map(|k| sumbu[k].map(|x| x / r[k]));
    let mg = r[2].min(4.0);
    let k = [0, 1, 2].map(|i| p.iter().fold([1e18, -1e18], |k: [f64; 2], q| [k[0].min(q.0[i]), k[1].max(q.0[i])])).map(|k| [k[0] - mg, k[1] + mg]);
    let vol: f64 = k.iter().map(|k| k[1] - k[0]).product();
    let mut res = if a.res > 0.0 { a.res } else { (r[2].min(10.0) / 2.0).max(1.0) };
    while vol / (res * res * res) > 3e6 {
        res *= 1.15;
    }
    let n = k.map(|k| ((k[1] - k[0]) / res).floor() as usize + 2);
    let (asal, pusat) = (k.map(|k| k[0]), k.map(|k| (k[0] + k[1]) / 2.0));
    let iso: Vec<P3> = p.iter().map(|q| { let e = selisih(q.0, pusat); putar.map(|m| kali(m, e)) }).collect();
    let titik: Vec<P3> = p.iter().map(|q| q.0).collect();
    let log = |v: f64| (v.max(0.0) + 0.001).ln();
    let kerja: Vec<(Vec<f64>, Vec<f64>)> = if a.indikator { a.cut.iter().map(|c| (vec![*c], p.iter().map(|q| (q.1 >= *c) as u8 as f64).collect())).collect() } else { vec![(a.cut.clone(), p.iter().map(|q| log(q.1)).collect())] };
    let mut o = vec![];
    for (cut, nilai) in kerja {
        let ambang: Vec<f64> = cut.iter().map(|c| if a.indikator { a.ambang.clamp(0.01, 0.99) } else { log(*c) }).collect();
        let luar = if a.indikator { 0.0 } else { nilai.iter().copied().fold(1e18, f64::min) - 1.0 };
        let g = Rbf { titik: &iso, nilai: &nilai, putar, pusat, asal, n, res, k: 16, alpha: 3.0, nugget: a.nugget, jepit: a.indikator.then_some([0.0, 1.0]) };
        let (v, _) = g.dekat_permukaan(&ambang, &titik);
        for (cut, t) in cut.into_iter().zip(ambang) {
            let (mut m, dalam) = g.permukaan(&v, t, luar);
            m.nama = format!("Grade shell {} ≥ {}", b.unsur[a.unsur], js::angka(cut));
            m.v.iter_mut().for_each(|p| (0..2).for_each(|i| p[i] += b.offset[i]));
            let mut cek = [0; 4];
            for q in &p {
                let i = if q.1 >= cut { 0 } else { 2 };
                cek[i] += 1;
                cek[i + 1] += (g.di(&v, q.0, luar) >= t) as usize;
            }
            o.push(Shell { cut, m, volume: dalam as f64 * res * res * res, cek });
        }
    }
    Ok((o, res))
}
/// `ogAxCsv`: sumbu shoot, `(nama, dip dan dip azimuth vein, sumbu)`.
pub fn csv_sumbu(b: &Bor, l: &[(String, [f64; 2], Sumbu)]) -> String {
    let f = js::to_fixed;
    let mut o = vec!["No,X,Y,Z,Dip,Dip_Azimuth,Plunge,Trend,Pitch,Keterangan".to_string()];
    for (i, (n, v, s)) in l.iter().enumerate() {
        let c = [0, 1, 2].map(|k| (s.p[0][k] + s.p[1][k]) / 2.0 + if k < 2 { b.offset[k] } else { 0.0 });
        o.push(format!("{},{},{},{},{},{},{},{},{},\"Ore Geometry: {}\"", i + 1, f(c[0], 2), f(c[1], 2), f(c[2], 2), f(v[0], 1), f(v[1], 1), f(s.plunge, 1), f(s.trend, 1), f(s.pitch, 1), n.replace('"', "'")));
    }
    "\u{feff}".to_string() + &o.join("\r\n")
}
/// `ogIcCsv`
pub fn csv(b: &Bor, h: &Hasil) -> String {
    let f = js::to_fixed;
    let mut o = vec!["HoleID,From,To,Panjang_semu,Kadar_rata2,GT_semu,Cos_ke_normal,GT_sebenarnya,X,Y,Z".to_string()];
    let letak = |p: P3| format!("{},{},{}", f(p[0] + b.offset[0], 2), f(p[1] + b.offset[1], 2), f(p[2], 2));
    for t in &h.h {
        let id = &b.lubang[t.lubang].id;
        if t.ic.is_empty() {
            o.push(format!("{id},,,0,0,0,,0,{}", letak(t.p)));
        }
        o.extend(t.ic.iter().map(|r| {
            let p = r.ke - r.dari;
            format!("{id},{},{},{},{},{},{},{},{}", js::angka(r.dari), js::angka(r.ke), f(p, 2), f(r.gt / p, 3), f(r.gt, 3), f(r.cos, 3), f(r.gt * r.cos, 3), letak(r.p))
        }));
    }
    "\u{feff}".to_string() + &o.join("\r\n")
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn kelas_dan_warna() {
        assert_eq!((daftar_angka("0.5, 1, 2"), daftar_angka("2; 0,5; x; -1")), (vec![0.5, 1.0, 2.0], vec![0.5, 2.0]));
        assert_eq!(kelas_gt(3.0), [0.5, 1.0, 2.0]);
        assert_eq!([0.25, 0.5, 1.5, 4.0].map(|v| indeks_gt(v, &[0.5, 1.0, 2.0])), [0.5, 1.0, 2.5, 4.0]);
        assert_eq!([warna_gt(0.0), warna_gt(0.1), warna_gt(1.0)], [[0x2b, 0x3a, 0x8c], [0x2c, 0x5b, 0xa1], [0xb2, 0x18, 0x2b]]);
    }
}
