//! Disalin dari Block Model (`bm-core/src/js.rs`): pembacaan angka untuk `berkas.rs` dan `mesh.rs`.
/// Pemisah ribuan titik.
pub fn ribuan(n: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}
/// `toLocaleString('id-ID')` dengan `d` desimal; tak terdefinisi = "-"
/// `Number(s)`
pub fn number(s: &str) -> f64 {
    let s = s.trim();
    match s {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => awal_angka(s).filter(|&n| n == s.len()).map_or(f64::NAN, |_| s.parse().unwrap_or(f64::NAN)),
    }
}
/// `parseFloat(s)`
/// Panjang angka desimal di awal teks: `[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?`
pub fn awal_angka(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let digit = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let a = matches!(b.first(), Some(b'+' | b'-')) as usize;
    let mut i = digit(a);
    let mut ada = i > a;
    if b.get(i) == Some(&b'.') {
        let j = digit(i + 1);
        if ada || j > i + 1 {
            ada = true;
            i = j;
        }
    }
    if !ada {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let e = i + 1 + matches!(b.get(i + 1), Some(b'+' | b'-')) as usize;
        let j = digit(e);
        if j > e {
            i = j;
        }
    }
    Some(i)
}
