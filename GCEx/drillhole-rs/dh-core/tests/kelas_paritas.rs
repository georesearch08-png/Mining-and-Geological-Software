//! Klasifikasi keyakinan dan ekspor `.mdl` = HTML. Kunci jawaban: `alat/rekam_kelas.py`, data rekaan.
use dh_core::kelas::{self, Ambang};
use dh_core::mdl_tulis::{Mdl, tulis};
use dh_core::{blok, model::Model};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn di(n: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data")).join(n)
}
fn jawaban() -> Value {
    serde_json::from_slice(&std::fs::read(di("kelas.json")).unwrap()).unwrap()
}
/// Atribut estimasi dari rumus yang sama dengan perekamnya.
fn isi(m: &mut Model) {
    let mut f = |n: &str, g: &dyn Fn(usize) -> f64| drop(m.num.insert(n.into(), (0..m.n).map(|i| g(i) as f32).collect()));
    let r = |i: usize, k: usize| (i % k) as f64;
    f("au_est", &|i| r(i, 7) / 2.0);
    f("au_final", &|i| r(i, 7) / 2.0 + 0.25);
    f("est_pass", &|i| r(i, 4));
    f("est_sor", &|i| if i % 9 == 0 { -99.0 } else { r(i, 11) / 10.0 });
    f("est_ke", &|i| r(i, 13) / 12.0);
    f("est_nsamp", &|i| r(i, 17));
    f("est_nhole", &|i| r(i, 5));
    f("est_spasi", &|i| if i % 19 == 0 { -99.0 } else { r(i, 61) });
    f("est_type", &|i| if i % 23 == 0 { 3.0 } else { 1.0 });
}
/// Ukuran dan sidik isi dengan nama model yang sama dengan rekaman.
fn sidik(t: &Mdl) -> Value {
    let a = t.isi.windows(t.nama.len()).position(|w| w == t.nama.as_bytes()).unwrap();
    let b = [&t.isi[..a], b"uji.mdl", &t.isi[a + t.nama.len()..]].concat();
    json!([b.len(), Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect::<String>()])
}

#[test]
fn klasifikasi_sama_dengan_html() {
    let j = jawaban();
    let mut m = blok::baca(&di("mini_bm.csv")).unwrap();
    assert!(kelas::pasang(&mut m, &Ambang::default()).is_none(), "tanpa hasil estimasi tidak ada kelas");
    isi(&mut m);
    for k in j["kelas"].as_array().unwrap() {
        let a = Ambang::baca(&k["p"]).unwrap();
        assert_eq!(Ambang::baca(&a.tulis()).unwrap(), a);
        assert_eq!(json!(kelas::pasang(&mut m, &a).unwrap()), k["n"]);
        assert_eq!(m.kat["klasifikasi"].kode.iter().map(|c| c.to_string()).collect::<String>(), k["k"].as_str().unwrap());
        assert_eq!(m.num["klasifikasi_kode"].iter().map(|v| *v as f64).sum::<f64>(), k["a"].as_f64().unwrap());
    }
    m.num.shift_remove("est_sor");
    m.num.shift_remove("est_nhole");
    assert_eq!(kelas::kurang(&m, false), ["est_sor", "est_nhole"]);
    assert_eq!(json!(kelas::pasang(&mut m, &Ambang::default()).unwrap()), j["kurang"]);
    // ekspor dengan kepala baru: byte demi byte
    let t = tulis(&m, m.n, "20261230").unwrap();
    assert_eq!(t.nama, "mini_bm_gcex_20261230.mdl");
    assert_eq!(sidik(&t), j["baru"]["f"]);
}

#[test]
fn mdl_ditulis_sama_dengan_html() {
    let j = jawaban();
    let mut m = blok::baca(&di("mini.mdl")).unwrap();
    let t = tulis(&m, m.n, "20261230").unwrap();
    assert_eq!((t.janggal, t.tambahan.len()), (0, 0));
    assert_eq!(sidik(&t), j["asli"]);
    isi(&mut m);
    m.num.shift_remove("est_nhole");
    m.num.shift_remove("est_spasi");
    let html = blok::baca(&di("mini.mdl")).map(|mut h| { isi(&mut h); kelas::pasang(&mut h, &Ambang::default()); h }).unwrap();
    m.kat = html.kat.clone();
    m.num.insert("klasifikasi_kode".into(), html.num["klasifikasi_kode"].clone());
    let t = tulis(&m, m.n, "20261230").unwrap();
    assert_eq!(t.tambahan.len(), 9);
    assert_eq!(sidik(&t), j["tambah"]);
    // dibaca lagi: blok, kadar, dan kelas tidak berubah
    let f = std::env::temp_dir().join(format!("dh_{}_tulis.mdl", std::process::id()));
    std::fs::write(&f, &t.isi).unwrap();
    let b = blok::baca(&f).unwrap();
    std::fs::remove_file(&f).unwrap();
    assert_eq!((b.n, &b.x, &b.y, &b.z, &b.sx), (m.n, &m.x, &m.y, &m.z, &m.sx));
    assert_eq!(b.num["au_final"], m.num["au_final"]);
    let teks = |m: &Model| (0..m.n).map(|i| m.kat["klasifikasi"].teks(i).unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(teks(&b), teks(&m));
}

/// Audit 30 Des 2026: atribut hasil estimasi ditambahkan ke berkas yang modelnya punya deskripsi; letak jumlah atribut ikut bergeser.
#[test]
fn mdl_berdeskripsi_ditambah_atribut() {
    let b = std::fs::read(di("mini.mdl")).unwrap();
    let q = blok::baca(&di("mini.mdl")).unwrap().mdl["nmB"].as_u64().unwrap() as usize + 1;
    let f = std::env::temp_dir().join(format!("dh_{}_deskripsi.mdl", std::process::id()));
    std::fs::write(&f, [&b[..q], b"Model fiktif", &b[q..]].concat()).unwrap();
    let mut m = blok::baca(&f).unwrap();
    isi(&mut m);
    std::fs::write(&f, tulis(&m, m.n, "20261230").unwrap().isi).unwrap();
    let h = blok::baca(&f).unwrap();
    std::fs::remove_file(&f).unwrap();
    assert_eq!((h.n, &h.x, &h.num["au_final"]), (m.n, &m.x, &m.num["au_final"]));
}
