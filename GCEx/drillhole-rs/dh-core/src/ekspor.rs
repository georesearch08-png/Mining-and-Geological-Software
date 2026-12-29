//! Berkas keluaran mesh: OBJ, DXF R12 (3DFACE), dan Surpac STR + DTM (`imFiles`, `dxfLengkap`).
use crate::js::to_fixed;
use crate::mesh::Mesh;
use std::collections::HashMap;

/// `gxSlug`
pub fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in if s.is_empty() { "proyek" } else { s }.chars() {
        if c.is_ascii_alphanumeric() || c == '-' { o.push(c) } else if c == '_' { o.push('_') } else if !o.ends_with('\u{1}') { o.push('\u{1}') }
    }
    o.replace('\u{1}', "_").chars().take(60).collect()
}
/// Sebagian segitiga berikut titik yang dipakainya saja.
pub fn bagian(m: &Mesh, r: std::ops::Range<usize>) -> Mesh {
    let (mut v, mut no) = (vec![], HashMap::new());
    let t = m.t[r].iter().map(|t| t.map(|i| *no.entry(i).or_insert_with(|| {
        v.push(m.v[i as usize]);
        v.len() as u32 - 1
    }))).collect();
    Mesh { v, t, ..Default::default() }
}
pub fn obj(nama: &str, m: &Mesh, ket: &str) -> String {
    let mut o = format!("# {ket}\r\no {nama}\r\n");
    for p in &m.v {
        let [x, y, z] = p.map(|v| to_fixed(v, 3));
        o += &format!("v {x} {y} {z}\r\n");
    }
    for t in &m.t {
        o += &format!("f {} {} {}\r\n", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    o
}
pub fn dxf(lapisan: &str, m: &Mesh) -> String {
    let k: [[f64; 2]; 3] = [0, 1, 2].map(|i| m.v.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |k: [f64; 2], p| [k[0].min(p[i]), k[1].max(p[i])]));
    let p = |i: usize| k.map(|k| to_fixed(k[i], 3));
    let ([x0, y0, z0], [x1, y1, z1]) = (p(0), p(1));
    let mut o = format!("0\r\nSECTION\r\n2\r\nHEADER\r\n9\r\n$ACADVER\r\n1\r\nAC1009\r\n9\r\n$INSBASE\r\n10\r\n0.0\r\n20\r\n0.0\r\n30\r\n0.0\r\n9\r\n$EXTMIN\r\n10\r\n{x0}\r\n20\r\n{y0}\r\n30\r\n{z0}\r\n9\r\n$EXTMAX\r\n10\r\n{x1}\r\n20\r\n{y1}\r\n30\r\n{z1}\r\n0\r\nENDSEC\r\n");
    o += "0\r\nSECTION\r\n2\r\nTABLES\r\n0\r\nTABLE\r\n2\r\nLTYPE\r\n70\r\n1\r\n0\r\nLTYPE\r\n2\r\nCONTINUOUS\r\n70\r\n64\r\n3\r\nSolid line\r\n72\r\n65\r\n73\r\n0\r\n40\r\n0.0\r\n0\r\nENDTAB\r\n";
    o += &format!("0\r\nTABLE\r\n2\r\nLAYER\r\n70\r\n2\r\n0\r\nLAYER\r\n2\r\n0\r\n70\r\n0\r\n62\r\n7\r\n6\r\nCONTINUOUS\r\n0\r\nLAYER\r\n2\r\n{lapisan}\r\n70\r\n0\r\n62\r\n7\r\n6\r\nCONTINUOUS\r\n0\r\nENDTAB\r\n");
    o += "0\r\nTABLE\r\n2\r\nSTYLE\r\n70\r\n1\r\n0\r\nSTYLE\r\n2\r\nSTANDARD\r\n70\r\n0\r\n40\r\n0.0\r\n41\r\n1.0\r\n50\r\n0.0\r\n71\r\n0\r\n42\r\n0.2\r\n3\r\ntxt\r\n4\r\n\r\n0\r\nENDTAB\r\n0\r\nENDSEC\r\n0\r\nSECTION\r\n2\r\nBLOCKS\r\n0\r\nENDSEC\r\n0\r\nSECTION\r\n2\r\nENTITIES\r\n";
    for t in &m.t {
        o += &format!("0\r\n3DFACE\r\n8\r\n{lapisan}\r\n");
        for (q, i) in [t[0], t[1], t[2], t[2]].into_iter().enumerate() {
            let [x, y, z] = m.v[i as usize].map(|v| to_fixed(v, 3));
            o += &format!("1{q}\r\n{x}\r\n2{q}\r\n{y}\r\n3{q}\r\n{z}\r\n");
        }
    }
    o + "0\r\nENDSEC\r\n0\r\nEOF\r\n"
}
/// Isi `.str` dan `.dtm`; `tgl` seperti `29-Dec-26`.
pub fn surpac(nama: &str, m: &Mesh, tertutup: bool, tgl: &str) -> [String; 2] {
    let mut s = format!("{nama},{tgl},,ssi_styles:styles.ssi\r\n0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000\r\n");
    for p in &m.v {
        let [x, y, z] = p.map(|v| to_fixed(v, 3));
        s += &format!("1, {y}, {x}, {z},\r\n");
    }
    s += "0, 0.000, 0.000, 0.000,\r\n0, 0.000, 0.000, 0.000, END\r\n";
    let sisi = |t: &[u32; 3]| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].map(|[a, b]| (a.min(b), a.max(b)));
    let mut e: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in m.t.iter().enumerate() {
        sisi(t).into_iter().for_each(|k| e.entry(k).or_default().push(i));
    }
    let mut d = format!("{nama}.str,{tgl},,ssi_styles:styles.ssi\r\n0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000\r\nOBJECT, 1,\r\nTRISOLATION, 1, neighbours=yes,validated=true,closed={}\r\n", if tertutup { "yes" } else { "no" });
    for (i, t) in m.t.iter().enumerate() {
        let n = sisi(t).map(|k| e[&k].iter().find(|x| **x != i).map_or(0, |x| x + 1));
        d += &format!("{}, {}, {}, {}, {}, {}, {},\r\n", i + 1, t[0] + 1, t[1] + 1, t[2] + 1, n[0], n[1], n[2]);
    }
    [s, d + "END\r\n"]
}

