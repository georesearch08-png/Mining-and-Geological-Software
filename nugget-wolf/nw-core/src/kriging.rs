//! Ordinary kriging multi-pass per domain, blok dari wireframe, dan penyetelan jumlah maksimum komposit terhadap target f.
use crate::data::{Blok, Komposit};
use crate::dukungan::rata_var;
use crate::hitung::{MIN_BLOK, MIN_KOMPOSIT, DataDomain, Par, Tanda, dekat_blok, satuan};
use crate::padat::Padat;
use crate::pohon::Pohon;
use crate::vario::Variogram;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Satu pass pencarian.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pas {
    /// jari-jari sepanjang tiap sumbu variogram, dalam kelipatan range
    pub radius: f64,
    pub min: usize,
    pub maks: usize,
    /// maksimum komposit per lubang bor; 0 = tanpa batas
    pub per_lubang: usize,
}
pub fn pas_bawaan() -> Vec<Pas> {
    [0.5, 1.0, 3.0].map(|radius| Pas { radius, min: 3, maks: 16, per_lubang: 4 }).into()
}
/// Bentuk deposit, untuk nilai awal pencarian.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tipe {
    Vein,
    Laterit,
}
/// Pass awal menurut tipe deposit. Laterit: lapisan tipis dengan bor tegak, jadi radius pass pertama satu range penuh dan
/// paling banyak dua komposit per lubang, supaya setiap blok ditaksir dari lebih dari satu lubang.
pub fn pas_tipe(t: Tipe) -> Vec<Pas> {
    match t {
        Tipe::Vein => pas_bawaan(),
        Tipe::Laterit => [1.0, 2.0, 3.0].map(|radius| Pas { radius, min: 3, maks: 16, per_lubang: 2 }).into(),
    }
}
/// Batas `maks`, juga jumlah terbanyak yang dicoba saat menyetel.
pub const MAKS: usize = 40;
/// komposit terdekat yang diperiksa sebelum batas per lubang
const CARI: usize = 200;
/// titik per sisi blok
const SISI: usize = 4;
const MAKS_SEL: f64 = 2e7;

