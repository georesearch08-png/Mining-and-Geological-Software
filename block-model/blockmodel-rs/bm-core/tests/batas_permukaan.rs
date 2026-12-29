//! Laporan di batas permukaan (spesifikasi/03_BATAS_PERMUKAAN.md) lawan `uji_emas/permukaan/jawaban_permukaan.json`,
//! lewat berkas asli .mdl + .str/.dtm; padanan `uji_emas/permukaan/uji_permukaan_app.py --ketat`.
use bm_core::mdl::{OpsiMdl, baca_kepala, baca_mdl};
use bm_core::mesh;
use bm_core::model::Model;
use bm_core::pilih;
use bm_core::reporting::{self as r, Atur, Batas, Grup, Kelompok, Sumber};
use bm_core::rujukan::{Muka, Rujukan};
use serde_json::Value;
use std::io::Cursor;

fn isi(n: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../uji_emas/permukaan").join(n)).unwrap()
}
fn model(u: &[u8]) -> Model {
    let h = baca_kepala(&mut Cursor::new(u), "uji.mdl").unwrap();
    baca_mdl(&mut Cursor::new(u), &h, &OpsiMdl::default(), &mut |_, _, _| true).unwrap()
}
fn blok(m: &Model) -> pilih::Atur {
    let mut u = pilih::Atur::bawaan(m);
    u.sg_kol = "sg".into();
    u
}
fn polos(m: &Model) -> Atur {
    Atur { kadar: "au".into(), atribut: vec!["au".into()], batas: Batas::Tidak, cutoff: "0".into(), grup: Kelompok::Tanpa, tinggi: 5.0, acuan: 0.0, ..Atur::bawaan(m, &blok(m), None, false) }
}
fn sumber(muka: Vec<mesh::Mesh>) -> Sumber {
    let mut ruj = Rujukan::default();
    ruj.muka = muka.into_iter().enumerate().map(|(i, m)| Muka::baru(m, true, i)).collect();
    Sumber { topo: Default::default(), pit: Default::default(), ruj: ruj.into(), off: [0.0; 2], poligon: vec![], memo: Default::default() }
}

#[test]
fn m1_sama_dengan_jawaban_emas() {
    let j: Value = serde_json::from_slice(&isi("jawaban_permukaan.json")).unwrap();
    let k = |s: &str| j.as_object().unwrap().iter().find(|x| x.0.starts_with(s)).unwrap().1.clone();
    let f = |n: &str| (n.to_string(), isi(n));
    let s = sumber(mesh::baca(&[f("uji_c_topo.str"), f("uji_c_topo.dtm"), f("uji_c_pit.str"), f("uji_c_pit.dtm")], true).unwrap().0);
    let (penuh, barat) = (model(&isi("uji_c.mdl")), model(&isi("uji_c_barat.mdl")));
    assert_eq!((penuh.n, barat.n), (8320, 128));
    let topo = vec![(0, false)];
    let pit = vec![(0, false), (1, true)];
    let mut salah = vec![];
    for (kasus, m, dtm, cut) in [("S1", &penuh, &topo, "0"), ("S2", &penuh, &pit, "0"), ("S3", &penuh, &pit, "1"), ("S4", &barat, &pit, "0")] {
        let h = r::hitung(m, &blok(m), &Atur { dtm: dtm.clone(), cutoff: cut.into(), ..polos(m) }, &s, None).unwrap();
        let (t, k) = (r::total(&h.baris[0]), k(kasus)["M1 pusat sub-blok minimum (aturan Surpac)"].clone());
        let a = |x: &str| k[x].as_f64().unwrap();
        // SG dan au disimpan 32 bit, jadi tonase dan kadar sama sampai 1e-7; volume harus persis
        let ok = t.n as f64 == a("blok") && (t.vol - a("volume")).abs() < 1e-3 && (t.ton / a("ton") - 1.0).abs() < 1e-7 && (t.kadar(0) / a("au") - 1.0).abs() < 1e-7;
        println!("{kasus}: harap {} m3 {} t, native {} m3 {} t", a("volume"), a("ton"), t.vol, t.ton);
        if !ok {
            salah.push(format!("{kasus}: harap {} m3 {} t {} blok, native {} m3 {} t {} blok", a("volume"), a("ton"), a("blok"), t.vol, t.ton, t.n));
        }
    }
    let h = r::hitung(&penuh, &blok(&penuh), &Atur { dtm: pit, grup: Kelompok::Bench, ..polos(&penuh) }, &s, None).unwrap();
    let k = k("S5");
    assert_eq!(h.baris[0].len(), k.as_object().unwrap().len(), "S5");
    for (n, v) in k.as_object().unwrap() {
        let b = n[3..].split('-').next().unwrap().parse::<i64>().unwrap() / 5;
        let i = &h.baris[0][&Grup::Bench(b)];
        if (i.vol - v[0].as_f64().unwrap()).abs() > 1e-2 || (i.ton - v[1].as_f64().unwrap()).abs() > 1e-2 {
            salah.push(format!("S5 {n}: harap {v}, native {} m3 {} t", i.vol, i.ton));
        }
    }
    assert!(salah.is_empty(), "{salah:#?}");
}