#[cfg(test)]
mod uji {
    use super::*;
    /// Yang ditulis terbaca kembali oleh pembaca berkas yang dipakai saat import.
    #[test]
    fn terbaca_kembali() {
        let m = Mesh { nama: "x".into(), v: vec![[101.5, 202.25, 3.0], [111.5, 202.25, 3.0], [101.5, 212.25, 3.0], [101.5, 202.25, 13.0]], t: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]], buang: 0 };
        let [s, d] = surpac("x", &m, true, "29-Dec-26");
        assert!(d.contains("\r\n1, 1, 3, 2, 4, 3, 2,\r\n"), "{d}");
        let baca = |f: &[(&str, String)]| crate::mesh::baca(&f.iter().map(|f| (f.0.to_string(), f.1.clone().into_bytes())).collect::<Vec<_>>(), true).unwrap().0.remove(0);
        // topografi dan pit STR / DTM juga dibaca sebagai Y, X, Z
        for f in [vec![("x.str".to_string(), s.clone().into_bytes())], vec![("x.str".into(), s.clone().into_bytes()), ("x.dtm".into(), d.clone().into_bytes())]] {
            assert_eq!(crate::spasial::baca(&f).unwrap().kotak, [101.5, 111.5, 202.25, 212.25, 3.0, 13.0]);
        }
        for k in [baca(&[("x.obj", obj("x", &m, "uji"))]), baca(&[("x.dxf", dxf("x", &m))]), baca(&[("x.str", s), ("x.dtm", d)])] {
            let titik = |m: &Mesh| { let mut t: Vec<String> = m.t.iter().map(|t| format!("{:?}", t.map(|i| m.v[i as usize]))).collect(); t.sort(); t };
            assert_eq!(titik(&k), titik(&m));
        }
        assert_eq!((slug("QV Utama/1"), bagian(&m, 1..2).v.len()), ("QV_Utama_1".into(), 3));
    }
}
