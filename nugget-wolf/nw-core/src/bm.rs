//! Block model Surpac `.mdl` Version 4.0 yang dibuka untuk diperbarui, termasuk yang berotasi.
//!
//! Isi berkas disimpan apa adanya. Yang ditulis ulang hanya nilai atribut blok yang diestimasi, jadi blok dan atribut lain sama
//! persis dengan berkas asalnya. Pembaca daftar atribut disalin dari GC-Ex Drill Hole (`GCEx/drillhole-rs/dh-core/src/mdl.rs`);
//! perbaiki keduanya bila ada kesalahan di sini. Format berotasi: berkas ekspor Leapfrog Geo, belum dicek dengan berkas dari Surpac.
use crate::data::Blok;
use crate::kerangka::{self, CatatanKerangka, Kerangka};
use crate::mdl::Atribut;
use crate::mesh::Mesh;
use crate::padat::Padat;
use std::collections::{HashMap, HashSet};

/// Baris matriks 3 x 3; kolomnya arah sumbu X, Y, Z model di lapangan.
pub type Sumbu = [[f64; 3]; 3];

/// Titik model (dari titik asal) ke lapangan, tanpa titik asal.
pub(crate) fn putar(r: &Option<Sumbu>, p: [f64; 3]) -> [f64; 3] {
    r.map_or(p, |r| r.map(|b| b[0] * p[0] + b[1] * p[1] + b[2] * p[2]))
}

#[derive(Debug, Clone, PartialEq)]
pub enum NilaiBawaan {
    Angka(f64),
    Teks(String),
}
#[derive(Debug, Clone)]
pub struct AtrMdl {
    pub nama: String,
    /// rumus, dihitung Surpac saat dibaca; tidak punya nilai per blok
    pub kalkulasi: bool,
    /// 1 = integer, 2 = real, 3 = karakter
    pub tipe: i32,
    bawaan: NilaiBawaan,
}
impl AtrMdl {
    pub fn teks(&self) -> bool {
        self.tipe == 3
    }
    /// Tanda kosong atribut angka: nilai bawaannya bila memang negatif, selain itu -99.
    fn kosong(&self) -> f64 {
        match self.bawaan {
            NilaiBawaan::Angka(v) if v <= -1.0 => v,
            _ => -99.0,
        }
    }
}

/// Satu blok di kisi octree: tingkat, dan nomor sel per sumbu di tingkat itu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sel {
    pub l: u32,
    pub i: [i32; 3],
}
#[derive(Debug, Clone, PartialEq)]
pub struct Kisi {
    pub asal: [f64; 3],
    akar: [f64; 3],
    /// tingkat blok induk, dan tingkat sub-blok minimum per sumbu
    induk: u32,
    maks: [u32; 3],
    pub putar: Option<Sumbu>,
}
impl Kisi {
    fn t(&self, l: u32, k: usize) -> u32 {
        l.min(self.maks[k])
    }
    fn uk(&self, l: u32) -> [f64; 3] {
        [0, 1, 2].map(|k| self.akar[k] / libm::pow(2.0, self.t(l, k) as f64))
    }
    pub fn uk_induk(&self) -> [f64; 3] {
        self.uk(self.induk)
    }
    /// Sub-blok yang bisa dibuat di kisi ini: induk dibagi 2^sub.
    pub fn sub(&self) -> u8 {
        (self.maks.iter().min().unwrap().saturating_sub(self.induk) as u8).min(kerangka::MAKS_SUB)
    }
    fn lapangan(&self, p: [f64; 3]) -> [f64; 3] {
        let g = putar(&self.putar, p);
        [0, 1, 2].map(|k| self.asal[k] + g[k])
    }
    pub fn lokal(&self, p: [f64; 3]) -> [f64; 3] {
        let d = [0, 1, 2].map(|k| p[k] - self.asal[k]);
        self.putar.map_or(d, |r| [0, 1, 2].map(|k| r[0][k] * d[0] + r[1][k] * d[1] + r[2][k] * d[2]))
    }
    fn pusat(&self, s: Sel) -> [f64; 3] {
        let u = self.uk(s.l);
        self.lapangan([0, 1, 2].map(|k| (s.i[k] as f64 + 0.5) * u[k]))
    }
    /// Pusat blok induk dari blok berukuran `uk` di `p`; blok yang lebih besar dari induk memakai pusatnya sendiri.
    pub fn pusat_induk(&self, p: [f64; 3], uk: [f64; 3]) -> [f64; 3] {
        let u = self.uk_induk();
        if (0..3).any(|k| uk[k] > u[k] * (1.0 + 1e-9)) {
            return p;
        }
        let q = self.lokal(p);
        self.lapangan([0, 1, 2].map(|k| (libm::floor(q[k] / u[k]) + 0.5) * u[k]))
    }
    /// Sel yang memuat `s` di tingkat `l` yang lebih kasar.
    fn atas(&self, s: Sel, l: u32) -> Sel {
        Sel { l, i: [0, 1, 2].map(|k| s.i[k] >> (self.t(s.l, k) - self.t(l, k))) }
    }
    fn anak(&self, s: Sel) -> Vec<Sel> {
        let bagi = [0, 1, 2].map(|k| s.l < self.maks[k]);
        (0..8).filter(|q| (0..3).all(|k| bagi[k] || q >> k & 1 == 0)).map(|q| Sel { l: s.l + 1, i: [0, 1, 2].map(|k| if bagi[k] { s.i[k] * 2 + (q >> k & 1) } else { s.i[k] }) }).collect()
    }
}

/// Block model yang dibuka.
pub struct Bm {
    pub nama: String,
    pub kisi: Kisi,
    pub atr: Vec<AtrMdl>,
    /// blok di berkas, urut seperti di berkas
    pub sel: Vec<Sel>,
    u: Vec<u8>,
    berotasi: bool,
    panjang: [f64; 3],
    /// letak di berkas: nama model, tiga int32 tingkat, jumlah atribut, akhir daftar atribut
    letak: [usize; 5],
    /// awal nilai atribut tiap blok
    rekam: Vec<usize>,
    kamus: HashMap<i32, String>,
}

