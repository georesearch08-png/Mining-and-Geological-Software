//! Ordinary kriging multi-pass per domain, blok dari wireframe, dan penyetelan jumlah maksimum komposit terhadap target f.
use crate::bm::{Sumbu, putar};
use crate::data::{Blok, Komposit};
use crate::dukungan::rata_var;
use crate::hitung::{DataDomain, MIN_BLOK, MIN_KOMPOSIT, Par, ParDomain, Tanda, dekat_blok, satuan};
use crate::kerangka::Kerangka;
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
/// Pass awal menurut tipe deposit. Vein: radius lebih besar dari jarak antar lubang, sebab range vein sering lebih pendek darinya;
/// dengan 0,5 / 1 / 3 x range varians kriging jauh di atas target f. Laterit: lapisan tipis dengan bor tegak, jadi radius pass pertama satu range penuh dan
/// paling banyak dua komposit per lubang, supaya setiap blok ditaksir dari lebih dari satu lubang.
pub fn pas_tipe(t: Tipe) -> Vec<Pas> {
    match t {
        Tipe::Vein => [2.0, 3.0, 4.0].map(|radius| Pas { radius, min: 3, maks: 16, per_lubang: 4 }).into(),
        Tipe::Laterit => [1.0, 2.0, 3.0].map(|radius| Pas { radius, min: 3, maks: 16, per_lubang: 2 }).into(),
    }
}
/// Batas `maks`, juga jumlah terbanyak yang dicoba saat menyetel.
pub const MAKS: usize = 40;
/// komposit terdekat yang diperiksa sebelum batas per lubang
const CARI: usize = 200;
/// satuan `Mutu::jarak`, dalam kelipatan range
const LANGKAH: f64 = 0.02;
/// titik per sisi blok
const SISI: usize = 4;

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
/// Titik tengah `sisi`^3 sel di dalam blok yang sisinya searah sumbu `r`.
pub(crate) fn titik_blok(p: [f64; 3], uk: [f64; 3], sisi: usize, r: &Option<Sumbu>) -> Vec<[f64; 3]> {
    (0..sisi * sisi * sisi)
        .map(|q| [q % sisi, q / sisi % sisi, q / sisi / sisi])
        .map(|q| {
            let d = putar(r, [0, 1, 2].map(|i| ((q[i] as f64 + 0.5) / sisi as f64 - 0.5) * uk[i]));
            [0, 1, 2].map(|i| p[i] + d[i])
        })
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
    crate::kerangka::bangun(w, None, &Kerangka { asal: [0.0; 3], blok: uk, sub: 0, aoi: None, batas: &[], lapangan: None }).map(|x| x.0)
}

/// Mutu taksiran satu blok, untuk klasifikasi dan validasi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mutu {
    pub komposit: u16,
    pub lubang: u16,
    /// varians kriging dalam satuan kadar kuadrat
    pub kv: f32,
    /// slope of regression
    pub sor: f32,
    /// kriging efficiency
    pub ke: f32,
    /// jarak ke komposit terdekat yang dipakai (m)
    pub dekat: f32,
    /// spasi bor setempat: rata-rata jarak mendatar tiap lubang yang dipakai ke lubang terdekatnya; NaN bila kurang dari dua lubang
    pub spasi: f32,
    /// jarak komposit yang dipakai, terurut dari yang terdekat, dan jarak tiap lubangnya; satuan 0,02 x range menurut variogram,
    /// dibulatkan ke atas, 255 = tidak ada atau lebih jauh
    pub jarak: [u8; MAKS],
    pub jarak_lubang: [u8; 20],
}
impl Mutu {
    /// Jumlah komposit dan lubang yang dipakai di dalam `r` x range.
    pub fn dalam(&self, r: f64) -> (usize, usize) {
        let b = (r / LANGKAH + 1e-6).min(254.0) as u8;
        let n = |l: &[u8]| l.iter().filter(|j| **j <= b).count();
        (n(&self.jarak), n(&self.jarak_lubang))
    }
}
/// Satu taksiran: nomor pass, kadar untuk maksimum 1, 2, 3, ... komposit, dan mutu taksiran yang memakai semuanya.
type Taksiran = (usize, Vec<f64>, Mutu);

