//! Tabel CSV dan pengenalan kolom: port `parseDelim`, `mkTable`, `numV`, `findCol`, `feat`, `score`.
use std::collections::HashSet;

pub const HOLE: &str = "HOLE_ID|HOLEID|BHID|DHID|HOLE|HOLE_NAME|HOLE_NO|HOLENUMBER|DRILLHOLE|DRILLHOLE_ID|DRILLHOLE_NAME|NAMA_LUBANG|LUBANG|KODE_LUBANG|NO_LUBANG|ID";
pub const FROM: &str = "FROM|DEPTH_FROM|FROM_M|M_FROM|SAMP_FROM|MFROM|DARI|DARI_M|MULAI|START|DEPTHFROM";
pub const TO: &str = "TO|DEPTH_TO|TO_M|M_TO|SAMP_TO|MTO|SAMPAI|SAMPAI_M|HINGGA|KE|END|DEPTHTO";
pub const SAMP: &str = "SAMPLE_ID|SAMPLE|SAMP_ID|SAMPLE_NO|SAMPLE_NUMBER|SAMPID|NO_SAMPEL|KODE_SAMPEL|ID_SAMPEL|SAMPEL";
pub const EAST: &str = "EASTING|EAST|X|X_COLLAR|E|EAST_M|EASTING_M|X_M|TIMUR|XCOLLAR";
pub const NORTH: &str = "NORTHING|NORTH|Y|Y_COLLAR|N|NORTH_M|NORTHING_M|Y_M|UTARA|YCOLLAR";
pub const RL: &str = "RL|ELEVATION|ELEV|Z|Z_COLLAR|RL_COLLAR|COLLAR_RL|ELEVASI|ELEVASI_M|Z_M|ZCOLLAR";
pub const TD: &str = "TOTAL_DEPTH|EOH|MAX_DEPTH|HOLE_DEPTH|TD|DEPTH|LENGTH|FINAL_DEPTH|KEDALAMAN|KEDALAMAN_TOTAL|KEDALAMAN_AKHIR|TOTALDEPTH";
pub const SDEP: &str = "DEPTH|SURVEY_DEPTH|AT|DISTANCE|DEPTH_M|KEDALAMAN|KEDALAMAN_SURVEY|JARAK";
pub const DIP: &str = "DIP|INCLINATION|INCL|INC|KEMIRINGAN|INKLINASI";
pub const AZI: &str = "AZIMUTH|AZI|AZ|AZM|BEARING|BRG|AZIMUT|ARAH";
const GRUP: &str = "BENCH|LEVEL|AREA|PIT|BLOCK|ZONE|ZONA|PHASE|PROSPECT|LOKASI|JENIS_LUBANG|HOLE_TYPE|HOLE_PURPOSE|PURPOSE|TUJUAN|JENIS";
const META: &str = "BATCH_ID|BATCH|LAB_REF|LAB_STAT|LAB|MOISTURE|COMMENT|COMMENTS|REMARK|REMARKS|QAQC|QC|DATE|SAMPLE_TYPE|STATUS|LENGTH|LEN|INTERVAL|SAMPLE_LENGTH|WEIGHT|WT|RECOVERY|REC|CORE_REC";
const CEXCL: &str = "BATCH_ID|BATCH|LAB_REF|LAB|COMMENT|COMMENTS|REMARK|REMARKS|DATE|SAMPLE_ID|SAMPLE ID|SAMPLE|SAMP_ID|HOLE_ID|FROM|TO";
/// kode berbeda paling banyak dalam satu kolom kategori
const KATEGORI_MAKS: usize = 60;

#[derive(Debug, Clone, Default)]
pub struct Tabel {
    pub nama: String,
    pub sumber: String,
    pub h: Vec<String>,
    pub r: Vec<Vec<Option<String>>>,
    /// berkasnya bukan UTF-8; dibaca sebagai Windows-1252
    pub bukan_utf8: bool,
}

