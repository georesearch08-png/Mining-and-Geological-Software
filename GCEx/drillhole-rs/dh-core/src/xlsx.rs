//! Pembaca lembar Excel `.xlsx` / `.xlsm` (port `readXlsx`): satu tabel per lembar.
use crate::js;
use crate::prj::Arsip;
use crate::tabel::Tabel;
use std::collections::HashMap;
use std::path::Path;

/// `&amp;`, `&#177;`, …
fn urai(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let (mut o, mut r) = (String::new(), s);
    while let Some(i) = r.find('&') {
        o += &r[..i];
        r = &r[i..];
        let huruf = r.find(';').and_then(|j| {
            let k = &r[1..j];
            let c = match k {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => k.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
            };
            c.map(|c| (c, j + 1))
        });
        let (c, n) = huruf.unwrap_or(('&', 1));
        o.push(c);
        r = &r[n..];
    }
    o + r
}
/// Satu penanda XML: nama tanpa awalan ruang nama, atribut mentah, dan teks sesudahnya.
struct Tag<'a> {
    nama: &'a str,
    tutup: bool,
    kosong: bool,
    atr: &'a str,
    isi: &'a str,
}
fn tag(x: &str) -> impl Iterator<Item = Tag<'_>> {
    x.split('<').skip(1).filter_map(|s| {
        // `>` di dalam nilai atribut sah menurut XML, tetapi Excel dan LibreOffice menulisnya sebagai &gt;
        let (t, isi) = s.split_once('>')?;
        let tutup = t.starts_with('/');
        let t = t.trim_start_matches('/');
        let kosong = t.ends_with('/');
        let t = t.trim_end_matches('/');
        let (n, atr) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        Some(Tag { nama: n.rsplit(':').next().unwrap_or(n), tutup, kosong, atr, isi })
    })
}
/// Nilai atribut; awalan ruang nama pada nama atribut diabaikan (`r:id` = `id`).
fn atr(a: &str, n: &str) -> Option<String> {
    let mut r = a;
    while let Some((k, s)) = r.split_once('=') {
        let s = s.trim_start();
        let q = s.chars().next().filter(|c| "\"'".contains(*c))?;
        let (v, sisa) = s[1..].split_once(q)?;
        if k.trim().rsplit(':').next() == Some(n) {
            return Some(urai(v));
        }
        r = sisa;
    }
    None
}
/// "AB12" → 27
fn kolom(r: &str) -> Option<usize> {
    let n = r.bytes().take_while(u8::is_ascii_uppercase).try_fold(0usize, |c, b| c.checked_mul(26)?.checked_add((b - b'A') as usize + 1))?;
    // lembar Excel paling lebar 16.384 kolom
    (1..=16_384).contains(&n).then(|| n - 1)
}
fn teks_bersama(x: &str) -> Vec<String> {
    let (mut o, mut fonetik) = (vec![], false);
    for t in tag(x) {
        match t.nama {
            "si" if !t.tutup => o.push(String::new()),
            "rPh" => fonetik = !t.tutup && !t.kosong,
            "t" if !t.tutup && !fonetik => {
                if let Some(s) = o.last_mut() {
                    *s += &urai(t.isi);
                }
            }
            _ => {}
        }
    }
    o
}
fn lembar(x: &str, bersama: &[String]) -> Vec<Vec<Option<String>>> {
    let mut o: Vec<Vec<Option<String>>> = vec![];
    let (mut jenis, mut k, mut buf, mut ada) = (String::new(), None::<usize>, String::new(), false);
    let mut lanjut = 0;
    for t in tag(x) {
        match (t.nama, t.tutup) {
            ("row", false) => {
                o.push(vec![]);
                lanjut = 0;
            }
            ("c", false) => {
                k = atr(t.atr, "r").map_or(Some(lanjut), |r| kolom(&r));
                lanjut = k.map_or(lanjut, |k| k + 1);
                jenis = atr(t.atr, "t").unwrap_or_default();
                (buf, ada) = (String::new(), false);
            }
            ("v", false) if jenis != "inlineStr" => (buf, ada) = (urai(t.isi), true),
            ("t", false) if jenis == "inlineStr" => {
                buf += &urai(t.isi);
                ada = true;
            }
            ("c", true) => {
                let v = match jenis.as_str() {
                    _ if !ada => None,
                    "s" => buf.trim().parse::<usize>().ok().and_then(|i| bersama.get(i).cloned()),
                    "e" => None,
                    "b" => Some((buf == "1").to_string()),
                    "str" | "inlineStr" => Some(std::mem::take(&mut buf)),
                    // angka disimpan sampai 17 digit; ditulis seperti yang tampak di Excel
                    _ => Some(buf.trim().parse::<f64>().map_or_else(|_| buf.clone(), js::angka)),
                };
                if let (Some(k), Some(b), Some(v)) = (k, o.last_mut(), v.filter(|v| !v.trim().is_empty())) {
                    b.resize(b.len().max(k + 1), None);
                    b[k] = Some(v);
                }
            }
            _ => {}
        }
    }
    o
}

