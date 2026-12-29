//! Laporan CSV.
use crate::data::Blok;
use crate::hitung::{Hasil, Kurva, Par, Tanda};
use std::fmt::Write;

fn petik(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}

/// Kalibrasi dan grade-tonase dalam satu berkas; angka penuh supaya bisa dibandingkan antar versi.
pub fn ringkasan(h: &Hasil, par: &Par) -> String {
    let mut o = format!("Nugget Wolf {}\nSMU (m),{},{},{}\nToleransi varians,{}\n\n", env!("CARGO_PKG_VERSION"), par.smu[0], par.smu[1], par.smu[2], par.toleransi);
    o.push_str("KALIBRASI\nDomain,Pass,Blok,Komposit NN,Rata-rata kriging,Rata-rata NN,Bias,Varians kriging,Varians NN,Nisbah varians,Target f,Putusan\n");
    for d in &h.domain {
        for k in &d.kal {
            let _ = writeln!(o, "{},{},{},{},{},{},{},{},{},{},{},{}", petik(&d.nama), petik(k.pas.as_deref().unwrap_or("Semua")), k.blok, k.komposit, k.rata_est, k.rata_nn, k.bias(), k.var_est, k.var_nn, k.nisbah, d.f, k.putusan.teks());
        }
    }
    o.push_str("\nGRADE-TONASE\nDomain,Cut-off,Ton kriging,Kadar kriging,Metal kriging (g),Ton SMU,Kadar SMU,Metal SMU (g),Ton NN,Kadar NN,Metal NN (g)\n");
    let mut kurva = |n: &str, k: &Kurva| {
        for (i, c) in h.cutoff.iter().enumerate() {
            let _ = write!(o, "{},{c}", petik(n));
            for t in [k.kriging[i], k.smu[i], k.nn[i]] {
                let g = if t.ton > 0.0 { t.kadar().to_string() } else { String::new() };
                let _ = write!(o, ",{},{g},{}", t.ton, t.metal);
            }
            o.push('\n');
        }
    };
    h.domain.iter().for_each(|d| kurva(&d.nama, &d.kurva));
    kurva("TOTAL", &h.total);
    if !h.lewat.is_empty() {
        o.push_str("\nDILEWATI\nDomain,Alasan\n");
        h.lewat.iter().for_each(|(n, a)| { let _ = writeln!(o, "{},{}", petik(n), petik(a)); });
    }
    o
}

/// Block model dengan domain dan kadar nearest neighbour.
pub fn blok(b: &[Blok], t: &Tanda, h: &Hasil) -> String {
    let mut o = String::from("X,Y,Z,DX,DY,DZ,DOMAIN,PASS,EST,NN\n");
    for (i, b) in b.iter().enumerate() {
        let d = t.blok[i].map_or("", |d| t.nama[d as usize].as_str());
        let e = b.kadar.map_or(String::new(), |k| k.to_string());
        let n = if h.nn[i].is_finite() { h.nn[i].to_string() } else { String::new() };
        let _ = writeln!(o, "{},{},{},{},{},{},{},{},{e},{n}", b.p[0], b.p[1], b.p[2], b.uk[0], b.uk[1], b.uk[2], petik(d), petik(&b.pas));
    }
    o
}
