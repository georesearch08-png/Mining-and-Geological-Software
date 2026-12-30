//! Geostatistik dan Model Estimation native = versi HTML. Kunci jawaban: `alat/rekam_estimasi.py`, data latihan kecil rekaan.
use dh_core::bor::{Bor, Masukan, data};
use dh_core::domain::{self, Gm, Kolom};
use dh_core::geostat::{self, Analisis, Atur, Lag, Saring, Stat, Trans};
use dh_core::krige::{self, AturKna, AturUji, Maju, Pass};
use dh_core::sayatan::{Bidang, Slab};
use dh_core::solid::Topo;
use dh_core::spasial::{self, Peran};
use dh_core::tabel::Tabel;
use serde_json::{Value as J, json};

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
