//! Proyek baru dari data bor, dan penulisan `.prj` yang aman.
use crate::prj::{self, Arsip};
use crate::proyek::Proyek;
use crate::waktu;
use serde_json::{Value, json};
use std::path::Path;

/// `lanjut` = jalan masuk "Lanjutkan" (`JLR.mode`).
pub fn proyek_baru(mut data: Value, lanjut: bool, jam: i64) -> Proyek {
    let t = waktu::iso(jam);
    data["orthoImg"] = Value::Null;
    data["date"] = t.as_str().into();
    data["spv"] = json!({"topo": [], "pit": [], "ortho": []});
    data["spAct"] = json!({});
    let mode = if lanjut { "lanjut" } else { "nol" };
    let work = json!({"date": t, "jalur": {"mode": mode, "acuan": {"wf": false, "bm": false, "par": false}, "log": [{"t": t, "ket": "Jalur dipilih di versi native"}], "tebak": false}});
    Proyek::baru(data["name"].as_str().unwrap_or("Tanpa nama").into(), t, data, work)
}
pub fn lanjut(p: &Proyek) -> bool {
    p.work["jalur"]["mode"] == "lanjut"
}

/// Tulis ke berkas sementara di folder yang sama, lalu ganti nama: berkas lama tetap utuh bila penulisan gagal.
/// `asal` = `.prj` yang dibuka; file sumber di dalamnya (`sumber/…`) ikut disalin. `sumber` = berkas block model besar yang baru
/// diimpor; isinya tidak muat di proyek, jadi berkasnya yang disertakan dan menggantikan yang lama.
pub fn simpan(p: &Proyek, asal: Option<&Path>, sumber: Option<&Path>, ke: &Path, jam: i64) -> Result<(), String> {
    let galat = |e: std::io::Error| format!("Proyek tidak tersimpan: {e}");
    let sementara = ke.with_extension("prj.tmp");
    let hasil = (|| {
        let nama = sumber.map(|s| s.file_name().unwrap_or_default().to_string_lossy());
        let lama = asal.filter(|_| sumber.is_none()).filter(|a| a.is_file()).map(Arsip::buka).transpose()?.filter(|a| !a.sumber().is_empty());
        match lama {
            Some(a) => std::fs::write(&sementara, a.ganti(&[("proyek.dh3d".into(), p.ke_dh3d().into_bytes())])?).map_err(galat)?,
            None => drop(prj::tulis(std::fs::File::create(&sementara).map_err(galat)?, p, "", nama.as_deref().zip(sumber), jam)?),
        }
        // dibaca ulang sebelum menggantikan berkas lama
        Arsip::buka(&sementara)?.proyek()?;
        std::fs::rename(&sementara, ke).map_err(galat)
    })();
    if hasil.is_err() {
        let _ = std::fs::remove_file(&sementara);
    }
    hasil
}
/// `.prj` atau `.dh3d`
pub fn buka(p: &Path) -> Result<Proyek, String> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prj")) {
        return Arsip::buka(p)?.proyek();
    }
    Proyek::dari_dh3d(&std::fs::read_to_string(p).map_err(|e| format!("tidak terbaca ({e})"))?)
}
