//! Impor CSV komposit dan block model, dengan pemetaan kolom.
use crate::berkas::{tabel, teks_utf8};
use crate::js;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default)]
pub struct Tabel {
    pub kolom: Vec<String>,
    pub baris: Vec<Vec<String>>,
}
impl Tabel {
    pub fn baca(u: &[u8]) -> Result<Tabel, String> {
        let mut b = tabel(&teks_utf8(u)).into_iter().filter(|r| r.iter().any(|c| !c.is_empty()));
        let kolom = b.next().ok_or("berkas kosong")?;
        let baris: Vec<_> = b.collect();
        if kolom.len() < 4 || baris.is_empty() {
            return Err("tabel harus punya judul kolom dan paling sedikit 4 kolom (X, Y, Z, kadar)".into());
        }
        Ok(Tabel { kolom, baris })
    }
    /// Kolom pertama yang namanya cocok, menurut urutan `nama`.
    pub(crate) fn cari(&self, nama: &[&str]) -> Option<usize> {
        let k: Vec<String> = self.kolom.iter().map(|k| k.to_uppercase().replace([' ', '-', '.'], "_")).collect();
        nama.iter().find_map(|n| k.iter().position(|k| k == n))
    }
    fn awalan(&self, nama: &[&str]) -> Option<usize> {
        let k: Vec<String> = self.kolom.iter().map(|k| k.to_uppercase()).collect();
        nama.iter().find_map(|n| k.iter().position(|k| k.starts_with(n)))
    }
    /// Kolom pertama yang judulnya nama unsur, mis. `Ni`, `NI_PCT`, `gold`.
    fn kolom_unsur(&self) -> Option<usize> {
        self.kolom.iter().position(|k| unsur_satuan(k).is_some())
    }
}

/// (kata di judul kolom, nama unsur, satuannya persen)
const UNSUR: &[(&str, &str, bool)] = &[
    ("AU", "Au", false), ("GOLD", "Au", false), ("EMAS", "Au", false), ("AG", "Ag", false), ("SILVER", "Ag", false), ("PERAK", "Ag", false),
    ("PT", "Pt", false), ("PD", "Pd", false), ("NI", "Ni", true), ("NICKEL", "Ni", true), ("NIKEL", "Ni", true), ("CO", "Co", true),
    ("FE", "Fe", true), ("CU", "Cu", true), ("PB", "Pb", true), ("ZN", "Zn", true), ("SN", "Sn", true), ("MN", "Mn", true), ("CR", "Cr", true),
    ("AL", "Al", true), ("MGO", "MgO", true), ("SIO2", "SiO2", true), ("AL2O3", "Al2O3", true), ("FE2O3", "Fe2O3", true), ("CAO", "CaO", true), ("MNO", "MnO", true), ("CR2O3", "Cr2O3", true),
];

/// Nama unsur dan satuan (true = persen) dari judul kolom kadar; `None` bila judulnya tidak menyebut unsur.
/// Satuan di judul (`_PCT`, `%`, `_PPM`, `_GPT`) menang atas satuan lazim unsurnya.
pub fn unsur_satuan(judul: &str) -> Option<(String, bool)> {
    let j = judul.to_uppercase();
    let mut kata = j.split(|c: char| !c.is_ascii_alphanumeric()).filter(|k| !k.is_empty());
    let (_, nama, lazim) = UNSUR.iter().find(|u| Some(u.0) == kata.clone().next())?;
    let persen = if j.contains('%') || kata.clone().any(|k| k == "PCT" || k == "PERCENT" || k == "PERSEN") {
        true
    } else if kata.any(|k| matches!(k, "PPM" | "GPT" | "G" | "GT")) {
        false
    } else {
        *lazim
    };
    Some((nama.to_string(), persen))
}

pub(crate) const DENSITY: &[&str] = &["DENSITY", "DENS", "SG", "BD", "DENSITAS", "BULK_DENSITY", "DRY_DENSITY", "SG_CORE"];
pub(crate) const X: &[&str] = &["X", "EAST", "EASTING", "XC", "XCENTRE", "X_CENTRE", "XCENTER", "X_CENTER", "CENTROID_X", "XCEN", "XMID", "MID_X", "E", "TIMUR"];
pub(crate) const Y: &[&str] = &["Y", "NORTH", "NORTHING", "YC", "YCENTRE", "Y_CENTRE", "YCENTER", "Y_CENTER", "CENTROID_Y", "YCEN", "YMID", "MID_Y", "N", "UTARA"];
pub(crate) const Z: &[&str] = &["Z", "RL", "ELEV", "ELEVATION", "ZC", "ZCENTRE", "Z_CENTRE", "ZCENTER", "Z_CENTER", "CENTROID_Z", "ZCEN", "ZMID", "MID_Z", "ELEVASI"];
pub(crate) const DOMAIN: &[&str] = &["DOMAIN", "DOM", "ZONE", "ZONA", "ORE_DOMAIN", "KODE_DOMAIN", "VEIN", "LODE", "OBJECT"];

