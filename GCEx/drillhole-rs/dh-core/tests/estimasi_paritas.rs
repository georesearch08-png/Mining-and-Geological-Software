//! Geostatistik dan Model Estimation native = versi HTML. Kunci jawaban: `alat/rekam_estimasi.py`, data latihan kecil rekaan.
use dh_core::bor::{Bor, Masukan, data};
use dh_core::domain::{self, Gm, Kolom};
use dh_core::estimasi::{self, Aoi, Bahan, Baris, Opsi, Salin, Toko};
use dh_core::geostat::{self, Analisis, Atur, Lag, Saring, Stat, Trans};
use dh_core::krige::{self, AturKna, AturUji, Maju, Pass};
use dh_core::sayatan::{Bidang, Slab};
use dh_core::solid::{self, Solid, Topo};
use dh_core::spasial::{self, Peran};
use dh_core::tabel::Tabel;
use serde_json::{Value as J, json};
use std::collections::HashMap;
use std::sync::Arc;

fn f(v: &J) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn dekat(a: f64, b: f64, tol: f64, apa: &str) {
    assert!((a.is_nan() && b.is_nan()) || (a - b).abs() <= tol * b.abs().max(1.0), "{apa}: native {a}, HTML {b}");
}
fn berkas(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../docs/tutorial-gcex/data/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
struct Uji {
    b: Bor,
    t: Topo,
    g: Gm,
    /// Lensa1, Splay (cabang Lensa1), Lensa2
    dom: [String; 3],
    j: J,
}
fn siapkan() -> Uji {
    let mut m = Masukan::default();
    for (k, n) in ["collar", "survey", "assay", "geologi"].iter().enumerate() {
        m.tabel[k] = Some(Tabel::baca(n, &berkas(&format!("SIM_kecil_{n}.csv"))).unwrap());
    }
    let (mut d, buang) = data("uji", &m).unwrap();
    let b = Bor::dari_data(&d, buang).unwrap();
    let t = String::from_utf8(berkas("SIM_topo_xyz.csv")).unwrap();
    let t: Vec<&str> = t.lines().enumerate().filter(|(i, l)| *i == 0 || l.split(',').take(2).all(|v| v.parse::<f64>().unwrap() % 20.0 == 0.0)).map(|x| x.1).collect();
    spasial::pasang(&mut d, Peran::Topo, spasial::baca(&[("topo.csv".into(), (t.join("\n") + "\n").into_bytes())]).unwrap(), 0);
    let j: J = serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/estimasi_kecil.json")).unwrap()).unwrap();
    let mut g = Gm::baca(&J::Null);
    let k = Kolom::semua(&d);
    let k = &k[Kolom::bawaan(&k)];
    g.dari_kolom(&d, &b, k, &domain::kode(&d, &b, k), 0.0);
    let dom = [0, 1, 2].map(|i| g.dom.iter().find(|d| j["dom"][i] == d.nama.as_str()).unwrap().id.clone());
    g.atur_induk(&dom[1], Some(dom[0].clone()));
    Uji { t: Topo::dari(&d, b.offset).unwrap(), b, g, dom, j }
}
impl Uji {
    fn saring(&self, nama: &J) -> Saring<'_> {
        Saring { gm: &self.g, dom: nama.as_str().map(|n| self.g.dom.iter().find(|d| d.nama == n).unwrap().id.as_str()) }
    }
    fn iris(&self, dip: f64, dip_az: f64) -> Bidang {
        Bidang { dip, dip_az, pusat: self.b.pusat() }
    }
    fn analisis(&self, j: &J, o: &Atur) -> Analisis {
        let i = &j["iris"];
        // penggeser posisi di HTML membulatkan ke 0,5 m
        let pos = if f(&i[0]) == 0.0 { 243.5 } else { f(&i[2]) };
        geostat::analisis(&self.b, self.saring(&j["dom"]), &self.iris(f(&i[0]), f(&i[1])), pos, f(&i[3]), o)
    }
}
fn atur(b: &Bor, p: &J) -> Atur {
    let n = |k: &str| p[k].as_f64().or_else(|| p[k].as_str().and_then(|s| s.parse().ok()));
    let u = Atur::default();
    Atur {
        unsur: b.unsur_awal(), komposit: n("gComp"), topcut: n("gTop"), lag: n("gLag"), nl: n("gNL").map(|v| v as usize), tol_sudut: n("gAT").unwrap_or(u.tol_sudut), min_pasang: n("gMinP").unwrap_or(u.min_pasang),
        struktur: n("gNS").unwrap_or(0.0) as u8, minor: n("mMin"), trans: Trans::SEMUA.into_iter().find(|t| p["gTr"] == t.kode()).unwrap_or(Trans::Raw), ..u
    }
}
fn sama_stat(s: &Stat, j: &J) {
    let k = ["min", "p10", "q1", "med", "q3", "p90", "p95", "p975", "p99", "max"];
    k.iter().zip(s.kuantil).for_each(|(k, v)| dekat(v, f(&j[k]), 1e-9, k));
    for (v, k) in [(s.n as f64, "n"), (s.panjang, "len"), (s.mean, "mean"), (s.mean_panjang, "wmean"), (s.varian, "vari"), (s.sd, "sd"), (s.cv, "cv"), (s.skew, "skew"), (s.kurt, "kurt"), (s.mean_geo, "gmean"), (s.mean_ln, "lmean"), (s.var_ln, "lvar"), (s.mean_logn, "lnMean")] {
        dekat(v, f(&j[k]), 1e-9, k);
    }
}
fn sama_lag(l: &[Lag], j: &J, apa: &str) {
    let j = j.as_array().unwrap();
    assert_eq!(l.len(), j.len(), "{apa}");
    for (l, j) in l.iter().zip(j) {
        assert_eq!(l.n, f(&j["n"]), "{apa}: pasangan pada {}", l.h);
        dekat(l.h, f(&j["h"]), 1e-9, apa);
        dekat(l.g, f(&j["g"]), 1e-9, apa);
    }
}
fn sama_elips(m: &krige::Elips, j: &J) {
    for (v, k) in m.v.iter().zip(["vM", "vS", "vN"]) {
        (0..3).for_each(|i| dekat(v[i], f(&j[k][i]), 1e-12, k));
    }
    dekat(m.c0, f(&j["c0"]), 1e-9, "nugget");
    for (l, k) in [(&m.cs, "cs"), (&m.a, "A"), (&m.b, "B"), (&m.c, "Cn")] {
        assert_eq!(l.len(), j[k].as_array().unwrap().len(), "{k}");
        l.iter().enumerate().for_each(|(i, v)| dekat(*v, f(&j[k][i]), 1e-9, k));
    }
}
fn sama_analisis(u: &Uji, a: &Analisis, h: &J, dom: bool) {
    let i = a.isi.as_ref().unwrap();
    assert_eq!(json!([a.label, a.l, a.c.len(), a.nh]), json!([h["label"].as_str().unwrap().split(" | Domain").next(), f(&h["L"]), h["n"], h["nh"]]));
    for q in h["C"].as_array().unwrap() {
        let c = &a.c[q[0].as_u64().unwrap() as usize];
        assert_eq!(u.b.lubang[c.lubang].id, q[1].as_str().unwrap());
        for (v, k) in [(c.dari, 2), (c.ke, 3), (c.panjang, 4), (c.v, 5), (c.p[0], 6), (c.p[1], 7), (c.p[2], 8), (c.s, 9), (c.w, 10)] {
            dekat(v, f(&q[k]), 1e-9, "komposit");
        }
    }
    sama_stat(&i.st, &h["st"]);
    assert_eq!(i.stc.is_some(), h["stc"].is_object());
    if let Some(s) = &i.stc {
        sama_stat(s, &h["stc"]);
    }
    for (v, k) in [(i.spasi, "spasi"), (i.sel, "sel"), (i.dec, "dec"), (i.bentang, "ext"), (i.sill, "sill"), (i.nugget_bor.unwrap_or(f64::NAN), "nugDH")] {
        dekat(v, f(&h[k]), 1e-9, k);
    }
    let p = &h["P"];
    for (v, k) in [(i.p.lag, "lag"), (i.p.nl as f64, "nl"), (i.p.tol_sudut, "at"), (i.p.lebar, "bw"), (i.p.lag_bor, "dlag"), (i.p.nl_bor as f64, "dnl"), (i.p.min_pasang, "minP")] {
        dekat(v, f(&p[k]), 1e-12, k);
    }
    for (n, j) in [0, 7, 18, 29].into_iter().enumerate() {
        sama_lag(&i.e.d[j], &h["D"][n], &format!("arah {}", j * 5));
    }
    sama_lag(&i.e.omni, &h["O"], "omni");
    sama_lag(&i.e.bor, &h["DH"], "searah lubang");
    i.kipas.iter().zip(h["fan"].as_array().unwrap()).for_each(|(a, b)| dekat(a.unwrap_or(f64::NAN), f(b), 1e-9, "range per arah"));
    let (m, j) = (&i.m, &h["M"]);
    dekat(m.pitch, f(&j["pitch"]), 0.0, "pitch");
    dekat(m.c0, f(&j["c0"]), 1e-9, "nugget");
    for (l, k) in [(&m.c, "c"), (&m.a, "a"), (&m.b, "b"), (&m.d, "d")] {
        (0..2).for_each(|i| dekat(l[i], f(&j[k][i]), 1e-9, k));
    }
    let (s, j) = (geostat::sumbu(&a.r, m.pitch), &h["ax"]);
    assert_eq!(json!([s.major, s.semi, s.minor, [s.putar, 0.0]]), json!([[f(&j["maj"][0]), f(&j["maj"][1])], [f(&j["semi"][0]), f(&j["semi"][1])], [f(&j["min"][0]), f(&j["min"][1])], [f(&j["rot"]), 0.0]]));
    let t = h["teks"].as_str().unwrap();
    let t = if dom { t.lines().map(|l| if l.starts_with("Sayatan ") { let (a, b) = l.split_once(" | Domain").map_or((l, ""), |x| x); format!("{a}{}", b.find(" | slab").map_or("", |i| &b[i..])) } else { l.into() }).collect::<Vec<_>>().join("\n") } else { t.into() };
    assert_eq!(a.teks(), t);
    match (geostat::usul_topcut(a), h["top"].is_object()) {
        (Some(t), true) => [(t.tc, "tc"), (t.q, "q"), (t.hilang, "loss")].iter().for_each(|(v, k)| dekat(*v, f(&h["top"][k]), 1e-9, k)),
        (t, ada) => assert_eq!(t.is_some(), ada),
    }
    let c = geostat::cocok(&i.e, &i.p, i.sill).unwrap();
    dekat(c.skor, f(&h["fit"]["score"]), 1e-9, "skor");
    let l = geostat::panduan(a, &Default::default(), true);
    for (l, j) in l.iter().zip(h["lv"].as_array().unwrap()) {
        assert_eq!(json!([l.lv, l.judul]), *j);
    }
    sama_elips(&a.elips().unwrap(), &h["pasang"]);
}

