//! Disalin dari Block Model (`bm-core/src/berkas.rs`): Surpac `.str` teks / biner, entitas DXF, dan tabel CSV.
use crate::js;

pub type P3 = [f64; 3];


/// Satu string; `sn` = nomor string Surpac bila ada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ruas {
    pub sn: Option<f64>,
    pub p: Vec<P3>,
}

pub fn ekstensi(nama: &str) -> String {
    nama.rsplit('.').next().unwrap_or("").to_lowercase()
}
/// Nama tanpa ekstensi.
pub fn pangkal(nama: &str) -> &str {
    nama.rsplit_once('.').map_or(nama, |x| if x.0.is_empty() { nama } else { x.0 })
}
pub fn teks_utf8(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b);
    t.strip_prefix('\u{feff}').unwrap_or(&t).to_string()
}
fn baris(t: &str) -> impl Iterator<Item = &str> {
    t.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}
/// `RXN`: angka desimal utuh
fn rxn(s: &str) -> Option<f64> {
    (js::awal_angka(s) == Some(s.len())).then(|| s.parse().unwrap_or(f64::NAN))
}
/// `parseInt(s, 10)`
fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let a = s.starts_with(['+', '-']) as usize;
    let n = s[a..].bytes().take_while(u8::is_ascii_digit).count();
    (n > 0).then(|| s[..a + n].parse().unwrap_or(i64::MAX))
}

#[derive(Default)]
struct Kumpul {
    l: Vec<Ruas>,
    cur: Vec<P3>,
    csn: Option<f64>,
}
impl Kumpul {
    fn tutup(&mut self) {
        if !self.cur.is_empty() {
            self.l.push(Ruas { sn: self.csn, p: std::mem::take(&mut self.cur) });
        }
    }
}

/// `yx` = kolom Y, X, Z (standar Surpac)
pub fn baca_str(u: &[u8], yx: bool) -> Result<Vec<Ruas>, String> {
    let ds = u.iter().enumerate().filter(|x| *x.1 == 10).nth(1).map(|x| x.0 + 1).filter(|&d| d < u.len()).ok_or("format STR tidak dikenali")?;
    if u[ds].is_ascii_digit() || b" -\r\n\t+.".contains(&u[ds]) {
        return Ok(str_teks(&teks_utf8(u), yx));
    }
    let n = u.len();
    let end = (ds..=n.saturating_sub(3)).rev().take_while(|k| n - k <= 64).find(|&k| &u[k..k + 3] == b"END").unwrap_or(n);
    Ok(str_biner(u, ds, end, yx).unwrap_or_else(|| str_tetap(u, ds, end, yx)))
}

fn str_teks(t: &str, yx: bool) -> Vec<Ruas> {
    let mut k = Kumpul::default();
    let mut prev: Option<String> = None;
    for l in baris(t) {
        let ln = l.replace('\t', " ");
        let ln = ln.trim();
        if ln.is_empty() {
            continue;
        }
        let a: Vec<&str> = if ln.contains(',') { ln.split(',').map(str::trim).collect() } else { ln.split_whitespace().collect() };
        let v: Vec<Option<f64>> = a.iter().take(4).map(|s| rxn(s)).collect();
        let (sn, [mut x, mut y, z]) = match v[..] {
            [Some(_), Some(x), Some(y), Some(z)] => (a[0].to_string(), [x, y, z]),
            [Some(x), Some(y), Some(z)] if a.len() == 3 => ("1".to_string(), [x, y, z]),
            _ => continue,
        };
        if yx {
            std::mem::swap(&mut x, &mut y);
        }
        if x == 0.0 && y == 0.0 && z == 0.0 {
            k.tutup();
            prev = None;
            continue;
        }
        if prev.as_ref().is_some_and(|p| *p != sn) {
            k.tutup();
        }
        k.csn = Some(js::number(&sn));
        prev = Some(sn);
        k.cur.push([x, y, z]);
    }
    k.tutup();
    k.l
}