/// Kolom yang dipakai; `None` = tidak ada.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Peta {
    pub x: Option<usize>,
    pub y: Option<usize>,
    pub z: Option<usize>,
    pub kadar: Option<usize>,
    pub domain: Option<usize>,
    /// komposit: Hole ID; block model: nomor pass
    pub label: Option<usize>,
    pub ukuran: [Option<usize>; 3],
    pub density: Option<usize>,
    /// kolom kadar unsur lain, dihitung terpisah dengan parameternya sendiri
    pub lain: Vec<usize>,
}
/// Kolom lain yang judulnya menyebut unsur yang belum ada; satu kolom per unsur.
pub(crate) fn kolom_lain(t: &Tabel, kadar: Option<usize>) -> Vec<usize> {
    let mut ada: Vec<String> = kadar.and_then(|k| unsur_satuan(&t.kolom[k])).map(|u| u.0).into_iter().collect();
    let mut o = vec![];
    for (i, k) in t.kolom.iter().enumerate().filter(|(i, _)| Some(*i) != kadar) {
        // NN, simulasi, pass dan mutu kriging unsur itu bukan kadarnya
        let bukan = k.to_uppercase().split(|c: char| !c.is_ascii_alphanumeric()).skip(1).any(|k| matches!(k, "NN" | "PASS" | "PS" | "SIM" | "KV" | "KE" | "SOR" | "VAR" | "P10" | "P50" | "P90" | "REC"));
        if let Some((u, _)) = unsur_satuan(k).filter(|u| !bukan && !ada.contains(&u.0)) {
            ada.push(u);
            o.push(i);
        }
    }
    o
}
impl Peta {
    pub fn komposit(t: &Tabel) -> Peta {
        let mut p = Peta {
            x: t.cari(X),
            y: t.cari(Y),
            z: t.cari(Z),
            kadar: t.cari(&["AU_CUT", "AU_TC", "AU_CAP", "AU", "AU_PPM", "AU_GPT", "AU_G_T", "GRADE", "KADAR"]).or_else(|| t.awalan(&["AU"])).or_else(|| t.kolom_unsur()),
            domain: t.cari(DOMAIN),
            label: t.cari(&["HOLE_ID", "HOLEID", "BHID", "HOLE", "DHID", "HOLENAME", "LUBANG"]),
            density: t.cari(DENSITY),
            ..Default::default()
        };
        p.lain = kolom_lain(t, p.kadar);
        p
    }
    pub fn blok(t: &Tabel) -> Peta {
        let u = |a: &str| t.cari(&[&format!("D{a}"), &format!("{a}INC"), &format!("{a}_INC"), &format!("DIM_{a}"), &format!("{a}SIZE"), &format!("{a}_SIZE"), &format!("SIZE_{a}"), &format!("{a}_EXTENT")]);
        let mut p = Peta {
            kadar: t.cari(&["AU_OK", "AU_FINAL", "EST_AU", "OK_AU", "AU_EST", "AU", "AU_PPM", "AU_GPT", "GRADE", "KADAR", "EST"]).or_else(|| t.awalan(&["AU"])).or_else(|| t.kolom_unsur()),
            label: t.cari(&["PASS", "EST_PASS", "PASS_NO", "PS", "RUN", "EST_PS", "AU_PASS"]),
            ukuran: [u("X"), u("Y"), u("Z")],
            ..Self::komposit(t)
        };
        p.lain = kolom_lain(t, p.kadar);
        p
    }
    pub fn lengkap(&self) -> bool {
        self.x.is_some() && self.y.is_some() && self.z.is_some() && self.kadar.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Komposit {
    pub p: [f64; 3],
    pub kadar: f64,
    pub domain: String,
    pub lubang: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Blok {
    pub p: [f64; 3],
    pub uk: [f64; 3],
    pub kadar: Option<f64>,
    pub domain: String,
    pub pas: String,
    pub density: Option<f64>,
}

/// Catatan mutu data saat impor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catatan {
    pub baris: usize,
    pub tanpa_koordinat: usize,
    pub tanpa_kadar: usize,
    pub di_bawah_deteksi: usize,
    pub berhimpit: usize,
}

pub(crate) enum Kadar {
    Ada(f64),
    Bdl(f64),
    Kosong,
}
/// `<x` dan nilai negatif kecil (konvensi -LOD) = di bawah batas deteksi, dipakai separuhnya. `<= -1` = kode kosong.
pub(crate) fn kadar(s: &str) -> Kadar {
    let s = s.trim();
    if let Some(r) = s.strip_prefix('<') {
        return angka(r).map_or(Kadar::Kosong, |v| Kadar::Bdl(v / 2.0));
    }
    match angka(s) {
        Some(v) if v <= -1.0 => Kadar::Kosong,
        Some(v) if v < 0.0 => Kadar::Bdl(-v / 2.0),
        Some(v) => Kadar::Ada(v),
        None => Kadar::Kosong,
    }
}
/// Angka dengan titik atau koma desimal.
pub fn angka(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let v = if s.contains(',') && !s.contains('.') { js::number(&s.replace(',', ".")) } else { js::number(s) };
    v.is_finite().then_some(v)
}

pub(crate) fn isi<'a>(r: &'a [String], k: Option<usize>) -> &'a str {
    k.and_then(|k| r.get(k)).map_or("", |s| s.as_str())
}
/// "1.0" dan "1" = domain yang sama.
pub fn kode(s: &str) -> String {
    match s.trim().strip_suffix(".0") {
        Some(a) if a.bytes().all(|b| b.is_ascii_digit()) => a.into(),
        _ => s.trim().into(),
    }
}
fn koordinat(r: &[String], m: &Peta) -> Option<[f64; 3]> {
    Some([angka(isi(r, m.x))?, angka(isi(r, m.y))?, angka(isi(r, m.z))?])
}