#[test]
fn analisis_sayatan() {
    let u = siapkan();
    for g in u.j["gs"].as_array().unwrap() {
        sama_analisis(&u, &u.analisis(g, &atur(&u.b, &g["p"])), &g["h"], true);
    }
}
/// Analisis domain Lensa1 setelah pengaturan terbaik diterapkan, dipakai semua uji berikutnya.
fn lensa1(u: &Uji) -> Analisis {
    let g = &u.j["gs"][3];
    let o = atur(&u.b, &g["p"]);
    let (o, _) = geostat::cari_terbaik(&u.analisis(g, &o), &o).unwrap();
    u.analisis(g, &o)
}
#[test]
fn pengaturan_terbaik_dan_csv() {
    let u = siapkan();
    let a = lensa1(&u);
    let j = &u.j["auto"];
    let p = &a.isi.as_ref().unwrap().p;
    assert_eq!(json!([p.lag, p.nl, p.tol_sudut, p.min_pasang, p.trans.kode(), a.tc]), json!([f(&j["lag"]), j["nl"], f(&j["at"]), f(&j["minP"]), j["tr"], j["tc"].as_str().unwrap().parse::<f64>().unwrap()]));
    sama_analisis(&u, &a, &j["h"], true);
    let g = &u.j["gs"][3];
    let a = u.analisis(g, &atur(&u.b, &g["p"]));
    let awal = |t: String| json!(t.lines().take(4).collect::<Vec<_>>());
    assert_eq!(json!([awal(a.csv_komposit(&u.b)), awal(a.csv_variogram())]), u.j["csv"]);
}
fn pass(l: [(f64, usize, usize, usize); 3]) -> Vec<Pass> {
    l.map(|(faktor, min, maks, mph)| Pass { faktor, min, maks, mph }).to_vec()
}
#[test]
fn uji_estimasi_dan_kna() {
    let u = siapkan();
    let a = lensa1(&u);
    let s = u.saring(&u.j["dom"][0]);
    let o = AturUji { bs: [10.0, 10.0, 5.0], nd: [3, 3, 2], pass: pass([(1.0, 4, 12, 4), (1.5, 3, 12, 4), (2.5, 2, 8, 0)]), slab: false, topo: true };
    for (o, bid, pos, tebal, j) in [(o.clone(), u.iris(0.0, 0.0), 243.5, 400.0, &u.j["uji"]), (AturUji { slab: true, topo: false, ..o }, u.iris(90.0, 45.0), 0.0, 40.0, &u.j["ujiSlab"])] {
        let h = krige::uji(&u.b, s, &a, &o, &Slab::baru(&bid, pos, tebal), Some(&u.t), &Maju::default()).unwrap().unwrap();
        assert_eq!(json!([h.p.len(), h.kandidat, h.cnt]), json!([j["n"], j["cand"], j["cnt"]]));
        dekat(h.cbb, f(&j["cbb"]), 1e-9, "cbb");
        dekat(h.mean_komposit, f(&j["zmean"]), 1e-9, "mean komposit");
        let n = h.h.len() as f64;
        for (k, v) in [h.rata(|h| h.est), h.rata(|h| h.kv), h.rata(|h| h.sor), h.rata(|h| h.ke), h.ns.iter().sum::<usize>() as f64 / n, h.rata(|h| h.neg)].into_iter().enumerate() {
            dekat(v * n, f(&j["jum"][k]), 1e-7, &format!("jumlah {k}"));
        }
        for q in j["b"].as_array().unwrap() {
            let i = q[0].as_u64().unwrap() as usize;
            let (p, r) = (h.p[i], &h.h[i]);
            for (k, v) in [p[0], p[1], p[2], r.est, r.kv, r.sor, r.ke, h.ns[i] as f64, h.pass[i] as f64, r.neg].into_iter().enumerate() {
                dekat(v, f(&q[k + 1]), 1e-7, &format!("blok {i} kolom {k}"));
            }
        }
    }
    let j = &u.j["kna"];
    let k = krige::kna(&u.b, s, &a, [10.0, 10.0, 5.0], [3, 3, 2], &AturKna { maks: vec![4, 8, 12, 16, 24], ..Default::default() }).unwrap();
    for (p, q) in k.blok.iter().zip(j["tb"].as_array().unwrap()) {
        (0..3).for_each(|i| dekat(p[i], f(&q[i]), 1e-9, "blok uji"));
    }
    let sama = |r: &krige::Susunan, q: &J| {
        assert_eq!(r.blok as f64, f(&q["cnt"]));
        for (v, k) in [(r.sor, "sor"), (r.ke, "ke")] {
            dekat(v, f(&q[k]), 1e-8, k);
        }
    };
    assert_eq!(k.hasil.len(), j["res"].as_array().unwrap().len());
    k.hasil.iter().zip(j["res"].as_array().unwrap()).for_each(|(r, q)| sama(r, q));
    k.ukuran.iter().zip(j["bres"].as_array().unwrap()).for_each(|(r, q)| sama(&r.2, q));
    let r = k.hasil[k.usul.unwrap()];
    assert_eq!(json!([r.radius, r.maks]), json!([f(&j["rec"][0]), j["rec"][1]]));
}