fn f64_be(u: &[u8], o: usize) -> f64 {
    f64::from_be_bytes(u[o..o + 8].try_into().unwrap())
}
fn wajar(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e8
}
/// Rekaman 29 byte di `p` masuk akal (`sane`).
fn waras(u: &[u8], p: usize) -> bool {
    let [y, x, z] = [5, 13, 21].map(|k| f64_be(u, p + k));
    (x == 0.0 && y == 0.0 && z == 0.0) || (wajar(x) && wajar(y) && z.abs() < 1e6 && (x.abs() > 1e-3 || y.abs() > 1e-3))
}
fn cetak(b: u8) -> bool {
    (32..=126).contains(&b)
}
fn rekam(k: &mut Kumpul, pn: &mut Option<u32>, u: &[u8], p: usize, yx: bool) -> bool {
    let no = u32::from_be_bytes(u[p + 1..p + 5].try_into().unwrap());
    let [mut y, mut x, z] = [5, 13, 21].map(|o| f64_be(u, p + o));
    if !yx {
        std::mem::swap(&mut x, &mut y);
    }
    if x == 0.0 && y == 0.0 && z == 0.0 {
        k.tutup();
        *pn = None;
        return true;
    }
    if pn.is_some_and(|q| q != no) {
        k.tutup();
    }
    *pn = Some(no);
    k.csn = Some(no as f64);
    k.cur.push([x, y, z]);
    wajar(x) && wajar(y) && z.abs() < 1e6
}

/// Rekaman 29 byte diikuti deskripsi teks berpanjang bebas. `None` = bukan pola ini.
fn str_biner(u: &[u8], ds: usize, end: usize, yx: bool) -> Option<Vec<Ruas>> {
    let batas = end.min(ds + 4096);
    let awal = (ds..=ds + 16).take_while(|k| k + 58 <= batas).find(|&k| {
        if u[k] != 0 || !waras(u, k) {
            return false;
        }
        let nx = k + 29 + u[k + 29..batas].iter().take_while(|b| cetak(**b)).count();
        nx + 29 > batas || (u[nx] == 0 && waras(u, nx))
    })?;
    let mut k = Kumpul::default();
    let (mut p, mut pn, mut tot, mut rusak) = (awal, None, 0usize, 0usize);
    while p + 29 <= end {
        if u[p..p + 29].iter().all(|b| *b == 0) {
            k.tutup();
            pn = None;
            p += 29;
            continue;
        }
        if u[p] != 0 {
            p += 1;
            rusak += 1;
            continue;
        }
        tot += 1;
        if wajar(f64_be(u, p + 5)) && wajar(f64_be(u, p + 13)) && f64_be(u, p + 21).abs() < 1e6 {
            rekam(&mut k, &mut pn, u, p, yx);
        } else {
            rusak += 1;
        }
        p += 29;
        p += u[p..end].iter().take_while(|b| cetak(**b)).count();
    }
    if tot > 0 && rusak as f64 > tot as f64 / 2.0 {
        return None;
    }
    k.tutup();
    Some(k.l)
}

/// Cadangan: rekaman tetap 29 + 8 byte per kolom deskripsi biner; panjangnya ditebak dari kewajaran koordinat.
fn str_tetap(u: &[u8], ds: usize, end: usize, yx: bool) -> Vec<Ruas> {
    let (mut rl, mut baik) = (29, -1.0f64);
    let contoh = end.min(ds + 8_388_608);
    for rs in (29..=29 + 8 * 12).step_by(8) {
        let o0 = ds + (end - ds) % rs;
        let nr = contoh.saturating_sub(o0) / rs;
        let st = (nr / 3000).max(1);
        let (g, t) = (0..nr).step_by(st).fold((0, 0), |(g, t), q| (g + waras(u, o0 + q * rs) as usize, t + 1));
        let sc = if t > 0 { g as f64 / t as f64 } else { 0.0 };
        if sc > baik + 1e-9 {
            (baik, rl) = (sc, rs);
        }
        if sc == 1.0 {
            break;
        }
    }
    let mut k = Kumpul::default();
    let mut pn = None;
    let mut o = ds + (end - ds) % rl;
    while o + rl <= end {
        rekam(&mut k, &mut pn, u, o, yx);
        o += rl;
    }
    k.tutup();
    k.l
}

