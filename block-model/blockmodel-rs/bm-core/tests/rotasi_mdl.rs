//! Berkas .mdl berotasi dan miring lawan `uji_emas/rotasi/jawaban_rotasi.json` (`tools/uji/mdl_rotasi.py`, tanpa kode GC-Ex).
use bm_core::mdl::{KepalaMdl, OpsiMdl, baca_kepala, baca_mdl};
use bm_core::model::Model;
use bm_core::pilih::{self, IndeksZ};
use bm_core::reporting::{self as r, Atur, Batas, Grup, Kelompok, Sumber};
use bm_core::ringkas;
use bm_core::sayatan::Slab;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

fn isi(n: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../uji_emas/rotasi").join(n)).unwrap()
}
fn buka(u: &[u8]) -> (KepalaMdl, Model) {
    let k = baca_kepala(&mut Cursor::new(u), "uji.mdl").unwrap();
    let m = baca_mdl(&mut Cursor::new(u), &k, &OpsiMdl::default(), &mut |_, _, _| true).unwrap();
    (k, m)
}
fn topo(v: &Value) -> r::Fz {
    let t: Vec<f64> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    Arc::new(move |x: f64, y: f64| Some(t[0] + t[1] * (x - 5000.0) + t[2] * (y - 8000.0)))
}
fn dekat(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

#[test]
fn sama_dengan_jawaban_emas() {
    let j: Value = serde_json::from_slice(&isi("jawaban_rotasi.json")).unwrap();
    for w in j.as_array().unwrap() {
        let nama = w["model"].as_str().unwrap();
        let u = isi(&format!("{nama}.mdl"));
        let (k, m) = buka(&u);
        let blok = w["blok"].as_array().unwrap();
        assert_eq!(m.n, blok.len());
        for (i, b) in blok.iter().enumerate() {
            let f = |k: usize| b[k].as_f64().unwrap_or(f64::NAN);
            assert!([m.x[i], m.y[i], m.z[i]].iter().enumerate().all(|(k, v)| (v - f(k)).abs() < 1e-6), "{nama} blok {i}");
            assert_eq!([m.sx[i], m.sy[i], m.sz[i]].map(f64::from), [f(3), f(4), f(5)]);
            assert!(if f(6).is_nan() { m.num["au"][i].is_nan() } else { (m.num["au"][i] as f64 - f(6)).abs() < 1e-6 });
            assert_eq!(m.kat["batuan"].teks(i), b[7].as_str());
        }
        assert_eq!(m.miring(), nama == "rotasi_miring");
        // rentang RL di kepala memuat semua blok, dan tidak lebih lebar dari kotak model
        let z = (0..m.n).fold([f64::MAX, f64::MIN], |a, i| [a[0].min(m.z[i] - m.jari(i, 2)), a[1].max(m.z[i] + m.jari(i, 2))]);
        assert!((0..2).all(|q| (z[q] - k.rl()[q]).abs() < 1e-3), "{z:?} {:?}", k.rl());
        // simpan proyek lalu buka lagi: rotasinya persis sama
        assert_eq!(Model::dari_json(&m.ke_json()).unwrap().rot, m.rot);

        let mut a = pilih::Atur::bawaan(&m);
        a.sg = 2.5;
        for l in w["lapor"].as_array().unwrap() {
            let (b, h) = (&l["batas"], &l["harap"]);
            let mut s = Sumber { topo: Default::default(), pit: Default::default(), ruj: Default::default(), off: [0.0; 2], poligon: vec![], memo: Default::default() };
            let mut o = Atur { kadar: "au".into(), atribut: vec!["au".into()], batas: Batas::Tidak, cutoff: "0".into(), grup: Kelompok::Bench, tinggi: 5.0, acuan: 0.0, ..Atur::bawaan(&m, &a, None, false) };
            o.z1 = b["z1"].as_f64().map_or(String::new(), |z| z.to_string());
            if let Some(p) = b["poly"].as_array() {
                o.poligon = "uji".into();
                s.poligon = vec![r::Poligon { id: "uji".into(), label: "uji".into(), cincin: vec![p.iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect()] }];
            }
            let ganti = b["topo"].is_array().then(|| (Some(topo(&b["topo"])), None));
            let g = r::hitung(&m, &a, &o, &s, ganti.as_ref()).unwrap();
            let t = r::total(&g.baris[0]);
            assert!(dekat(t.vol, h["volume"].as_f64().unwrap()) && (t.kadar(0) / h["au"].as_f64().unwrap() - 1.0).abs() < 1e-6, "{nama} {}: {} harap {}", l["nama"], t.vol, h["volume"]);
            let q = h["bench"].as_object().unwrap();
            assert_eq!(q.len(), g.baris[0].len(), "{nama} {}", l["nama"]);
            assert!(q.iter().all(|(k, v)| dekat(g.baris[0][&Grup::Bench(k.parse().unwrap())].vol, v.as_f64().unwrap())), "{nama} {}", l["nama"]);
            if ganti.is_some() {
                o.proporsi = true;
                assert!(r::hitung(&m, &a, &o, &s, ganti.as_ref()).err().unwrap().contains("berotasi"));
            }
        }
        // ringkasan per RL, dari model di memori dan dari seluruh berkas
        let o = ringkas::Atur { tinggi: 5.0, acuan: 0.0, cut: String::new(), cut_attr: String::new(), pit: false, topo: true, sembunyi_nol: false };
        let b = ringkas::Batas { pit: None, topo: Some(topo(&w["lapor"][2]["batas"]["topo"])), off: [0.0; 2] };
        let at = ["au".to_string()];
        let harap: BTreeMap<i64, f64> = w["ringkas"]["bench"].as_object().unwrap().iter().map(|(k, v)| (k.parse().unwrap(), v.as_f64().unwrap())).collect();
        for g in [ringkas::dari_model(&m, &a, &o, &at, &b).unwrap(), ringkas::dari_berkas(&mut Cursor::new(&u), &k, &m, &a, &o, &at, &b, &mut |_, _| true).unwrap()] {
            let q: BTreeMap<i64, f64> = g.baris.iter().map(|(_, bawah, b)| ((bawah / 5.0).round() as i64, b.vol)).collect();
            assert!(q.len() == harap.len() && q.iter().all(|(k, v)| dekat(*v, harap[k])), "{nama}: {q:?} harap {harap:?}");
        }
    }
}

/// Bidang datar melewati blok miring bila jaraknya kurang dari setengah tinggi kotak pembatasnya, bukan setengah tinggi bloknya.
#[test]
fn sayatan_memilih_blok_yang_terpotong() {
    let (_, mut m) = buka(&isi("rotasi_miring.mdl"));
    let mut u = pilih::Atur::bawaan(&m);
    u.attr = "batuan".into();
    u.siapkan(&m);
    let s = m.sumbu();
    // tinggi tiap blok dari kedelapan sudutnya
    let mut harap = vec![];
    for i in 0..m.n {
        let h = [m.sx[i], m.sy[i], m.sz[i]].map(|v| v as f64 / 2.0);
        let z = (0..8).map(|c| m.z[i] + (0..3).map(|k| if c >> k & 1 == 1 { h[k] } else { -h[k] } * s[k][2]).sum::<f64>());
        let (lo, hi) = z.fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        if lo < 330.0 && hi > 330.0 {
            harap.push(i as u32);
        }
    }
    let k = [Slab { n: [0.0, 0.0, 1.0], c: [0.0, 0.0, 330.0], lo: -0.001, hi: 0.001 }];
    assert_eq!(pilih::pilih(&m, &u, None, [0.0; 2], &k).idx, harap);
    assert!(harap.len() > 10 && harap.len() < m.n);
    // indeks Z model besar memberi pilihan yang sama
    let (n, ulang) = (m.n, 200_000 / m.n + 1);
    for v in [&mut m.x, &mut m.y, &mut m.z] {
        *v = v.repeat(ulang);
    }
    for v in [&mut m.sx, &mut m.sy, &mut m.sz] {
        *v = v.repeat(ulang);
    }
    m.n = n * ulang;
    let c = IndeksZ::baru(&m).unwrap().calon(329.999, 330.001);
    assert!(harap.iter().all(|i| c.binary_search(i).is_ok()));
    // flitch tidak berlaku untuk model miring
    assert_eq!(bm_core::flitch::tebal(&m, harap[0] as usize, [332.0, 328.0], true), 0.0);
}
