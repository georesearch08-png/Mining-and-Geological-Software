//! Lembar "Layout & Ekspor": peta A4/A3 dengan legenda, skala, panah utara, dan kotak judul (`mapLayoutOut`), serta penulis PDF-nya.
//! Satuan lembar = mm, sumbu Y ke atas. Pratinjau, PNG, dan PDF memakai daftar unsur yang sama.
//! Penulis PDF diringkas dari `block-model/blockmodel-rs/bm-core/src/lembar.rs`.
use std::io::Write;

pub type P2 = [f64; 2];
pub type Warna = [u8; 3];
const HITAM: Warna = [0x1a, 0x1c, 0x22];
const ABU: Warna = [0x5c, 0x60, 0x6a];
const KISI: Warna = [0xb4, 0xb8, 0xc0];

/// `paper` di `work.map`
pub const KERTAS: [(&str, &str, P2); 4] = [("A4L", "A4 lanskap", [297.0, 210.0]), ("A4P", "A4 potret", [210.0, 297.0]), ("A3L", "A3 lanskap", [420.0, 297.0]), ("A3P", "A3 potret", [297.0, 420.0])];
pub const SKALA: [f64; 11] = [100., 200., 250., 500., 1000., 2000., 2500., 5000., 10000., 20000., 25000.];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Jangkar {
    Awal,
    Tengah,
    Akhir,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Teks {
    pub p: P2,
    pub s: f64,
    pub t: String,
    pub warna: Warna,
    pub tebal: bool,
    pub jangkar: Jangkar,
    /// tepi putih supaya terbaca di atas gambar
    pub halo: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Kotak { r: [f64; 4], isi: Option<Warna>, tepi: Option<(Warna, f64)> },
    Garis { p: Vec<P2>, warna: Warna, tebal: f64 },
    Poli { p: Vec<P2>, isi: Warna },
    Teks(Teks),
    /// isi peta: digambar kartu grafis, di PDF sebagai gambar
    Peta([f64; 4]),
}
pub struct Gambar {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Baris {
    Judul(String),
    /// `garis`: contoh warnanya garis tebal, bukan kotak
    Butir { warna: Warna, nama: String, garis: bool },
}
/// Isi satu lembar; letak di dalam bingkai peta memakai mm dari pojok kiri bawah bingkai.
#[derive(Debug, Clone, Default)]
pub struct Isi {
    pub ukuran: P2,
    pub judul: String,
    pub sub: String,
    pub oleh: String,
    pub tanggal: String,
    /// kosong = pandangan perspektif, tanpa skala
    pub skala: Option<f64>,
    /// letak sayatan atau arah pandang
    pub ket: String,
    pub legenda: Vec<Baris>,
    /// arah utara di kertas; kosong = penampang
    pub utara: Option<P2>,
    pub kisi: [Vec<(f64, String)>; 2],
    /// arah di ujung kiri dan kanan penampang
    pub ujung: Option<[String; 2]>,
    pub label: Vec<(P2, String)>,
}

const TEPI: f64 = 8.0;
const JEDA: f64 = 3.0;
const KAKI: f64 = 30.0;
/// Bingkai peta: x, y, lebar, tinggi
pub fn bingkai([w, h]: P2) -> [f64; 4] {
    let l = (w * 0.2).max(48.0);
    [TEPI, TEPI + KAKI + JEDA, w - 2.0 * TEPI - l - JEDA, h - 2.0 * TEPI - KAKI - JEDA]
}
/// Skala bulat yang memuat selebar layar: 1, 2, 2,5, 5 kali pangkat sepuluh
pub fn skala_bulat(n: f64) -> f64 {
    let p = 10f64.powf(n.max(1.0).log10().floor());
    [1.0, 2.0, 2.5, 5.0].into_iter().map(|k| k * p).find(|v| *v >= n * 0.999).unwrap_or(10.0 * p)
}
/// Perkiraan lebar huruf Helvetica
fn lebar(t: &str, s: f64) -> f64 {
    s * t.chars().map(|c| if "il.,:;|!'1 ".contains(c) { 0.28 } else if "mwMW@".contains(c) { 0.85 } else if c.is_ascii_uppercase() || c.is_ascii_digit() { 0.64 } else { 0.52 }).sum::<f64>()
}
fn pas(t: &str, s: f64, l: f64) -> String {
    if lebar(t, s) <= l {
        return t.into();
    }
    let mut o = String::new();
    for c in t.chars() {
        if lebar(&o, s) + s * 1.4 > l {
            break;
        }
        o.push(c);
    }
    o.trim_end().to_string() + "..."
}
fn teks(x: f64, y: f64, s: f64, t: impl Into<String>, warna: Warna, tebal: bool) -> Teks {
    Teks { p: [x, y], s, t: t.into(), warna, tebal, jangkar: Jangkar::Awal, halo: false }
}
fn garis(p: Vec<P2>, warna: Warna, tebal: f64) -> Op {
    Op::Garis { p, warna, tebal }
}

pub fn susun(a: &Isi) -> Vec<Op> {
    let [w, h] = a.ukuran;
    let f @ [fx, fy, fw, fh] = bingkai(a.ukuran);
    let mut o = vec![Op::Peta(f)];
    let atas = |t: Teks, jangkar| Op::Teks(Teks { halo: true, jangkar, ..t });
    // kisi koordinat; labelnya di tepi bawah dan kiri
    for (x, _) in &a.kisi[0] {
        o.push(garis(vec![[fx + x, fy], [fx + x, fy + fh]], KISI, 0.1));
    }
    for (y, _) in &a.kisi[1] {
        o.push(garis(vec![[fx, fy + y], [fx + fw, fy + y]], KISI, 0.1));
    }
    for (x, t) in a.kisi[0].iter().filter(|k| k.0 < fw - 22.0) {
        o.push(atas(teks(fx + x + 0.8, fy + 1.2, 2.2, t, ABU, false), Jangkar::Awal));
    }
    for (y, t) in a.kisi[1].iter().filter(|k| k.0 > 5.0 && k.0 < fh - 4.0) {
        o.push(atas(teks(fx + 1.0, fy + y + 0.7, 2.2, t, ABU, false), Jangkar::Awal));
    }
    for (p, t) in a.label.iter().filter(|(p, _)| (0.0..fw).contains(&p[0]) && (0.0..fh).contains(&p[1])) {
        o.push(atas(teks(fx + p[0] + 1.5, fy + p[1] + 1.0, 2.6, t, HITAM, true), Jangkar::Awal));
    }
    if let Some([k, n]) = &a.ujung {
        o.push(atas(teks(fx + 4.0, fy + fh - 7.0, 4.0, k, HITAM, true), Jangkar::Awal));
        o.push(atas(teks(fx + fw - 4.0, fy + fh - 7.0, 4.0, n, HITAM, true), Jangkar::Akhir));
    }
    if let Some(u) = a.utara {
        let l = u[0].hypot(u[1]).max(1e-6);
        let ([ux, uy], c) = ([u[0] / l, u[1] / l], [fx + fw - 13.0, fy + fh - 14.0]);
        let q = |d: f64, s: f64| [c[0] + ux * d - uy * s, c[1] + uy * d + ux * s];
        o.push(Op::Poli { p: vec![q(8.0, 0.0), q(-5.0, 3.5), q(-2.5, 0.0)], isi: HITAM });
        o.push(Op::Poli { p: vec![q(8.0, 0.0), q(-2.5, 0.0), q(-5.0, -3.5)], isi: [0xc4, 0xc7, 0xce] });
        o.push(garis(vec![q(8.0, 0.0), q(-5.0, 3.5), q(-2.5, 0.0), q(-5.0, -3.5), q(8.0, 0.0)], HITAM, 0.25));
        let t = q(10.5, 0.0);
        o.push(atas(teks(t[0], t[1] - 1.3, 3.6, "U", HITAM, true), Jangkar::Tengah));
    }
    o.push(Op::Kotak { r: f, isi: None, tepi: Some((HITAM, 0.35)) });
    // legenda
    let lx = fx + fw + JEDA;
    let lw = w - TEPI - lx;
    o.push(Op::Kotak { r: [lx, fy, lw, fh], isi: None, tepi: Some((HITAM, 0.35)) });
    o.push(Op::Teks(teks(lx + 4.0, fy + fh - 8.0, 4.2, "Legenda", HITAM, true)));
    let mut y = fy + fh - 15.0;
    for (i, b) in a.legenda.iter().enumerate() {
        if y < fy + 8.0 && i + 1 < a.legenda.len() {
            let n = a.legenda[i..].iter().filter(|b| matches!(b, Baris::Butir { .. })).count();
            o.push(Op::Teks(teks(lx + 4.0, y, 2.6, format!("dan {n} lagi"), ABU, false)));
            break;
        }
        match b {
            Baris::Judul(t) => {
                y -= if i > 0 { 2.0 } else { 0.0 };
                o.push(Op::Teks(teks(lx + 4.0, y, 2.8, pas(t, 2.8, lw - 7.0), ABU, true)));
            }
            Baris::Butir { warna, nama, garis: g } => {
                let r = if *g { [lx + 4.0, y + 0.5, 7.0, 1.2] } else { [lx + 4.0, y - 0.5, 7.0, 3.4] };
                o.push(Op::Kotak { r, isi: Some(*warna), tepi: (!g).then_some((ABU, 0.15)) });
                o.push(Op::Teks(teks(lx + 13.0, y, 2.8, pas(nama, 2.8, lw - 15.0), HITAM, false)));
            }
        }
        y -= 5.0;
    }
    // kotak judul: judul, skala, merek
    let (kx, kw) = (TEPI, w - 2.0 * TEPI);
    let (x2, x1) = (lx, lx - (kw * 0.24).max(48.0));
    o.push(Op::Kotak { r: [kx, TEPI, kw, KAKI], isi: None, tepi: Some((HITAM, 0.35)) });
    for x in [x1, x2] {
        o.push(garis(vec![[x, TEPI], [x, TEPI + KAKI]], HITAM, 0.25));
    }
    let l = x1 - kx - 8.0;
    let judul = if a.judul.trim().is_empty() { "Peta Geologi" } else { &a.judul };
    for (y, s, t, c, b) in [(20.5, 6.0, judul, HITAM, true), (13.5, 3.6, a.sub.as_str(), HITAM, false), (8.0, 2.7, a.ket.as_str(), ABU, false)] {
        o.push(Op::Teks(teks(kx + 4.0, TEPI + y, s, pas(t, s, l), c, b)));
    }
    let oleh = if a.oleh.trim().is_empty() { String::new() } else { format!("Dibuat oleh {}, ", a.oleh.trim()) };
    o.push(Op::Teks(teks(kx + 4.0, TEPI + 3.5, 2.7, pas(&format!("{oleh}{}", a.tanggal), 2.7, l), ABU, false)));
    if let Some(n) = a.skala {
        o.push(Op::Teks(teks(x1 + 4.0, TEPI + 21.5, 4.2, format!("Skala 1 : {}", ribuan(n)), HITAM, true)));
        let maks = (x2 - x1 - 18.0) * n / 1000.0;
        let p = 10f64.powf(maks.log10().floor());
        let m = [5.0, 2.0, 1.0].into_iter().map(|k| k * p).find(|v| *v <= maks).unwrap_or(p);
        let mm = m / n * 1000.0;
        for i in 0..4 {
            let r = [x1 + 4.0 + mm / 4.0 * i as f64, TEPI + 13.5, mm / 4.0, 1.8];
            o.push(Op::Kotak { r, isi: Some(if i % 2 == 0 { HITAM } else { [255; 3] }), tepi: Some((HITAM, 0.2)) });
        }
        o.push(Op::Teks(teks(x1 + 4.0, TEPI + 16.4, 2.4, "0", HITAM, false)));
        let t = if m < 1.0 { format!("{m} m").replace('.', ",") } else { format!("{} m", ribuan(m)) };
        o.push(Op::Teks(Teks { jangkar: Jangkar::Tengah, ..teks(x1 + 4.0 + mm, TEPI + 16.4, 2.4, t, HITAM, false) }));
    } else {
        o.push(Op::Teks(teks(x1 + 4.0, TEPI + 21.5, 4.2, "Pandangan 3D", HITAM, true)));
        o.push(Op::Teks(teks(x1 + 4.0, TEPI + 15.5, 2.6, "Tidak berskala", ABU, false)));
    }
    o.push(Op::Teks(teks(x1 + 4.0, TEPI + 7.0, 2.4, "Koordinat sesuai data proyek", ABU, false)));
    o.push(Op::Teks(teks(x1 + 4.0, TEPI + 3.5, 2.4, "(Easting / Northing)", ABU, false)));
    let c = (x2 + kx + kw) / 2.0;
    for (y, s, t, k) in [(16.0, 7.5, "GC-Ex", HITAM), (11.5, 2.7, "DRILL HOLE ULTIMATE", [0xa3, 0x7c, 0x3c])] {
        o.push(Op::Teks(Teks { jangkar: Jangkar::Tengah, ..teks(c, TEPI + y, s, t, k, true) }));
    }
    o.push(Op::Kotak { r: [TEPI / 2.0, TEPI / 2.0, w - TEPI, h - TEPI], isi: None, tepi: Some((HITAM, 0.6)) });
    o
}
fn ribuan(v: f64) -> String {
    let s = format!("{v:.0}");
    s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some('.').into_iter().chain([c])).collect()
}

/// Huruf bawaan PDF hanya mengenal WinAnsi; tanda di luar itu diganti padanannya.
fn esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '\\' | '(' | ')' => o.extend(['\\', c]),
            ' '..='~' => o.push(c),
            '\u{a0}'..='\u{ff}' => o += &format!("\\{:03o}", c as u32),
            '≥' => o += ">=",
            '≤' => o += "<=",
            '→' => o += "->",
            '…' => o += "...",
            '–' | '—' | '−' => o += "\\226",
            _ => o.push('?'),
        }
    }
    o
}
/// PDF 1.4 satu halaman; gambar peta disimpan tanpa kehilangan mutu.
pub fn pdf(ukuran: P2, isi: &[Op], peta: Option<&Gambar>, judul: &str) -> Vec<u8> {
    let n = |v: f64| format!("{:.2}", v * (72.0 / 25.4));
    let warna = |c: Warna| c.map(|v| format!("{:.3}", v as f64 / 255.0)).join(" ");
    let titik = |p: &[P2]| p.iter().enumerate().map(|(i, q)| format!("{} {} {}", n(q[0]), n(q[1]), if i > 0 { "l" } else { "m" })).collect::<Vec<_>>().join(" ");
    let kempis = |b: &[u8]| {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(b).and_then(|_| z.finish()).expect("menulis ke memori")
    };
    let mut c: Vec<String> = vec![];
    for u in isi {
        match u {
            Op::Kotak { r, isi, tepi } => {
                let r = r.map(n).join(" ");
                c.extend(isi.map(|i| format!("{} rg {r} re f", warna(i))));
                c.extend(tepi.map(|(t, l)| format!("{} RG {} w {r} re S", warna(t), n(l))));
            }
            Op::Garis { p, warna: w, tebal } => c.push(format!("{} RG {} w 1 J 1 j {} S", warna(*w), n(*tebal), titik(p))),
            Op::Poli { p, isi } => c.push(format!("{} rg {} h f", warna(*isi), titik(p))),
            Op::Peta(r) => c.extend(peta.map(|_| format!("q {} 0 0 {} {} {} cm /Im0 Do Q", n(r[2]), n(r[3]), n(r[0]), n(r[1])))),
            Op::Teks(t) => {
                let dx = lebar(&t.t, t.s) * match t.jangkar {
                    Jangkar::Awal => 0.0,
                    Jangkar::Tengah => -0.5,
                    Jangkar::Akhir => -1.0,
                };
                let f = format!("/{} {} Tf 1 0 0 1 {} {} Tm ({}) Tj ET", if t.tebal { "B" } else { "H" }, n(t.s), n(t.p[0] + dx), n(t.p[1]), esc(&t.t));
                if t.halo {
                    c.push(format!("q 1 1 1 RG {} w 1 j 2 Tr BT {f} Q", n(t.s * 0.25)));
                }
                c.push(format!("{} rg BT {f}", warna(t.warna)));
            }
        }
    }
    let aliran = |kepala: String, isi: Vec<u8>| [format!("<< {kepala} /Filter /FlateDecode /Length {} >>\nstream\n", isi.len()).into_bytes(), isi, b"\nendstream".to_vec()].concat();
    let huruf = |f: &str| format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>").into_bytes();
    let gambar = if peta.is_some() { " /XObject << /Im0 8 0 R >>" } else { "" };
    let mut objek = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /Font << /H 5 0 R /B 6 0 R >>{gambar} >> >>", n(ukuran[0]), n(ukuran[1])).into_bytes(),
        aliran(String::new(), kempis(c.join("\n").as_bytes())),
        huruf("Helvetica"),
        huruf("Helvetica-Bold"),
        format!("<< /Producer (GC-Ex Drill Hole) /Title ({}) >>", esc(judul)).into_bytes(),
    ];
    objek.extend(peta.map(|g| aliran(format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8", g.w, g.h), kempis(&g.rgb))));
    let mut o = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut letak = vec![];
    for (i, b) in objek.iter().enumerate() {
        letak.push(o.len());
        o.extend(format!("{} 0 obj\n", i + 1).bytes());
        o.extend(b);
        o.extend(b"\nendobj\n");
    }
    let (xref, m) = (o.len(), objek.len() + 1);
    o.extend(format!("xref\n0 {m}\n0000000000 65535 f \n").bytes());
    letak.iter().for_each(|l| o.extend(format!("{l:010} 00000 n \n").bytes()));
    o.extend(format!("trailer\n<< /Size {m} /Root 1 0 R /Info 7 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
    o
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn unsur_tidak_keluar_kertas() {
        for (_, _, ukuran) in KERTAS {
            let legenda = (0..90).map(|i| Baris::Butir { warna: [9; 3], nama: format!("Domain vein yang namanya panjang sekali {i}"), garis: false }).collect();
            let a = Isi { ukuran, judul: "Judul peta yang sangat panjang ".repeat(6), skala: Some(1000.0), legenda, utara: Some([0.0, 1.0]), ..Default::default() };
            let o = susun(&a);
            assert!(o.iter().any(|u| matches!(u, Op::Teks(t) if t.t.starts_with("dan ") && t.t.ends_with(" lagi"))));
            for u in &o {
                let k = match u {
                    Op::Teks(t) => {
                        let x = t.p[0] - lebar(&t.t, t.s) * if t.jangkar == Jangkar::Tengah { 0.5 } else { 0.0 };
                        [x, t.p[1], lebar(&t.t, t.s), t.s]
                    }
                    Op::Kotak { r, .. } | Op::Peta(r) => *r,
                    _ => continue,
                };
                assert!(k[0] >= 4.0 && k[1] >= 4.0 && k[0] + k[2] <= ukuran[0] - 3.9 && k[1] + k[3] <= ukuran[1] - 3.9, "{ukuran:?} {u:?}");
            }
        }
    }
    #[test]
    fn skala_dan_batang_benar() {
        assert_eq!([90.0, 100.0, 101.0, 240.0, 2600.0].map(skala_bulat), [100.0, 100.0, 200.0, 250.0, 5000.0]);
        let o = susun(&Isi { ukuran: KERTAS[0].2, skala: Some(1000.0), ..Default::default() });
        // batang 20 m pada 1 : 1.000 = 20 mm di kertas
        let l: f64 = o.iter().filter_map(|u| if let Op::Kotak { r, isi: Some(_), .. } = u { Some(r[2]) } else { None }).sum();
        let t = o.iter().find_map(|u| if let Op::Teks(t) = u { t.t.strip_suffix(" m") } else { None }).unwrap();
        assert!((l - t.parse::<f64>().unwrap()).abs() < 1e-9, "{l} {t}");
    }
    #[test]
    fn pdf_memuat_gambar_dan_teks_khusus() {
        let g = Gambar { w: 2, h: 1, rgb: vec![255, 0, 0, 0, 0, 255] };
        let b = pdf([297.0, 210.0], &[Op::Peta([8.0, 8.0, 50.0, 50.0])], Some(&g), "Dip 45° (≥ 1)");
        let s = String::from_utf8_lossy(&b);
        assert!(s.contains("/MediaBox [0 0 841.89 595.28]") && s.contains("/Im0 8 0 R") && s.contains("(Dip 45\\260 \\(>= 1\\))"));
        // tabel letak menunjuk ke objeknya
        let x: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let i = b.windows(8).position(|w| w == b"\n3 0 obj").unwrap() + 1;
        let baris = std::str::from_utf8(&b[x..]).unwrap().lines().nth(5).unwrap();
        assert_eq!(baris, format!("{i:010} 00000 n "));
    }
}