/// Entitas DXF: jenis dan pasangan (kode, isi), hanya bagian ENTITIES.
pub fn dxf_entitas(t: &str, mut f: impl FnMut(&str, &[(i64, &str)])) {
    let mut l = baris(t);
    let (mut di, mut ent, mut g) = (false, None::<&str>, vec![]);
    while let (Some(c), Some(v)) = (l.next(), l.next()) {
        let v = v.trim();
        let Some(c) = parse_int(c) else { continue };
        if c == 0 {
            if v == "SECTION" && ent.is_none() {
                continue;
            }
            if let Some(e) = ent.take() {
                f(e, &g);
                g.clear();
            }
            if v == "ENDSEC" {
                di = false;
            } else if di {
                ent = Some(v);
            }
        } else if c == 2 && v == "ENTITIES" && ent.is_none() {
            di = true;
        } else if ent.is_some() {
            g.push((c, v));
        }
    }
    if let Some(e) = ent {
        f(e, &g);
    }
}
pub fn dxf_angka(g: &[(i64, &str)], c: i64) -> f64 {
    g.iter().find(|x| x.0 == c).map_or(0.0, |x| js::number(x.1))
}
/// Poligon tertutup (x, y) dan rentang elevasinya.
pub type Batas = (Vec<Vec<[f64; 2]>>, Option<[f64; 2]>);
/// Poligon tertutup dari `.str` atau `.dxf`, untuk batas AOI. String terbuka ditutup dengan garis lurus; string yang kurang dari
/// tiga titik atau tanpa luas (mis. string axis Surpac) diabaikan. Poligon yang semua elevasinya nol dianggap tanpa elevasi.
pub fn poligon(nama: &str, u: &[u8]) -> Result<Batas, String> {
    let mut l: Vec<Vec<[f64; 3]>> = vec![];
    if ekstensi(nama) == "str" {
        l.extend(baca_str(u, true)?.into_iter().map(|r| r.p));
    } else {
        let mut poli: Option<Vec<[f64; 3]>> = None;
        dxf_entitas(&teks_utf8(u), |e, g| match e {
            "LWPOLYLINE" => {
                let (mut p, mut x, z) = (vec![], None, dxf_angka(g, 38));
                for (c, v) in g {
                    match c {
                        10 => x = Some(js::number(v)),
                        20 => p.extend(x.take().map(|x| [x, js::number(v), z])),
                        _ => {}
                    }
                }
                l.push(p);
            }
            "POLYLINE" => poli = Some(vec![]),
            "VERTEX" => {
                if let Some(p) = &mut poli {
                    p.push([dxf_angka(g, 10), dxf_angka(g, 20), dxf_angka(g, 30)]);
                }
            }
            "SEQEND" => l.extend(poli.take()),
            _ => {}
        });
    }
    let (mut o, mut z) = (vec![], [f64::INFINITY, f64::NEG_INFINITY]);
    for r in l {
        let mut p: Vec<[f64; 2]> = r.iter().map(|p| [p[0], p[1]]).collect();
        p.dedup();
        if p.len() > 1 && p.first() == p.last() {
            p.pop();
        }
        if p.len() > 2 && (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| (a[0] - p[0][0]) * (b[1] - p[0][1]) - (b[0] - p[0][0]) * (a[1] - p[0][1])).sum::<f64>().abs() > 1e-3 {
            o.push(p);
            z = r.iter().map(|p| p[2]).filter(|z| z.is_finite() && r.iter().any(|p| p[2] != 0.0)).fold(z, |z, v| [z[0].min(v), z[1].max(v)]);
        }
    }
    if o.is_empty() { Err(format!("{nama}: tidak ada poligon tertutup")) } else { Ok((o, Some(z).filter(|z| z[0].is_finite()))) }
}
/// `parseDelim`: pemisah dari baris pertama, tanda petik, sel kosong menjadi "".
pub fn tabel(t: &str) -> Vec<Vec<String>> {
    let t = t.strip_prefix('\u{feff}').unwrap_or(t);
    let awal = baris(t).next().unwrap_or("");
    let awal: String = awal.chars().take(4000).collect();
    let mut pisah = ',';
    let mut byk = 0;
    for d in [',', ';', '\t', '|'] {
        let n = awal.matches(d).count() + 1;
        if n > byk {
            (byk, pisah) = (n, d);
        }
    }
    let (mut o, mut r, mut c, mut petik) = (vec![], vec![], String::new(), false);
    let mut it = t.chars().peekable();
    let sel = |c: &mut String| std::mem::take(c).trim().to_string();
    while let Some(ch) = it.next() {
        if petik {
            if ch != '"' {
                c.push(ch);
            } else if it.peek() == Some(&'"') {
                it.next();
                c.push('"');
            } else {
                petik = false;
            }
        } else if ch == '"' {
            petik = true;
        } else if ch == pisah {
            r.push(sel(&mut c));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && it.peek() == Some(&'\n') {
                it.next();
            }
            r.push(sel(&mut c));
            o.push(std::mem::take(&mut r));
        } else {
            c.push(ch);
        }
    }
    if !c.is_empty() || !r.is_empty() {
        r.push(sel(&mut c));
        o.push(r);
    }
    o
}