fn jam() -> i64 {
    dh_core::waktu::sekarang()
}
fn solid_semua(u: &Uji) -> HashMap<String, Arc<Solid>> {
    u.g.dom.iter().map(|d| (d.id.clone(), Arc::new(solid::bangun(&u.b, &u.g, d, Some(&u.t)).unwrap()))).collect()
}
fn sama_nilai(a: &J, b: &J, tol: f64, apa: &str) {
    match (a, b) {
        (J::Number(_), J::Number(_)) => dekat(f(a), f(b), tol, apa),
        (J::Array(x), J::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{apa}: {a} {b}");
            x.iter().zip(y).enumerate().for_each(|(i, (a, b))| sama_nilai(a, b, tol, &format!("{apa}[{i}]")));
        }
        (J::Object(x), J::Object(y)) => {
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{apa}");
            x.iter().for_each(|(k, a)| sama_nilai(a, &y[k], tol, &format!("{apa}.{k}")));
        }
        _ => assert_eq!(a, b, "{apa}"),
    }
}
/// Baris hasil dalam urutan kolom `MEF` HTML tanpa tanggal.
fn kolom(b: &Baris) -> Vec<f64> {
    vec![b.p[0], b.p[1], b.p[2], b.s[0], b.s[1], b.s[2], b.est, b.pass as f64, b.sor, b.ke, b.kv, b.ns as f64, b.nh as f64, b.dmin, b.spasi, b.jenis as f64, b.run as f64, b.idw]
}
fn sama_run(u: &Uji, t: &Toko, j: &J) {
    let ket = j["ket"].as_str().unwrap();
    assert_eq!(t.b.len() as f64, f(&j["n"]), "{ket}");
    let k = ["x", "y", "z", "sx", "sy", "sz", "est", "pass", "sor", "ke", "kv", "ns", "nh", "dmin", "spasi", "type", "run", "idw"];
    for (i, k) in k.iter().enumerate() {
        dekat(t.b.iter().map(|b| kolom(b)[i]).sum(), f(&j["jum"][k]), 1e-7, &format!("{ket}: jumlah {k}"));
    }
    for (i, e) in j["ex"].as_array().unwrap().iter().enumerate() {
        assert_eq!(t.ex_b[i], e[0].as_str().unwrap());
        dekat(t.b.iter().map(|b| b.ex[i]).sum(), f(&e[1]), 1e-7, &format!("{ket}: {}", e[0]));
    }
    for r in j["b"].as_array().unwrap() {
        let b = t.b.iter().find(|b| (0..3).all(|i| b.p[i] == f(&r[i + 1]))).unwrap();
        assert_eq!(u.g.cari(&b.dom).unwrap().nama, r[7].as_str().unwrap());
        let r: Vec<f64> = r.as_array().unwrap()[1..].iter().filter(|v| v.is_number()).map(f).collect();
        kolom(b).iter().zip(&r).enumerate().for_each(|(i, (a, h))| dekat(*a, *h, 1e-7, &format!("{ket}: blok {:?} {}", b.p, k[i])));
    }
    let id = t.run.last().unwrap()["id"].clone();
    let l: Vec<J> = t.run.iter().filter(|r| r["id"] == id).map(|r| { let mut r = r.clone(); ["date", "ms", "user", "domId"].iter().for_each(|k| drop(r.as_object_mut().unwrap().shift_remove(*k))); r }).collect();
    sama_nilai(&json!(l), &j["run"], 1e-6, &format!("{ket}: catatan run"));
}
#[test]
fn estimasi_blok_validasi_dan_skenario() {
    let mut u = siapkan();
    let j = u.j.clone();
    let [l1, _, l2] = u.dom.clone();
    let mut solid = solid_semua(&u);
    // kerangka blok
    let d = Aoi::bawaan(&u.b, None, true);
    let batas = |j: &J| ["x0", "x1", "y0", "y1", "zb", "zt"].map(|k| f(&j[k]));
    assert_eq!(d.batas, batas(&j["aoiDef"]));
    let o = Aoi { batas: batas(&j["aoi"]), blok: [10.0, 10.0, 5.0], nama: "Kerangka uji".into(), ..d };
    let (dasar, h) = o.bangun(&u.b, None, Some(&u.t)).unwrap();
    assert_eq!(json!([dasar.n, h.topo, dasar.ukuran]), json!([j["bm"]["n"], j["bm"]["out"]["topo"], j["bm"]["sizes"]]));
    assert_eq!(dasar.ext.to_vec(), j["bm"]["ext"].as_array().unwrap().iter().map(f).collect::<Vec<_>>());
    for q in j["bm"]["xyz"].as_array().unwrap() {
        let i = f(&q[0]) as usize;
        assert_eq!([dasar.x[i], dasar.y[i], dasar.z[i]], [f(&q[1]), f(&q[2]), f(&q[3])]);
    }
    // parameter domain dari Geostatistik
    let a = lensa1(&u);
    let ps = pass([(1.0, 4, 12, 4), (1.5, 3, 12, 4), (2.5, 2, 8, 0)]);
    let mut est = estimasi::dari_analisis(&a, &ps, [3, 3, 2], &J::Null, jam()).unwrap();
    let tanpa_tanggal = |v: &J| { let mut v = v.clone(); v["date"] = "".into(); v };
    sama_nilai(&tanpa_tanggal(&est), &tanpa_tanggal(&j["est"]), 1e-9, "parameter");
    est["date"] = j["est"]["date"].clone();
    for d in [&l1, &l2] {
        u.g.cari_mut(d).unwrap().atur_lain("est", est.clone());
    }
    let setel = |g: &mut Gm, d: &str, l: &[(&str, J)]| { let mut e = g.cari(d).unwrap().lain("est").clone(); l.iter().for_each(|(k, v)| e[*k] = v.clone()); g.cari_mut(d).unwrap().atur_lain("est", e) };
    // lima run berurutan
    let mut toko: Option<Toko> = None;
    let mut ops = Opsi::default();
    let ikut = [l1.clone(), l2.clone()];
    for (i, r) in j["run"].as_array().unwrap().iter().enumerate() {
        match i {
            2 => {
                setel(&mut u.g, &l2, &[("hard", true.into()), ("va", "vein".into()), ("sr", json!([60, 45, 20])), ("lim", json!({"d": 35, "pre": "SIM"})), ("tc", 3.into())]);
                ops.ex.insert("Ag".into(), 40.0);
            }
            3 => setel(&mut u.g, &l1, &[("hard", true.into())]),
            4 => {
                let q = &j["lepas"];
                u.g.setel(q[0].as_str().unwrap(), f(&q[1]), f(&q[2]), None);
                solid = solid_semua(&u);
            }
            _ => {}
        }
        let a = Bahan { b: &u.b, gm: &u.g, solid: &solid };
        let (t, galat) = estimasi::jalankan(&a, &dasar, toko.as_ref(), &ikut, &ops, &Maju::default()).unwrap().unwrap();
        assert!(galat.is_empty(), "{galat:?}");
        sama_run(&u, &t, r);
        // simpan dan buka lagi; HTML menyimpan sebagian kolom sebagai f32
        let lagi = Toko::baca(&t.tulis()).unwrap().unwrap();
        assert_eq!((lagi.b.len(), &lagi.sig, &lagi.par, lagi.tulis()["B"].to_string()), (t.b.len(), &t.sig, &t.par, t.tulis()["B"].to_string()));
        toko = Some(t);
    }
    let toko = toko.unwrap();
    let a = Bahan { b: &u.b, gm: &u.g, solid: &solid };
    let t = estimasi::pasang(&dasar, &toko, &u.g);
    let p = &j["pasang"];
    assert_eq!(json!([t.m.n, t.m.num.keys().collect::<Vec<_>>(), t.m.kat.keys().collect::<Vec<_>>(), [json!(t.m.kat["domain_est"].kamus), json!(t.m.kat["domain_est"].jumlah)]]), json!([p["n"], p["num"], p["cat"], p["dom"]]));
    for (k, h) in ["au_est", "au_final", "est_pass", "est_type", "est_run"].iter().zip(p["jum"].as_array().unwrap()) {
        dekat(t.m.num[*k].iter().map(|v| *v as f64).sum(), f(h), 1e-6, k);
    }
    let mut lepas = (*t.m).clone();
    estimasi::lepas(&mut lepas, &toko);
    assert_eq!((lepas.n, lepas.num.len(), lepas.kat.len()), (dasar.n, dasar.num.len(), dasar.kat.len()));
    for (d, v) in [&l1, &l2].into_iter().zip(j["valid"].as_array().unwrap()) {
        sama_nilai(&estimasi::validasi(&a, u.g.cari(d).unwrap(), &t, &toko).unwrap().json(), v, 1e-6, "validasi");
    }
    // tanggal run ikut tertulis di CSV
    let potong = |s: &str| { let k: Vec<&str> = s.split(',').collect(); k.iter().enumerate().filter(|(i, _)| *i != 16).map(|x| *x.1).collect::<Vec<_>>().join(",") };
    let csv: Vec<String> = estimasi::csv_blok(&t, &toko).split("\r\n").take(4).map(potong).collect();
    assert_eq!(csv, j["csvBlok"].as_array().unwrap().iter().map(|s| potong(s.as_str().unwrap())).collect::<Vec<_>>());
    let r = estimasi::csv_run(&toko);
    assert_eq!(r.split("\r\n").next(), j["csvRun"][0].as_str());
    assert_eq!(r.trim_end().split("\r\n").count(), 11);
    // salin parameter dan skenario
    estimasi::salin(&mut u.g, &l2, &l1, Salin { variogram: true, pencarian: true, ..Default::default() }, jam()).unwrap();
    sama_nilai(&tanpa_tanggal(u.g.cari(&l2).unwrap().lain("est")), &tanpa_tanggal(&j["salin"]), 1e-9, "salinan");
    let d = u.g.cari_mut(&l1).unwrap();
    estimasi::simpan_skenario(d, "A", jam());
    let mut e = d.lain("est").clone();
    (e["P"][0]["max"], e["tc"]) = (6.into(), 0.into());
    e.as_object_mut().unwrap().shift_remove("hard");
    d.atur_lain("est", e);
    estimasi::simpan_skenario(d, "B", jam());
    for q in j["sk"].as_array().unwrap() {
        let d = u.g.cari(&l1).unwrap();
        let s = estimasi::skenario(d).into_iter().find(|s| q["n"] == s.nama.as_str()).unwrap();
        let co: Option<Vec<f64>> = d.lain("skCo").as_array().map(|c| c.iter().map(f).collect());
        let h = estimasi::uji_skenario(&Bahan { b: &u.b, gm: &u.g, solid: &solid }, d, &s, co.as_deref(), &t.m, 2.6, &Maju::default()).unwrap().unwrap();
        let d = u.g.cari_mut(&l1).unwrap();
        estimasi::terima_uji(d, h);
        let s = d.lain("sk").as_array().unwrap().iter().find(|s| s["n"] == q["n"]).unwrap();
        for k in ["cv", "gt", "nIn"] {
            sama_nilai(&s[k], &q[k], 1e-7, &format!("skenario {} {k}", q["n"]));
        }
    }
    let d = u.g.cari_mut(&l1).unwrap();
    assert_eq!(*d.lain("skCo"), j["skCo"]);
    let (nama, alasan) = estimasi::opini(d).unwrap();
    assert_eq!(json!({"nama": nama, "alasan": alasan}), j["opini"]);
    estimasi::pakai_skenario(d, "A", jam());
    assert_eq!((d.lain("est")["src"].as_str(), d.lain("est")["hard"].as_bool()), (Some("Horizontal Z 243.5 m (Skenario: A)"), Some(true)));
    estimasi::hapus_skenario(d, "A");
    estimasi::hapus_skenario(d, "B");
    assert!(d.lain("sk").is_null() && d.lain("skA").is_null() && d.lain("skCo").is_null());
}
/// Solid yang lebih luas dari block model diisi blok tambahan, dan kembali hilang saat hasilnya dihapus.
#[test]
fn blok_tambahan_dan_isi_kekosongan() {
    let mut u = siapkan();
    let solid = solid_semua(&u);
    let l2 = u.dom[2].clone();
    let est = u.j["est"].clone();
    u.g.cari_mut(&l2).unwrap().atur_lain("est", est);
    let o = Aoi { batas: ["x0", "x1", "y0", "y1", "zb", "zt"].map(|k| f(&u.j["aoi"][k])), blok: [10.0, 10.0, 5.0], topo: false, nama: "Penuh".into(), ..Aoi::bawaan(&u.b, None, false) };
    let penuh = o.bangun(&u.b, None, None).unwrap().0;
    let k = &penuh.ext;
    let separuh = Aoi { batas: [k[0] - 5.0, k[1] + 5.0, k[2] - 5.0, k[3] + 5.0, k[4] - 2.5, (k[4] + k[5]) / 2.0], ..o.clone() }.bangun(&u.b, None, None).unwrap().0;
    let a = Bahan { b: &u.b, gm: &u.g, solid: &solid };
    let run = |m: &dh_core::model::Model| estimasi::jalankan(&a, m, None, std::slice::from_ref(&l2), &Opsi::default(), &Maju::default()).unwrap().unwrap().0;
    let (p, s) = (run(&penuh), run(&separuh));
    let tambahan = s.b.iter().filter(|b| b.jenis == 2).count();
    assert!(tambahan > 0 && tambahan < s.b.len());
    assert_eq!((p.b.len(), p.b.iter().map(|b| b.est).sum::<f64>() as f32), (s.b.len(), s.b.iter().map(|b| b.est).sum::<f64>() as f32));
    let t = estimasi::pasang(&separuh, &s, &u.g);
    assert_eq!((t.m.n, t.n_dasar), (separuh.n + tambahan, separuh.n));
    let mut m = (*t.m).clone();
    estimasi::lepas(&mut m, &s);
    assert_eq!((m.n, m.ext, &m.ukuran), (separuh.n, separuh.ext, &separuh.ukuran));
    // run kedua tanpa perubahan tidak menghitung apa pun
    let lagi = estimasi::jalankan(&a, &separuh, Some(&s), std::slice::from_ref(&l2), &Opsi::default(), &Maju::default()).unwrap().unwrap().0;
    assert_eq!((lagi.b.len(), &lagi.run[1]["nAff"], &lagi.run[1]["nRev"]), (s.b.len(), &json!(0), &json!(0)));
    // kerangka "isi kekosongan" melengkapi model yang separuh
    let (isi, h) = Aoi { isi: true, ..o }.bangun(&u.b, Some(&separuh), None).unwrap();
    assert_eq!((isi.n, h.tercakup, isi.kat["AOI_ASAL"].jumlah.clone()), (penuh.n, separuh.n, vec![separuh.n, penuh.n - separuh.n]));
}

