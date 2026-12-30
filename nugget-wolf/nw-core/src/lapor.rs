//! Laporan CSV.
use crate::data::Blok;
use crate::hitung::{Hasil, Kurva, Par, Tanda, Titik};
use crate::simulasi::{HasilSim, Rentang};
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
    // laporan Au g/t tidak berubah; unsur lain menyebut dirinya, dan metal persen ditulis dalam ton
    let bagi = if par.persen { 100.0 } else { 1.0 };
    if par.persen || par.unsur != "Au" {
        let _ = writeln!(o, "\nUnsur,{},{}", petik(&par.unsur), par.satuan());
    }
    o.push_str(&"\nGRADE-TONASE\nDomain,Cut-off,Ton kriging,Kadar kriging,Metal kriging (g),Ton SMU,Kadar SMU,Metal SMU (g),Ton NN,Kadar NN,Metal NN (g)\n".replace("(g)", if par.persen { "(t)" } else { "(g)" }));
    let mut kurva = |n: &str, k: &Kurva| {
        for (i, c) in h.cutoff.iter().enumerate() {
            let _ = write!(o, "{},{c}", petik(n));
            for t in [k.kriging[i], k.smu[i], k.nn[i]] {
                let g = if t.ton > 0.0 { t.kadar().to_string() } else { String::new() };
                let _ = write!(o, ",{},{g},{}", t.ton, t.metal / bagi);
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

/// Rentang P10, P50, P90 per cut-off di samping kurva kriging.
pub fn simulasi(s: &HasilSim, h: &Hasil, par: &Par) -> String {
    let mut o = format!("Nugget Wolf {}\nRealisasi,{}\nBenih,{}\nP10 = nilai rendah: 10% realisasi di bawahnya\n\nVARIANS\nDomain,Varians blok simulasi / varians komposit,Target f\n", env!("CARGO_PKG_VERSION"), s.par.realisasi, s.par.benih);
    s.domain.iter().for_each(|d| { let _ = writeln!(o, "{},{},{}", petik(&d.nama), d.nisbah, d.f); });
    let bagi = if par.persen { 100.0 } else { 1.0 };
    if par.persen || par.unsur != "Au" {
        let _ = writeln!(o, "\nUnsur,{},{}", petik(&par.unsur), par.satuan());
    }
    o.push_str(&"\nGRADE-TONASE\nDomain,Cut-off,Ton P10,Ton P50,Ton P90,Ton kriging,Kadar P10,Kadar P50,Kadar P90,Kadar kriging,Metal P10 (g),Metal P50 (g),Metal P90 (g),Metal kriging (g)\n".replace("(g)", if par.persen { "(t)" } else { "(g)" }));
    let mut kurva = |n: &str, r: &[Rentang], k: &[Titik]| {
        for ((c, r), k) in s.cutoff.iter().zip(r).zip(k) {
            let _ = write!(o, "{},{c}", petik(n));
            for (r, k) in [(r.ton, k.ton), (r.kadar, k.kadar()), (r.metal.map(|m| m / bagi), k.metal / bagi)] {
                for v in r.into_iter().chain([k]) {
                    let _ = if v.is_finite() { write!(o, ",{v}") } else { write!(o, ",") };
                }
            }
            o.push('\n');
        }
    };
    for d in &s.domain {
        if let Some(k) = h.domain.iter().find(|k| k.nama == d.nama) {
            kurva(&d.nama, &d.rentang, &k.kurva.kriging);
        }
    }
    kurva("TOTAL", &s.total, &h.total.kriging);
    if !s.lewat.is_empty() {
        o.push_str("\nDILEWATI\nDomain,Alasan\n");
        s.lewat.iter().for_each(|(n, a)| { let _ = writeln!(o, "{},{}", petik(n), petik(a)); });
    }
    o
}

/// Komposit dengan koordinat, bisa dibuka lagi sebagai CSV komposit.
pub fn komposit(k: &[crate::data::Komposit], unsur: &str) -> String {
    let mut o = format!("HOLE_ID,X,Y,Z,{},DOMAIN\n", petik(unsur));
    for k in k {
        let _ = writeln!(o, "{},{},{},{},{},{}", petik(&k.lubang), k.p[0], k.p[1], k.p[2], k.kadar, petik(&k.domain));
    }
    o
}

/// Block model dengan domain dan kadar nearest neighbour, ditambah kolom simulasi bila ada.
pub fn blok(b: &[Blok], t: &Tanda, h: &Hasil, s: Option<&HasilSim>) -> String {
    let mut o = String::from("X,Y,Z,DX,DY,DZ,DOMAIN,PASS,EST,NN");
    o.push_str(if s.is_some() { ",SIM_RATA,SIM_P10,SIM_P50,SIM_P90\n" } else { "\n" });
    for (i, b) in b.iter().enumerate() {
        let d = t.blok[i].map_or("", |d| t.nama[d as usize].as_str());
        let e = b.kadar.map_or(String::new(), |k| k.to_string());
        let n = if h.nn[i].is_finite() { h.nn[i].to_string() } else { String::new() };
        let _ = write!(o, "{},{},{},{},{},{},{},{},{e},{n}", b.p[0], b.p[1], b.p[2], b.uk[0], b.uk[1], b.uk[2], petik(d), petik(&b.pas));
        for v in s.map_or(&[][..], |s| &s.blok[i]) {
            let _ = if v.is_finite() { write!(o, ",{v}") } else { write!(o, ",") };
        }
        o.push('\n');
    }
    o
}