struct Domain {
    v: Variogram,
    pas: Vec<Pas>,
    sumbu: [[f64; 3]; 3],
    data: Vec<[f64; 3]>,
    kadar: Vec<f64>,
    /// nomor lubang bor; None = tanpa Hole ID
    lubang: Vec<Option<usize>>,
    pohon: Pohon,
    putar: Option<Sumbu>,
    /// pengali varians kriging ke satuan kadar kuadrat
    skala: f64,
}
/// Pengali varians kriging: varians komposit bila sill variogram dinormalisasi ke 1, selain itu 1 (sill sudah dalam satuan kadar kuadrat).
/// Bobot kriging, slope of regression dan kriging efficiency tidak bergantung pada satuan sill.
fn skala_kv(v: &Variogram, kadar: &[f64]) -> f64 {
    let var = rata_var(kadar.iter().map(|z| (*z, 1.0))).1;
    if (v.sill() - 1.0).abs() < 0.005 && var > 0.0 { var } else { 1.0 }
}
impl Domain {
    fn baru(c: &DataDomain, p: &ParDomain, lubang: Vec<Option<usize>>, putar: Option<Sumbu>) -> Domain {
        let sumbu = p.vario.sumbu();
        let pohon = Pohon::baru(c.titik.iter().map(|q| satuan(&p.vario, &sumbu, *q)));
        Domain { v: p.vario.clone(), pas: p.pas.clone(), sumbu, data: c.titik.clone(), kadar: c.kadar.clone(), lubang, pohon, putar, skala: skala_kv(&p.vario, &c.kadar) }
    }
    /// Kovarians rata-rata di dalam blok (atau di satu titik), tanpa nugget.
    fn cbb(&self, uk: [f64; 3], sisi: usize) -> f64 {
        let titik = titik_blok([0.0; 3], uk, sisi, &self.putar);
        let n = (titik.len() * titik.len()) as f64;
        titik.iter().flat_map(|a| titik.iter().map(move |b| [a[0] - b[0], a[1] - b[1], a[2] - b[2]])).map(|h| self.v.kovarians(h, &self.sumbu)).sum::<f64>() / n
    }
    /// Pass pertama yang cukup datanya, dan taksiran untuk `maks` = 1, 2, 3, ... dari komposit yang lolos.
    ///
    /// Urutan komposit tetap (dari yang terdekat), jadi satu faktorisasi Cholesky melayani semua `maks`: dengan u = L^-1 c,
    /// v = L^-1 1, w = L^-1 z, taksiran OK = u.w + v.w (1 - u.v) / v.v pada m unsur pertama.
    /// `buang` = komposit yang tidak boleh dipakai (validasi silang).
    fn taksir(&self, p: [f64; 3], uk: [f64; 3], sisi: usize, cbb: f64, cukup: usize, buang: impl Fn(usize) -> bool) -> Option<Taksiran> {
        let q = satuan(&self.v, &self.sumbu, p);
        let dekat = self.pohon.terdekat_n(q, CARI);
        let jarak: Vec<f64> = dekat.iter().map(|&i| satuan(&self.v, &self.sumbu, self.data[i])).map(|a| (0..3).map(|k| (a[k] - q[k]) * (a[k] - q[k])).sum::<f64>().sqrt()).collect();
        let (no, l) = self.pas.iter().enumerate().find_map(|(no, x)| {
            let mut n: HashMap<usize, usize> = HashMap::new();
            let l: Vec<(usize, f64)> = dekat
                .iter()
                .zip(&jarak)
                .take_while(|a| *a.1 <= x.radius)
                .filter(|(i, _)| !buang(**i))
                .filter(|(i, _)| match self.lubang[**i] {
                    Some(h) if x.per_lubang > 0 => {
                        let n = n.entry(h).or_default();
                        *n += 1;
                        *n <= x.per_lubang
                    }
                    _ => true,
                })
                .map(|a| (*a.0, *a.1))
                .take(cukup.max(x.maks))
                .collect();
            (l.len() >= x.min.max(1)).then_some((no, l))
        })?;
        let (mut jauh, mut jauh_lubang, mut lihat) = ([u8::MAX; MAKS], [u8::MAX; 20], vec![]);
        for (n, (i, j)) in l.iter().enumerate() {
            let j = (j / LANGKAH - 1e-6).ceil().clamp(0.0, 255.0) as u8;
            jauh.iter_mut().skip(n).take(1).for_each(|x| *x = j);
            // komposit tanpa Hole ID dianggap lubang sendiri-sendiri
            if self.lubang[*i].is_none() || !lihat.contains(&self.lubang[*i]) {
                jauh_lubang.iter_mut().skip(lihat.len()).take(1).for_each(|x| *x = j);
                lihat.push(self.lubang[*i]);
            }
        }
        let l: Vec<usize> = l.into_iter().map(|a| a.0).collect();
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
        let titik = titik_blok(p, uk, sisi, &self.putar);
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
        // lambda = K^-1 (c + mu 1): kovarians taksiran dengan blok = u.u + mu u.v, varians taksiran = kovarians itu + mu
        let mu = (1.0 - uv) / vv;
        let kov_tb = u.iter().map(|u| u * u).sum::<f64>() + mu * uv;
        let kv = (cbb - kov_tb + mu).max(0.0);
        let sor = kov_tb / (kov_tb + mu);
        let (lubang, spasi) = self.spasi(&l, p);
        let mutu = Mutu { komposit: m as u16, lubang: lubang as u16, kv: (kv * self.skala) as f32, sor: sor as f32, ke: ((cbb - kv) / cbb) as f32, dekat: self.jarak(l.iter().copied(), p) as f32, spasi: spasi as f32, jarak: jauh, jarak_lubang: jauh_lubang };
        Some((no, e, mutu))
    }
    fn jarak(&self, l: impl Iterator<Item = usize>, p: [f64; 3]) -> f64 {
        l.map(|i| self.data[i]).map(|q| (0..3).map(|k| (q[k] - p[k]) * (q[k] - p[k])).sum::<f64>()).fold(f64::INFINITY, f64::min).sqrt()
    }
    /// Jumlah lubang yang dipakai dan spasi bor setempat, seperti `meSpasi` di GC-Ex Drill Hole: tiap lubang diwakili kompositnya yang
    /// paling dekat ke blok. Komposit tanpa Hole ID dianggap lubang sendiri-sendiri.
    fn spasi(&self, l: &[usize], p: [f64; 3]) -> (usize, f64) {
        let mut w: Vec<(Option<usize>, f64, [f64; 3])> = vec![];
        for &i in l {
            let (h, d) = (self.lubang[i], self.jarak(std::iter::once(i), p));
            match w.iter_mut().find(|w| h.is_some() && w.0 == h) {
                Some(w) if d < w.1 => *w = (h, d, self.data[i]),
                Some(_) => {}
                None => w.push((h, d, self.data[i])),
            }
        }
        let n = w.len();
        if n < 2 {
            return (n, f64::NAN);
        }
        let dekat = |i: usize| (0..n).filter(|&j| j != i).map(|j| libm::hypot(w[i].2[0] - w[j].2[0], w[i].2[1] - w[j].2[1])).fold(f64::INFINITY, f64::min);
        (n, (0..n).map(dekat).sum::<f64>() / n as f64)
    }
}
/// Nomor lubang bor tiap komposit domain `d`; Hole ID kosong = `None`.
fn nomor_lubang<'a>(k: &'a [Komposit], t: &Tanda, d: u16, no: &mut HashMap<&'a str, usize>) -> Vec<Option<usize>> {
    (0..k.len()).filter(|&i| t.komposit[i] == Some(d)).map(|i| (!k[i].lubang.is_empty()).then(|| { let n = no.len(); *no.entry(&k[i].lubang).or_insert(n) })).collect()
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