struct Buf<'a>(&'a [u8]);
impl Buf<'_> {
    fn i32(&self, p: usize) -> i32 {
        i32::from_be_bytes(self.0[p..p + 4].try_into().unwrap())
    }
    fn u32(&self, p: usize) -> u32 {
        u32::from_be_bytes(self.0[p..p + 4].try_into().unwrap())
    }
    fn f64(&self, p: usize) -> f64 {
        f64::from_be_bytes(self.0[p..p + 8].try_into().unwrap())
    }
    fn latin1(&self, a: usize, b: usize) -> String {
        self.0[a..b].iter().map(|&c| cp1252(c)).collect()
    }
    /// teks sampai byte 0, dan posisi sesudahnya
    fn str0(&self, p: usize) -> Result<(String, usize), Gagal> {
        let e = self.0.get(p..).and_then(|s| s.iter().position(|c| *c == 0)).ok_or(Gagal::Kurang)? + p;
        Ok((self.latin1(p, e), e + 1))
    }
}
enum Gagal {
    Kurang,
    Galat(String),
}

fn cp1252(b: u8) -> char {
    const T: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C,
        0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    if (0x80..0xA0).contains(&b) { char::from_u32(T[(b - 0x80) as usize] as u32).unwrap_or('\u{fffd}') } else { b as char }
}

#[derive(Clone, Copy)]
enum Lebar {
    B(usize),
    S(usize),
    D4,
    D8,
    Ds,
}

fn kandidat(ty: i32) -> Vec<Lebar> {
    use Lebar::*;
    match ty {
        1 => vec![B(5), B(9), B(4), B(8), B(13), D4, D8],
        2 | 4 | 5 => vec![B(9), B(8), B(13), B(5), B(17), D8, D4],
        3 => vec![S(1), S(0), S(5), S(9), Ds],
        _ => vec![B(9), B(5), S(1), B(8), B(4), B(13), B(17), S(0), S(5), D8, D4, Ds],
    }
}

fn dikenal(ty: i32) -> bool {
    matches!(ty, 1..=5)
}
fn cetak(b: u8) -> bool {
    (32..127).contains(&b)
}

/// `mdlAttrs`: daftar atribut dengan verifikasi lebar nilai bawaan (runut-balik sampai kunci blok pertama).
/// `topeng` = bit tingkat di kunci blok (berkas berotasi 15, lainnya 31).
fn mdl_attrs(b: &Buf, p: usize, na: usize, topeng: u32) -> Result<(Vec<AtrMdl>, usize), Gagal> {
    let l = b.0.len();
    let mut langkah = 0usize;
    let dat_ok = |q: usize| -> Result<bool, Gagal> {
        let q = q + 4;
        if q + 8 > l {
            return Err(Gagal::Kurang);
        }
        Ok((b.u32(q) & topeng) <= 24)
    };
    let desk = |q: usize| -> Result<Option<(String, usize)>, Gagal> {
        let mut e = q;
        while e < l && e - q < 128 && cetak(b.0[e]) {
            e += 1;
        }
        if e >= l {
            return Err(Gagal::Kurang);
        }
        Ok((e - q < 128 && b.0[e] == 0).then(|| (b.latin1(q, e), e + 1)))
    };
    fn baca(
        b: &Buf,
        p: usize,
        i: usize,
        na: usize,
        langkah: &mut usize,
        dat_ok: &dyn Fn(usize) -> Result<bool, Gagal>,
        desk: &dyn Fn(usize) -> Result<Option<(String, usize)>, Gagal>,
    ) -> Result<Option<(Vec<AtrMdl>, usize)>, Gagal> {
        let l = b.0.len();
        *langkah += 1;
        if *langkah > 20000 {
            return Ok(None);
        }
        if i == na {
            return Ok(if dat_ok(p)? { Some((Vec::new(), p)) } else { None });
        }
        let mut e = p;
        while e < l && e - p < 96 && cetak(b.0[e]) {
            e += 1;
        }
        if e >= l {
            return Err(Gagal::Kurang);
        }
        if e == p || e - p >= 96 || b.0[e] != 0 {
            return Ok(None);
        }
        let nm = b.latin1(p, e);
        let mut q = e + 1;
        if q + 12 > l {
            return Err(Gagal::Kurang);
        }
        let calc = b.i32(q);
        if calc != 0 && calc != 1 {
            return Ok(None);
        }
        q += 8;
        let atr = |kalk: bool, tipe: i32, bawaan: NilaiBawaan| AtrMdl {
            nama: nm.clone(),
            kalkulasi: kalk,
            tipe,
            bawaan,
        };
        if calc == 1 {
            let xp = b.str0(q)?.1;
            for k in 0..2 {
                if let Some((mut a, pp)) = baca(b, xp + k, i + 1, na, langkah, dat_ok, desk)? {
                    a.insert(0, atr(true, 0, NilaiBawaan::Angka(0.0)));
                    return Ok(Some((a, pp)));
                }
            }
            if let Some((ds, dp)) = desk(xp)? {
                if !ds.is_empty() {
                    if let Some((mut a, pp)) = baca(b, dp, i + 1, na, langkah, dat_ok, desk)? {
                        a.insert(0, atr(true, 0, NilaiBawaan::Angka(0.0)));
                        return Ok(Some((a, pp)));
                    }
                }
            }
            return Ok(None);
        }
        if q + 28 > l {
            return Err(Gagal::Kurang);
        }
        let ty = b.i32(q);
        q += 4;
        for w in kandidat(ty) {
            match w {
                Lebar::D4 | Lebar::D8 | Lebar::Ds => {
                    let (dvl, vq) = match w {
                        Lebar::Ds => {
                            let (s, sp) = b.str0(q)?;
                            (NilaiBawaan::Teks(s), sp)
                        }
                        _ => {
                            if q + 8 > l {
                                return Err(Gagal::Kurang);
                            }
                            if matches!(w, Lebar::D4) { (NilaiBawaan::Angka(b.i32(q) as f64), q + 4) } else { (NilaiBawaan::Angka(b.f64(q)), q + 8) }
                        }
                    };
                    let Some((ds, dp)) = desk(vq)? else { continue };
                    if ds.is_empty() {
                        continue;
                    }
                    if let Some((mut a, pp)) = baca(b, dp, i + 1, na, langkah, dat_ok, desk)? {
                        let tipe = if dikenal(ty) {
                            ty
                        } else if matches!(w, Lebar::Ds) {
                            3
                        } else if matches!(w, Lebar::D4) {
                            1
                        } else {
                            2
                        };
                        a.insert(0, atr(false, tipe, dvl));
                        return Ok(Some((a, pp)));
                    }
                }
                Lebar::S(k) | Lebar::B(k) => {
                    let teks = matches!(w, Lebar::S(_));
                    let (dvl, nq, v0) = if teks {
                        let (s, sp) = b.str0(q)?;
                        (NilaiBawaan::Teks(s), sp + k, sp)
                    } else {
                        let int = k == 5 || k == 4;
                        let v = if int { b.i32(q) as f64 } else { b.f64(q) };
                        (NilaiBawaan::Angka(v), q + k, q + if int { 4 } else { 8 })
                    };
                    if nq > l {
                        return Err(Gagal::Kurang);
                    }
                    // byte ekor sesudah nilai tidak boleh huruf (itu awal nama atribut berikutnya)
                    if (v0..nq).any(|z| cetak(b.0[z])) {
                        continue;
                    }
                    if let Some((mut a, pp)) = baca(b, nq, i + 1, na, langkah, dat_ok, desk)? {
                        let tipe = if dikenal(ty) {
                            ty
                        } else if teks {
                            3
                        } else if k == 5 || k == 4 {
                            1
                        } else {
                            2
                        };
                        a.insert(0, atr(false, tipe, dvl));
                        return Ok(Some((a, pp)));
                    }
                }
            }
        }
        Ok(None)
    }
    match baca(b, p, 0, na, &mut langkah, &dat_ok, &desk)? {
        Some(r) => Ok(r),
        None => Err(Gagal::Galat("Daftar atribut .mdl tidak bisa dipastikan. Kirim file .mdl ini supaya formatnya bisa dipelajari.".into())),
    }
}

