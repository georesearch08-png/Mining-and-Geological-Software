//! Permukaan dan wireframe di proyek (`work.md.models`, seperti `MD.models` HTML). Bagian `md` lain tidak disentuh.
//! Diringkas dari `block-model/blockmodel-rs/bm-core/src/rujukan.rs`.
use crate::berkas::{P3, Ruas};
use crate::js;
use crate::mesh::Mesh;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::sync::Arc;

pub const PALET: [&str; 8] = ["#d9480f", "#9c36b5", "#1098ad", "#e67700", "#2f9e44", "#c2255c", "#5f3dc4", "#495057"];

pub fn rgb(h: &str) -> [u8; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0xcccccc);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}
fn ta(jenis: &str, b: impl Iterator<Item = u8>) -> Value {
    json!({"__ta": jenis, "b": B64.encode(b.collect::<Vec<u8>>())})
}
/// Larik angka JSON biasa atau `{__ta, b}`.
fn baca_ta(v: &Value) -> Result<Vec<f64>, String> {
    if let Some(a) = v.as_array() {
        return Ok(a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect());
    }
    let b = B64.decode(v["b"].as_str().ok_or("larik tidak dikenal")?).map_err(|e| e.to_string())?;
    macro_rules! ubah {
        ($t:ty) => {
            b.as_chunks().0.iter().map(|c| <$t>::from_le_bytes(*c) as f64).collect()
        };
    }
    Ok(match v["__ta"].as_str() {
        Some("Float64Array") => ubah!(f64),
        Some("Float32Array") => ubah!(f32),
        Some("Uint32Array") => ubah!(u32),
        Some("Int32Array") => ubah!(i32),
        Some("Uint16Array") => ubah!(u16),
        _ => return Err("jenis larik tidak dikenal".into()),
    })
}

/// `{name, v, t}`: titik dan segitiga sebagai larik datar.
pub fn mesh_dari(v: &Value) -> Result<Mesh, String> {
    let v3: Vec<P3> = baca_ta(&v["v"])?.as_chunks().0.to_vec();
    let t: Vec<u32> = baca_ta(&v["t"])?.into_iter().map(|x| x as u32).collect();
    let t: Vec<[u32; 3]> = t.as_chunks().0.to_vec();
    if t.iter().flatten().any(|&k| k as usize >= v3.len()) {
        return Err("indeks segitiga di luar jumlah titik".into());
    }
    Ok(Mesh { nama: v["name"].as_str().unwrap_or("").into(), v: v3, t, buang: 0 })
}
pub fn mesh_ke(m: &Mesh) -> [Value; 2] {
    [ta("Float64Array", m.v.iter().flatten().flat_map(|x| x.to_le_bytes())), ta("Uint32Array", m.t.iter().flatten().flat_map(|k| k.to_le_bytes()))]
}

#[derive(Debug, Clone)]
pub struct Muka {
    pub m: Arc<Mesh>,
    pub warna: [u8; 3],
    pub op: f64,
    pub tampak: bool,
    /// permukaan (`jenis: surf`), bukan wireframe geologi
    pub permukaan: bool,
}
impl Muka {
    pub fn baru(m: Mesh, permukaan: bool, urut: usize) -> Muka {
        Muka { m: Arc::new(m), warna: rgb(PALET[urut % 8]), op: 0.55, tampak: true, permukaan }
    }
    fn dari_json(v: &Value) -> Result<Muka, String> {
        Ok(Muka {
            m: Arc::new(mesh_dari(v)?),
            warna: rgb(v["col"].as_str().unwrap_or(PALET[0])),
            op: v["op"].as_f64().unwrap_or(0.55),
            tampak: v["vis"] != false,
            permukaan: v["jenis"] == "surf",
        })
    }
    fn ke_json(&self) -> Value {
        let m = &self.m;
        let [v, t] = mesh_ke(m);
        json!({"name": m.nama, "v": v, "t": t, "nv": m.v.len(), "nt": m.t.len(),
            "col": format!("#{:02x}{:02x}{:02x}", self.warna[0], self.warna[1], self.warna[2]), "op": js::nilai(self.op), "vis": self.tampak, "jenis": if self.permukaan { "surf" } else { "geo" }})
    }
}
/// Tiap butir berikut letaknya di `models`; yang tidak terbaca dilaporkan dan tetap tersimpan di proyek.
pub fn baca(work: &Value) -> (Vec<(usize, Muka)>, Vec<String>) {
    let (mut o, mut galat) = (vec![], vec![]);
    for (i, v) in work["md"]["models"].as_array().into_iter().flatten().enumerate() {
        match Muka::dari_json(v) {
            Ok(m) => o.push((i, m)),
            Err(e) => galat.push(format!("{}: {e}", v["name"].as_str().unwrap_or("?"))),
        }
    }
    (o, galat)
}
/// Bagian `md` proyek yang lengkap; HTML gagal membuka proyek bila salah satu daftarnya tidak ada.
pub fn md(work: &mut Value) -> &mut Value {
    if !work["md"].is_object() {
        work["md"] = json!({});
    }
    for k in ["models", "pts", "str"] {
        if !work["md"][k].is_array() {
            work["md"][k] = json!([]);
        }
    }
    &mut work["md"]
}
fn model(work: &mut Value) -> &mut Vec<Value> {
    md(work)["models"].as_array_mut().unwrap()
}
/// Tambah satu butir; hasilnya letaknya di `models`.
pub fn tambah(work: &mut Value, m: &Muka) -> usize {
    let l = model(work);
    l.push(m.ke_json());
    l.len() - 1
}
/// Tambah satu berkas string (`mdStr`); hasilnya letaknya di `str`. Segmen dipisah NaN.
pub fn tambah_tali(work: &mut Value, nama: &str, g: &[Ruas]) -> usize {
    const WARNA: [&str; 8] = ["#1c7ed6", "#e8590c", "#2b8a3e", "#ae3ec9", "#f59f00", "#0b7285", "#c92a2a", "#5c7cfa"];
    let sumbu = |k: usize| g.iter().flat_map(move |r| r.p.iter().map(move |p| p[k]).chain([f64::NAN]));
    let sn: Vec<Value> = g.iter().map(|r| crate::js::nilai(r.sn.unwrap_or(0.0))).collect();
    let l = md(work)["str"].as_array_mut().unwrap();
    l.push(json!({"name": nama, "sn": sn, "x": ta("Float64Array", sumbu(0).flat_map(f64::to_le_bytes)), "y": ta("Float64Array", sumbu(1).flat_map(f64::to_le_bytes)), "z": ta("Float32Array", sumbu(2).flat_map(|v| (v as f32).to_le_bytes())), "ns": g.len(), "np": g.iter().map(|r| r.p.len()).sum::<usize>(), "col": WARNA[l.len() % 8], "vis": true, "lw": 3}));
    l.len() - 1
}
pub fn hapus_tali(work: &mut Value, i: usize) {
    let l = md(work)["str"].as_array_mut().unwrap();
    if i < l.len() {
        l.remove(i);
    }
}
pub fn setel_tampak(work: &mut Value, i: usize, on: bool) {
    if let Some(v) = model(work).get_mut(i) {
        v["vis"] = on.into();
    }
}
pub fn hapus(work: &mut Value, i: usize) {
    let l = model(work);
    if i < l.len() {
        l.remove(i);
    }
}