/// Blok induk tempat sub-blok ditaksir: titik asal kisi dan ukurannya.
pub type Induk = ([f64; 3], [f64; 3]);

/// Satu domain yang siap dikriging.
struct Tugas {
    d: u16,
    c: DataDomain,
    x: Domain,
    /// yang ditaksir: pusat dan ukuran blok, atau blok induknya
    sel: Vec<([f64; 3], [f64; 3])>,
    /// sel milik tiap blok di `c.blok`
    ke: Vec<usize>,
    cbb: HashMap<[u64; 3], f64>,
}

/// Kriging bertahap, supaya layar tetap hidup selama berjalan.
pub struct Kriging {
    par: Par,
    /// mencari `maks` terbaik lebih dulu
    setel: bool,
    domain: Vec<Tugas>,
    /// domain, sel berikutnya, dan apakah `maks` domain itu sedang dicari
    kini: (usize, usize, bool),
    /// taksiran domain yang sedang dikerjakan
    antre: Vec<Option<Taksiran>>,
    uk: Vec<([f64; 3], [f64; 3])>,
    nama: Vec<String>,
    /// kadar dan nomor pass per blok
    pub hasil: Vec<Option<(f64, usize)>>,
    pub mutu: Vec<Option<Mutu>>,
    pub lewat: Vec<(String, String)>,
}
impl Kriging {
    pub fn siapkan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, setel: bool) -> Result<Kriging, String> {
        Self::siapkan_induk(k, b, t, par, setel, None)
    }
    /// Dengan `induk`, sub-blok dalam satu induk dan satu domain mendapat kadar yang sama, yaitu kadar blok induknya.
    pub fn siapkan_induk(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, setel: bool, induk: Option<Induk>) -> Result<Kriging, String> {
        let mut o = Kriging { par: par.clone(), setel, domain: vec![], kini: (0, 0, setel), antre: vec![], uk: b.iter().map(|b| (b.p, b.uk)).collect(), nama: t.nama.clone(), hasil: vec![None; b.len()], mutu: vec![None; b.len()], lewat: vec![] };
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
            let x = Domain::baru(&c, &p, nomor_lubang(k, t, d as u16, &mut no), par.putar);
            let (mut sel, mut ke, mut ada) = (vec![], vec![], HashMap::new());
            for &i in &c.blok {
                let q = match induk {
                    Some((asal, uk)) if (0..3).all(|k| b[i].uk[k] < uk[k] * (1.0 + 1e-9)) => {
                        let d = [0, 1, 2].map(|k| b[i].p[k] - asal[k]);
                        let q = par.putar.map_or(d, |r| [0, 1, 2].map(|k| r[0][k] * d[0] + r[1][k] * d[1] + r[2][k] * d[2]));
                        let s = [0, 1, 2].map(|k| libm::floor(q[k] / uk[k]) as i64);
                        *ada.entry(s).or_insert_with(|| {
                            let g = putar(&par.putar, [0, 1, 2].map(|k| (s[k] as f64 + 0.5) * uk[k]));
                            sel.push(([0, 1, 2].map(|k| asal[k] + g[k]), uk));
                            sel.len() - 1
                        })
                    }
                    _ => {
                        sel.push((b[i].p, b[i].uk));
                        sel.len() - 1
                    }
                };
                ke.push(q);
            }
            let mut cbb = HashMap::new();
            for (_, uk) in &sel {
                cbb.entry(uk.map(f64::to_bits)).or_insert_with(|| x.cbb(*uk, SISI));
            }
            o.domain.push(Tugas { d: d as u16, c, x, sel, ke, cbb });
        }
        if o.domain.is_empty() {
            return Err(o.lewat.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("; "));
        }
        Ok(o)
    }
    pub fn kemajuan(&self) -> f64 {
        let kali = 1 + self.setel as usize;
        let n: usize = self.domain.iter().map(|d| d.sel.len()).sum();
        let lalu = self.domain.get(self.kini.0).map_or(0, |d| if self.setel && !self.kini.2 { d.sel.len() } else { 0 });
        (self.domain[..self.kini.0].iter().map(|d| d.sel.len() * kali).sum::<usize>() + lalu + self.kini.1) as f64 / (n * kali) as f64
    }
    /// Mengerjakan paling banyak `n` blok berikutnya; benar bila semuanya selesai.
    pub fn jalan(&mut self, n: usize) -> bool {
        let Some(g) = self.domain.get_mut(self.kini.0) else { return true };
        let ini: Vec<usize> = (self.kini.1..(self.kini.1 + n).min(g.sel.len())).collect();
        let cukup = if self.kini.2 { MAKS } else { 0 };
        self.antre.extend(sejajar(&ini, |i| { let (p, uk) = g.sel[i]; g.x.taksir(p, uk, SISI, g.cbb[&uk.map(f64::to_bits)], cukup, |_| false) }));
        self.kini.1 += ini.len();
        if self.kini.1 < g.sel.len() {
            return false;
        }
        let nama = &self.nama[g.d as usize];
        let p = self.par.domain.get_mut(nama).expect("domain sudah disiapkan");
        if self.kini.2 {
            let f = p.vario.faktor_f(self.par.smu);
            for (no, x) in p.pas.iter_mut().enumerate() {
                let l: Vec<(usize, &Vec<f64>)> = g.ke.iter().enumerate().filter_map(|(i, s)| self.antre[*s].as_ref().filter(|e| e.0 == no).map(|e| (i, &e.1))).collect();
                let vol = |i: usize| { let u = self.uk[g.c.blok[i]].1; u[0] * u[1] * u[2] };
                if l.len() < MIN_BLOK || l.iter().map(|(i, _)| g.c.dekat[*i]).collect::<HashSet<_>>().len() < MIN_KOMPOSIT {
                    continue;
                }
                let ambil = |e: &[f64], m: usize| e[m.min(e.len()) - 1];
                let nn = rata_var(l.iter().map(|(i, _)| (g.c.kadar[g.c.dekat[*i]], vol(*i)))).1;
                let salah = |m: usize| (rata_var(l.iter().map(|(i, e)| (ambil(e, m), vol(*i)))).1 / nn - f).abs();
                // sama baik: pilih komposit terbanyak
                let baik = (x.min..=MAKS).rev().map(|m| (salah(m), m)).filter(|a| a.0.is_finite()).min_by(|a, b| a.0.total_cmp(&b.0));
                x.maks = baik.map_or(x.maks, |b| b.1);
            }
            // ditaksir sekali lagi dengan `maks` terpilih, supaya mutunya milik taksiran yang dipakai
            g.x.pas = p.pas.clone();
            self.antre.clear();
            self.kini = (self.kini.0, 0, false);
            return false;
        }
        for (&i, s) in g.c.blok.iter().zip(&g.ke) {
            let e = &self.antre[*s];
            self.hasil[i] = e.as_ref().map(|(no, e, _)| (e[e.len() - 1], *no));
            self.mutu[i] = e.as_ref().map(|e| e.2);
        }
        self.antre.clear();
        self.kini = (self.kini.0 + 1, 0, self.setel);
        self.kini.0 == self.domain.len()
    }
    /// Parameter yang dipakai; `maks` sudah disetel bila diminta.
    pub fn par(&self) -> &Par {
        &self.par
    }
    /// Menulis kadar dan pass ke block model. Blok yang tidak terjangkau pass mana pun menjadi tanpa kadar.
    pub fn tulis(&self, b: &mut [Blok]) {
        self.tulis_di(b, |_| true);
    }
    /// Hanya menulis blok yang dipilih `kena`; blok lain tidak disentuh.
    pub fn tulis_di(&self, b: &mut [Blok], kena: impl Fn(usize) -> bool) {
        for (_, (b, h)) in b.iter_mut().zip(&self.hasil).enumerate().filter(|x| kena(x.0)) {
            b.kadar = h.map(|h| h.0);
            b.pas = h.map_or(String::new(), |h| (h.1 + 1).to_string());
        }
    }
}

