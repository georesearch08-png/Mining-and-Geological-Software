//! Pencarian kolom dan angka CSV untuk berkas spasial. Disalin dari `bm-core/src/bmcsv.rs`.
use crate::js;

pub fn norm(h: &str) -> String {
    h.trim().to_uppercase().chars().filter(|c| !c.is_whitespace() && !"_-.()[]/".contains(*c)).collect()
}
pub fn cari(h: &[String], alias: &str) -> Option<usize> {
    let hs: Vec<String> = h.iter().map(|t| norm(t)).collect();
    alias.split('|').find_map(|a| hs.iter().position(|t| *t == norm(a)))
}

/// `numV`: koma desimal diterima; `<x` (di bawah batas deteksi) dibaca setengahnya.
pub fn angka(v: &str) -> Option<f64> {
    let s = v.trim().replacen(',', ".", 1);
    let (kurang, s) = match s.as_bytes().first() {
        None => return None,
        Some(b'<') => (true, s[1..].trim()),
        Some(b'>') => (false, s[1..].trim()),
        _ => (false, s.as_str()),
    };
    if js::awal_angka(s) != Some(s.len()) {
        return None;
    }
    let x: f64 = s.parse().ok()?;
    Some(if kurang { x / 2.0 } else { x })
}
