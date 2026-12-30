//! Reporting BM native = versi HTML dan kunci jawaban batas permukaan. Rekaman: `alat/rekam_lapor.py`; semua data rekaan.
use dh_core::blok;
use dh_core::bor::{Bor, Masukan, data};
use dh_core::domain::{self, Gm, Kolom};
use dh_core::mdl::{OpsiMdl, baca_kepala, baca_mdl};
use dh_core::model::Model;
use dh_core::reporting::{self as lapor, Asal, Atur, Banding, Batas, Domain, Fz, Grup, Kelompok, Progres, SgKosong, Sumber};
use dh_core::rujukan::{self, Muka};
use dh_core::solid::{self, Solid, Topo};
use dh_core::spasial::{self, Peran};
use dh_core::subblok::SubMin;
use dh_core::tabel::Tabel;
use dh_core::mesh;
use serde_json::{Value as J, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const AKAR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
fn jalur(n: &str) -> PathBuf {
    PathBuf::from(AKAR).join(n)
}
fn berkas(n: &str) -> Vec<u8> {
    std::fs::read(jalur(n)).unwrap()
}
fn json_(n: &str) -> J {
    serde_json::from_slice(&berkas(n)).unwrap()
}
fn dekat(a: f64, b: f64, tol: f64, apa: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{apa}: native {a}, acuan {b}");
}
struct Uji {
    d: J,
    work: J,
    b: Bor,
    g: Gm,
    solid: HashMap<String, Arc<Solid>>,
    dom: Vec<String>,
    unsur: Vec<String>,
}
/// Data latihan kecil dengan topografi titik, solid tiga domain, dan satu wireframe.
fn siapkan(j: &J) -> Uji {
    let mut m = Masukan::default();
    for (k, n) in ["collar", "survey", "assay", "geologi"].iter().enumerate() {
        m.tabel[k] = Some(Tabel::baca(n, &berkas(&format!("docs/tutorial-gcex/data/SIM_kecil_{n}.csv"))).unwrap());
    }
    let (mut d, buang) = data("uji", &m).unwrap();
    let b = Bor::dari_data(&d, buang).unwrap();
    let t = String::from_utf8(berkas("docs/tutorial-gcex/data/SIM_topo_xyz.csv")).unwrap();
    let t: Vec<&str> = t.lines().enumerate().filter(|(i, l)| *i == 0 || l.split(',').take(2).all(|v| v.parse::<f64>().unwrap() % 20.0 == 0.0)).map(|x| x.1).collect();
    spasial::pasang(&mut d, Peran::Topo, spasial::baca(&[("topo.csv".into(), (t.join("\n") + "\n").into_bytes())]).unwrap(), 0);
    let mut g = Gm::baca(&J::Null);
    let k = Kolom::semua(&d);
    let k = &k[Kolom::bawaan(&k)];
    g.dari_kolom(&d, &b, k, &domain::kode(&d, &b, k), 0.0);
    let dom: Vec<String> = (0..3).map(|i| g.dom.iter().find(|d| j["dom"][i] == d.nama.as_str()).unwrap().id.clone()).collect();
    g.atur_induk(&dom[1], Some(dom[0].clone()));
    let topo = Topo::dari(&d, b.offset).unwrap();
    let solid = g.dom.iter().map(|d| (d.id.clone(), Arc::new(solid::bangun(&b, &g, d, Some(&topo)).unwrap()))).collect();
    let mut work = json!({});
    let n = "QV_Lensa2_Leapfrog.obj";
    let w = mesh::baca(&[(n.into(), berkas(&format!("docs/tutorial-gcex/data/{n}")))], false).unwrap().0.remove(0);
    rujukan::tambah(&mut work, &Muka::baru(w, false, 0));
    let unsur = j["un"].as_array().unwrap().iter().map(|u| u.as_str().unwrap().into()).collect();
    Uji { d, work, b, g, solid, dom, unsur }
}
impl Uji {
    fn sumber(&self) -> Sumber {
        Sumber::baru(Arc::new(self.d.clone()), &self.work, &self.b, &self.g, &self.solid)
    }
    fn asal(&self, k: &J) -> Asal {
        let a: Vec<&str> = k.as_str().unwrap().split(':').collect();
        if a[0] == "wf" {
            return Asal::Muka(a[1].parse().unwrap());
        }
        let p = if a[1] == "topo" { Peran::Topo } else { Peran::Pit };
        Asal::Versi(p, spasial::versi(&self.d, p)[a[2].parse::<usize>().unwrap()].id.clone())
    }
    fn atur(&self, m: &Model, r: &J) -> Atur {
        let p = &r["p"];
        let mut o = Atur::bawaan(m, &self.unsur, ["au_final", "au_est"], None, true);
        let t = |k: &str| p[k].as_str().unwrap_or("").to_string();
        o.atribut = r["atts"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().into()).collect();
        o.satuan = r["unit"].as_object().unwrap().iter().map(|(a, u)| (a.clone(), u.as_str().unwrap().into())).collect();
        for (k, v) in p.as_object().unwrap() {
            let s = v.as_str().unwrap_or("");
            match k.as_str() {
                "surf" => o.batas = match s { "none" => Batas::Tidak, "pit" => Batas::Pit, _ => Batas::Topo },
                "grp" => o.grup = match s { "none" => Kelompok::Tanpa, "dom" => Kelompok::Domain, "cat" => Kelompok::Kategori, _ => Kelompok::Bench },
                "bh" => o.tinggi = v.as_f64().unwrap(),
                "cuts" => o.cutoff = s.into(),
                "catAttr" => o.kat_attr = s.into(),
                "cat" => o.kat_mati = v.as_object().unwrap().keys().cloned().collect(),
                "dom" => {
                    let (a, b) = s.split_once(':').unwrap();
                    o.domain = match a { "gm" => Domain::Solid(self.dom[b.parse::<usize>().unwrap()].clone()), "wf" => Domain::Wireframe(b.parse().unwrap()), _ => Domain::Kategori(b.into()) };
                }
                "sx" => o.dtm = v.as_array().unwrap().iter().map(|q| (self.asal(&q["k"]), q["side"] == "above")).collect(),
                "sgMode" => o.sg_atribut = s == "a",
                "sgAttr" => o.sg_attr = s.into(),
                "sgKos" => o.sg_kos = SgKosong::Tetap,
                "sg" => o.sg = v.as_f64().unwrap(),
                "z0" => o.z0 = s.into(),
                "z1" => o.z1 = s.into(),
                "poly" => o.poligon = s.into(),
                "polyOut" => o.poli_luar = true,
                "fA" => (o.f_attr, o.f_nilai, o.f_op) = (s.into(), t("fV"), if p["fOp"] == "le" { Banding::Le } else { Banding::Eq }),
                "frac" => o.frac = s.into(),
                "sfrac" => o.proporsi = true,
                "sfN" => o.kolom = v.as_u64().unwrap() as usize,
                "atts" | "fOp" | "fV" | "subMin" | "jenis" | "atas" | "bawah" | "pits" | "ci" | "semua" => {}
                k => panic!("setelan {k}"),
            }
        }
        o
    }
    fn cocokkan(&self, m: &Model, l: &J) {
        let src = self.sumber();
        for r in l.as_array().unwrap() {
            let (p, apa) = (&r["p"], r["p"].to_string());
            let o = self.atur(m, r);
            let sub = dh_core::subblok::isian(p);
            let ci = p["ci"].as_u64().unwrap_or(0) as usize;
            let csv = match p["jenis"].as_str() {
                Some("metode") => lapor::metode(m, sub, &o, &src).unwrap().csv("-").1,
                Some(q) => {
                    let g = if q == "pit" { Progres::Pit { topo: Some(self.asal(&p["atas"])), pit: p["pits"].as_array().unwrap().iter().map(|k| self.asal(k)).collect() } } else { Progres::Topo { atas: Some(self.asal(&p["atas"])), bawah: Some(self.asal(&p["bawah"])), semua: true } };
                    lapor::progres(m, sub, &o, &src, &g).unwrap().csv(ci, "-", "").1
                }
                None => {
                    let h = lapor::hitung(m, sub, &o, &src, None).unwrap();
                    let n = |k: &str| r[k].as_u64().unwrap() as usize;
                    assert_eq!((h.n[0], h.n_induk, h.sebagian), (n("nb"), n("nPar"), n("nSf")), "{apa}");
                    for (i, (k, _)) in lapor::ALASAN.iter().enumerate() {
                        assert_eq!(h.keluar[i] as u64, if *k == "fr" { r["fr"].as_u64() } else { r["out"][*k].as_u64() }.unwrap(), "{apa}: dikeluarkan {k}");
                    }
                    match &h.sub {
                        Some(s) => assert_eq!(s.ke_json(), r["sub"], "{apa}"),
                        None => assert!(r["sub"].is_null(), "{apa}"),
                    }
                    for (q, b) in r["jum"].as_array().unwrap().iter().zip(&h.baris) {
                        let t = lapor::total(b);
                        assert_eq!(t.n as u64, q[1].as_u64().unwrap(), "{apa}");
                        dekat(t.vol, q[2].as_f64().unwrap(), 1e-9, &apa);
                        dekat(t.ton, q[3].as_f64().unwrap(), 1e-7, &apa);
                        t.s.iter().enumerate().filter(|_| t.n > 0).for_each(|(i, s)| (0..2).for_each(|k| dekat(s[k], q[4 + i][k].as_f64().unwrap_or(0.0), 1e-7, &apa)));
                    }
                    h.csv("-", "").1
                }
            };
            // sengaja berbeda: "[DTM]" hanya untuk permukaan bersegitiga, pembobotan proporsi dan jenis permukaan disebut
            let rapi = |t: &str| t.replace("di atas Wireframe ", "di atas ").replace("topo [DTM] (sisa)", "topo (sisa)").replace(" · ditimbang proporsi sb_frac", "");
            let html: Vec<String> = r["csv"].as_array().unwrap().iter().map(|l| rapi(l.as_str().unwrap())).collect();
            let kami: Vec<String> = csv.split("\r\n").map(rapi).collect();
            // atribut .mdl 32 bit di native, 64 bit di HTML: angka terakhir boleh berbeda
            for (a, b) in kami.iter().zip(&html).filter(|x| x.0 != x.1) {
                let k = [a, b].map(|t| t.split(',').collect::<Vec<_>>());
                assert_eq!(k[0].len(), k[1].len(), "{apa}: {a} | {b}");
                for (x, y) in k[0].iter().zip(&k[1]).filter(|x| x.0 != x.1) {
                    let v = [x, y].map(|t| t.parse::<f64>().unwrap_or_else(|_| panic!("{apa}: {a} | {b}")));
                    let angka_akhir = 1.01 * 10f64.powi(-(y.split('.').nth(1).map_or(0, str::len) as i32));
                    assert!((v[0] - v[1]).abs() <= (1e-7 * v[1].abs()).max(angka_akhir), "{apa}: {a} | {b}");
                }
            }
            assert_eq!(kami.len(), html.len(), "{apa}");
        }
    }
}
fn mdl(n: &str, o: &OpsiMdl) -> Model {
    let mut f = std::fs::File::open(jalur(&format!("uji_emas/permukaan/{n}.mdl"))).unwrap();
    let k = baca_kepala(&mut f, n).unwrap();
    baca_mdl(&mut f, &k, o, &mut |_, _, _| true).unwrap()
}
fn dtm(d: &mut J, p: Peran, n: &str) {
    let f = [".str", ".dtm"].map(|e| (format!("{n}{e}"), berkas(&format!("uji_emas/permukaan/{n}{e}"))));
    spasial::pasang(d, p, spasial::baca(&f).unwrap(), 1);
}

#[test]
fn laporan_sama_dengan_html() {
    let j = json_("drillhole-rs/data/lapor.json");
    let mut u = siapkan(&j);
    let m = blok::baca(&jalur("drillhole-rs/data/lapor_bm.csv")).unwrap();
    let (o, h) = (Atur::bawaan(&m, &u.unsur, ["au_final", "au_est"], None, true), &j["b"][0]["bawaan"]);
    assert_eq!(json!([o.kadar, o.atribut, o.sg, o.tinggi, o.cutoff, o.kolom]), json!([h["gr"], h["atts"], h["sg"], 5.0, h["cuts"], h["sfN"]]));
    assert_eq!(json!(o.satuan), h["unit"]);
    u.cocokkan(&m, &j["b"]);
    dtm(&mut u.d, Peran::Topo, "uji_c_topo");
    dtm(&mut u.d, Peran::Pit, "uji_c_pit");
    u.work["md"]["str"] = j["md"].clone();
    u.cocokkan(&mdl("uji_c", &OpsiMdl::default()), &j["a"]);
}

/// Kunci yang dihitung tanpa kode GC-Ex (`uji_emas/permukaan`), juga kasus yang masih berbeda di HTML 0.24.134.
#[test]
fn batas_permukaan_sama_dengan_jawaban() {
    let j = json_("drillhole-rs/data/lapor.json");
    let mut u = siapkan(&j);
    dtm(&mut u.d, Peran::Topo, "uji_c_topo");
    dtm(&mut u.d, Peran::Pit, "uji_c_pit");
    let src = u.sumber();
    let g = json_("uji_emas/permukaan/jawaban_permukaan.json");
    let g: Vec<&J> = g.as_object().unwrap().values().collect();
    let jalan = |m: &Model, batas, cut: &str, kolom: usize| {
        let o = Atur { sg_atribut: true, sg_attr: "sg".into(), batas, cutoff: cut.into(), proporsi: kolom > 0, kolom, ..Atur::bawaan(m, &u.unsur, ["", ""], None, true) };
        lapor::hitung(m, [None; 3], &o, &src, None).unwrap().baris.remove(0)
    };
    let sama = |t: &lapor::Isi, h: &J, tol: f64| {
        dekat(t.vol, h["volume"].as_f64().unwrap(), tol, "volume");
        dekat(t.ton, h["ton"].as_f64().unwrap(), tol.max(1e-7), "tonase");
        dekat(t.kadar(0), h["au"].as_f64().unwrap(), tol.max(1e-7), "kadar");
    };
    let (m1, m4) = ("M1 pusat sub-blok minimum (aturan Surpac)", "M4 volume sebenarnya (eksak)");
    let m = mdl("uji_c", &OpsiMdl::default());
    for (i, b, c) in [(0, Batas::Topo, "0"), (1, Batas::Pit, "0"), (2, Batas::Pit, "1")] {
        let t = lapor::total(&jalan(&m, b, c, 0));
        sama(&t, &g[i][m1], 1e-9);
        assert_eq!(t.n as u64, g[i][m1]["blok"].as_u64().unwrap());
    }
    // S5: S2 per bench 5 m, volume dan ton
    let b = Atur { sg_atribut: true, sg_attr: "sg".into(), batas: Batas::Pit, cutoff: "0".into(), grup: Kelompok::Bench, tinggi: 5.0, ..Atur::bawaan(&m, &u.unsur, ["", ""], None, true) };
    let (b, s5) = (lapor::hitung(&m, [None; 3], &b, &src, None).unwrap().baris.remove(0), g[4].as_object().unwrap());
    assert_eq!(b.len(), s5.len());
    for (k, v) in s5 {
        let t = &b[&Grup::Bench(k[3..].split('-').next().unwrap().parse::<i64>().unwrap() / 5)];
        dekat(t.vol, v[0].as_f64().unwrap(), 1e-9, k);
        dekat(t.ton, v[1].as_f64().unwrap(), 1e-7, k);
    }
    sama(&lapor::total(&jalan(&mdl("uji_c_barat", &OpsiMdl::default()), Batas::Pit, "0", 0)), &g[3][m1], 1e-9);
    [4, 8].iter().for_each(|&n| sama(&lapor::total(&jalan(&m, Batas::Pit, "0", n)), &g[1][m4], 0.01));
}

#[test]
fn sub_blok_p08() {
    let j = json_("uji_emas/permukaan/jawaban_p08.json");
    let u = siapkan(&json_("drillhole-rs/data/lapor.json"));
    let a = [0, 1].map(|i| j["asal"][i].as_f64().unwrap());
    for k in j["kasus"].as_array().unwrap() {
        let (l, h, nama) = (&k["lapor"], &k["harap"], k["nama"].as_str().unwrap());
        let mut m = mdl(k["model"].as_str().unwrap(), &OpsiMdl { z_min: k["lo"].as_f64(), ..Default::default() });
        if k["pit"].is_null() {
            assert_eq!(m.n as u64, h["dimuat"].as_u64().unwrap(), "{nama}");
        }
        if k["header"] == false {
            m.mdl["hraw"] = J::Null;
        }
        if k["seluruh"] == false {
            m.mdl["maxF"] = J::Null;
        }
        let mut w = u.work.clone();
        w["map"]["F"] = json!([{"id": "uji", "name": "uji", "closed": true, "pts": l["poly"]}]);
        let src = Sumber::baru(Arc::new(u.d.clone()), &w, &u.b, &u.g, &u.solid);
        let off = u.b.offset;
        let topo = l["topo"].as_array().map(|t| {
            let t: Vec<f64> = t.iter().map(|v| v.as_f64().unwrap()).collect();
            Arc::new(move |x: f64, y: f64| Some(t[0] + t[1] * (x + off[0] - a[0]) + t[2] * (y + off[1] - a[1]))) as Fz
        });
        let mut o = Atur { batas: Batas::Tidak, cutoff: "0".into(), sg: j["sg"].as_f64().unwrap(), grup: if l["bh"].is_null() { Kelompok::Tanpa } else { Kelompok::Bench }, tinggi: l["bh"].as_f64().unwrap_or(5.0), ..Atur::bawaan(&m, &u.unsur, ["", ""], None, false) };
        o.z1 = l["z1"].as_f64().map_or(String::new(), |v| v.to_string());
        o.poligon = if l["poly"].is_array() { "uji".into() } else { String::new() };
        let i = [0, 1, 2].map(|i| k["isian"][i].as_f64());
        let r = lapor::hitung(&m, i, &o, &src, Some(&(topo, None))).unwrap();
        let t = lapor::total(&r.baris[0]);
        assert_eq!(t.n as u64, h["blok"].as_u64().unwrap(), "{nama}");
        dekat(t.vol, h["volume"].as_f64().unwrap(), 1e-9, nama);
        dekat(t.ton, h["ton"].as_f64().unwrap(), 1e-9, nama);
        dekat(t.kadar(0), h["au"].as_f64().unwrap(), 1e-7, nama);
        let s: SubMin = r.sub.unwrap();
        assert_eq!((json!(s.u), s.asal.kunci()), (h["ukuran"].clone(), h["asal"].as_str().unwrap()), "{nama}");
        assert_eq!(s.awas().is_some_and(|a| a.contains("tidak diketahui")), h["asal"] == "muat", "{nama}");
        for (b, v) in h["bench"].as_object().into_iter().flatten() {
            dekat(r.baris[0][&Grup::Bench(b.parse().unwrap())].vol, v.as_f64().unwrap(), 1e-9, nama);
        }
    }
}

/// Audit 30 Des 2026: berkas nyata memuat deskripsi model sesudah nama, dan tingkat minimum ada di int32 ketiga (yang kedua = blok induk).
#[test]
fn kepala_berdeskripsi() {
    let b = std::fs::read(jalur("uji_emas/permukaan/p08_tepi.mdl")).unwrap();
    let asli = baca_kepala(&mut std::io::Cursor::new(&b), "uji.mdl").unwrap();
    let q = asli.nm.1 + 1;
    for des in ["", "Model fiktif"] {
        let mut u = [&b[..q], des.as_bytes(), &[0]].concat();
        [1i32, 7, 10].iter().for_each(|v| u.extend(v.to_be_bytes()));
        u.extend(&b[q + 13..]);
        let k = baca_kepala(&mut std::io::Cursor::new(&u), "uji.mdl").unwrap();
        assert_eq!((k.root, k.atribut.len(), k.nama), (asli.root, asli.atribut.len(), asli.nama.clone()));
        assert_eq!(dh_core::subblok::tingkat_kepala(&k.mentah, k.nm.1), 10, "{des}");
    }
    let r = String::from_utf8_lossy(&b[..40]).find("Version 4.0\n").unwrap() + 12;
    let u = [&b[..r], b"Rotated\n", &b[r..]].concat();
    assert!(baca_kepala(&mut std::io::Cursor::new(&u), "uji.mdl").unwrap_err().contains("berotasi"));
}

/// Berkas .mdl berotasi dan miring lawan `uji_emas/rotasi/jawaban_rotasi.json` (`tools/uji/mdl_rotasi.py`, tanpa kode GC-Ex).
#[test]
fn berkas_berotasi() {
    let u = siapkan(&json_("drillhole-rs/data/lapor.json"));
    let j = json_("uji_emas/rotasi/jawaban_rotasi.json");
    for w in j.as_array().unwrap() {
        let nama = w["model"].as_str().unwrap();
        let mut f = std::io::Cursor::new(berkas(&format!("uji_emas/rotasi/{nama}.mdl")));
        let k = baca_kepala(&mut f, nama).unwrap();
        let m = baca_mdl(&mut f, &k, &OpsiMdl::default(), &mut |_, _, _| true).unwrap();
        let b = w["blok"].as_array().unwrap();
        assert_eq!((m.n, k.rot, m.rot.as_ref().unwrap().miring()), (b.len(), 0, nama == "rotasi_miring"));
        for (i, b) in b.iter().enumerate() {
            let h = |k: usize| b[k].as_f64().unwrap_or(f64::NAN);
            (0..3).for_each(|k| assert!(([m.x[i], m.y[i], m.z[i]][k] - h(k)).abs() < 1e-6, "{nama} blok {i}"));
            assert_eq!([m.sx[i], m.sy[i], m.sz[i]].map(f64::from), [h(3), h(4), h(5)]);
            assert!(if h(6).is_nan() { m.num["au"][i].is_nan() } else { (m.num["au"][i] as f64 - h(6)).abs() < 1e-6 });
            assert_eq!(m.kat["batuan"].teks(i), b[7].as_str());
        }
        // rentang RL di kepala = tinggi semua sudut blok
        let z = (0..m.n).flat_map(|i| blok::sudut(&m, i, [0.0; 2])).fold([f64::MAX, f64::MIN], |a, p| [a[0].min(p[2]), a[1].max(p[2])]);
        assert!((0..2).all(|q| (z[q] - k.rl()[q]).abs() < 1e-3), "{z:?} {:?}", k.rl());
        assert_eq!(Model::dari_json(&m.ke_json()).unwrap().rot, m.rot);
        // luas penampang tiap 1 m × 1 m = volume; sisi yang menempel tidak digambar
        let vol: f64 = (0..m.n).map(|i| m.volume(i)).sum();
        for (dip, dip_az) in [(0.0, 0.0), (90.0, 90.0), (60.0, 35.0)] {
            let r = dh_core::sayatan::Bidang { dip, dip_az, pusat: [0.0; 3] }.rangka();
            let mut v = 0.0;
            for i in 0..m.n {
                let s = blok::sudut(&m, i, [5185.0, 8066.0]);
                let t = s.map(|p| r.sepanjang(r.n, p)).into_iter().fold([f64::MAX, f64::MIN], |a, t| [a[0].min(t), a[1].max(t)]);
                for p in t[0].floor() as i64..=t[1].ceil() as i64 {
                    let p = p as f64 + 0.5;
                    let g = if blok::di_slab(&m, i, [5185.0, 8066.0], &r, p, 0.0) { blok::irisan(&r, p, &s) } else { vec![] };
                    for q in 1..g.len().saturating_sub(1) {
                        let (a, b) = ([0, 1, 2].map(|k| g[q][k] - g[0][k]), [0, 1, 2].map(|k| g[q + 1][k] - g[0][k]));
                        let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                        v += dh_core::sayatan::kali(n, n).sqrt() / 2.0;
                    }
                }
            }
            dekat(v, vol, 2e-3, nama);
        }
        let semua: Vec<usize> = (0..m.n).collect();
        assert!(blok::sisi_luar(&m, &semua).len() < 6 * m.n * 3 / 4);
        for l in w["lapor"].as_array().unwrap() {
            let (b, h, apa) = (&l["batas"], &l["harap"], format!("{nama} {}", l["nama"]));
            let mut kerja = u.work.clone();
            kerja["map"]["F"] = json!([{"id": "uji", "name": "uji", "closed": true, "pts": b["poly"]}]);
            let src = Sumber::baru(Arc::new(u.d.clone()), &kerja, &u.b, &u.g, &u.solid);
            let off = u.b.offset;
            let topo = b["topo"].as_array().map(|t| {
                let t: Vec<f64> = t.iter().map(|v| v.as_f64().unwrap()).collect();
                Arc::new(move |x: f64, y: f64| Some(t[0] + t[1] * (x + off[0] - 5000.0) + t[2] * (y + off[1] - 8000.0))) as Fz
            });
            let mut o = Atur { kadar: "au".into(), batas: Batas::Tidak, cutoff: "0".into(), grup: Kelompok::Bench, tinggi: 5.0, ..Atur::bawaan(&m, &u.unsur, ["", ""], None, false) };
            o.z1 = b["z1"].as_f64().map_or(String::new(), |v| v.to_string());
            o.poligon = if b["poly"].is_array() { "uji".into() } else { String::new() };
            let ganti = (topo, None);
            let r = lapor::hitung(&m, [None; 3], &o, &src, Some(&ganti)).unwrap();
            let t = lapor::total(&r.baris[0]);
            dekat(t.vol, h["volume"].as_f64().unwrap(), 1e-9, &apa);
            dekat(t.kadar(0), h["au"].as_f64().unwrap(), 1e-6, &apa);
            let q = h["bench"].as_object().unwrap();
            assert_eq!(q.len(), r.baris[0].len(), "{apa}");
            q.iter().for_each(|(b, v)| dekat(r.baris[0][&Grup::Bench(b.parse().unwrap())].vol, v.as_f64().unwrap(), 1e-9, &apa));
            if ganti.0.is_some() {
                o.proporsi = true;
                assert!(lapor::hitung(&m, [None; 3], &o, &src, Some(&ganti)).err().unwrap().contains("berotasi"));
            }
        }
        // yang belum didukung ditolak, bukan memberi angka yang salah
        assert!(dh_core::mdl_tulis::tulis(&m, m.n, "20261230").err().unwrap().contains("berotasi"));
        let e = dh_core::estimasi::jalankan(&dh_core::estimasi::Bahan { b: &u.b, gm: &u.g, solid: &u.solid }, &m, None, &[], &Default::default(), &Default::default());
        assert!(e.err().unwrap().contains("berotasi"));
    }
}
