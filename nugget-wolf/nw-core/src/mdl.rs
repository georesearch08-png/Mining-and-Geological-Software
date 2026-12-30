//! Tulis block model ke `.mdl` Surpac Version 4.0. Disalin dari GC-Ex Drill Hole (`GCEx/drillhole-rs/dh-core/src/mdl_tulis.rs`,
//! jalur kepala baru `kepala_baru` + `tulis`); perbaiki keduanya bila ada kesalahan di sini. Aturannya:
//! kisi octree dengan paling sedikit 10 dan paling banyak 19 tingkat, akar = ukuran blok terkecil x 2^tingkat, origin = sudut bawah
//! model, rekaman urut octree, atribut angka kosong = -99, atribut teks memakai kamus kode, nama model = nama berkas.
use crate::data::Blok;
use std::collections::HashMap;

/// Nilai per blok; angka yang bukan bilangan (NaN) ditulis sebagai nilai bawaan -99.
pub enum Atribut<'a> {
    Angka(String, Vec<f64>),
    Teks(String, Vec<&'a str>),
}
impl Atribut<'_> {
    pub(crate) fn nama(&self) -> String {
        let (Atribut::Angka(n, _) | Atribut::Teks(n, _)) = self;
        n.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(30).collect()
    }
}

/// Nama berkas yang aman: huruf, angka, `_`, `.`, `-`.
pub fn rapi(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        if c.is_ascii_alphanumeric() || "_.-".contains(c) {
            o.push(c)
        } else if !o.ends_with('_') || o.is_empty() {
            o.push('_')
        }
    }
    o
}

/// Satu atribut di daftar atribut kepala berkas.
pub(crate) fn kepala_atribut(o: &mut Vec<u8>, nama: &str, a: &Atribut) {
    o.extend(nama.bytes().chain([0]));
    match a {
        // 3 desimal, tipe 2 (real), bawaan -99
        Atribut::Angka(..) => {
            [0i32, 3, 2].iter().for_each(|v| o.extend(v.to_be_bytes()));
            o.extend((-99.0f64).to_be_bytes());
            o.push(0);
        }
        // tipe 3 (teks), bawaan kosong
        Atribut::Teks(..) => {
            [0i32, 0, 3].iter().for_each(|v| o.extend(v.to_be_bytes()));
            o.extend([0, 0]);
        }
    }
}

fn sudut(b: &Blok) -> [f64; 3] {
    [0, 1, 2].map(|k| b.p[k] - b.uk[k] / 2.0)
}