#[cfg(test)]
mod uji_poligon {
    use super::*;
    #[test]
    fn dari_str_dan_dxf() {
        let kotak = vec![[100.0, 200.0], [150.0, 200.0], [150.0, 260.0], [100.0, 260.0]];
        let s = "aoi,30-Dec-26,,\n0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000\n1, 200.0, 100.0, 5.0,\n1, 200.0, 150.0, 5.0,\n1, 260.0, 150.0, 5.0,\n1, 260.0, 100.0, 5.0,\n1, 200.0, 100.0, 5.0,\n0, 0.0, 0.0, 0.0,\n2, 1.0, 1.0, 0.0,\n2, 9.0, 9.0, 0.0,\n0, 0.0, 0.0, 0.0,\n0, 0.0, 0.0, 0.0, END\n";
        assert_eq!(poligon("aoi.str", s.as_bytes()).unwrap(), (vec![kotak.clone()], Some([5.0, 5.0])));
        // elevasi string yang diabaikan (axis) tidak ikut; elevasi yang semuanya nol = tidak ada
        assert_eq!(poligon("aoi.str", s.replacen("150.0, 5.0", "150.0, 42.5", 1).as_bytes()).unwrap().1, Some([5.0, 42.5]));
        assert_eq!(poligon("aoi.str", s.replace(", 5.0,", ", 0.0,").as_bytes()).unwrap().1, None);
        let lw = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n70\n1\n10\n100\n20\n200\n10\n150\n20\n200\n10\n150\n20\n260\n10\n100\n20\n260\n0\nENDSEC\n0\nEOF\n";
        assert_eq!(poligon("a.dxf", lw.as_bytes()).unwrap(), (vec![kotak.clone()], None));
        assert_eq!(poligon("a.dxf", lw.replace("LWPOLYLINE\n", "LWPOLYLINE\n38\n310\n").as_bytes()).unwrap().1, Some([310.0; 2]));
        let v = kotak.iter().map(|p| format!("0\nVERTEX\n10\n{}\n20\n{}\n30\n{}\n", p[0], p[1], p[0] + 200.0)).collect::<String>();
        assert_eq!(poligon("a.dxf", format!("0\nSECTION\n2\nENTITIES\n0\nPOLYLINE\n70\n1\n{v}0\nSEQEND\n0\nENDSEC\n0\nEOF\n").as_bytes()).unwrap(), (vec![kotak], Some([300.0, 350.0])));
        // poligon tanpa elevasi tidak menarik rentang poligon lain ke nol
        let dua = |a: &str, b: &str| format!("0\nSECTION\n2\nENTITIES\n0\nPOLYLINE\n70\n1\n{a}0\nSEQEND\n0\nPOLYLINE\n70\n1\n{b}0\nSEQEND\n0\nENDSEC\n0\nEOF\n");
        let nol = v.replace("\n30\n300\n", "\n30\n0\n").replace("\n30\n350\n", "\n30\n0\n");
        assert!(nol != v);
        assert_eq!(poligon("a.dxf", dua(&v, &nol).as_bytes()).unwrap().1, Some([300.0, 350.0]));
        assert_eq!(poligon("a.dxf", dua(&nol, &nol).as_bytes()).unwrap().1, None);
        assert!(poligon("a.dxf", b"0\nEOF\n").is_err());
    }
}