/// Yang disembunyikan saat menaksir satu komposit dalam validasi silang.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Sembunyi {
    Komposit,
    /// semua komposit di lubang yang sama; lebih ketat, karena komposit tetangga di lubang yang sama sangat mirip
    Lubang,
}
/// Hasil validasi silang satu komposit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Duga {
    /// nomor komposit dan domainnya
    pub i: usize,
    pub domain: u16,
    /// kadar sesudah top-cut
    pub benar: f64,
    /// `None` = tidak terjangkau pass mana pun
    pub taksir: Option<f64>,
    /// varians kriging titik dalam satuan kadar kuadrat, termasuk nugget
    pub kv: f64,
}
/// Validasi silang bertahap: tiap komposit ditaksir dari komposit lain dengan pencarian yang sama seperti blok.
pub struct Silang {
    cara: Sembunyi,
    /// domain, nomor komposit asalnya, kovarians titik
    domain: Vec<(u16, Vec<usize>, Domain, f64)>,
    kini: (usize, usize),
    pub hasil: Vec<Duga>,
    pub lewat: Vec<(String, String)>,
}
impl Silang {
    pub fn siapkan(k: &[Komposit], t: &Tanda, par: &Par, cara: Sembunyi) -> Result<Silang, String> {
        let mut o = Silang { cara, domain: vec![], kini: (0, 0), hasil: vec![], lewat: vec![] };
        let mut no = HashMap::new();
        for (d, nama) in t.nama.iter().enumerate() {
            let p = par.domain.get(nama).cloned().unwrap_or_default();
            let c = dekat_blok(k, &[], t, d as u16, &p, false);
            let galat = if c.kadar.len() < 2 { Err("kurang dari dua komposit".to_string()) } else { p.vario.periksa().and_then(|_| periksa(&p.pas)) };
            if let Err(e) = galat {
                o.lewat.push((nama.clone(), e));
                continue;
            }
            let x = Domain::baru(&c, &p, nomor_lubang(k, t, d as u16, &mut no), None);
            let cbb = x.cbb([0.0; 3], 1);
            o.domain.push((d as u16, (0..k.len()).filter(|&i| t.komposit[i] == Some(d as u16)).collect(), x, cbb));
        }
        if o.domain.is_empty() {
            return Err(o.lewat.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("; "));
        }
        Ok(o)
    }
    pub fn kemajuan(&self) -> f64 {
        self.hasil.len() as f64 / self.domain.iter().map(|d| d.1.len()).sum::<usize>() as f64
    }
    pub fn jalan(&mut self, n: usize) -> bool {
        let Some((d, asal, x, cbb)) = self.domain.get(self.kini.0) else { return true };
        let ini: Vec<usize> = (self.kini.1..(self.kini.1 + n).min(asal.len())).collect();
        self.hasil.extend(sejajar(&ini, |i| {
            let sama = |j: usize| j == i || (self.cara == Sembunyi::Lubang && x.lubang[i].is_some() && x.lubang[j] == x.lubang[i]);
            let e = x.taksir(x.data[i], [0.0; 3], 1, *cbb, 0, sama);
            Duga { i: asal[i], domain: *d, benar: x.kadar[i], taksir: e.as_ref().map(|e| e.1[e.1.len() - 1]), kv: e.map_or(f64::NAN, |e| e.2.kv as f64 + x.v.nugget * x.skala) }
        }));
        self.kini.1 += ini.len();
        if self.kini.1 == asal.len() {
            self.kini = (self.kini.0 + 1, 0);
        }
        self.kini.0 == self.domain.len()
    }
}
