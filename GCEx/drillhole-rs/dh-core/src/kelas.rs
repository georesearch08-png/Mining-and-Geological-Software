//! Klasifikasi keyakinan (Measured, Indicated, Inferred) dari hasil estimasi: `cls_dh.js`.
//! Ambangnya usulan geostatistik yang bisa diulang; penetapan kelas tetap wewenang Competent Person (KCMI, JORC).
use crate::js;
use crate::model::{Kategori, Model};
use serde_json::{Value, json};

pub const ATRIBUT: &str = "klasifikasi";
const KODE: &str = "klasifikasi_kode";
/// kelas terakhir: material di luar seluruh solid, bukan sumber daya
pub const NAMA: [&str; 5] = ["Measured", "Indicated", "Inferred", "Belum terklasifikasi", "Waste (di luar solid)"];

/// Syarat satu kelas; semuanya harus terpenuhi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Syarat {
    pub pass: f64,
    pub komposit: f64,
    pub ukuran: f64,
    pub lubang: f64,
    pub spasi: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ambang {
    /// Measured, Indicated; blok terestimasi lainnya Inferred
    pub s: [Syarat; 2],
    /// ukuran keyakinan: kriging efficiency, bukan slope of regression
    pub ke: bool,
}
impl Default for Ambang {
    fn default() -> Self {
        Ambang { s: [Syarat { pass: 1.0, komposit: 12.0, ukuran: 0.75, lubang: 3.0, spasi: 25.0 }, Syarat { pass: 2.0, komposit: 7.0, ukuran: 0.45, lubang: 2.0, spasi: 50.0 }], ke: false }
    }
}
impl Ambang {
    /// `m.clsO`
    pub fn baca(v: &Value) -> Option<Ambang> {
        v.as_object()?;
        let b = Ambang::default();
        let s = [0, 1].map(|i| {
            let (h, d) = (["M", "I"][i], b.s[i]);
            let n = |k: &str, d: f64| v[format!("{k}{h}")].as_f64().unwrap_or(d);
            Syarat { pass: n("p", d.pass), komposit: n("n", d.komposit), ukuran: n("s", d.ukuran), lubang: n("h", d.lubang), spasi: n("k", d.spasi) }
        });
        Some(Ambang { s, ke: v["use"] == "ke" })
    }
    /// Ambang yang tersimpan bersama block model di `work`; block model besar tidak ikut di berkas, jadi ada di `bxBig`.
    pub fn dari_work(w: &Value) -> Option<Ambang> {
        ["bx", "bxBig"].into_iter().find_map(|k| Ambang::baca(&w[k]["clsO"]))
    }
    pub fn ke_work(&self, w: &mut Value) {
        if let Some(k) = ["bx", "bxBig"].into_iter().find(|k| w[*k].is_object()) {
            w[k]["clsO"] = self.tulis();
        }
    }
    pub fn tulis(&self) -> Value {
        let mut o = json!({"pX": 3, "use": if self.ke { "ke" } else { "sor" }});
        for (h, d) in ["M", "I"].into_iter().zip(self.s) {
            for (k, v) in [("p", d.pass), ("n", d.komposit), ("s", d.ukuran), ("h", d.lubang), ("k", d.spasi)] {
                o[format!("{k}{h}")] = js::nilai(v);
            }
        }
        o
    }
}
/// Atribut yang diperlukan tetapi tidak ada; syaratnya diabaikan.
pub fn kurang(m: &Model, ke: bool) -> Vec<&'static str> {
    ["est_nsamp", if ke { "est_ke" } else { "est_sor" }, "est_nhole", "est_spasi"].into_iter().filter(|a| !m.num.contains_key(*a)).collect()
}
/// `clsBuild`: jumlah blok tiap kelas, atau `None` bila block model belum punya hasil estimasi.
pub fn pasang(m: &mut Model, a: &Ambang) -> Option<[usize; 5]> {
    let k = |n: &str| m.num.get(n);
    let pass = k("est_pass")?;
    let (n, g, h, s, jenis) = (k("est_nsamp"), k(if a.ke { "est_ke" } else { "est_sor" }), k("est_nhole"), k("est_spasi"), k("est_type"));
    let mut jumlah = [0; 5];
    let kode: Vec<u16> = (0..m.n).map(|i| {
        let v = |a: Option<&Vec<f32>>| a.map_or(f64::NAN, |a| a[i] as f64);
        let (p, n, g, h, s) = (pass[i] as f64, v(n), v(g), v(h), v(s));
        // nilai yang tidak ada atau belum terisi (-99) tidak menghalangi
        let lolos = |q: &Syarat| p <= q.pass && !(n < q.komposit) && (!g.is_finite() || g <= -90.0 || g >= q.ukuran) && (!h.is_finite() || h <= 0.0 || h >= q.lubang) && (!s.is_finite() || s <= -90.0 || s <= q.spasi);
        let c = if v(jenis) == 3.0 { 4 } else if !p.is_finite() || p <= 0.0 { 3 } else { a.s.iter().position(lolos).unwrap_or(2) };
        jumlah[c] += 1;
        c as u16
    }).collect();
    m.num.insert(KODE.into(), kode.iter().map(|c| [1.0, 2.0, 3.0, 0.0, -99.0][*c as usize]).collect());
    m.kat.insert(ATRIBUT.into(), Kategori { kode, kamus: NAMA.map(String::from).to_vec(), jumlah: jumlah.to_vec() });
    Some(jumlah)
}
pub fn lepas(m: &mut Model) {
    m.num.shift_remove(KODE);
    m.kat.shift_remove(ATRIBUT);
}