/// Cholesky di tempat (segitiga bawah), matriks m x m.
pub(crate) fn cholesky(a: &mut [f64], m: usize) {
    for j in 0..m {
        for i in j..m {
            let mut s = a[i * m + j];
            for k in 0..j {
                s -= a[i * m + k] * a[j * m + k];
            }
            a[i * m + j] = if i == j { s.max(1e-10).sqrt() } else { s / a[j * m + j] };
        }
    }
}
/// b <- L^-1 b
pub(crate) fn maju(l: &[f64], m: usize, b: &mut [f64]) {
    for i in 0..m {
        b[i] = (b[i] - (0..i).map(|k| l[i * m + k] * b[k]).sum::<f64>()) / l[i * m + i];
    }
}
/// Titik tengah `sisi`^3 sel di dalam blok.
pub(crate) fn titik_blok(p: [f64; 3], uk: [f64; 3], sisi: usize) -> Vec<[f64; 3]> {
    (0..sisi * sisi * sisi)
        .map(|q| [q % sisi, q / sisi % sisi, q / sisi / sisi])
        .map(|q| [0, 1, 2].map(|i| p[i] + ((q[i] as f64 + 0.5) / sisi as f64 - 0.5) * uk[i]))
        .collect()
}
/// `f` untuk setiap nomor, dibagi ke semua inti prosesor; urutan hasil tetap.
#[cfg(target_arch = "wasm32")]
pub(crate) fn sejajar<T>(ini: &[usize], f: impl Fn(usize) -> T) -> Vec<T> {
    ini.iter().map(|&i| f(i)).collect()
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn sejajar<T: Send>(ini: &[usize], f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get());
    let f = &f;
    std::thread::scope(|s| {
        let h: Vec<_> = ini.chunks(ini.len().div_ceil(n).max(1)).map(|c| s.spawn(move || c.iter().map(|&i| f(i)).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|h| h.join().expect("thread hitung")).collect()
    })
}

/// Blok seukuran `uk` yang titik tengahnya di dalam wireframe; tepi blok berada di kelipatan ukurannya.
pub fn blok_dari_wireframe(w: &[Padat], uk: [f64; 3]) -> Result<Vec<Blok>, String> {
    if w.is_empty() {
        return Err("belum ada wireframe".into());
    }
    if uk.iter().any(|x| !x.is_finite() || *x <= 0.0) {
        return Err("ukuran blok harus lebih dari 0".into());
    }
    let mut ada = HashSet::new();
    let mut o = vec![];
    for w in w {
        let (a, n): (Vec<f64>, Vec<f64>) = (0..3).map(|i| ((w.kotak[0][i] / uk[i]).floor(), (w.kotak[1][i] / uk[i]).ceil() - (w.kotak[0][i] / uk[i]).floor())).unzip();
        if n.iter().product::<f64>() > MAKS_SEL {
            return Err(format!("{}: blok terlalu kecil untuk wireframe sebesar ini", w.nama));
        }
        for z in 0..n[2] as i64 {
            for y in 0..n[1] as i64 {
                for x in 0..n[0] as i64 {
                    let s = [a[0] as i64 + x, a[1] as i64 + y, a[2] as i64 + z];
                    let p = [0, 1, 2].map(|i| (s[i] as f64 + 0.5) * uk[i]);
                    if w.memuat(p) && ada.insert(s) {
                        o.push(Blok { p, uk, kadar: None, domain: w.nama.clone(), pas: String::new(), density: None });
                    }
                }
            }
        }
    }
    if o.is_empty() { Err("tidak ada titik tengah blok di dalam wireframe; coba blok yang lebih kecil".into()) } else { Ok(o) }
}

struct Domain {
    v: Variogram,
    pas: Vec<Pas>,
    sumbu: [[f64; 3]; 3],
    data: Vec<[f64; 3]>,
    kadar: Vec<f64>,
    /// nomor lubang bor; None = tanpa Hole ID
    lubang: Vec<Option<usize>>,
    pohon: Pohon,
}
impl Domain {
    /// Pass pertama yang cukup datanya, dan taksiran untuk `maks` = 1, 2, 3, ... dari komposit yang lolos.
    ///
    /// Urutan komposit tetap (dari yang terdekat), jadi satu faktorisasi Cholesky melayani semua `maks`: dengan u = L^-1 c,
    /// v = L^-1 1, w = L^-1 z, taksiran OK = u.w + v.w (1 - u.v) / v.v pada m unsur pertama.
    fn taksir(&self, p: [f64; 3], uk: [f64; 3], cukup: usize) -> Option<(usize, Vec<f64>)> {
        let q = satuan(&self.v, &self.sumbu, p);
        let dekat = self.pohon.terdekat_n(q, CARI);
        let jarak: Vec<f64> = dekat.iter().map(|&i| satuan(&self.v, &self.sumbu, self.data[i])).map(|a| (0..3).map(|k| (a[k] - q[k]) * (a[k] - q[k])).sum::<f64>().sqrt()).collect();
        let (no, l) = self.pas.iter().enumerate().find_map(|(no, x)| {
            let mut n: HashMap<usize, usize> = HashMap::new();
            let l: Vec<usize> = dekat
                .iter()
                .zip(&jarak)
                .take_while(|a| *a.1 <= x.radius)
                .filter(|(i, _)| match self.lubang[**i] {
                    Some(h) if x.per_lubang > 0 => {
                        let n = n.entry(h).or_default();
                        *n += 1;
                        *n <= x.per_lubang
                    }
                    _ => true,
                })
                .map(|a| *a.0)
                .take(cukup.max(x.maks))
                .collect();
            (l.len() >= x.min.max(1)).then_some((no, l))
        })?;
        let m = l.len();
        let kov = |a: [f64; 3], b: [f64; 3]| self.v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], &self.sumbu);
        let mut k = vec![0.0; m * m];
        for i in 0..m {
            for j in 0..=i {
                k[i * m + j] = kov(self.data[l[i]], self.data[l[j]]);
            }
            k[i * m + i] += self.v.nugget + 1e-9 * self.v.sill();
        }
        cholesky(&mut k, m);
        let titik = titik_blok(p, uk, SISI);
        let mut u: Vec<f64> = l.iter().map(|&i| titik.iter().map(|t| kov(*t, self.data[i])).sum::<f64>() / titik.len() as f64).collect();
        let mut v = vec![1.0; m];
        let mut w: Vec<f64> = l.iter().map(|&i| self.kadar[i]).collect();
        [&mut u, &mut v, &mut w].into_iter().for_each(|b| maju(&k, m, b));
        let (mut uw, mut vw, mut uv, mut vv) = (0.0, 0.0, 0.0, 0.0);
        let e = (0..m)
            .map(|i| {
                uw += u[i] * w[i];
                vw += v[i] * w[i];
                uv += u[i] * v[i];
                vv += v[i] * v[i];
                // bobot negatif bisa membuat kadar di bawah nol
                (uw + vw * (1.0 - uv) / vv).max(0.0)
            })
            .collect();
        Some((no, e))
    }
}

