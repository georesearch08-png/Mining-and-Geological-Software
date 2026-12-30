//! Tulis block model ke `.mdl` Surpac: `bxMdlBytes` dan `mdlSynth`. Model yang asalnya `.mdl` memakai kepala berkas aslinya;
//! selain itu kepalanya disusun baru dengan kisi octree.
use crate::model::{Model, baca_ta};
use serde_json::{Value, json};
use std::collections::HashMap;

struct Atribut {
    nama: String,
    /// nama di block model GC-Ex
    dari: String,
    /// 1 bilangan bulat, 2 real, 3 teks
    tipe: i64,
    des: i32,
    bawaan: Value,
}
impl Atribut {
    fn real(nama: &str, des: i32, bawaan: f64) -> Atribut {
        Atribut { nama: nama.into(), dari: nama.into(), tipe: 2, des, bawaan: json!(bawaan) }
    }
    fn teks(nama: &str, bawaan: &str) -> Atribut {
        Atribut { nama: nama.into(), dari: nama.into(), tipe: 3, des: 0, bawaan: json!(bawaan) }
    }
    fn definisi(&self) -> Vec<u8> {
        let mut b = self.nama.clone().into_bytes();
        b.push(0);
        [0, if self.tipe == 3 { 0 } else { self.des }, self.tipe as i32].iter().for_each(|v| b.extend(v.to_be_bytes()));
        if self.tipe == 3 {
            b.extend(self.bawaan.as_str().unwrap_or("").bytes().chain([0, 0]));
        } else {
            b.extend(self.bawaan.as_f64().unwrap_or(0.0).to_be_bytes());
            b.push(0);
        }
        b
    }
}
struct Kepala {
    asal: [f64; 3],
    akar: [f64; 3],
    mentah: Vec<u8>,
    nama: [usize; 2],
    atribut: Vec<Atribut>,
}
pub struct Mdl {
    pub nama: String,
    pub isi: Vec<u8>,
    /// atribut yang ditambahkan ke berkas asli; kosong bila kepalanya baru
    pub tambahan: Vec<String>,
    /// blok yang ukurannya tidak cocok dengan kisi octree
    pub janggal: usize,
}

fn rapi(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        if c.is_ascii_alphanumeric() || "_.-".contains(c) { o.push(c) } else if !o.ends_with('_') || o.is_empty() { o.push('_') }
    }
    o
}
fn tanpa_mdl(t: &str) -> &str {
    if t.to_lowercase().ends_with(".mdl") { &t[..t.len() - 4] } else { t }
}
fn sudut(m: &Model, i: usize) -> ([f64; 3], [f64; 3]) {
    let s = [m.sx[i] as f64, m.sy[i] as f64, m.sz[i] as f64];
    ([m.x[i] - s[0] / 2.0, m.y[i] - s[1] / 2.0, m.z[i] - s[2] / 2.0], s)
}

