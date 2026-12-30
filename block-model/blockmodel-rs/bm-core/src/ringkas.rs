//! Ringkasan seluruh model per RL (`mdlsum.js`): ton × kadar per bench, dari model di memori atau langsung dari seluruh file .mdl.
use crate::js;
use crate::mdl::{KepalaMdl, pindai};
use crate::model::{Model, Rotasi};
use crate::pilih::Atur as AturBlok;
use crate::reporting::{Fz, nama_berkas};
use crate::subblok::{self, BEBAS, SubMin};
use std::collections::BTreeMap;
use std::io::{Read, Seek};

#[derive(Debug, Clone, PartialEq)]
pub struct Atur {
    pub tinggi: f64,
    /// batas bench
    pub acuan: f64,
    /// kosong = semua blok
    pub cut: String,
    pub cut_attr: String,
    pub pit: bool,
    pub topo: bool,
    pub sembunyi_nol: bool,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Baris {
    pub n: usize,
    pub vol: f64,
    pub ton: f64,
    pub s: Vec<[f64; 2]>,
}
impl Baris {
    pub fn kadar(&self, k: usize) -> Option<f64> {
        let [s, w] = self.s[k];
        (w != 0.0).then(|| s / w)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Ringkas {
    /// (RL atas, RL bawah, isi), dari atas ke bawah
    pub baris: Vec<(f64, f64, Baris)>,
    pub total: Baris,
    pub atribut: Vec<String>,
    /// blok yang diperiksa
    pub n: usize,
    /// dibaca dari seluruh file
    pub berkas: bool,
    pub atur: Atur,
    pub cut: Option<f64>,
    pub sub: SubMin,
    sg: String,
    bm: String,
}
/// Batas pit dan topografi, koordinat lokal.
#[derive(Default, Clone)]
pub struct Batas {
    pub pit: Option<Fz>,
    pub topo: Option<Fz>,
    pub off: [f64; 2],
}
struct Hitung<'a> {
    rot: Option<&'a Rotasi>,
    b: &'a Batas,
    sub: SubMin,
    tinggi: f64,
    acuan: f64,
    g: BTreeMap<i64, Baris>,
    na: usize,
    kolom: usize,
}
impl Hitung<'_> {
    fn blok(&mut self, c: [f64; 3], s: [f64; 3], vol: f64, ton: f64, nilai: &dyn Fn(usize) -> f32) -> Result<(), String> {
        let mut n = self.sub.bagi(s);
        let ada_batas = self.b.pit.is_some() || self.b.topo.is_some();
        if let Some(r) = self.rot {
            return self.blok_putar(r, c, s, n, vol, ton, nilai);
        }
        if !ada_batas {
            // tanpa batas hanya letak tegaknya yang menentukan
            (n[0], n[1]) = (1, 1);
        }
        let nc = (n[0] * n[1] * n[2]) as f64;
        let di = |k: usize, j: usize| if n[k] > 1 { c[k] - s[k] / 2.0 + s[k] / n[k] as f64 / 2.0 + j as f64 * (s[k] / n[k] as f64) } else { c[k] };
        self.kolom += n[0] * n[1];
        self.sub.jaga(self.kolom)?;
        let (z0, dz) = (di(2, 0), s[2] / n[2] as f64);
        let (tinggi, acuan) = (self.tinggi, self.acuan);
        let kunci = |c: usize| ((z0 + c as f64 * dz - acuan) / tinggi - 1e-9).ceil() as i64 - 1;
        let mut pertama = true;
        for a in 0..n[0] {
            for q in 0..n[1] {
                let (x, y) = (di(0, a) - self.b.off[0], di(1, q) - self.b.off[1]);
                let batas = |f: &Option<Fz>| f.as_ref().map(|f| f(x, y).unwrap_or(f64::NAN));
                let (p, t) = (batas(&self.b.pit), batas(&self.b.topo));
                if p.is_some_and(f64::is_nan) || t.is_some_and(f64::is_nan) {
                    continue;
                }
                let [c0, c1] = subblok::Syarat { lo: p.unwrap_or(BEBAS.lo), hi: t.unwrap_or(BEBAS.hi), ..BEBAS }.rentang(z0, dz, n[2]);
                subblok::ruas(c0, c1, kunci, |k, j| {
                    let na = self.na;
                    let r = self.g.entry(k).or_insert_with(|| Baris { s: vec![[0.0; 2]; na], ..Default::default() });
                    let t = ton * j as f64 / nc;
                    r.n += std::mem::take(&mut pertama) as usize;
                    r.vol += vol * j as f64 / nc;
                    r.ton += t;
                    for (j, s) in r.s.iter_mut().enumerate() {
                        let v = nilai(j) as f64;
                        if v.is_finite() && v > -1e20 {
                            *s = [s[0] + v * t, s[1] + t];
                        }
                    }
                });
            }
        }
        Ok(())
    }
    /// Blok berotasi: sub-blok dibagi di sumbu blok, pusatnya diputar ke lapangan, lalu dinilai satu per satu
    #[allow(clippy::too_many_arguments)]
    fn blok_putar(&mut self, r: &Rotasi, c: [f64; 3], s: [f64; 3], n: [usize; 3], vol: f64, ton: f64, nilai: &dyn Fn(usize) -> f32) -> Result<(), String> {
        let nc = n[0] * n[1] * n[2];
        self.kolom += nc;
        self.sub.jaga(self.kolom)?;
        let (v, t) = (vol / nc as f64, ton / nc as f64);
        let mut pertama = true;
        for j in 0..nc {
            let u = [j / (n[1] * n[2]), j / n[2] % n[1], j % n[2]];
            let g = r.ke_lapangan(std::array::from_fn(|k| (u[k] as f64 + 0.5) * s[k] / n[k] as f64 - s[k] / 2.0));
            let (x, y, z) = (c[0] + g[0] - self.b.off[0], c[1] + g[1] - self.b.off[1], c[2] + g[2]);
            let batas = |f: &Option<Fz>| f.as_ref().map(|f| f(x, y).unwrap_or(f64::NAN));
            // NaN = di luar permukaan, dan perbandingannya selalu gagal
            if batas(&self.b.pit).is_some_and(|p| !(z >= p)) || batas(&self.b.topo).is_some_and(|p| !(z <= p)) {
                continue;
            }
            let k = ((z - self.acuan) / self.tinggi - 1e-9).ceil() as i64 - 1;
            let na = self.na;
            let e = self.g.entry(k).or_insert_with(|| Baris { s: vec![[0.0; 2]; na], ..Default::default() });
            e.n += std::mem::take(&mut pertama) as usize;
            e.vol += v;
            e.ton += t;
            for (j, s) in e.s.iter_mut().enumerate() {
                let g = nilai(j) as f64;
                if g.is_finite() && g > -1e20 {
                    *s = [s[0] + g * t, s[1] + t];
                }
            }
        }
        Ok(())
    }
    fn selesai(self, m: &Model, u: &AturBlok, o: &Atur, atribut: &[String], cut: Option<f64>, n: usize, berkas: bool) -> Ringkas {
        let mut total = Baris { s: vec![[0.0; 2]; self.na], ..Default::default() };
        let baris: Vec<_> = self.g.into_iter().rev().map(|(k, b)| (o.acuan + (k + 1) as f64 * o.tinggi, o.acuan + k as f64 * o.tinggi, b)).collect();
        for (_, _, b) in &baris {
            total.n += b.n;
            total.vol += b.vol;
            total.ton += b.ton;
            total.s.iter_mut().zip(&b.s).for_each(|(a, b)| *a = [a[0] + b[0], a[1] + b[1]]);
        }
        let sg = if u.sg_kol.is_empty() { format!("tetap {}", js::angka(u.sg)) } else { format!("{} (<=0 = {})", u.sg_kol, js::angka(u.sg_kosong(m))) };
        Ringkas { baris, total, atribut: atribut.to_vec(), n, berkas, atur: o.clone(), cut, sub: self.sub, sg, bm: m.nama.clone() }
    }
}
fn cut(o: &Atur) -> Option<f64> {
    (!o.cut.trim().is_empty()).then(|| js::parse_float(&o.cut))
}
fn perlu<'a>(u: &'a AturBlok, o: &'a Atur, atribut: &'a [String]) -> Vec<&'a String> {
    atribut.iter().chain(cut(o).map(|_| &o.cut_attr)).chain((!u.sg_kol.is_empty()).then_some(&u.sg_kol)).collect()
}
/// Dari model yang dimuat (`bsLocal`; dengan batas = `bsStream` atas model yang dimuat penuh).
pub fn dari_model(m: &Model, u: &AturBlok, o: &Atur, atribut: &[String], b: &Batas) -> Result<Ringkas, String> {
    if !(o.tinggi > 0.0) {
        return Err("Tinggi bench harus > 0.".into());
    }
    let hilang: Vec<_> = perlu(u, o, atribut).into_iter().filter(|a| !m.num.contains_key(*a)).map(String::as_str).collect();
    if !hilang.is_empty() {
        return Err(format!("Atribut bukan angka / tidak ada di model: {}", hilang.join(", ")));
    }
    let mut h = Hitung { rot: m.rot.as_ref(), b, sub: SubMin::dari(m, u), tinggi: o.tinggi, acuan: o.acuan, g: BTreeMap::new(), na: atribut.len(), kolom: 0 };
    let kol: Vec<&Vec<f32>> = atribut.iter().map(|a| &m.num[a]).collect();
    let (cut, sg) = (cut(o), u.sg_blok(m));
    let ca = cut.map(|c| (c, &m.num[&o.cut_attr]));
    for i in 0..m.n {
        if ca.is_some_and(|(c, a)| !(a[i].is_finite() && a[i] as f64 >= c)) {
            continue;
        }
        let v = m.volume(i);
        h.blok([m.x[i], m.y[i], m.z[i]], [m.sx[i], m.sy[i], m.sz[i]].map(f64::from), v, v * sg(i), &|j| kol[j][i])?;
    }
    Ok(h.selesai(m, u, o, atribut, cut, m.n, false))
}
/// Dari SELURUH file .mdl, blok tidak disimpan. Tingkat terdalam di file ikut menentukan sub-blok minimum, jadi file dibaca dua kali.
/// `maju(persen, blok dibaca)`; `false` = batalkan.
pub fn dari_berkas(f: &mut (impl Read + Seek), k: &KepalaMdl, m: &Model, u: &AturBlok, o: &Atur, atribut: &[String], b: &Batas, maju: &mut dyn FnMut(u32, usize) -> bool) -> Result<Ringkas, String> {
    if !(o.tinggi > 0.0) {
        return Err("Tinggi bench harus > 0.".into());
    }
    let st: Vec<_> = k.tersimpan().collect();
    let letak = |n: &String| st.iter().position(|a| a.nama == *n && a.tipe != 3).ok_or(format!("Atribut bukan angka tersimpan di file: {n} (atribut kalkulasi / teks tidak bisa dipakai di sini)."));
    for n in perlu(u, o, atribut) {
        letak(n)?;
    }
    let kol: Vec<usize> = atribut.iter().map(letak).collect::<Result<_, _>>()?;
    let cut = cut(o);
    let ca = cut.map(|c| Ok::<_, String>((c, letak(&o.cut_attr)?))).transpose()?;
    let ks = if u.sg_kol.is_empty() { None } else { Some(letak(&u.sg_kol)?) };
    let kosong = u.sg_kosong(m);
    let sisi = k.sisi();
    let ukuran = |l: usize| [0, 1, 2].map(|q| sisi[q][l]);
    let mut dalam = 0;
    let mut kamus = Default::default();
    pindai(f, k, &mut kamus, &mut |p, n| maju(p / 2, n), &mut |l, _, _| dalam = dalam.max(l))?;
    let sub = SubMin::dari_akar(k.root, k.ax, k.tingkat(), Some(dalam), dalam).unwrap().dengan_isian(u);
    let mut h = Hitung { rot: k.putar.as_ref(), b, sub, tinggi: o.tinggi, acuan: o.acuan, g: BTreeMap::new(), na: atribut.len(), kolom: 0 };
    let mut galat = None;
    let n = pindai(f, k, &mut kamus, &mut |p, n| maju(50 + p / 2, n), &mut |l, c, v| {
        if ca.is_some_and(|(c, k)| !(v[k].0.is_finite() && v[k].0 as f64 >= c)) {
            return;
        }
        let s = ukuran(l);
        let vol = s[0] * s[1] * s[2];
        let sg = ks.map_or(u.sg, |k| Some(v[k].0 as f64).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(kosong));
        if galat.is_none() {
            galat = h.blok(c, s, vol, vol * sg, &|j| v[kol[j]].0).err();
        }
    })?;
    if let Some(e) = galat {
        return Err(e);
    }
    Ok(h.selesai(m, u, o, atribut, cut, n, true))
}
impl Ringkas {
    /// `bsCsv`: nama berkas dan isinya
    pub fn csv(&self) -> (String, String) {
        let kadar = |b: &Baris| (0..self.atribut.len()).map(|k| b.kadar(k).map_or(String::new(), |v| js::to_fixed(v, 5))).collect::<Vec<_>>();
        let mut l = vec![["RL_atas", "RL_bawah", "Blok", "Volume_m3", "Ton"].map(String::from).into_iter().chain(self.atribut.clone()).collect::<Vec<_>>().join(",")];
        let isi = |a: String, b: String, r: &Baris| [a, b, r.n.to_string(), js::to_fixed(r.vol, 2), js::to_fixed(r.ton, 2)].into_iter().chain(kadar(r)).collect::<Vec<_>>().join(",");
        l.extend(self.baris.iter().map(|(a, b, r)| isi(js::angka(*a), js::angka(*b), r)));
        l.push(isi("TOTAL".into(), String::new(), &self.total));
        l.push(String::new());
        let o = &self.atur;
        l.push(format!(
            "Parameter,bench {} m,acuan RL {}{}{}{},SG {}",
            js::angka(o.tinggi),
            js::angka(o.acuan),
            self.cut.map_or(",tanpa cut-off".into(), |c| format!(",cut-off {} >= {}", o.cut_attr, js::angka(c))),
            if o.pit { ",di dalam desain pit" } else { "" },
            if o.topo { ",di bawah topografi" } else { "" },
            self.sg
        ));
        l.push(format!("\"Blok dinilai dari pusat sub-blok; {}\"", self.sub.teks()));
        (format!("Ringkasan_PerRL_{}.csv", nama_berkas(&self.bm)), l.join("\r\n") + "\r\n")
    }
}