fn periksa(p: &[Pas]) -> Result<(), String> {
    if p.is_empty() {
        return Err("belum ada pass".into());
    }
    for (i, x) in p.iter().enumerate() {
        if !(x.radius.is_finite() && x.radius > 0.0) {
            return Err(format!("radius pass {} harus lebih dari 0", i + 1));
        }
        if x.min == 0 || x.min > x.maks || x.maks > MAKS {
            return Err(format!("pass {}: minimum harus 1 sampai maksimum, dan maksimum paling banyak {MAKS}", i + 1));
        }
    }
    Ok(())
}

/// Kriging bertahap, supaya layar tetap hidup selama berjalan.
pub struct Kriging {
    par: Par,
    /// mencari `maks` terbaik lebih dulu
    setel: bool,
    /// nomor domain, blok (dan komposit terdekatnya), pencarian
    domain: Vec<(u16, DataDomain, Domain)>,
    kini: (usize, usize),
    /// taksiran domain yang sedang dikerjakan
    antre: Vec<Option<(usize, Vec<f64>)>>,
    uk: Vec<([f64; 3], [f64; 3])>,
    nama: Vec<String>,
    /// kadar dan nomor pass per blok
    pub hasil: Vec<Option<(f64, usize)>>,
    pub lewat: Vec<(String, String)>,
}
impl Kriging {
    pub fn siapkan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, setel: bool) -> Result<Kriging, String> {
        let mut o = Kriging { par: par.clone(), setel, domain: vec![], kini: (0, 0), antre: vec![], uk: b.iter().map(|b| (b.p, b.uk)).collect(), nama: t.nama.clone(), hasil: vec![None; b.len()], lewat: vec![] };
        let mut no: HashMap<&str, usize> = HashMap::new();
        for (d, nama) in t.nama.iter().enumerate() {
            let p = o.par.domain.entry(nama.clone()).or_default().clone();
            let c = dekat_blok(k, b, t, d as u16, &p, false);
            let galat = if c.blok.is_empty() {
                Err("tidak ada blok".to_string())
            } else if c.kadar.is_empty() {
                Err("tidak ada komposit".into())
            } else {
                p.vario.periksa().and_then(|_| periksa(&p.pas))
            };
            if let Err(e) = galat {
                o.lewat.push((nama.clone(), e));
                continue;
            }
            let lubang = (0..k.len()).filter(|&i| t.komposit[i] == Some(d as u16)).map(|i| (!k[i].lubang.is_empty()).then(|| { let n = no.len(); *no.entry(&k[i].lubang).or_insert(n) })).collect();
            let sumbu = p.vario.sumbu();
            let pohon = Pohon::baru(c.titik.iter().map(|q| satuan(&p.vario, &sumbu, *q)));
            let x = Domain { v: p.vario, pas: p.pas, sumbu, data: c.titik.clone(), kadar: c.kadar.clone(), lubang, pohon };
            o.domain.push((d as u16, c, x));
        }
        if o.domain.is_empty() {
            return Err(o.lewat.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("; "));
        }
        Ok(o)
    }
    pub fn kemajuan(&self) -> f64 {
        let n: usize = self.domain.iter().map(|d| d.1.blok.len()).sum();
        (self.domain[..self.kini.0].iter().map(|d| d.1.blok.len()).sum::<usize>() + self.kini.1) as f64 / n as f64
    }
    /// Mengerjakan paling banyak `n` blok berikutnya; benar bila semuanya selesai.
    pub fn jalan(&mut self, n: usize) -> bool {
        let Some((d, c, x)) = self.domain.get(self.kini.0) else { return true };
        let nama = &self.nama[*d as usize];
        let p = self.par.domain.get_mut(nama).expect("domain sudah disiapkan");
        let ini: Vec<usize> = (self.kini.1..(self.kini.1 + n).min(c.blok.len())).collect();
        let cukup = if self.setel { MAKS } else { 0 };
        self.antre.extend(sejajar(&ini, |i| { let (p, uk) = self.uk[c.blok[i]]; x.taksir(p, uk, cukup) }));
        self.kini.1 += ini.len();
        if self.kini.1 < c.blok.len() {
            return false;
        }
        let ambil = |e: &[f64], m: usize| e[m.min(e.len()) - 1];
        if self.setel {
            let f = p.vario.faktor_f(self.par.smu);
            for (no, x) in p.pas.iter_mut().enumerate() {
                let l: Vec<(usize, &Vec<f64>)> = self.antre.iter().enumerate().filter_map(|(i, e)| e.as_ref().filter(|e| e.0 == no).map(|e| (i, &e.1))).collect();
                let vol = |i: usize| { let u = self.uk[c.blok[i]].1; u[0] * u[1] * u[2] };
                if l.len() < MIN_BLOK || l.iter().map(|(i, _)| c.dekat[*i]).collect::<HashSet<_>>().len() < MIN_KOMPOSIT {
                    continue;
                }
                let nn = rata_var(l.iter().map(|(i, _)| (c.kadar[c.dekat[*i]], vol(*i)))).1;
                let salah = |m: usize| (rata_var(l.iter().map(|(i, e)| (ambil(e, m), vol(*i)))).1 / nn - f).abs();
                // sama baik: pilih komposit terbanyak
                let baik = (x.min..=MAKS).rev().map(|m| (salah(m), m)).filter(|a| a.0.is_finite()).min_by(|a, b| a.0.total_cmp(&b.0));
                x.maks = baik.map_or(x.maks, |b| b.1);
            }
        }
        for (&i, e) in c.blok.iter().zip(self.antre.drain(..)) {
            self.hasil[i] = e.map(|(no, e)| (ambil(&e, p.pas[no].maks), no));
        }
        self.kini = (self.kini.0 + 1, 0);
        self.kini.0 == self.domain.len()
    }
    /// Parameter yang dipakai; `maks` sudah disetel bila diminta.
    pub fn par(&self) -> &Par {
        &self.par
    }
    /// Menulis kadar dan pass ke block model. Blok yang tidak terjangkau pass mana pun menjadi tanpa kadar.
    pub fn tulis(&self, b: &mut [Blok]) {
        for (b, h) in b.iter_mut().zip(&self.hasil) {
            b.kadar = h.map(|h| h.0);
            b.pas = h.map_or(String::new(), |h| (h.1 + 1).to_string());
        }
    }
}