/// `nama` = nama berkas, dengan atau tanpa `.mdl`. Atribut bernama sama (sesudah dirapikan) hanya ditulis yang pertama.
pub fn tulis(nama: &str, b: &[Blok], atribut: &[Atribut]) -> Result<Vec<u8>, String> {
    let (mut mn, mut lo, mut hi) = ([f64::INFINITY; 3], [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for b in b.iter().filter(|b| b.uk[0] > 0.0) {
        let a = sudut(b);
        for k in 0..3 {
            (mn[k], lo[k], hi[k]) = (mn[k].min(b.uk[k]), lo[k].min(a[k]), hi[k].max(a[k] + b.uk[k]));
        }
    }
    if !mn[0].is_finite() {
        return Err("Block model kosong.".into());
    }
    // dengan sub-blok, blok paling pinggir bisa sub-blok: origin digeser ke tepi kisi blok terbesar supaya blok itu tetap sejajar
    let besar = b.iter().filter(|b| b.uk[0] > 0.0).max_by(|a, b| a.uk[0].total_cmp(&b.uk[0])).unwrap();
    if besar.uk[0] > mn[0] * 1.000001 {
        let a = sudut(besar);
        lo = [0, 1, 2].map(|k| a[k] - libm::ceil((a[k] - lo[k]) / besar.uk[k] - 1e-6) * besar.uk[k]);
    }
    let sub = libm::round(libm::log2(besar.uk[0] / mn[0])).max(0.0) as u32;
    let l = (0..3).map(|k| libm::ceil(libm::log2(((hi[k] - lo[k]) / mn[k]).max(1.0)) - 1e-9).max(0.0) as u32).max().unwrap();
    if l > 19 {
        return Err(format!("Area block model terlalu besar untuk berkas .mdl ({l} tingkat, paling banyak 19)."));
    }
    let l = l.max(10); // Surpac meminta paling sedikit 10 tingkat
    let akar = mn.map(|v| v * libm::pow(2.0, l as f64));
    let janggal = b.iter().filter(|b| {
        let a = sudut(b);
        let t = [0, 1, 2].map(|k| libm::log2(akar[k] / b.uk[k]));
        (t[0] - libm::round(t[0])).abs() > 1e-6 || (t[0] - t[1]).abs() > 1e-6 || (t[0] - t[2]).abs() > 1e-6 || (0..3).any(|k| { let q = (a[k] - lo[k]) / b.uk[k]; (q - libm::round(q)).abs() > 1e-4 })
    }).count();
    if janggal > 0 {
        return Err(format!("{janggal} blok tidak sejajar dengan kisi octree Surpac, jadi .mdl tidak bisa ditulis. Pakai ekspor CSV."));
    }
    let mut kolom: Vec<(String, &Atribut)> = vec![];
    for a in atribut.iter().filter(|a| matches!(a, Atribut::Angka(..))).chain(atribut.iter().filter(|a| matches!(a, Atribut::Teks(..)))) {
        if !kolom.iter().any(|k| k.0 == a.nama()) {
            kolom.push((a.nama(), a));
        }
    }
    let dasar = if nama.to_lowercase().ends_with(".mdl") { &nama[..nama.len() - 4] } else { nama };
    let mut o = b"### Block Model ###\nVersion 4.0\n\0".to_vec();
    o.extend(rapi(dasar).bytes().chain(*b".mdl"));
    o.extend([0, 0]);
    // tingkat blok induk, lalu tingkat sub-blok minimum
    [1, l - sub, l].iter().for_each(|v| o.extend(v.to_be_bytes()));
    lo.into_iter().chain(akar).chain([0, 1, 2].map(|k| hi[k] - lo[k])).for_each(|v| o.extend(v.to_be_bytes()));
    [0, kolom.len() as u32].iter().for_each(|v| o.extend(v.to_be_bytes()));
    for (n, a) in &kolom {
        kepala_atribut(&mut o, n, a);
    }
    o.extend([0; 4]);

    let tingkat = |i: usize| libm::round(libm::log2(akar[0] / b[i].uk[0])) as u32;
    let sel = |i: usize| {
        let a = sudut(&b[i]);
        [0, 1, 2].map(|j| libm::round((a[j] - lo[j]) / b[i].uk[j]) as i64)
    };
    let digit = |c: [i64; 3], s: u32| ((c[0] >> s & 1) << 2 | (c[1] >> s & 1) << 1 | (c[2] >> s & 1)) as u64;
    let maks = (0..b.len()).map(tingkat).max().unwrap_or(0);
    let mut urut: Vec<usize> = (0..b.len()).collect();
    urut.sort_by_cached_key(|&i| {
        let c = sel(i).map(|v| v << (maks - tingkat(i)));
        (0..maks).rev().fold(0u64, |q, s| q << 3 | digit(c, s))
    });
    let mut kode = HashMap::<&str, i32>::new();
    for i in urut {
        let (l, c) = (tingkat(i), sel(i));
        let (mut a, mut e, mut d) = (0u64, 0u64, 0u64);
        for t in 1..=l {
            let g = digit(c, l - t);
            match t {
                1..=3 => a |= g << (3 * (t - 1)),
                4..=9 => e += g << (3 * (t - 4)),
                _ => d += g << (3 * (t - 10)),
            }
        }
        o.extend(((e * 16384 + a * 32 + l as u64) as u32).to_be_bytes());
        o.extend((d as u32).to_be_bytes());
        for (_, q) in &kolom {
            match q {
                Atribut::Teks(_, v) => {
                    let t = v.get(i).copied().unwrap_or("");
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
                Atribut::Angka(_, v) => o.extend(v.get(i).copied().filter(|v| v.is_finite()).unwrap_or(-99.0).to_be_bytes()),
            }
        }
    }
    o.extend([255, 255, 255, 224, 255, 255, 255, 255]);
    Ok(o)
}

#[cfg(test)]
mod uji {
    use super::*;

    fn blok(p: [f64; 3], uk: f64) -> Blok {
        Blok { p, uk: [uk; 3], kadar: None, domain: String::new(), pas: String::new(), density: None }
    }
    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Keluaran `dh_core::mdl_tulis::tulis` (GC-Ex Drill Hole, main 30 Des 2026) untuk model yang sama, disalin apa adanya.
    const DRILL_HOLE: &str = "23232320426c6f636b204d6f64656c202323230a56657273696f6e20342e300a006b6563696c5f676365785f32303236313233302e6d646c0000000000010000000a0000000a00000000000000000000000000000000000000000000000040c400000000000040c400000000000040c4000000000000403400000000000040340000000000004024000000000000000000000000000261755f65737400000000000000000300000002c058c0000000000000646f6d61696e000000000000000000000000030000000000000000000a000000003ff8000000000000ffffffff41000000000a000000023fd0000000000000000000010000000a00000004c058c00000000000fffffffe00ffffffe0ffffffff";

    #[test]
    fn sama_dengan_drill_hole() {
        let b = [blok([5.0, 5.0, 5.0], 10.0), blok([15.0, 5.0, 5.0], 10.0), blok([5.0, 15.0, 5.0], 10.0)];
        let a = [Atribut::Angka("Au_est".into(), vec![1.5, f64::NAN, 0.25]), Atribut::Teks("domain".into(), vec!["A", "", "A"])];
        assert_eq!(hex(&tulis("kecil_gcex_20261230.mdl", &b, &a).unwrap()), DRILL_HOLE);
    }

    #[test]
    fn paling_sedikit_sepuluh_tingkat() {
        // 3 blok 10 m cukup dengan 1 tingkat, tetapi kepala harus menulis 10 dan akar 10 x 2^10
        let b = [blok([5.0, 5.0, 5.0], 10.0), blok([15.0, 5.0, 5.0], 10.0)];
        let o = tulis("a", &b, &[]).unwrap();
        let p = b"### Block Model ###\nVersion 4.0\n\0a.mdl\0\0".len();
        let i = |q: usize| u32::from_be_bytes(o[q..q + 4].try_into().unwrap());
        assert_eq!([i(p), i(p + 4), i(p + 8)], [1, 10, 10]);
        assert_eq!(f64::from_be_bytes(o[p + 36..p + 44].try_into().unwrap()), 10240.0);
        // model lebar: 2^12 blok sepanjang X perlu 12 tingkat
        let b = [blok([0.5, 0.5, 0.5], 1.0), blok([4095.5, 0.5, 0.5], 1.0)];
        let o = tulis("a", &b, &[]).unwrap();
        assert_eq!(u32::from_be_bytes(o[p + 4..p + 8].try_into().unwrap()), 12);
    }

    /// Sub-blok: tingkat induk dan tingkat minimum berbeda, dan origin ikut kisi induk walaupun blok paling pinggir sub-blok.
    #[test]
    fn sub_blok() {
        let b = [blok([7.5, 2.5, 2.5], 5.0), blok([15.0, 5.0, 5.0], 10.0)];
        let o = tulis("a", &b, &[]).unwrap();
        let p = b"### Block Model ###\nVersion 4.0\n\0a.mdl\0\0".len();
        let i = |q: usize| u32::from_be_bytes(o[q..q + 4].try_into().unwrap());
        let f = |q: usize| f64::from_be_bytes(o[q..q + 8].try_into().unwrap());
        assert_eq!([i(p), i(p + 4), i(p + 8)], [1, 9, 10]);
        assert_eq!([f(p + 12), f(p + 20), f(p + 28), f(p + 36)], [0.0, 0.0, 0.0, 5120.0]);
    }
    #[test]
    fn blok_tidak_sejajar_ditolak() {
        // ukuran 3 bukan 2^n kali ukuran terkecil
        let e = tulis("a", &[blok([0.5, 0.5, 0.5], 1.0), blok([2.5, 2.5, 2.5], 3.0)], &[]).unwrap_err();
        assert!(e.contains("tidak sejajar"), "{e}");
        // dua blok 2 m yang bergeser 1 m satu sama lain: tidak ada origin yang cocok untuk keduanya
        let e = tulis("a", &[blok([0.5, 0.5, 0.5], 1.0), blok([2.0, 1.0, 1.0], 2.0), blok([5.0, 1.0, 1.0], 2.0), blok([1.0, 5.0, 1.0], 2.0)], &[]).unwrap_err();
        assert!(e.contains("blok tidak sejajar"), "{e}");
        assert!(tulis("a", &[], &[]).is_err());
    }
}