const KURANG: &str = "header .mdl terpotong";

impl Bm {
    pub fn baca(u: Vec<u8>, nama: &str) -> Result<Bm, String> {
        let l = u.len();
        if !u.starts_with(b"### Block Model ###\n") {
            return Err("bukan block model Surpac (.mdl)".into());
        }
        let b = Buf(&u);
        let e = u[20..].iter().position(|c| *c == 10).ok_or(KURANG)? + 20;
        let versi = b.latin1(20, e);
        if !versi.trim_start().starts_with("Version 4") {
            return Err(format!("versi {versi} belum didukung (yang didukung: Version 4.0)"));
        }
        let mut p = e + 1;
        let berotasi = u[p..].starts_with(b"Rotated\n");
        if berotasi {
            p += 8;
        }
        if u.get(p) == Some(&0) {
            p += 1;
        }
        let teks = |p: usize| b.str0(p).map(|x| x.1).map_err(|_| KURANG.to_string());
        let mut letak = [p, 0, 0, 0, 0];
        letak[1] = teks(p)?;
        letak[2] = teks(letak[1])?;
        p = letak[2];
        if p + 20 + 72 + 128 + 8 > l {
            return Err(KURANG.into());
        }
        let tingkat: Vec<i32> = (0..if berotasi { 5 } else { 3 }).map(|k| b.i32(p + 4 * k)).collect();
        let maks_l = if berotasi { 15 } else { 19 };
        if tingkat[1..].iter().any(|v| !(0..=maks_l).contains(v)) || (berotasi && tingkat[0] != 2) {
            return Err("susunan header .mdl ini belum dikenali".into());
        }
        let maks = if berotasi { [tingkat[2], tingkat[3], tingkat[4]] } else { [tingkat[2]; 3] }.map(|v| v as u32);
        p += 4 * tingkat.len();
        let d: Vec<f64> = (0..9).map(|i| b.f64(p + i * 8)).collect();
        if d.iter().any(|v| !v.is_finite()) || d[3..].iter().any(|v| *v <= 0.0) {
            return Err("susunan header .mdl ini belum dikenali".into());
        }
        p += 72;
        let mut putar = None;
        if berotasi {
            let m: Sumbu = [0, 1, 2].map(|i| [0, 1, 2].map(|j| b.f64(p + 8 * (4 * i + j))));
            // kolomnya harus tegak lurus satu sama lain dan sepanjang satu, selain itu rumus baliknya salah
            let kali = |a: usize, c: usize| (0..3).map(|i| m[i][a] * m[i][c]).sum::<f64>();
            if !(0..3).all(|a| (0..3).all(|c| (kali(a, c) - (a == c) as u8 as f64).abs() < 1e-6)) {
                return Err("matriks rotasi .mdl ini belum dikenali".into());
            }
            putar = (0..3).any(|k| (m[k][k] - 1.0).abs() > 1e-12).then_some(m);
            p += 128;
        }
        if !berotasi && b.i32(p) != 0 {
            return Err("model .mdl ini berotasi dengan susunan yang belum dikenali".into());
        }
        letak[3] = p + 4;
        let na = b.i32(p + 4);
        if !(0..500).contains(&na) {
            return Err(format!("susunan header .mdl ini belum dikenali (jumlah atribut {na})"));
        }
        let (atr, akhir) = mdl_attrs(&b, p + 8, na as usize, if berotasi { 15 } else { 31 }).map_err(|e| match e { Gagal::Kurang => KURANG.to_string(), Gagal::Galat(e) => e })?;
        letak[4] = akhir;
        let mut bm = Bm {
            nama: nama.into(),
            kisi: Kisi { asal: [d[0], d[1], d[2]], akar: [d[3], d[4], d[5]], induk: tingkat[1] as u32, maks, putar },
            atr,
            sel: vec![],
            berotasi,
            panjang: [d[6], d[7], d[8]],
            letak,
            rekam: vec![],
            kamus: HashMap::new(),
            u: vec![],
        };
        bm.rekaman(&b, akhir + 4)?;
        if !bm.sel.iter().any(|s| s.l == bm.kisi.induk) {
            bm.kisi.induk = bm.sel.iter().map(|s| s.l).min().unwrap();
        }
        bm.u = u;
        Ok(bm)
    }
    fn rekaman(&mut self, b: &Buf, mut p: usize) -> Result<(), String> {
        let l = b.0.len();
        let potong = || "berkas .mdl terpotong atau rusak di akhir".to_string();
        let tipe: Vec<i32> = self.atr.iter().filter(|a| !a.kalkulasi).map(|a| a.tipe).collect();
        loop {
            if p + 8 > l {
                return Err(potong());
            }
            let (hi, lo) = (b.u32(p), b.u32(p + 4));
            if hi >= 0xffff_ff00 && lo >> 16 == 0xffff {
                break;
            }
            self.sel.push(self.dari_kunci(hi, lo));
            self.rekam.push(p + 8);
            p += 8;
            for t in &tipe {
                let n = if *t == 1 || *t == 3 { 4 } else { 8 };
                if p + n > l {
                    return Err(potong());
                }
                if *t == 3 && b.i32(p) < 0 {
                    let (s, q) = b.str0(p + 4).map_err(|_| potong())?;
                    self.kamus.insert(b.i32(p).wrapping_neg(), s);
                    p = q;
                } else {
                    p += n;
                }
            }
        }
        if self.sel.is_empty() { Err("block model ini tidak berisi blok".into()) } else { Ok(()) }
    }
    fn dari_kunci(&self, hi: u32, lo: u32) -> Sel {
        let mut i = [0i32; 3];
        if self.berotasi {
            let mut k = ((lo as u64) << 32 | hi as u64) >> 4;
            let l = hi & 15;
            for t in 1..=l {
                for s in [2, 1, 0] {
                    if t <= self.kisi.maks[s] {
                        i[s] = i[s] << 1 | (k & 1) as i32;
                        k >>= 1;
                    }
                }
            }
            return Sel { l, i };
        }
        let l = hi & 31;
        for t in 1..=l {
            let g = match t {
                1..=3 => hi >> (5 + 3 * (t - 1)),
                4..=9 => hi >> (14 + 3 * (t - 4)),
                _ => lo >> (3 * (t - 10)),
            };
            i = [i[0] << 1 | (g >> 2 & 1) as i32, i[1] << 1 | (g >> 1 & 1) as i32, i[2] << 1 | (g & 1) as i32];
        }
        Sel { l, i }
    }
    fn kunci(&self, s: Sel) -> (u32, u32) {
        if self.berotasi {
            let (mut k, mut b) = (s.l as u64, 4);
            for t in 1..=s.l {
                for x in [2, 1, 0] {
                    if t <= self.kisi.maks[x] {
                        k |= ((s.i[x] >> (self.kisi.t(s.l, x) - t) & 1) as u64) << b;
                        b += 1;
                    }
                }
            }
            return (k as u32, (k >> 32) as u32);
        }
        let (mut hi, mut lo) = (s.l, 0);
        for t in 1..=s.l {
            let d = |k: usize| (s.i[k] >> (s.l - t) & 1) as u32;
            let g = d(0) << 2 | d(1) << 1 | d(2);
            match t {
                1..=3 => hi |= g << (5 + 3 * (t - 1)),
                4..=9 => hi |= g << (14 + 3 * (t - 4)),
                _ => lo |= g << (3 * (t - 10)),
            }
        }
        (hi, lo)
    }