/// Semua lembar yang punya baris kepala kolom.
pub fn baca(p: &Path) -> Result<Vec<Tabel>, String> {
    let nama = p.file_name().unwrap_or_default().to_string_lossy();
    let a = Arsip::buka_zip(p).map_err(|_| format!("{nama}: bukan workbook Excel yang sah (.xlsx). Bila filenya berpassword, simpan ulang tanpa password."))?;
    let isi = |n: &str| if a.berkas.iter().any(|b| b.nama == n) { a.teks(n).map(Some) } else { Ok(None) };
    let wb = isi("xl/workbook.xml")?.ok_or_else(|| format!("{nama}: bukan workbook Excel"))?;
    let rel = isi("xl/_rels/workbook.xml.rels")?.unwrap_or_default();
    let rel: HashMap<String, String> = tag(&rel).filter(|t| t.nama == "Relationship").filter_map(|t| Some((atr(t.atr, "Id")?, atr(t.atr, "Target")?))).collect();
    let bersama = teks_bersama(&isi("xl/sharedStrings.xml")?.unwrap_or_default());
    let mut o = vec![];
    for t in tag(&wb).filter(|t| t.nama == "sheet" && !t.tutup) {
        let (Some(n), Some(r)) = (atr(t.atr, "name"), atr(t.atr, "id").and_then(|i| rel.get(&i))) else { continue };
        let letak = r.strip_prefix('/').map_or_else(|| if r.starts_with("xl/") { r.clone() } else { format!("xl/{r}") }, String::from);
        if let Some(x) = isi(&letak)?
            && let Ok(t) = Tabel::dari_baris(&n, &format!("{nama} › {n}"), lembar(&x, &bersama))
        {
            o.push(t);
        }
    }
    if o.is_empty() { Err(format!("{nama}: tidak ada lembar yang berisi tabel")) } else { Ok(o) }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn sel_berbagai_jenis() {
        let s = teks_bersama("<sst><si><t>Hole</t></si><si><r><t>A&amp;</t></r><r><t xml:space=\"preserve\"> B</t></r><rPh sb=\"0\"><t>x</t></rPh></si></sst>");
        assert_eq!(s, ["Hole", "A& B"]);
        let x = r#"<x:worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="inlineStr"><is><t>chl&#177;</t></is></c></row><row r="3"><c t="s"><v>1</v></c><c><v>0.30000000000000004</v></c><c t="e"><v>#N/A</v></c><c r="E3"><v>12</v></c><c r="F3"/></row></sheetData></x:worksheet>"#;
        let t = |s: &str| Some(s.to_string());
        assert_eq!(lembar(x, &s), [vec![t("Hole"), None, t("chl±")], vec![t("A& B"), t("0.30000000000000004"), None, None, t("12")]]);
        assert_eq!((kolom("AB12"), kolom("1"), kolom("ZZZZZZZZZZZZZZZZ1")), (Some(27), None, None));
    }
}
