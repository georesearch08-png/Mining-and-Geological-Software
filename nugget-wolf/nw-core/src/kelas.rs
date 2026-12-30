//! Klasifikasi Measured, Indicated, Inferred dari mutu kriging. Aturannya mengikuti GC-Ex Drill Hole
//! (`GCEx/drillhole-rs/dh-core/src/kelas.rs`), kecuali nomor pass diganti jarak dalam satuan range: komposit dan lubang hanya dihitung bila
//! berada di dalam jarak itu, sehingga memperbesar radius pencarian tidak melonggarkan kelas,
//! dan slope of regression Indicated paling kecil 0,6 (Drill Hole 0,45). Ambangnya usulan; penetapan kelas tetap wewenang Competent Person (JORC, KCMI).
use crate::kriging::Mutu;
use serde::{Deserialize, Serialize};

/// Syarat satu kelas; semuanya harus terpenuhi.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "SyaratBerkas")]
pub struct Syarat {
    /// hanya komposit dan lubang sampai jarak ini yang dihitung, dalam kelipatan range
    pub jarak: f64,
    pub komposit: usize,
    /// slope of regression paling kecil
    pub sor: f64,
    pub lubang: usize,
    /// spasi bor setempat paling besar (m)
    pub spasi: f64,
}
/// Berkas sebelum 0.6.0 menyimpan nomor pass; dibaca sebagai radius pass bawaan waktu itu (0,5 / 1 / 3 x range).
#[derive(Deserialize)]
struct SyaratBerkas {
    jarak: Option<f64>,
    pass: Option<usize>,
    komposit: usize,
    sor: f64,
    lubang: usize,
    spasi: f64,
}
impl From<SyaratBerkas> for Syarat {
    fn from(b: SyaratBerkas) -> Self {
        let jarak = b.jarak.unwrap_or(match b.pass { Some(1) => 0.5, Some(2) => 1.0, _ => 3.0 });
        Syarat { jarak, komposit: b.komposit, sor: b.sor, lubang: b.lubang, spasi: b.spasi }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ambang {
    pub measured: Syarat,
    /// blok terisi lainnya Inferred
    pub indicated: Syarat,
}
impl Default for Ambang {
    fn default() -> Self {
        Ambang { measured: Syarat { jarak: 0.5, komposit: 12, sor: 0.75, lubang: 3, spasi: 25.0 }, indicated: Syarat { jarak: 1.0, komposit: 7, sor: 0.6, lubang: 2, spasi: 50.0 } }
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
    /// Spasi yang tidak ada (hanya satu lubang) tidak menghalangi, sama seperti di Drill Hole.
    pub fn nilai(&self, m: &Mutu) -> Kelas {
        let lolos = |s: &Syarat| {
            let (komposit, lubang) = m.dalam(s.jarak);
            komposit >= s.komposit && lubang >= s.lubang && m.sor as f64 >= s.sor && !(m.spasi as f64 > s.spasi)
        };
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
    /// `komposit` komposit dari `lubang` lubang, semuanya sejauh `j` x range
    fn mutu(komposit: usize, lubang: usize, j: f64) -> Mutu {
        let isi = |n: usize, k: usize| if k < n { (j * 50.0).ceil() as u8 } else { 255 };
        Mutu { komposit: komposit as u16, lubang: lubang as u16, kv: 0.1, sor: 0.75, ke: 0.5, dekat: 1.0, spasi: 25.0, jarak: std::array::from_fn(|k| isi(komposit, k)), jarak_lubang: std::array::from_fn(|k| isi(lubang, k)) }
    }
    #[test]
    fn setiap_syarat_menurunkan_kelas() {
        let a = Ambang::default();
        let m = mutu(12, 3, 0.5);
        assert_eq!(a.nilai(&m), Kelas::Measured);
        for m in [mutu(12, 3, 0.51), mutu(12, 3, 1.0), mutu(11, 3, 0.5), Mutu { sor: 0.74, ..m }, mutu(12, 2, 0.5), Mutu { spasi: 26.0, ..m }] {
            assert_eq!(a.nilai(&m), Kelas::Indicated);
        }
        for m in [mutu(12, 3, 1.01), mutu(12, 3, 9.0), mutu(6, 3, 0.5), Mutu { sor: 0.59, ..m }, Mutu { spasi: f32::NAN, ..mutu(12, 1, 0.5) }, Mutu { spasi: 51.0, ..m }] {
            assert_eq!(a.nilai(&m), Kelas::Inferred);
        }
    }
    #[test]
    fn berkas_lama_dengan_nomor_pass() {
        let l: Ambang = serde_json::from_str(r#"{"measured":{"pass":1,"komposit":12,"sor":0.75,"lubang":3,"spasi":25.0},"indicated":{"pass":2,"komposit":7,"sor":0.45,"lubang":2,"spasi":50.0}}"#).unwrap();
        let d = Ambang::default();
        assert_eq!(l, Ambang { indicated: Syarat { sor: 0.45, ..d.indicated }, ..d });
        assert_eq!(serde_json::from_str::<Ambang>(&serde_json::to_string(&l).unwrap()).unwrap(), l);
    }
}