    /// Posisi dan ukuran satu blok; kadar dan domainnya kosong.
    pub fn blok(&self, s: Sel) -> Blok {
        Blok { p: self.kisi.pusat(s), uk: self.kisi.uk(s.l), kadar: None, domain: String::new(), pas: String::new(), density: None }
    }
    pub fn cari(&self, nama: &str) -> Option<usize> {
        self.atr.iter().position(|a| a.nama.eq_ignore_ascii_case(nama))
    }
    /// Letak nilai atribut ke-`a` untuk setiap blok.
    fn letak_nilai(&self, a: usize) -> impl Iterator<Item = usize> + '_ {
        let tipe: Vec<i32> = self.atr[..a].iter().filter(|a| !a.kalkulasi).map(|a| a.tipe).collect();
        self.rekam.iter().map(move |&p| tipe.iter().fold(p, |p, t| self.lewati(p, *t)))
    }
    fn lewati(&self, p: usize, tipe: i32) -> usize {
        match tipe {
            3 if self.u[p] & 0x80 != 0 => p + 5 + self.u[p + 4..].iter().position(|c| *c == 0).unwrap(),
            1 | 3 => p + 4,
            _ => p + 8,
        }
    }
    /// Nilai atribut angka; tanda kosong Leapfrog (-1e30) menjadi NaN. Atribut teks dibaca sebagai angka bila bisa.
    pub fn angka(&self, a: usize) -> Vec<f64> {
        let b = Buf(&self.u);
        if self.atr[a].kalkulasi {
            return vec![f64::NAN; self.sel.len()];
        }
        if self.atr[a].teks() {
            return self.teks(a).iter().map(|t| crate::data::angka(t).unwrap_or(f64::NAN)).collect();
        }
        let int = self.atr[a].tipe == 1;
        self.letak_nilai(a).map(|p| if int { b.i32(p) as f64 } else { b.f64(p) }).map(|v| if v <= -1e29 { f64::NAN } else { v }).collect()
    }
    pub fn teks(&self, a: usize) -> Vec<String> {
        if !self.atr[a].teks() || self.atr[a].kalkulasi {
            return self.angka(a).iter().map(|v| if v.is_finite() { v.to_string() } else { String::new() }).collect();
        }
        let b = Buf(&self.u);
        self.letak_nilai(a).map(|p| self.kamus.get(&(b.i32(p).wrapping_abs())).cloned().unwrap_or_default()).collect()
    }

    /// Blok baru di kisi yang sama untuk bagian wireframe yang belum punya blok. Blok induk yang pusatnya di luar AOI dilewati.
    pub fn tambahan(&self, w: &[Mesh], topo: Option<&Padat>, aoi: Option<[f64; 6]>, batas: &[Vec<[f64; 2]>]) -> Result<(Vec<(Sel, String)>, CatatanKerangka), String> {
        let k = &self.kisi;
        let lokal: Vec<Padat> = w.iter().map(|m| Padat::baru(&Mesh { v: m.v.iter().map(|p| k.lokal(*p)).collect(), ..m.clone() })).collect();
        let o = Kerangka { asal: [0.0; 3], blok: k.uk_induk(), sub: k.sub(), aoi, batas, lapangan: Some((k.asal, k.putar)) };
        let (isi, c) = kerangka::bangun(&lokal, topo, &o)?;
        let ada: HashSet<Sel> = self.sel.iter().copied().collect();
        let mut dalam: HashSet<Sel> = HashSet::new();
        for s in &self.sel {
            for l in (0..s.l).rev() {
                if !dalam.insert(k.atas(*s, l)) {
                    break;
                }
            }
        }
        fn pilah(k: &Kisi, ada: &HashSet<Sel>, dalam: &HashSet<Sel>, s: Sel, d: &str, o: &mut Vec<(Sel, String)>) {
            if ada.contains(&s) {
            } else if dalam.contains(&s) {
                k.anak(s).into_iter().for_each(|s| pilah(k, ada, dalam, s, d, o));
            } else {
                o.push((s, d.into()));
            }
        }
        let mut o = vec![];
        for b in isi {
            let l = k.induk + libm::round(libm::log2(k.uk_induk()[0] / b.uk[0])) as u32;
            let u = k.uk(l);
            let s = Sel { l, i: [0, 1, 2].map(|k| libm::floor(b.p[k] / u[k]) as i32) };
            if !(0..l).any(|t| ada.contains(&k.atas(s, t))) {
                pilah(k, &ada, &dalam, s, &b.domain, &mut o);
            }
        }
        Ok((o, c))
    }

    /// Berkas `.mdl` baru. `baru` = blok tambahan; `ubah` = atribut yang diperbarui (nilai untuk blok berkas lalu blok tambahan) dan
    /// blok mana yang memakainya. Blok lain dan atribut lain tetap; atribut yang belum ada ditambahkan di belakang.
    pub fn tulis(&self, nama: &str, baru: &[Sel], ubah: &[(Atribut, &[bool])]) -> Result<Vec<u8>, String> {
        let (mut k, mut panjang) = (self.kisi.clone(), self.panjang);
        let mut sel: Vec<Sel> = self.sel.iter().chain(baru).copied().collect();
        if !baru.is_empty() {
            // kisi melebar bila blok baru di luar kotak model: titik asal mundur sekian blok terbesar, akar digandakan
            let l0 = sel.iter().map(|s| s.l).min().unwrap();
            let geser = [0, 1, 2].map(|x| sel.iter().map(|s| k.atas(*s, l0).i[x]).min().unwrap().min(0));
            let u0 = k.uk(l0);
            k.asal = k.lapangan([0, 1, 2].map(|x| geser[x] as f64 * u0[x]));
            for s in &mut sel {
                s.i = [0, 1, 2].map(|x| s.i[x] - (geser[x] << (k.t(s.l, x) - k.t(l0, x))));
            }
            for x in 0..3 {
                let atas = sel.iter().map(|s| (s.i[x] + 1) as f64 * k.uk(s.l)[x]).fold(0.0, f64::max);
                panjang[x] = atas.max(panjang[x] - geser[x] as f64 * u0[x]);
            }
            while (0..3).any(|x| panjang[x] > k.akar[x] * (1.0 + 1e-9)) {
                (k.akar, k.induk, k.maks) = (k.akar.map(|a| a * 2.0), k.induk + 1, k.maks.map(|m| m + 1));
                sel.iter_mut().for_each(|s| s.l += 1);
            }
            let batas = if self.berotasi { 15 } else { 19 };
            if k.maks.iter().any(|m| *m > batas) {
                return Err(format!("Blok tambahan terlalu jauh dari model lama untuk satu berkas .mdl (paling banyak {batas} tingkat)."));
            }
        }
        // atribut lama yang diperbarui, lalu atribut baru di belakang
        let mut pakai: Vec<Option<usize>> = vec![None; self.atr.len()];
        let mut tambah: Vec<(String, usize)> = vec![];
        for (j, (a, _)) in ubah.iter().enumerate() {
            let (n, teks) = (a.nama(), matches!(a, Atribut::Teks(..)));
            match self.cari(&n) {
                Some(i) if !self.atr[i].kalkulasi && self.atr[i].teks() == teks => pakai[i] = Some(j),
                Some(_) => tambah.push((format!("{n}_nw"), j)),
                None if !tambah.iter().any(|t| t.0 == n) => tambah.push((n, j)),
                None => {}
            }
        }
        let [a, b, c, d, e] = self.letak;
        let mut o = self.u[..a].to_vec();
        let dasar = if nama.to_lowercase().ends_with(".mdl") { &nama[..nama.len() - 4] } else { nama };
        o.extend(crate::mdl::rapi(dasar).bytes().chain(*b".mdl\0"));
        o.extend(&self.u[b..c]);
        o.extend(&self.u[c..c + 4]);
        let t: Vec<u32> = if self.berotasi { vec![k.induk, k.maks[0], k.maks[1], k.maks[2]] } else { vec![k.induk, k.maks[0]] };
        // tingkat induk di berkas dipertahankan bila kisinya tidak berubah
        if k == self.kisi { o.extend(&self.u[c + 4..c + 4 + 4 * t.len()]) } else { t.iter().for_each(|v| o.extend(v.to_be_bytes())) }
        k.asal.into_iter().chain(k.akar).chain(panjang).for_each(|v| o.extend(v.to_be_bytes()));
        o.extend(&self.u[c + 4 + 4 * t.len() + 72..d]);
        o.extend((self.atr.len() as u32 + tambah.len() as u32).to_be_bytes());
        o.extend(&self.u[d + 4..e]);
        for (n, j) in &tambah {
            crate::mdl::kepala_atribut(&mut o, n, &ubah[*j].0);
        }
        o.extend([0; 4]);

        let tulis = Bm { nama: String::new(), kisi: k, atr: vec![], sel: vec![], u: vec![], berotasi: self.berotasi, panjang, letak: [0; 5], rekam: vec![], kamus: HashMap::new() };
        let mut urut: Vec<usize> = (0..sel.len()).collect();
        if !baru.is_empty() {
            let k = &tulis.kisi;
            let dalam = *k.maks.iter().max().unwrap();
            urut.sort_by_cached_key(|&i| {
                let q = [0, 1, 2].map(|x| (sel[i].i[x] as u64) << (dalam - k.t(sel[i].l, x)));
                (0..dalam).rev().fold(0u64, |a, t| a << 3 | (q[0] >> t & 1) << 2 | (q[1] >> t & 1) << 1 | (q[2] >> t & 1))
            });
        }
        // kode teks lama dipertahankan; teks baru mendapat kode sesudahnya
        let mut kode: HashMap<&str, i32> = HashMap::new();
        for (c, t) in &self.kamus {
            kode.entry(t).and_modify(|k| *k = (*k).min(*c)).or_insert(*c);
        }
        let mut akhir = self.kamus.keys().copied().max().unwrap_or(0);
        let mut keluar: HashSet<i32> = HashSet::new();
        let mut tulis_teks = |o: &mut Vec<u8>, c: i32, t: &str| if keluar.insert(c) {
            o.extend((-c).to_be_bytes());
            // berkasnya cp1252; huruf di luar ASCII jarang, dan hanya teks lama yang memuatnya
            o.extend(t.chars().map(ke_cp1252).chain([0]));
        } else {
            o.extend(c.to_be_bytes());
        };
        let n = self.sel.len();
        let buf = Buf(&self.u);
        for i in urut {
            let (hi, lo) = tulis.kunci(sel[i]);
            o.extend(hi.to_be_bytes().into_iter().chain(lo.to_be_bytes()));
            let mut p = if i < n { self.rekam[i] } else { 0 };
            for (a, j) in self.atr.iter().zip(&pakai).filter(|x| !x.0.kalkulasi) {
                let kini = p;
                if i < n {
                    p = self.lewati(p, a.tipe);
                }
                let nilai = j.map(|j| &ubah[j]).filter(|u| u.1[i]).map(|u| &u.0);
                match (nilai, a.tipe) {
                    (Some(Atribut::Teks(_, v)), _) => {
                        let c = *kode.entry(v[i]).or_insert_with(|| { akhir += 1; akhir });
                        tulis_teks(&mut o, c, v[i]);
                    }
                    (Some(Atribut::Angka(_, v)), 1) => o.extend((if v[i].is_finite() { libm::round(v[i]) } else { a.kosong() } as i32).to_be_bytes()),
                    (Some(Atribut::Angka(_, v)), _) => o.extend((if v[i].is_finite() { v[i] } else { a.kosong() }).to_be_bytes()),
                    (None, 3) if i < n => {
                        let c = buf.i32(kini).wrapping_abs();
                        // kode tanpa teks (0 = kosong) disalin apa adanya
                        match self.kamus.get(&c) {
                            Some(t) => tulis_teks(&mut o, c, t),
                            None => o.extend(&self.u[kini..p]),
                        }
                    }
                    (None, _) if i < n => o.extend(&self.u[kini..p]),
                    (None, 3) => {
                        let t = match &a.bawaan { NilaiBawaan::Teks(t) => t.as_str(), _ => "" };
                        let c = *kode.entry(t).or_insert_with(|| { akhir += 1; akhir });
                        tulis_teks(&mut o, c, t);
                    }
                    (None, t) => {
                        let v = match a.bawaan { NilaiBawaan::Angka(v) => v, _ => -99.0 };
                        if t == 1 { o.extend((v as i32).to_be_bytes()) } else { o.extend(v.to_be_bytes()) }
                    }
                }
            }
            for (_, j) in &tambah {
                let (a, kena) = &ubah[*j];
                match a {
                    Atribut::Angka(_, v) => o.extend(if kena[i] && v[i].is_finite() { v[i] } else { -99.0 }.to_be_bytes()),
                    Atribut::Teks(_, v) => {
                        let t = if kena[i] { v[i] } else { "" };
                        let c = *kode.entry(t).or_insert_with(|| { akhir += 1; akhir });
                        tulis_teks(&mut o, c, t);
                    }
                }
            }
        }
        o.extend(if self.berotasi { [255, 255, 255, 240, 255, 255, 255, 255] } else { [255, 255, 255, 224, 255, 255, 255, 255] });
        Ok(o)
    }
}
fn ke_cp1252(c: char) -> u8 {
    if (c as u32) < 128 { c as u8 } else { (128..=255u8).find(|b| cp1252(*b) == c).unwrap_or(b'?') }
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::padat::balok;

    const ROTASI: &[u8] = include_bytes!("../tests/data/rotasi_fiktif.mdl");

    fn dekat(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }
    fn blok(p: [f64; 3], uk: f64) -> Blok {
        Blok { p, uk: [uk; 3], kadar: None, domain: String::new(), pas: String::new(), density: None }
    }
    /// Model 40 x 20 x 10 m di titik asal bukan nol: 7 blok 10 m, dan satu blok terpecah menjadi delapan sub-blok 5 m.
    fn contoh() -> Vec<u8> {
        let mut b: Vec<Blok> = (0..7).map(|i| blok([1005.0 + (i % 4) as f64 * 10.0, 2005.0 + (i / 4) as f64 * 10.0, 305.0], 10.0)).collect();
        b.extend((0..8).map(|q| blok([1032.5 + (q & 1) as f64 * 5.0, 2012.5 + (q >> 1 & 1) as f64 * 5.0, 302.5 + (q >> 2) as f64 * 5.0], 5.0)));
        let au = (0..15).map(|i| if i % 5 == 4 { f64::NAN } else { i as f64 / 3.0 }).collect();
        let kode = (0..15).map(|i| if i < 7 { "VN" } else if i < 10 { "WST" } else { "" }).collect();
        crate::mdl::tulis("lama.mdl", &b, &[Atribut::Angka("au".into(), au), Atribut::Teks("kode".into(), kode)]).unwrap()
    }

    /// Jawabannya dibuat tanpa kode aplikasi (`mdl_rotasi.py`); susunannya mengikuti ekspor Leapfrog Geo.
    #[test]
    fn berotasi_dan_miring() {
        let m = Bm::baca(ROTASI.to_vec(), "rotasi_fiktif.mdl").unwrap();
        let t = include_str!("../tests/data/rotasi_fiktif_jawaban.csv");
        let (au, bt) = (m.angka(m.cari("AU").unwrap()), m.teks(m.cari("batuan").unwrap()));
        assert_eq!(m.sel.len(), t.lines().count() - 1);
        for (i, r) in t.lines().skip(1).enumerate() {
            let r: Vec<&str> = r.split(',').collect();
            let f = |k: usize| r[k].parse::<f64>().unwrap();
            let b = m.blok(m.sel[i]);
            assert!(dekat(b.p, [f(0), f(1), f(2)]) && dekat(b.uk, [f(3), f(4), f(5)]), "{i}: {b:?}");
            assert!(if r[6].is_empty() { au[i].is_nan() } else { au[i] == f(6) }, "{i}");
            assert_eq!(bt[i], r[7]);
            // induk dari sub-blok, dan koordinat model
            assert!(dekat(m.kisi.lapangan(m.kisi.lokal(b.p)), b.p));
        }
        assert_eq!(m.kisi.uk_induk(), [100.0, 100.0, 8.0]);
        let (a, b) = (m.blok(m.sel[44]), m.blok(m.sel[75]));
        assert!(dekat(m.kisi.pusat_induk(a.p, a.uk), m.kisi.pusat_induk(b.p, b.uk)) && a.uk == [25.0, 25.0, 4.0]);
    }

    #[test]
    fn tanpa_perubahan_berkasnya_sama() {
        // hanya nama model yang ditulis ulang
        let m = Bm::baca(ROTASI.to_vec(), "x").unwrap();
        assert!(m.tulis("rotasi_uji.mdl", &[], &[]).unwrap() == ROTASI);
        let u = contoh();
        assert!(Bm::baca(u.clone(), "x").unwrap().tulis("lama", &[], &[]).unwrap() == u);
        assert!(Bm::baca(u[..u.len() - 20].to_vec(), "x").is_err());
    }

    #[test]
    fn hanya_blok_terpilih_yang_berubah() {
        for u in [contoh(), ROTASI.to_vec()] {
            let m = Bm::baca(u, "x").unwrap();
            let n = m.sel.len();
            let kena: Vec<bool> = (0..n).map(|i| i % 3 == 0).collect();
            let (au, nama_teks) = (m.angka(0), m.atr.last().unwrap().nama.clone());
            let baru = (0..n).map(|i| if i % 6 == 0 { 100.0 + i as f64 } else { f64::NAN }).collect();
            let o = m.tulis("baru", &[], &[
                (Atribut::Angka("AU".into(), baru), &kena),
                (Atribut::Teks(nama_teks.clone(), vec!["VEIN BARU"; n]), &kena),
                (Atribut::Teks("tgl_estimasi".into(), vec!["2026-12-30"; n]), &kena),
            ]).unwrap();
            let b = Bm::baca(o, "y").unwrap();
            assert_eq!((&b.sel, &b.kisi, b.atr.len()), (&m.sel, &m.kisi, m.atr.len() + 1));
            let (a2, t1, t2, tgl) = (b.angka(0), m.teks(m.cari(&nama_teks).unwrap()), b.teks(b.cari(&nama_teks).unwrap()), b.teks(b.cari("tgl_estimasi").unwrap()));
            for i in 0..n {
                if kena[i] {
                    assert_eq!((a2[i], t2[i].as_str(), tgl[i].as_str()), (if i % 6 == 0 { 100.0 + i as f64 } else { -99.0 }, "VEIN BARU", "2026-12-30"));
                } else {
                    assert_eq!((a2[i].to_bits(), &t2[i], tgl[i].as_str()), (au[i].to_bits(), &t1[i], ""));
                }
            }
        }
    }

    #[test]
    fn blok_tambahan_di_kisi_yang_sama() {
        let m = Bm::baca(contoh(), "x").unwrap();
        // wireframe baru melewati tepi model ke segala arah; sebagian sudah punya blok
        let w = [Mesh { nama: "VN".into(), ..balok([985.0, 2000.0, 290.0], [1040.0, 2020.0, 310.0]) }];
        let (t, _) = m.tambahan(&w, None, None, &[]).unwrap();
        let v = |s: &Sel| m.blok(*s).uk.iter().product::<f64>();
        // seluruh wireframe 55 x 20 x 20 dikurangi model lama 40 x 20 x 10, tanpa tumpang tindih
        assert_eq!(t.iter().map(|x| v(&x.0)).sum::<f64>(), 55.0 * 20.0 * 20.0 - 40.0 * 20.0 * 10.0);
        let mut titik = HashSet::new();
        for s in m.sel.iter().chain(t.iter().map(|x| &x.0)) {
            let b = m.blok(*s);
            for q in 0..8 {
                let p = [0, 1, 2].map(|k| b.p[k] + if q >> k & 1 == 1 { 0.25 } else { -0.25 } * b.uk[k]);
                if b.uk[0] == 5.0 { assert!(titik.insert(b.p.map(f64::to_bits)) || q > 0) } else { assert!(titik.insert(p.map(f64::to_bits))) }
            }
        }
        // berkas barunya memuat blok lama dan blok tambahan di tempat yang benar, walaupun titik asalnya mundur
        let s: Vec<Sel> = t.iter().map(|x| x.0).collect();
        let n = m.sel.len();
        let au: Vec<f64> = (0..n + s.len()).map(|i| i as f64).collect();
        let kena: Vec<bool> = (0..n + s.len()).map(|i| i >= n).collect();
        let b = Bm::baca(m.tulis("baru", &s, &[(Atribut::Angka("au".into(), au), &kena)]).unwrap(), "y").unwrap();
        assert_eq!((b.sel.len(), b.kisi.asal, b.kisi.uk_induk()), (n + s.len(), [980.0, 2000.0, 290.0], [10.0; 3]));
        let letak = |m: &Bm, s: &[Sel], a: &dyn Fn(usize) -> f64| -> HashMap<[u64; 3], u64> { s.iter().enumerate().map(|(i, s)| (m.blok(*s).p.map(f64::to_bits), a(i).to_bits())).collect() };
        let semua: Vec<Sel> = m.sel.iter().chain(&s).copied().collect();
        let (lama, isi) = (m.angka(0), b.angka(0));
        assert_eq!(letak(&m, &semua, &|i| if i < n { lama[i] } else { i as f64 }), letak(&b, &b.sel, &|i| isi[i]));
        // blok yang sudah ada tidak dibuat lagi, dan AOI membatasi blok tambahan
        assert!(m.tambahan(&[Mesh { nama: "VN".into(), ..balok([1000.0, 2000.0, 300.0], [1040.0, 2020.0, 310.0]) }], None, None, &[]).unwrap().0.is_empty());
        let (t, _) = m.tambahan(&w, None, Some([980.0, 1040.0, 2000.0, 2020.0, 300.0, 320.0]), &[]).unwrap();
        assert_eq!(t.iter().map(|x| v(&x.0)).sum::<f64>(), 15.0 * 20.0 * 10.0);
    }

    #[test]
    fn blok_tambahan_model_miring() {
        let m = Bm::baca(ROTASI.to_vec(), "x").unwrap();
        // kotak wireframe searah sumbu model, dari model lama sampai satu blok induk di luarnya
        let l = balok([0.0, 0.0, 0.0], [400.0, 300.0, 40.0]);
        let w = [Mesh { nama: "VN".into(), v: l.v.iter().map(|p| m.kisi.lapangan(*p)).collect(), ..l }];
        let (t, _) = m.tambahan(&w, None, None, &[]).unwrap();
        assert_eq!(t.len(), 15);
        for (s, _) in &t {
            let p = m.kisi.lokal(m.blok(*s).p);
            assert!((p[0] - 350.0).abs() < 1e-6 && m.blok(*s).uk == [100.0, 100.0, 8.0]);
        }
        let s: Vec<Sel> = t.iter().map(|x| x.0).collect();
        let kena = vec![true; m.sel.len() + s.len()];
        let b = Bm::baca(m.tulis("baru", &s, &[(Atribut::Angka("sg".into(), vec![2.7; kena.len()]), &kena)]).unwrap(), "y").unwrap();
        assert!(b.sel.len() == 91 && b.kisi == m.kisi && b.angka(1).iter().all(|v| *v == 2.7));
        // topografi datar di lapangan memotong menurut elevasi sebenarnya, bukan menurut sumbu Z model
        let z = m.kisi.lapangan([350.0, 150.0, 20.0])[2];
        let topo = Padat::baru(&Mesh { nama: "topo".into(), v: vec![[0.0, 0.0, z], [20_000.0, 0.0, z], [0.0, 20_000.0, z]], t: vec![[0, 1, 2]], buang: 0 });
        let (t, c) = m.tambahan(&w, Some(&topo), None, &[]).unwrap();
        assert!(!t.is_empty() && t.len() < 400 && c.atas_topo > 0.0);
        assert!(t.iter().all(|(s, _)| m.blok(*s).p[2] <= z));
    }

    /// Data dan model yang diputar bersama-sama memberi taksiran yang sama bila variogramnya sama ke semua arah.
    #[test]
    fn kriging_model_miring_sama_dengan_yang_tegak() {
        use crate::data::Komposit;
        use crate::hitung::{Par, tandai};
        use crate::kriging::Kriging;
        use crate::vario::{Jenis, Struktur, Variogram};
        let m = Bm::baca(ROTASI.to_vec(), "x").unwrap();
        let tegak = Kisi { putar: None, ..m.kisi.clone() };
        let mut hasil = vec![];
        for k in [&m.kisi, &tegak] {
            let b: Vec<Blok> = m.sel.iter().map(|s| Blok { p: k.pusat(*s), uk: k.uk(s.l), ..blok([0.0; 3], 1.0) }).collect();
            let c: Vec<Komposit> = (0..60).map(|i| Komposit { p: k.lapangan([(i * 37 % 300) as f64, (i * 71 % 290) as f64, (i * 13 % 40) as f64]), kadar: 1.0 + (i * 7 % 11) as f64, domain: String::new(), lubang: format!("L{}", i / 4) }).collect();
            let t = tandai(&c, &b, &[], false);
            let mut par = Par { putar: k.putar, ..Default::default() };
            par.domain.entry("Semua".into()).or_default().vario = Variogram { nugget: 1.0, struktur: vec![Struktur { jenis: Jenis::Spherical, sill: 9.0, range: [120.0; 3] }], ..Default::default() };
            let mut g = Kriging::siapkan_induk(&c, &b, &t, &par, false, Some((k.asal, k.uk_induk()))).unwrap();
            while !g.jalan(1000) {}
            hasil.push(g);
        }
        let (a, b) = (&hasil[0], &hasil[1]);
        for i in 0..m.sel.len() {
            let (x, y, u, v) = (a.hasil[i].unwrap(), b.hasil[i].unwrap(), a.mutu[i].unwrap(), b.mutu[i].unwrap());
            assert!((x.0 - y.0).abs() < 1e-6 && x.1 == y.1 && (u.kv - v.kv).abs() < 1e-4, "{i}: {x:?} {y:?}");
        }
        // sub-blok satu induk berkadar sama
        assert!(a.hasil[44..].iter().all(|h| *h == a.hasil[44]) && a.hasil[0].unwrap().0 != a.hasil[1].unwrap().0);
    }
}
