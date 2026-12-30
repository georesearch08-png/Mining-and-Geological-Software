//! Laporan di batas permukaan (spesifikasi/03_BATAS_PERMUKAAN.md) lawan `uji_emas/permukaan/jawaban_permukaan.json`,
//! lewat berkas asli .mdl + .str/.dtm; padanan `uji_emas/permukaan/uji_permukaan_app.py --ketat`.
use bm_core::mdl::{OpsiMdl, baca_kepala, baca_mdl};
use bm_core::mesh;
use bm_core::model::Model;
use bm_core::permukaan::{self, Cakupan, Grid};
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

/// 4a-4d lawan `jawaban_p08.json` (`buat_p08.py`, dihitung tanpa kode GC-Ex); kasus dan angkanya sama dengan uji JavaScript dan Python.
#[test]
fn p08_sama_dengan_jawaban_emas() {
    let j: Value = serde_json::from_slice(&isi("jawaban_p08.json")).unwrap();
    let angka = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap_or(0.0)).collect() };
    let asal = angka(&j["asal"]);
    let mut salah = vec![];
    for k in j["kasus"].as_array().unwrap() {
        let (nama, n, l, w) = (k["nama"].as_str().unwrap(), k["model"].as_str().unwrap(), &k["lapor"], &k["harap"]);
        let mut u = isi(&format!("{n}.mdl"));
        let mut kep = baca_kepala(&mut Cursor::new(&u), "uji.mdl").unwrap();
        if k["header"] == false {
            u[kep.nm.1 + 2..kep.nm.1 + 14].fill(0);
            kep = baca_kepala(&mut Cursor::new(&u), "uji.mdl").unwrap();
        }
        let pit = k["pit"].is_array().then(|| Grid::dari(&permukaan::garis(Some(&k["pit"])), Cakupan::Crest).unwrap());
        let mut m = baca_mdl(&mut Cursor::new(&u), &kep, &OpsiMdl { z_min: k["lo"].as_f64(), pit: pit.as_ref(), ..Default::default() }, &mut |_, _, _| true).unwrap();
        if k["seluruh"] == false {
            m.mdl.as_object_mut().unwrap().remove("maxF");
        }
        let mut b = blok(&m);
        if k["isian"].is_array() {
            b.setel_sub_isian(std::array::from_fn(|i| k["isian"][i].as_f64()));
        }
        let mut s = sumber(vec![]);
        let mut o = Atur { z1: l["z1"].as_f64().map_or(String::new(), |z| z.to_string()), ..polos(&m) };
        if let Some(h) = l["bh"].as_f64() {
            (o.grup, o.tinggi) = (Kelompok::Bench, h);
        }
        if let Some(p) = l["poly"].as_array() {
            o.poligon = "uji".into();
            s.poligon = vec![r::Poligon { id: "uji".into(), label: "uji".into(), cincin: vec![p.iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect()] }];
        }
        let ganti = l["topo"].is_array().then(|| {
            let (t, a) = (angka(&l["topo"]), asal.clone());
            (Some(std::sync::Arc::new(move |x: f64, y: f64| Some(t[0] + t[1] * (x - a[0]) + t[2] * (y - a[1]))) as r::Fz), None)
        });
        let h = r::hitung(&m, &b, &o, &s, ganti.as_ref()).unwrap();
        let t = r::total(&h.baris[0]);
        let f = |x: &str| w[x].as_f64().unwrap();
        let dekat = |a: f64, b: f64, t: f64| (a - b).abs() <= t * b.abs().max(1.0);
        let mut ok = m.n as f64 == f("dimuat") && t.n as f64 == f("blok") && dekat(t.vol, f("volume"), 1e-9) && dekat(t.ton, f("ton"), 1e-9) && dekat(t.kadar(0), f("au"), 1e-7);
        if let Some(q) = w["bench"].as_object() {
            ok &= q.len() == h.baris[0].len() && q.iter().all(|(k, v)| h.baris[0].get(&Grup::Bench(k.parse().unwrap())).is_some_and(|i| dekat(i.vol, v.as_f64().unwrap(), 1e-9)));
        }
        let q = h.sub.unwrap();
        ok &= q.u.to_vec() == angka(&w["ukuran"]) && q.asal.kunci() == w["asal"] && h.csv("", "").1.contains(&q.teks());
        ok &= q.awas().is_some_and(|t| t.contains("tidak diketahui")) == (w["asal"] == "muat");
        println!("{nama}: harap {} m3, native {} m3, {} blok dimuat, {}", f("volume"), t.vol, m.n, q.teks());
        if !ok {
            salah.push(format!("{nama}: harap {w}, native {} blok dimuat, {} blok, {} m3, {} t, {}", m.n, t.n, t.vol, t.ton, q.teks()));
        }
    }
    assert!(salah.is_empty(), "{salah:#?}");
}

/// Audit 30 Des 2026: berkas nyata memuat deskripsi model sesudah nama, dan tingkat minimum ada di int32 ketiga (yang kedua = blok induk).
#[test]
fn kepala_berdeskripsi() {
    let b = isi("p08_tepi.mdl");
    let asli = baca_kepala(&mut Cursor::new(&b), "uji.mdl").unwrap();
    let q = asli.nm.1 + 1;
    for des in ["", "Model fiktif"] {
        let mut u = [&b[..q], des.as_bytes(), &[0]].concat();
        [1i32, 7, 10].iter().for_each(|v| u.extend(v.to_be_bytes()));
        u.extend(&b[q + 13..]);
        let k = baca_kepala(&mut Cursor::new(&u), "uji.mdl").unwrap();
        assert_eq!((k.root, k.atribut.len(), k.nama), (asli.root, asli.atribut.len(), asli.nama.clone()));
        assert_eq!(bm_core::subblok::tingkat_kepala(&k.mentah, k.nm.1), 10, "{des}");
    }
    let r = String::from_utf8_lossy(&b[..40]).find("Version 4.0\n").unwrap() + 12;
    let u = [&b[..r], b"Rotated\n", &b[r..]].concat();
    assert!(baca_kepala(&mut Cursor::new(&u), "uji.mdl").unwrap_err().contains("berotasi"));
}