fn normal(s: &str) -> String {
    s.trim().to_uppercase().chars().filter(|c| !c.is_whitespace() && !"_-.()[]/".contains(*c)).collect()
}
/// Kategori kolom geologi dari namanya (`guessKat`): litologi, alterasi, oksidasi, mineralisasi, vein, struktur, deskripsi, kode lain.
pub fn kategori_geologi(h: &str) -> &'static str {
    let n = h.trim().to_lowercase().split(|c: char| c.is_whitespace() || c == '.').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("_");
    // (kategori, awal nama, isi nama)
    const G: [(&str, &str, &str); 7] = [
        ("lith", "lith|litologi|rock|batuan", ""),
        ("alt", "alt", "alter|ubahan"),
        ("ox", "ox", "oks|weath|lapuk"),
        ("min", "", "miner|sulf|sulph"),
        ("vein", "qv", "vein|urat|domain|orebody|orezone|ore_zone"),
        ("str", "", "struct|struk|fault|sesar|joint|kekar"),
        ("desc", "desc|desk|ket|remark|catatan|comment", ""),
    ];
    let daftar = |d: &'static str| d.split('|').filter(|x| !x.is_empty());
    G.iter().find(|(k, a, i)| daftar(a).any(|x| n.starts_with(x)) || daftar(i).any(|x| n.contains(x)) || (*k == "str" && n == "str")).map_or("code", |g| g.0)
}
fn dalam(h: &str, daftar: &str) -> bool {
    let n = normal(h);
    !n.is_empty() && daftar.split('|').any(|a| normal(a) == n)
}

/// Angka bergaya `RXN`: tanda, digit dengan titik, pangkat. Teks lain (termasuk `inf` dan `nan`) bukan angka.
fn angka_polos(s: &str) -> Option<f64> {
    let b = s.strip_prefix(['+', '-']).unwrap_or(s).as_bytes();
    if !(b.first()?.is_ascii_digit() || b[0] == b'.') || !b.iter().any(u8::is_ascii_digit) {
        return None;
    }
    s.parse().ok()
}
/// Isi sel sebagai angka. Koma desimal diterima; `<0,01` (di bawah batas deteksi) menjadi separuhnya; `>` dibuang.
pub fn angka(v: Option<&str>) -> Option<f64> {
    let s = v?.trim().replacen(',', ".", 1);
    if let Some(k) = s.strip_prefix('<') {
        return angka_polos(k.trim()).map(|x| x / 2.0);
    }
    angka_polos(s.strip_prefix('>').map_or(s.as_str(), str::trim))
}
pub fn teks(v: Option<&str>) -> &str {
    v.map_or("", str::trim)
}
/// Kode kategori; tanda kosong (`-`, `N/A`) menjadi teks kosong.
pub fn kode(v: Option<&str>) -> &str {
    match teks(v) {
        "-" | "#N/A" | "N/A" => "",
        s => s,
    }
}

/// UTF-8, atau Windows-1252 bila bukan UTF-8.
fn dekode(b: &[u8]) -> (String, bool) {
    const ATAS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match std::str::from_utf8(b) {
        Ok(t) => (t.to_string(), false),
        Err(_) => (b.iter().map(|&c| if (0x80..0xa0).contains(&c) { ATAS[c as usize - 0x80] } else { c as char }).collect(), true),
    }
}

fn belah(t: &str) -> Vec<Vec<Option<String>>> {
    // baris judul tanpa pemisah di atas kepala kolom dilewati
    let awal = t.lines().take(30).find(|l| l.contains([',', ';', '\t', '|'])).unwrap_or("");
    let mut sep = ',';
    for d in [';', '\t', '|'] {
        if awal.matches(d).count() > awal.matches(sep).count() {
            sep = d;
        }
    }
    let mut baris = vec![];
    let mut b: Vec<Option<String>> = vec![];
    let mut sel = String::new();
    let mut kutip = false;
    let tutup = |sel: &mut String, b: &mut Vec<Option<String>>| {
        let s = sel.trim();
        b.push((!s.is_empty()).then(|| s.to_string()));
        sel.clear();
    };
    let mut i = t.chars().peekable();
    while let Some(c) = i.next() {
        if kutip {
            if c != '"' {
                sel.push(c);
            } else if i.peek() == Some(&'"') {
                sel.push('"');
                i.next();
            } else {
                kutip = false;
            }
        } else if c == '"' {
            kutip = true;
        } else if c == sep {
            tutup(&mut sel, &mut b);
        } else if c == '\n' || c == '\r' {
            if c == '\r' && i.peek() == Some(&'\n') {
                i.next();
            }
            tutup(&mut sel, &mut b);
            baris.push(std::mem::take(&mut b));
        } else {
            sel.push(c);
        }
    }
    if !sel.is_empty() || !b.is_empty() {
        tutup(&mut sel, &mut b);
        baris.push(b);
    }
    baris
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peran {
    Collar,
    Survey,
    Assay,
    Geologi,
}
pub const PERAN: [Peran; 4] = [Peran::Collar, Peran::Survey, Peran::Assay, Peran::Geologi];
impl Peran {
    pub fn nama(self) -> &'static str {
        ["Collar", "Survey", "Assay", "Geologi"][self as usize]
    }
}