pub fn komposit(t: &Tabel, m: &Peta) -> Result<(Vec<Komposit>, Catatan), String> {
    if !m.lengkap() {
        return Err("kolom X, Y, Z, dan kadar harus dipilih".into());
    }
    let mut c = Catatan { baris: t.baris.len(), ..Default::default() };
    let mut o = vec![];
    let mut ada = std::collections::HashSet::new();
    for r in &t.baris {
        let Some(p) = koordinat(r, m) else {
            c.tanpa_koordinat += 1;
            continue;
        };
        let k = match kadar(isi(r, m.kadar)) {
            Kadar::Ada(v) => v,
            Kadar::Bdl(v) => {
                c.di_bawah_deteksi += 1;
                v
            }
            Kadar::Kosong => {
                c.tanpa_kadar += 1;
                continue;
            }
        };
        if !ada.insert(p.map(f64::to_bits)) {
            c.berhimpit += 1;
        }
        o.push(Komposit { p, kadar: k, domain: kode(isi(r, m.domain)), lubang: isi(r, m.label).into() });
    }
    if o.is_empty() { Err("tidak ada baris komposit yang terbaca; periksa pilihan kolom".into()) } else { Ok((o, c)) }
}

/// Sampel density: `kadar` = density (t/m3). Kosong bila tabel tidak punya kolomnya.
pub fn density(t: &Tabel, m: &Peta) -> Vec<Komposit> {
    let Some(d) = m.density else { return vec![] };
    let mut k = komposit(t, &Peta { kadar: Some(d), ..m.clone() }).map_or(vec![], |x| x.0);
    k.retain(|k| k.kadar > 0.0);
    k
}

/// Jarak antar pusat blok yang paling sering muncul.
fn selang(v: impl Iterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<i64> = v.map(|x| libm::round(x * 1000.0) as i64).collect();
    v.sort_unstable();
    v.dedup();
    let mut n = std::collections::BTreeMap::new();
    for w in v.windows(2) {
        *n.entry(w[1] - w[0]).or_insert(0usize) += 1;
    }
    n.into_iter().max_by_key(|x| (x.1, -x.0)).map(|x| x.0 as f64 / 1000.0)
}

