//! Klasifikasi Measured, Indicated, Inferred dari mutu kriging. Aturan dan ambang bawaan sama dengan GC-Ex Drill Hole
//! (`GCEx/drillhole-rs/dh-core/src/kelas.rs`). Ambangnya usulan; penetapan kelas tetap wewenang Competent Person (JORC, KCMI).
use crate::kriging::Mutu;
use serde::{Deserialize, Serialize};

/// Syarat satu kelas; semuanya harus terpenuhi.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Syarat {
    pub pass: usize,
    pub komposit: usize,
    /// slope of regression paling kecil
    pub sor: f64,
    pub lubang: usize,
    /// spasi bor setempat paling besar (m)
    pub spasi: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ambang {
    pub measured: Syarat,
    /// blok terisi lainnya Inferred
    pub indicated: Syarat,
}
impl Default for Ambang {
    fn default() -> Self {
        Ambang { measured: Syarat { pass: 1, komposit: 12, sor: 0.75, lubang: 3, spasi: 25.0 }, indicated: Syarat { pass: 2, komposit: 7, sor: 0.45, lubang: 2, spasi: 50.0 } }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kelas {
    Measured,
    Indicated,
    Inferred,
}
impl Kelas {
    pub const SEMUA: [Kelas; 3] = [Kelas::Measured, Kelas::Indicated, Kelas::Inferred];
    pub fn nama(self) -> &'static str {
        ["Measured", "Indicated", "Inferred"][self as usize]
    }
    /// Kelas dari isi atribut block model: nama atau singkatannya, atau 1, 2, 3.
    pub fn dari_teks(t: &str) -> Option<Kelas> {
        let t = t.trim().to_uppercase();
        let awal = |l: [&str; 2]| l.iter().any(|a| t.starts_with(a));
        match t.trim_end_matches(".0") {
            "1" => Some(Kelas::Measured),
            "2" => Some(Kelas::Indicated),
            "3" => Some(Kelas::Inferred),
            _ if awal(["MEA", "TERUKUR"]) => Some(Kelas::Measured),
            _ if awal(["IND", "TERTUNJUK"]) => Some(Kelas::Indicated),
            _ if awal(["INF", "TEREKA"]) => Some(Kelas::Inferred),
            _ => None,
        }
    }
}
impl Ambang {
    /// `pass` dimulai dari 1. Spasi yang tidak ada (hanya satu lubang) tidak menghalangi, sama seperti di Drill Hole.
    pub fn nilai(&self, pass: usize, m: &Mutu) -> Kelas {
        let lolos = |s: &Syarat| pass <= s.pass && m.komposit as usize >= s.komposit && m.sor as f64 >= s.sor && m.lubang as usize >= s.lubang && !(m.spasi as f64 > s.spasi);
        if lolos(&self.measured) {
            Kelas::Measured
        } else if lolos(&self.indicated) {
            Kelas::Indicated
        } else {
            Kelas::Inferred
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn setiap_syarat_menurunkan_kelas() {
        let a = Ambang::default();
        let m = Mutu { komposit: 12, lubang: 3, kv: 0.1, sor: 0.75, ke: 0.5, dekat: 1.0, spasi: 25.0 };
        assert_eq!(a.nilai(1, &m), Kelas::Measured);
        for (pass, m) in [(2, m), (1, Mutu { komposit: 11, ..m }), (1, Mutu { sor: 0.74, ..m }), (1, Mutu { lubang: 2, ..m }), (1, Mutu { spasi: 26.0, ..m })] {
            assert_eq!(a.nilai(pass, &m), Kelas::Indicated);
        }
        for (pass, m) in [(3, m), (1, Mutu { komposit: 6, ..m }), (1, Mutu { sor: 0.4, ..m }), (1, Mutu { lubang: 1, spasi: f32::NAN, ..m }), (1, Mutu { spasi: 51.0, ..m })] {
            assert_eq!(a.nilai(pass, &m), Kelas::Inferred);
        }
    }
}
