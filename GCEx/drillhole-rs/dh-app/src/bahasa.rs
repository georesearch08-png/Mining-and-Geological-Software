//! Bahasa antarmuka: Indonesia (teks sumber) dan Inggris. `kamus.tsv` = teks Indonesia, teks Inggris; `{}` menggantikan isi `format!`.
//! Diterjemahkan sesaat sebelum dilukis, jadi pesan dari `dh-core` ikut. Teks yang tidak ada di kamus, misalnya nama lubang dan
//! nama berkas, tampil apa adanya. Kunci dan isinya ditulis tanpa tanda baca di belakang. Kerangkanya dari `block-model/blockmodel-rs/bm-app/src/bahasa.rs`.
use eframe::egui::{RichText, WidgetText};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const BAHASA: [(&str, &str); 2] = [("id", "Bahasa Indonesia"), ("en", "English")];
thread_local! {
    // dipakai hanya oleh thread jendela
    static KINI: Cell<usize> = const { Cell::new(0) };
    static INGAT: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}
pub fn kini() -> usize {
    KINI.get()
}
pub fn setel(i: usize) {
    KINI.set(i.min(1));
}

struct Kamus {
    tetap: HashMap<&'static str, String>,
    /// potongan di antara `{}`, dan terjemahannya; yang teks tetapnya terpanjang lebih dulu
    pola: Vec<(Vec<&'static str>, &'static str)>,
}
fn kamus() -> &'static Kamus {
    static K: OnceLock<Kamus> = OnceLock::new();
    K.get_or_init(|| {
        let (mut tetap, mut pola) = (HashMap::new(), vec![]);
        for l in include_str!("kamus.tsv").lines() {
            let Some((a, b)) = l.split_once('\t') else { continue };
            if a.contains("{}") { pola.push((a.split("{}").collect::<Vec<_>>(), b)) } else { drop(tetap.insert(a, b.replace("\\n", "\n"))) }
        }
        pola.sort_by_key(|p| std::cmp::Reverse(p.0.iter().map(|x| x.len()).sum::<usize>()));
        Kamus { tetap, pola }
    })
}
const PISAH: [&str; 5] = ["\n", " · ", ". ", ": ", ", "];
/// Isi tiap `{}` bila `t` cocok dengan polanya.
fn cocok<'a>(t: &'a str, p: &[&str]) -> Option<Vec<&'a str>> {
    let (akhir, tengah) = p[1..].split_last()?;
    let mut s = t.strip_prefix(p[0])?.strip_suffix(akhir)?;
    let mut o = vec![];
    for x in tengah {
        let i = s.find(x).filter(|_| !x.is_empty())?;
        o.push(&s[..i]);
        s = &s[i + x.len()..];
    }
    o.push(s);
    Some(o)
}
/// Teks inti: tanpa tanda di depan dan tanpa tanda baca di belakang; keduanya dikembalikan apa adanya.
fn inti(t: &str) -> [&str; 3] {
    let a = t.find(|c: char| c.is_alphanumeric() || c == '(').unwrap_or(t.len());
    let s = &t[a..];
    let z = s.trim_end_matches([':', '…', '.', ' ', '▾', '▸']).len();
    [&t[..a], &s[..z], &s[z..]]
}
fn cari(t: &str) -> Option<String> {
    let k = kamus();
    if let Some(v) = k.tetap.get(t) {
        return Some(v.clone());
    }
    let [a, s, z] = inti(t);
    if let Some(v) = k.tetap.get(s) {
        return Some(format!("{a}{v}{z}"));
    }
    // pola pendek seperti `{} dari {}` hanya untuk satu frasa, supaya tidak menelan seluruh kalimat
    let kalimat = PISAH.iter().any(|p| s.contains(p));
    k.pola.iter().filter(|(p, _)| !kalimat || p.iter().map(|x| x.trim().len()).sum::<usize>() > 7).find_map(|(p, v)| {
        let isi: Vec<String> = cocok(s, p)?.into_iter().map(terjemah).collect();
        let (mut o, mut i) = (String::from(a), 0);
        for (n, x) in v.split('{').enumerate() {
            // `{}` berurutan, `{2}` = isi kedua
            let x = match x.split_once('}') {
                Some((j, x)) if n > 0 => {
                    o += &isi[j.parse::<usize>().map_or(i, |j| j - 1)];
                    i += 1;
                    x
                }
                _ => x,
            };
            o += x;
        }
        Some(o + z)
    })
}
fn terjemah(t: &str) -> String {
    if !t.contains(|c: char| c.is_alphabetic()) {
        return t.into();
    }
    // rantai sebelum dan sesudah, misalnya di log sesi
    if t.contains(": ") && let Some((a, b)) = t.split_once(" → ") {
        return format!("{} → {}", terjemah(a), terjemah(b));
    }
    if let Some(r) = cari(t) {
        return r;
    }
    for p in PISAH {
        if t.contains(p) {
            return t.split(p).map(terjemah).collect::<Vec<_>>().join(p);
        }
    }
    t.into()
}
/// Terjemahan ke bahasa yang dipilih.
pub fn teks(t: &str) -> String {
    if kini() == 0 {
        return t.into();
    }
    INGAT.with_borrow_mut(|m| {
        if let Some(r) = m.get(t) {
            return r.clone();
        }
        if m.len() > 4000 {
            m.clear(); // angka koordinat dan jarak berganti terus
        }
        let r = terjemah(t);
        m.insert(t.into(), r.clone());
        r
    })
}
/// Yang bisa ditampilkan. `RichText` buatan `tema` sudah diterjemahkan saat dibuat.
pub trait Teks {
    type O;
    fn tr(self) -> Self::O;
}
macro_rules! teks {
    ($($t:ty),*) => {$(impl Teks for $t {
        type O = String;
        fn tr(self) -> String {
            teks(self.as_ref())
        }
    })*};
}
teks!(&str, &&str, String, &String);
macro_rules! jadi {
    ($($t:ty),*) => {$(impl Teks for $t {
        type O = $t;
        fn tr(self) -> $t {
            self
        }
    })*};
}
jadi!(RichText, WidgetText);
pub fn tr<T: Teks>(t: T) -> T::O {
    t.tr()
}