/// Kepala untuk block model yang bukan dari `.mdl` (CSV, kerangka blok).
fn kepala_baru(m: &Model) -> Result<Kepala, String> {
    let (mut mn, mut lo, mut hi) = ([f64::INFINITY; 3], [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for i in (0..m.n).filter(|&i| m.sx[i] > 0.0) {
        let (a, s) = sudut(m, i);
        for k in 0..3 {
            (mn[k], lo[k], hi[k]) = (mn[k].min(s[k]), lo[k].min(a[k]), hi[k].max(a[k] + s[k]));
        }
    }
    if !mn[0].is_finite() {
        return Err("Block model kosong.".into());
    }
    let tingkat = |o: [f64; 3]| (0..3).map(|k| (((hi[k] - o[k]) / mn[k]).max(1.0).log2() - 1e-9).ceil().max(0.0) as u32).max().unwrap();
    // origin kerangka AOI dipakai bila bloknya memang sejajar dengannya
    let c = &m.src["cfg"];
    let g = ["ox", "oy", "oz"].map(|k| c[k].as_f64().unwrap_or(0.0));
    let sejajar = c["snap"] == true && g != [0.0; 3] && (0..3).all(|k| { let q = (lo[k] - g[k]) / mn[k]; q >= -1e-6 && (q - q.round()).abs() <= 1e-6 });
    let mut o = if sejajar { g } else { lo };
    if tingkat(o) > 19 {
        o = lo;
    }
    let l = tingkat(o);
    if l > 19 {
        return Err(format!("Area block model terlalu besar untuk berkas .mdl ({l} tingkat, paling banyak 19)."));
    }
    let l = l.max(10); // Surpac meminta paling sedikit 10 tingkat
    let akar = mn.map(|v| v * 2f64.powi(l as i32));
    let janggal = (0..m.n).filter(|&i| {
        let (a, s) = sudut(m, i);
        let t = [0, 1, 2].map(|k| (akar[k] / s[k]).log2());
        (t[0] - t[0].round()).abs() > 1e-6 || (t[0] - t[1]).abs() > 1e-6 || (t[0] - t[2]).abs() > 1e-6 || (0..3).any(|k| { let q = (a[k] - o[k]) / s[k]; (q - q.round()).abs() > 1e-4 })
    }).count();
    if janggal > 0 {
        return Err(format!("{janggal} blok tidak sejajar dengan kisi octree Surpac, jadi .mdl tidak bisa ditulis. Pakai ekspor CSV."));
    }
    let nama = |a: &str| a.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(30).collect::<String>();
    let mut atribut: Vec<Atribut> = vec![];
    for a in m.num.keys().filter(|a| *a != "AOI_BLOK").map(|a| Atribut { dari: a.clone(), ..Atribut::real(&nama(a), 3, -99.0) }).chain(m.kat.keys().map(|a| Atribut { dari: a.clone(), ..Atribut::teks(&nama(a), "") })) {
        if !atribut.iter().any(|b| b.nama == a.nama) {
            atribut.push(a);
        }
    }
    let mut h = b"### Block Model ###\nVersion 4.0\n\0".to_vec();
    let n0 = h.len();
    h.extend(rapi(tanpa_mdl(&m.nama)).bytes().chain(*b".mdl"));
    let n1 = h.len();
    h.extend([0, 0]);
    [1, l, l].iter().for_each(|v| h.extend(v.to_be_bytes()));
    o.into_iter().chain(akar).chain([0, 1, 2].map(|k| hi[k] - o[k])).for_each(|v| h.extend(v.to_be_bytes()));
    [0, atribut.len() as u32].iter().for_each(|v| h.extend(v.to_be_bytes()));
    atribut.iter().for_each(|a| h.extend(a.definisi()));
    h.extend([0; 4]);
    Ok(Kepala { asal: o, akar, mentah: h, nama: [n0, n1], atribut })
}
/// Kepala berkas asli ditambah atribut hasil estimasi; `None` = model ini bukan dari `.mdl`.
fn kepala_asli(m: &Model) -> Option<(Kepala, Vec<String>)> {
    let d = &m.mdl;
    let mut h: Vec<u8> = baca_ta(&d["hraw"]).ok().filter(|h| !h.is_empty())?.into_iter().map(|v| v as u8).collect();
    let tiga = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let nama = [d["nmA"].as_u64()? as usize, d["nmB"].as_u64()? as usize];
    let mut atribut: Vec<Atribut> = d["st"].as_array()?.iter().map(|a| {
        let n = a["name"].as_str().unwrap_or("").to_string();
        Atribut { dari: n.clone(), nama: n, tipe: a["type"].as_i64().unwrap_or(2), des: 0, bawaan: a["def"].clone() }
    }).collect();
    let (est, ex): (Vec<&String>, Vec<&String>) = {
        let mut l = m.num.keys().filter(|k| k.ends_with("_est"));
        (l.next().into_iter().collect(), l.collect())
    };
    let pasang = |a: &String| [a.clone(), format!("{}_final", a.trim_end_matches("_est"))].map(|n| Atribut::real(&n, 3, if n.ends_with("_est") { -99.0 } else { 0.0 }));
    let baku = [("est_pass", 0, 0.0), ("est_sor", 3, -99.0), ("est_ke", 3, -99.0), ("est_kv", 3, -99.0), ("est_nsamp", 0, 0.0), ("est_type", 0, 0.0), ("est_date", 0, 0.0), ("est_run", 0, 0.0)];
    let mut baru: Vec<Atribut> = est.into_iter().flat_map(pasang).collect();
    baru.extend(baku.map(|(n, d, b)| Atribut::real(n, d, b)));
    baru.push(Atribut::teks("domain_est", "-"));
    baru.extend(ex.into_iter().flat_map(pasang).map(|a| Atribut { bawaan: json!(-99.0), ..a }));
    baru.push(Atribut::real("klasifikasi_kode", 0, 0.0));
    baru.push(Atribut::teks("klasifikasi", "-"));
    baru.retain(|a| (m.num.contains_key(&a.dari) || m.kat.contains_key(&a.dari)) && !atribut.iter().any(|b| b.nama.eq_ignore_ascii_case(&a.nama)));
    // jumlah atribut 88 byte (3 int32, 9 float64, rotasi) sesudah deskripsi model; definisi baru sebelum penutup 4 byte
    let (p, akhir) = (crate::subblok::letak_angka(&h, nama[1]) + 88, h.len() - 4);
    let n = i32::from_be_bytes(h.get(p..p + 4)?.try_into().ok()?) + baru.len() as i32;
    h[p..p + 4].copy_from_slice(&n.to_be_bytes());
    h.splice(akhir..akhir, baru.iter().flat_map(Atribut::definisi));
    let tambahan = baru.iter().map(|a| a.nama.clone()).collect();
    atribut.extend(baru);
    Some((Kepala { asal: tiga(&d["origin"])?, akar: tiga(&d["root"])?, mentah: h, nama, atribut }, tambahan))
}
/// `tanggal` = YYYYMMDD untuk nama berkas; `n_dasar` = jumlah blok sebelum blok tambahan estimasi.
pub fn tulis(m: &Model, n_dasar: usize, tanggal: &str) -> Result<Mdl, String> {
    if m.rot.is_some() {
        return Err("Block model ini berotasi. Ekspor .mdl belum mendukung model berotasi, jadi dihentikan. Estimasi, kerangka blok (AOI), tampilan, dan laporan grade × tonase tetap bisa dipakai.".into());
    }
    let (k, tambahan, asli) = match kepala_asli(m) {
        Some((k, t)) => (k, t, true),
        None => (kepala_baru(m)?, vec![], false),
    };
    let dasar = if asli { m.mdl["file"].as_str().filter(|f| !f.is_empty()).unwrap_or(&m.nama).to_string() } else { rapi(tanpa_mdl(&m.nama)) };
    let nama = format!("{}.mdl", rapi(&format!("{}_gcex_{tanggal}", tanpa_mdl(&dasar))));
    let mut o = k.mentah[..k.nama[0]].to_vec();
    o.extend(nama.bytes());
    o.extend(&k.mentah[k.nama[1]..]);
    let tingkat = |i: usize| (k.akar[0] / m.sx[i] as f64).log2().round() as u32;
    let sel = |i: usize| {
        let (a, s) = sudut(m, i);
        [0, 1, 2].map(|j| ((a[j] - k.asal[j]) / s[j]).round() as i64)
    };
    let digit = |c: [i64; 3], s: u32| ((c[0] >> s & 1) << 2 | (c[1] >> s & 1) << 1 | (c[2] >> s & 1)) as u64;
    let mut urut: Vec<usize> = (0..m.n).collect();
    if !asli || m.n > n_dasar {
        let maks = (0..m.n).map(tingkat).max().unwrap_or(0);
        urut.sort_by_cached_key(|&i| { let (c, l) = (sel(i).map(|v| v << (maks - tingkat(i))), maks); (0..l).rev().fold(0u64, |q, s| q << 3 | digit(c, s)) });
    }
    enum Kolom<'a> {
        /// nilai, bawaan, bilangan bulat, dari berkas asli
        Angka(Option<&'a Vec<f32>>, f64, bool, bool),
        Teks(Option<&'a crate::model::Kategori>, &'a str),
    }
    let kolom: Vec<Kolom> = k.atribut.iter().enumerate().map(|(j, a)| if a.tipe == 3 { Kolom::Teks(m.kat.get(&a.dari), a.bawaan.as_str().unwrap_or("")) } else { Kolom::Angka(m.num.get(&a.dari), a.bawaan.as_f64().unwrap_or(0.0), a.tipe == 1, asli && j < k.atribut.len() - tambahan.len()) }).collect();
    let (mut kode, mut janggal) = (HashMap::<&str, i32>::new(), 0);
    for i in urut {
        let (l, c) = (tingkat(i), sel(i));
        let s = k.akar[0] * 2f64.powi(-(l as i32));
        janggal += ((s - m.sx[i] as f64).abs() > 1e-6 * s) as usize;
        let (mut a, mut b, mut d) = (0u64, 0u64, 0u64);
        for t in 1..=l {
            let g = digit(c, l - t);
            match t {
                1..=3 => a |= g << (3 * (t - 1)),
                4..=9 => b += g << (3 * (t - 4)),
                _ => d += g << (3 * (t - 10)),
            }
        }
        o.extend(((b * 16384 + a * 32 + l as u64) as u32).to_be_bytes());
        o.extend((d as u32).to_be_bytes());
        for q in &kolom {
            match q {
                Kolom::Teks(t, bawaan) => {
                    let t = t.and_then(|t| t.teks(i)).unwrap_or(bawaan);
                    let n = kode.len() as i32 + 1;
                    match kode.get(t) {
                        Some(n) => o.extend(n.to_be_bytes()),
                        None => {
                            kode.insert(t, n);
                            o.extend((-n).to_be_bytes());
                            o.extend(t.bytes().chain([0]));
                        }
                    }
                }
                Kolom::Angka(v, bawaan, bulat, semula) => {
                    // di memori nilainya f32; desimal terpendeknya mengembalikan angka berkas asli (1,48, bukan 1,4800000191)
                    let v = v.map(|v| if *semula { v[i].to_string().parse().unwrap_or(f64::NAN) } else { v[i] as f64 }).filter(|v| v.is_finite()).unwrap_or(*bawaan);
                    if *bulat { o.extend(((v + 0.5).floor() as i32).to_be_bytes()) } else { o.extend(v.to_be_bytes()) }
                }
            }
        }
    }
    o.extend([255, 255, 255, 224, 255, 255, 255, 255]);
    Ok(Mdl { nama, isi: o, tambahan, janggal })
}