/// HTML menulis kolom hasil estimasi di block model sebagai Float64Array, bukan Float32Array seperti kadar impor.
#[test]
fn block_model_berisi_hasil_html_terbaca() {
    let m = dh_core::blok::baca(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/mini_bm.csv").as_ref()).unwrap();
    let mut j = m.ke_json();
    let (k, v) = m.num.first().unwrap();
    j["num"][k] = dh_core::model::ta("Float64Array", &v.iter().flat_map(|x| (*x as f64).to_le_bytes()).collect::<Vec<u8>>());
    assert_eq!(dh_core::model::Model::dari_json(&j).unwrap().num, m.num);
}

/// Menghitung ke dalam model .mdl berotasi lawan `uji_emas/rotasi/jawaban_estimasi.json` (`tools/uji/rotasi_estimasi.py`, tanpa kode GC-Ex).
#[test]
fn model_berotasi() {
    let baca = |n: &str| std::fs::read(format!("{}/../../uji_emas/rotasi/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let j: J = serde_json::from_slice(&baca("jawaban_estimasi.json")).unwrap();
    let larik = |v: &J| -> Vec<f64> { v.as_array().unwrap().iter().map(f).collect() };
    let mut r = std::io::Cursor::new(baca("rotasi_estimasi.mdl"));
    let k = dh_core::mdl::baca_kepala(&mut r, "rotasi_estimasi").unwrap();
    let m = dh_core::mdl::baca_mdl(&mut r, &k, &Default::default(), &mut |_, _, _| true).unwrap();
    // lubang tegak, satu sampel per interval; topografi bidang miring
    let mut c = ["Hole_ID,Easting,Northing,RL,Total_depth", "Hole_ID,Depth,Dip,Azimuth", "Hole_ID,From,To,Sample_ID,Au", "Hole_ID,From,To,Vein"].map(|s| format!("{s}\n"));
    for h in j["lubang"].as_array().unwrap() {
        let id = h[0].as_str().unwrap();
        c[0] += &format!("{id},{},{},{},60\n", h[1], h[2], h[3]);
        c[1] += &format!("{id},0,-90,0\n");
        c[3] += &format!("{id},10,50,QV1\n");
        h[4].as_array().unwrap().iter().enumerate().for_each(|(i, s)| c[2] += &format!("{id},{},{},{id}_{i},{}\n", s[0], s[1], s[2]));
    }
    let mut q = Masukan::default();
    c.iter().enumerate().for_each(|(k, c)| q.tabel[k] = Some(Tabel::baca(["collar", "survey", "assay", "geologi"][k], c.as_bytes()).unwrap()));
    let (mut d, buang) = data("rotasi", &q).unwrap();
    let b = Bor::dari_data(&d, buang).unwrap();
    let (a, t) = (larik(&j["kerangka"]["area"]), larik(&j["kerangka"]["topo"]));
    let mut xyz = "X,Y,Z\n".to_string();
    for (x, y) in (0..=24).flat_map(|x| (0..=24).map(move |y| (x, y))) {
        let (x, y) = (a[0] - 60.0 + 20.0 * x as f64, a[2] - 60.0 + 20.0 * y as f64);
        xyz += &format!("{x},{y},{}\n", t[0] + t[1] * (x - (a[0] + a[1]) / 2.0) + t[2] * (y - (a[2] + a[3]) / 2.0));
    }
    spasial::pasang(&mut d, Peran::Topo, spasial::baca(&[("topo.csv".into(), xyz.into_bytes())]).unwrap(), 0);
    let topo = Topo::dari(&d, b.offset).unwrap();
    let mut g = Gm::baca(&J::Null);
    let k = Kolom::semua(&d);
    let k = &k[Kolom::bawaan(&k)];
    g.dari_kolom(&d, &b, k, &domain::kode(&d, &b, k), 0.0);
    let id = g.dom[0].id.clone();
    let mut mesh = dh_core::mesh::Mesh { nama: "rotasi".into(), ..Default::default() };
    mesh.v = j["solid"]["titik"].as_array().unwrap().iter().map(|p| larik(p).try_into().unwrap()).collect();
    mesh.t = j["solid"]["segitiga"].as_array().unwrap().iter().map(|t| [0, 1, 2].map(|i| t[i].as_u64().unwrap() as u32)).collect();
    let solid = HashMap::from([(id.clone(), Arc::new(Solid { m: mesh, bagian: [0; 2], r: Default::default(), muka: None }))]);
    let est = json!({"el": "Au", "L": 0, "tc": 0, "nd": j["nd"], "m": j["model"], "P": j["pass"]});
    g.cari_mut(&id).unwrap().atur_lain("est", est.clone());
    let bahan = Bahan { b: &b, gm: &g, solid: &solid };
    let kunci = |p: [f64; 3]| p.map(|v| (v * 100.0).round() as i64);
    let pusat = |v: &J| kunci([0, 1, 2].map(|i| f(&v[i])));

    // estimasi dan blok tambahan
    let run = |t: Option<&Toko>| { let (t, e) = estimasi::jalankan(&bahan, &m, t, std::slice::from_ref(&id), &Opsi::default(), &Maju::default()).unwrap().unwrap(); assert!(e.is_empty(), "{e:?}"); t };
    let t = run(None);
    let harap: HashMap<_, _> = j["blok"].as_array().unwrap().iter().map(|q| (pusat(q), q)).collect();
    assert_eq!(t.b.len(), harap.len());
    for q in &t.b {
        let h = harap.get(&kunci(q.p)).unwrap_or_else(|| panic!("blok {:?} tidak ada di kunci jawaban", q.p));
        assert_eq!(json!([q.s, q.jenis, q.pass, q.ns]), json!([[h[3], h[4], h[5]], h[6], h[9], h[10]]), "{:?}", q.p);
        dekat(q.est, f(&h[7]), 1e-8, "kadar");
        dekat(q.kv, f(&h[8]), 1e-8, "variansi kriging");
    }
    let tambah = t.b.iter().filter(|q| q.jenis == 2).count();
    let p = estimasi::pasang(&m, &t, &g);
    assert!(tambah > 0 && p.m.n == m.n + tambah && p.m.rot == m.rot && p.letak.iter().all(Option::is_some));
    assert_eq!(p.m.num["au_est"].iter().filter(|v| **v > -99.0).count(), harap.len());
    assert_eq!(run(Some(&t)).b.len(), t.b.len(), "run ulang tidak menambah blok lagi");

    // uji skenario
    let s = { let mut d = g.cari(&id).unwrap().clone(); d.atur_lain("sk", json!([{"n": "uji", "est": est}])); d };
    let h = estimasi::uji_skenario(&bahan, &s, &estimasi::skenario(&s)[0], Some(&larik(&j["cutoff"])), &m, 2.5, &Maju::default()).unwrap().unwrap();
    let mut s = s;
    estimasi::terima_uji(&mut s, h);
    let gt = &estimasi::skenario(&s)[0].gt;
    assert_eq!(gt.len(), 4);
    for (g, h) in gt.iter().zip(j["skenario"].as_array().unwrap()) {
        [(g[0], 0), (g[1], 1), (g[2], 2), (g[4], 3)].iter().for_each(|(v, k)| dekat(*v, f(&h[*k]), 1e-8, "skenario"));
    }

    // kerangka blok di kisi model
    assert_eq!(Aoi::bawaan(&b, Some(&m), true).blok, [100.0, 100.0, 8.0]);
    for (n, pakai) in [("tanpa", false), ("dengan", true)] {
        let o = Aoi { batas: a.clone().try_into().unwrap(), topo: pakai, ..Aoi::bawaan(&b, Some(&m), pakai) };
        let (q, h) = o.bangun(&b, Some(&m), Some(&topo)).unwrap();
        let urut = |mut v: Vec<[i64; 3]>| { v.sort(); v };
        assert_eq!(o.hitung(&b, Some(&m), Some(&topo)).unwrap(), h);
        assert_eq!((q.n - m.n, &q.rot), (h.n, &m.rot));
        assert_eq!(urut((m.n..q.n).map(|i| kunci([q.x[i], q.y[i], q.z[i]])).collect()), urut(j["kerangka"][n].as_array().unwrap().iter().map(pusat).collect()), "{n} topografi");
    }
}