impl Tabel {
    pub fn baca(nama_berkas: &str, isi: &[u8]) -> Result<Tabel, String> {
        let (t, bukan_utf8) = dekode(isi);
        let nama = nama_berkas.rsplit_once('.').map_or(nama_berkas, |p| p.0);
        let t = Tabel::dari_baris(nama, nama_berkas, belah(t.strip_prefix('\u{feff}').unwrap_or(&t)))?;
        Ok(Tabel { bukan_utf8, ..t })
    }
    /// `mkTable`
    pub fn dari_baris(nama: &str, sumber: &str, baris: Vec<Vec<Option<String>>>) -> Result<Tabel, String> {
        let mut baris = baris.into_iter();
        // kepala = baris pertama (dari 30) yang terisi sedikitnya dua sel
        let kepala = baris.by_ref().take(30).find(|r| r.iter().flatten().count() >= 2).ok_or_else(|| format!("{sumber}: tidak ada baris kepala kolom"))?;
        let mut h: Vec<String> = kepala.into_iter().map(Option::unwrap_or_default).collect();
        let r: Vec<_> = baris.filter(|r| r.iter().any(Option::is_some)).collect();
        h.resize(h.len().max(r.iter().map(Vec::len).max().unwrap_or(0)), String::new());
        Ok(Tabel { nama: nama.into(), sumber: sumber.into(), h, r, bukan_utf8: false })
    }
    pub fn sel(&self, baris: usize, kolom: Option<usize>) -> Option<&str> {
        self.r[baris].get(kolom?)?.as_deref()
    }
    pub fn cari(&self, alias: &str) -> Option<usize> {
        let h: Vec<String> = self.h.iter().map(|s| normal(s)).collect();
        alias.split('|').find_map(|a| h.iter().position(|x| *x == normal(a)))
    }
    /// kolom beralias, atau kolom ke-`k` bila tidak dikenali
    pub fn cari_atau(&self, alias: &str, k: usize) -> Option<usize> {
        self.cari(alias).or((k < self.h.len()).then_some(k))
    }
    /// (sel berangka, sel berteks)
    fn isi(&self, k: usize) -> (usize, usize) {
        let mut n = (0, 0);
        for i in 0..self.r.len() {
            let v = self.sel(i, Some(k));
            if angka(v).is_some() {
                n.0 += 1;
            } else if !matches!(teks(v), "" | "-") {
                n.1 += 1;
            }
        }
        n
    }
    /// Kolom unsur: berisi angka dan bukan kolom administrasi.
    pub fn kolom_unsur(&self, kecuali: &[Option<usize>]) -> Vec<usize> {
        (0..self.h.len()).filter(|k| !self.h[*k].is_empty() && !kecuali.contains(&Some(*k)) && self.isi(*k).0 > 0 && !dalam(&self.h[*k], META)).collect()
    }
    /// Kolom kategori beserta daftar kodenya (urut kemunculan); kolom dengan kode terlalu banyak dilewati.
    pub fn kolom_kategori(&self, kecuali: &[Option<usize>]) -> Vec<(usize, Vec<String>)> {
        (0..self.h.len())
            .filter(|k| !self.h[*k].is_empty() && !kecuali.contains(&Some(*k)) && !dalam(&self.h[*k], CEXCL) && !dalam(&self.h[*k], SAMP))
            .filter_map(|k| {
                let (mut ada, mut d) = (HashSet::new(), vec![]);
                for i in 0..self.r.len() {
                    let s = kode(self.sel(i, Some(k)));
                    if !s.is_empty() && ada.insert(s) {
                        d.push(s.to_string());
                        if d.len() > KATEGORI_MAKS {
                            return None;
                        }
                    }
                }
                (!d.is_empty()).then_some((k, d))
            })
            .collect()
    }
    /// Kolom pengelompok lubang di tabel collar (bench, area, zona, …) dengan paling banyak 300 isi berbeda.
    pub fn kolom_grup(&self, kecuali: &[Option<usize>]) -> Option<usize> {
        (0..self.h.len()).filter(|k| !kecuali.contains(&Some(*k)) && dalam(&self.h[*k], GRUP)).find(|&k| (1..=300).contains(&(0..self.r.len()).map(|i| teks(self.sel(i, Some(k)))).filter(|s| !s.is_empty()).collect::<HashSet<_>>().len()))
    }
    /// Kecocokan tabel dengan sebuah peran; 0 = kolom khasnya tidak ada.
    pub fn nilai(&self, p: Peran) -> f64 {
        let ada = |a| self.cari(a).is_some();
        let (en, sela) = (ada(EAST) && ada(NORTH), ada(FROM) && ada(TO));
        let b = |v: bool| v as u8 as f64;
        match p {
            Peran::Collar if en => 2.0 + b(ada(RL)) + b(ada(HOLE)) - 3.0 * b(sela),
            Peran::Survey if ada(DIP) && ada(AZI) && !en && !sela => 2.0 + b(ada(HOLE)) + b(ada(SDEP)),
            Peran::Assay | Peran::Geologi if sela => {
                let (mut n, mut k) = (0.0, 0.0);
                for c in 0..self.h.len() {
                    if self.h[c].is_empty() || [self.cari(HOLE), self.cari(FROM), self.cari(TO)].contains(&Some(c)) {
                        continue;
                    }
                    let s = self.isi(c);
                    if s.0 > 0 && s.0 >= s.1 && !dalam(&self.h[c], META) {
                        n += 1.0;
                    } else if s.1 > 0 && !dalam(&self.h[c], CEXCL) {
                        k += 1.0;
                    }
                }
                if p == Peran::Assay { 1.0 + n - 0.3 * k } else { 1.0 + k - 0.6 * n }
            }
            _ => 0.0,
        }
    }
    /// Peran yang paling cocok, untuk berkas yang dijatuhkan ke jendela.
    pub fn peran(&self) -> Option<Peran> {
        PERAN.into_iter().map(|p| (p, self.nilai(p))).filter(|x| x.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn kategori_dari_nama_kolom() {
        for (n, k) in [("Lith", "lith"), ("Alterasi", "alt"), ("Oksidasi", "ox"), ("Ore Zone", "vein"), ("STR", "str"), ("Street", "code"), ("Keterangan", "desc"), ("Kode", "code")] {
            assert_eq!(kategori_geologi(n), k, "{n}");
        }
    }
    #[test]
    fn angka_seperti_html() {
        for (s, v) in [("1,5", Some(1.5)), ("<0.01", Some(0.005)), ("> 30", Some(30.0)), ("-", None), ("", None), ("1.2.3", None), ("inf", None), ("nan", None), ("5.", Some(5.0)), (".5e1", Some(5.0)), ("-99", Some(-99.0)), ("12abc", None)] {
            assert_eq!(angka(Some(s)), v, "{s}");
        }
        assert_eq!(angka(None), None);
    }

    #[test]
    fn csv_berkutip_titik_koma_dan_judul() {
        let t = Tabel::baca("a.csv", "Daftar lubang\r\n\"Hole ID\";Easting;\"North\"\"ing\";RL\r\nA-1;\"1;0\";2;3\r\n;;;\r\nB;4;5;6;7".as_bytes()).unwrap();
        assert_eq!(t.h, ["Hole ID", "Easting", "North\"ing", "RL", ""]);
        assert_eq!((t.r.len(), t.sel(0, Some(1)), t.sel(1, Some(4)), t.sel(0, Some(4))), (2, Some("1;0"), Some("7"), None));
        assert_eq!(t.cari(HOLE), Some(0));
        assert!(Tabel::baca("x.csv", b"satu\ndua\n").is_err());
        let w = Tabel::baca("w.csv", b"Hole_ID,Alt\nA,chl\xb1ilt\n").unwrap();
        assert!(w.bukan_utf8 && w.sel(0, Some(1)) == Some("chl±ilt"));
    }

    #[test]
    fn peran_dikenali_dari_kolom() {
        for (isi, p) in [
            ("Hole_ID,Easting,Northing,RL,Total_depth\nA,1,2,3,4", Some(Peran::Collar)),
            ("Hole_ID,Depth,Dip,Azimuth\nA,0,-60,90", Some(Peran::Survey)),
            ("Hole_ID,From,To,Sample_ID,Au\nA,0,1,s1,0.5", Some(Peran::Assay)),
            ("Hole_ID,From,To,Lith\nA,0,1,TUF", Some(Peran::Geologi)),
            ("Nama,Catatan\nA,b", None),
        ] {
            assert_eq!(Tabel::baca("t.csv", isi.as_bytes()).unwrap().peran(), p, "{isi}");
        }
    }
}