/// `bawaan` = ukuran blok bila tabel tidak punya kolom ukuran; bila kosong ditebak dari jarak antar pusat blok.
pub fn blok(t: &Tabel, m: &Peta, bawaan: Option<[f64; 3]>) -> Result<(Vec<Blok>, Catatan), String> {
    if !m.lengkap() {
        return Err("kolom X, Y, Z, dan kadar harus dipilih".into());
    }
    let mut c = Catatan { baris: t.baris.len(), ..Default::default() };
    let mut o: Vec<Blok> = vec![];
    for r in &t.baris {
        let Some(p) = koordinat(r, m) else {
            c.tanpa_koordinat += 1;
            continue;
        };
        // kriging boleh menghasilkan nilai negatif kecil; kode kosong Surpac = -99 dan sejenisnya
        let k = angka(isi(r, m.kadar)).filter(|v| *v > -1.0);
        c.tanpa_kadar += k.is_none() as usize;
        let uk = m.ukuran.map(|k| angka(isi(r, k)).filter(|v| *v > 0.0).unwrap_or(0.0));
        o.push(Blok { p, uk, kadar: k, domain: kode(isi(r, m.domain)), pas: kode(isi(r, m.label)), density: angka(isi(r, m.density)).filter(|v| *v > 0.0) });
    }
    if o.is_empty() {
        return Err("tidak ada baris blok yang terbaca; periksa pilihan kolom".into());
    }
    for d in 0..3 {
        if o.iter().any(|b| b.uk[d] == 0.0) {
            let s = bawaan.map(|b| b[d]).filter(|b| *b > 0.0).or_else(|| selang(o.iter().map(|b| b.p[d]))).ok_or("ukuran blok tidak diketahui; isi ukurannya")?;
            o.iter_mut().filter(|b| b.uk[d] == 0.0).for_each(|b| b.uk[d] = s);
        }
    }
    Ok((o, c))
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn unsur_dan_satuan_dari_judul_kolom() {
        let u = |j| unsur_satuan(j).map(|(n, p)| (n, if p { "%" } else { "g/t" }));
        assert_eq!(u("Ni"), Some(("Ni".into(), "%")));
        assert_eq!(u("NI_PCT"), Some(("Ni".into(), "%")));
        assert_eq!(u("gold"), Some(("Au".into(), "g/t")));
        assert_eq!(u("Au_ppm"), Some(("Au".into(), "g/t")));
        assert_eq!(u("Au (%)"), Some(("Au".into(), "%")));
        assert_eq!(u("Co ppm"), Some(("Co".into(), "g/t")));
        assert_eq!(u("SiO2"), Some(("SiO2".into(), "%")));
        // kata yang hanya berawalan lambang unsur bukan kolom kadar
        assert_eq!((u("Code"), u("Alteration"), u("GRADE"), u("Z")), (None, None, None, None));
        let t = Tabel::baca(b"HoleID,X,Y,Z,Code,Ni,Fe\nA,1,2,3,LIM,1.4,40").unwrap();
        assert_eq!((Peta::komposit(&t).kadar, Peta::blok(&t).kadar), (Some(5), Some(5)));
        let t = Tabel::baca(b"HoleID,X,Y,Z,gold\nA,1,2,3,1.4").unwrap();
        assert_eq!(Peta::komposit(&t).kadar, Some(4));
    }
    #[test]
    fn komposit_dengan_data_bermasalah() {
        let t = Tabel::baca(b"Hole_ID;East;North;RL;Au;Domain\nA1;10,5;20;5;1,25;1.0\nA1;10,5;20;5;<0,02;1\nA2;11;20;5;-0.01;V2\nA3;;20;5;3;1\nA4;12;20;5;-99;1\nA5;12;20;6;;1\n\n").unwrap();
        let m = Peta::komposit(&t);
        assert!(m.lengkap() && m.domain == Some(5) && m.label == Some(0));
        let (k, c) = komposit(&t, &m).unwrap();
        assert_eq!(k.iter().map(|k| k.kadar).collect::<Vec<_>>(), [1.25, 0.01, 0.005]);
        assert_eq!((k[0].domain.as_str(), k[2].domain.as_str(), k[0].p[0]), ("1", "V2", 10.5));
        assert_eq!(c, Catatan { baris: 6, tanpa_koordinat: 1, tanpa_kadar: 2, di_bawah_deteksi: 2, berhimpit: 1 });
    }
    #[test]
    fn blok_ukuran_ditebak_atau_dari_kolom() {
        let t = Tabel::baca(b"X,Y,Z,au_ok,pass\n2.5,5,1,1.0,1\n7.5,5,1,-99,\n12.5,15,3.5,0.4,2\n12.5,25,6,0.4,2").unwrap();
        let (b, c) = blok(&t, &Peta::blok(&t), None).unwrap();
        assert_eq!((b[0].uk, b[1].kadar, c.tanpa_kadar), ([5.0, 10.0, 2.5], None, 1));
        let t = Tabel::baca(b"X,Y,Z,DX,DY,DZ,AU,DENSITY\n1,1,1,2,2,2,1,2.6\n1,1,2,2,2,1,1,").unwrap();
        let (b, _) = blok(&t, &Peta::blok(&t), None).unwrap();
        assert_eq!((b[1].uk, b[0].density, b[1].density), ([2.0, 2.0, 1.0], Some(2.6), None));
    }
}
