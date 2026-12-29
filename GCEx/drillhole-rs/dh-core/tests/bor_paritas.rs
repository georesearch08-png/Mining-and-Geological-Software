//! Data bor native = versi HTML. Kunci jawaban: `alat/rekam_bor.py`, data latihan rekaan.
use dh_core::bor::{Bor, Masukan};
use dh_core::periksa::periksa;
use dh_core::sayatan::{Bidang, Slab};
use dh_core::statistik::{Kelas, Statistik};
use dh_core::tabel::{PERAN, Tabel};
use serde_json::Value as J;

fn f(v: &J) -> f64 {
    v.as_f64().unwrap()
}
fn dekat(a: f64, b: f64, apa: &str) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{apa}: native {a}, HTML {b}");
}
fn uji(nama: &str, berkas: [&str; 4]) -> usize {
    let akar = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let j: J = serde_json::from_str(&std::fs::read_to_string(format!("{akar}data/bor_{nama}.json")).unwrap()).unwrap();
    let mut m = Masukan::default();
    for (k, n) in berkas.iter().enumerate() {
        let t = Tabel::baca(n, &std::fs::read(format!("{akar}../docs/tutorial-gcex/data/{n}")).unwrap()).unwrap();
        assert_eq!(t.peran(), Some(PERAN[k]), "{n}");
        m.tabel[k] = Some(t);
    }
    let b = Bor::susun(nama, &m).unwrap();
    for i in 0..2 {
        dekat(b.offset[i], f(&j["offset"][i]), "offset");
    }
    for i in 0..6 {
        dekat(b.batas[i], f(&j["batas"][i]), "batas");
    }
    assert_eq!(serde_json::json!(b.unsur), j["unsur"]);
    assert_eq!(serde_json::json!(b.atribut), j["atribut"]);
    for l in j["lubang"].as_array().unwrap() {
        let q = b.lubang.iter().find(|q| q.id == l[0].as_str().unwrap()).unwrap_or_else(|| panic!("{} tidak ada", l[0]));
        dekat(q.dasar, f(&l[1]), &q.id);
        for (k, d) in [0.0, q.dasar / 3.0, q.dasar].into_iter().enumerate() {
            let p = q.titik(d);
            (0..3).for_each(|s| dekat(p[s], f(&l[2][k][s]), &q.id));
        }
        assert_eq!(q.assay.len(), l[3].as_u64().unwrap() as usize, "{}", q.id);
    }
    let u = b.unsur_awal();
    assert_eq!(b.unsur[u], j["pilih"].as_str().unwrap());
    let c = b.pusat();
    for s in j["slab"].as_array().unwrap() {
        let slab = s["s"].as_array().map(|v| {
            let g = Bidang { dip: f(&v[0]), dip_az: f(&v[1]), pusat: c };
            (0..2).for_each(|i| dekat(g.rentang(&b.batas)[i], f(&s["rentang"][i]), "rentang"));
            Slab::baru(&g, f(&s["pos"]), 10.0)
        });
        let h = Statistik::hitung(&b, u, &Kelas::default(), slab.as_ref());
        assert_eq!(h.kosong, s["kosong"].as_u64().unwrap() as usize);
        for (k, q) in h.kelas.iter().enumerate() {
            let v = &s["kelas"][k];
            assert_eq!(q.n, v[0].as_u64().unwrap() as usize, "{nama} {} kelas {k}", s["s"]);
            dekat(q.panjang, f(&v[1]), "panjang");
            dekat(q.metal, f(&v[2]), "metal");
        }
    }
    let urut = |mut v: Vec<[String; 3]>| {
        v.sort();
        v
    };
    let html = j["periksa"].as_array().unwrap().iter().map(|t| [0, 1, 2].map(|i| t[i].as_str().unwrap().to_string())).collect();
    let native = periksa(&b).into_iter().map(|t| [t.tingkat.nama().to_string(), t.jenis, t.lubang]).collect::<Vec<_>>();
    let n = native.len();
    assert_eq!(urut(native), urut(html));
    n
}

#[test]
fn data_latihan() {
    uji("latihan", ["SIM_collar.csv", "SIM_survey.csv", "SIM_assay.csv", "SIM_geologi.csv"]);
}
#[test]
fn data_kecil() {
    uji("kecil", ["SIM_kecil_collar.csv", "SIM_kecil_survey.csv", "SIM_kecil_assay.csv", "SIM_kecil_geologi.csv"]);
}
#[test]
fn data_laterit() {
    uji("laterit", ["SIM_LAT_collar.csv", "SIM_LAT_survey.csv", "SIM_LAT_assay.csv", "SIM_LAT_geologi.csv"]);
}
#[test]
fn data_rusak_ditemukan_sama() {
    assert_eq!(uji("rusak", ["SIM_rusak_collar.csv", "SIM_kecil_survey.csv", "SIM_rusak_assay.csv", "SIM_kecil_geologi.csv"]), 15);
}
#[test]
fn jejak_sama_dengan_uji_emas() {
    let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../uji_emas/desurvey/");
    let baca = |n: &str| Tabel::baca(n, &std::fs::read(format!("{d}{n}")).unwrap()).unwrap();
    let b = Bor::susun("uji", &Masukan { tabel: [Some(baca("D_collar.csv")), Some(baca("D_survey.csv")), None, None] }).unwrap();
    let j: J = serde_json::from_str(&std::fs::read_to_string(format!("{d}jawaban_desurvey.json")).unwrap()).unwrap();
    for l in &b.lubang {
        let h = j[&l.id].as_object().unwrap().iter().find(|x| x.0.contains("tangen (")).unwrap().1;
        let p = l.titik(l.td);
        (0..3).for_each(|s| assert!((p[s] + [b.offset[0], b.offset[1], 0.0][s] - f(&h[s])).abs() < 1e-3, "{}", l.id));
    }
}
