//! Domain Estimasi dan Ore Geometry native = versi HTML. Kunci jawaban: `alat/rekam_domain.py`, data latihan kecil rekaan.
use dh_core::bor::{Bor, Masukan, data};
use dh_core::domain::{self, Gm, Kolom, Usul};
use dh_core::mesh::{self, Mesh};
use dh_core::oregeo::{self, Aturan, AturanLs, AturanShell, Hasil};
use dh_core::sayatan::{Bidang, Slab};
use dh_core::solid::{self, Dalam, Solid, Topo};
use dh_core::spasial::{self, Peran};
use dh_core::tabel::Tabel;
use serde_json::{Value as J, json};

fn f(v: &J) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("bukan angka: {v}"))
}
/// Mesh HTML disimpan sebagai f32, jadi toleransinya tidak lebih rapat dari itu.
fn dekat(a: f64, b: f64, tol: f64, apa: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{apa}: native {a}, HTML {b}");
}
fn berkas(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../docs/tutorial-gcex/data/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
struct Uji {
    d: J,
    b: Bor,
    t: Topo,
    j: J,
}
fn siapkan() -> Uji {
    let mut m = Masukan::default();
    for (k, n) in ["collar", "survey", "assay", "geologi"].iter().enumerate() {
        m.tabel[k] = Some(Tabel::baca(n, &berkas(&format!("SIM_kecil_{n}.csv"))).unwrap());
    }
    let (mut d, buang) = data("uji", &m).unwrap();
    let b = Bor::dari_data(&d, buang).unwrap();
    // topografi latihan yang dijarangkan ke kisi 20 m, sama dengan alat perekam
    let t = String::from_utf8(berkas("SIM_topo_xyz.csv")).unwrap();
    let t: Vec<&str> = t.lines().enumerate().filter(|(i, l)| *i == 0 || l.split(',').take(2).all(|v| v.parse::<f64>().unwrap() % 20.0 == 0.0)).map(|x| x.1).collect();
    spasial::pasang(&mut d, Peran::Topo, spasial::baca(&[("topo.csv".into(), (t.join("\n") + "\n").into_bytes())]).unwrap(), 0);
    let j = serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/domain_kecil.json")).unwrap()).unwrap();
    Uji { t: Topo::dari(&d, b.offset).unwrap(), d, b, j }
}
fn flag(g: &Gm) -> J {
    let mut k: Vec<_> = g.flag.iter().collect();
    k.sort_by(|a, b| a.0.cmp(b.0));
    J::Object(k.into_iter().map(|(h, l)| (h.clone(), l.iter().map(|x| json!([x.0, x.1, g.cari(&x.2).unwrap().nama])).collect())).collect())
}
fn sama_flag(a: &J, b: &J) {
    let (a, b) = (a.as_object().unwrap(), b.as_object().unwrap());
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    for (h, l) in a {
        let l = l.as_array().unwrap();
        assert_eq!(l.len(), b[h].as_array().unwrap().len(), "{h}: {l:?} {}", b[h]);
        for (x, y) in l.iter().zip(b[h].as_array().unwrap()) {
            assert!(f(&x[0]) == f(&y[0]) && f(&x[1]) == f(&y[1]) && x[2] == y[2], "{h}: {x} {y}");
        }
    }
}
fn sama_solid(s: &Solid, j: &J, off: [f64; 2]) {
    let (n, t) = (j["nama"].as_str().unwrap(), &j["st"]);
    let r = &s.r;
    assert_eq!((s.m.v.len() as u64, s.m.t.len() as u64), (j["nv"].as_u64().unwrap(), j["nt"].as_u64().unwrap()), "{n}: titik dan segitiga");
    assert_eq!(json!([s.bagian[0], s.bagian[1]]), json!([j["ntop"], j["nbot"]]));
    assert_eq!(json!([r.titik[0], r.titik[1], r.kontak, r.sambung, r.kosong, r.flag[0], r.flag[1], r.flag[2], r.terbuka, r.kelompok]), json!([t["nH"], t["nW"], t["nc"], t["nj"], t["nem"], t["nfl"], t["nin"], t["nab"], t["open"], t["ngr"]]), "{n}");
    for (a, k) in [(r.luas, "area"), (r.tebal[0], "tav"), (r.tebal[1], "tmin"), (r.tebal[2], "tmax"), (r.rms, "rms"), (r.emaks, "emax"), (r.dip, "dip"), (r.ddir, "ddir"), (r.radius, "emR"), (r.jauh[0], "far15"), (r.jauh[1], "far30"), (r.batas_tebal.unwrap_or(0.0), "tCap"), (r.res, "res")] {
        dekat(a, f(&t[k]), 1e-6, &format!("{n} {k}"));
    }
    dekat(r.volume, f(&t["vol"]), 1e-5, &format!("{n} volume"));
    for v in j["v"].as_array().unwrap() {
        let p = s.m.v[v[0].as_u64().unwrap() as usize];
        for i in 0..3 {
            dekat(p[i] - if i < 2 { off[i] } else { 0.0 }, f(&v[i + 1]), 1e-6, &format!("{n} titik {}", v[0]));
        }
    }
    let nt = s.m.t.len();
    for (k, i) in [0, nt / 2, nt - 1].into_iter().enumerate() {
        assert_eq!(json!(s.m.t[i]), j["t"][k], "{n} segitiga {i}");
    }
}
fn bidang(u: &Uji) -> Bidang {
    Bidang { dip: 90.0, dip_az: 45.0, pusat: u.b.pusat() }
}
fn dari_vein(u: &Uji) -> Gm {
    let mut g = Gm::baca(&J::Null);
    let k = Kolom::semua(&u.d);
    let k = &k[Kolom::bawaan(&k)];
    g.dari_kolom(&u.d, &u.b, k, &domain::kode(&u.d, &u.b, k), 0.0);
    g
}

#[test]
fn topografi_di_satu_titik() {
    let u = siapkan();
    for (p, z) in [[505000.0, 9011900.0], [504801.3, 9011777.7], [504385.0, 9011585.0], [504300.0, 9011500.0]].iter().zip(u.j["tz"].as_array().unwrap()) {
        let h = u.t.z(p[0] - u.b.offset[0], p[1] - u.b.offset[1]);
        assert_eq!(h.is_none(), z.is_null());
        if let Some(h) = h {
            dekat(h, f(z), 1e-9, "topografi");
        }
    }
}
#[test]
fn domain_dari_kolom_kode() {
    let u = siapkan();
    let k = Kolom::semua(&u.d);
    let k = &k[Kolom::bawaan(&k)];
    assert_eq!(k.nama, "Vein");
    let kode = domain::kode(&u.d, &u.b, k);
    for (a, b) in kode.iter().zip(u.j["kode"].as_array().unwrap()) {
        assert_eq!(json!([a.kode, a.n, a.lubang, a.panjang, a.pakai]), json!([b[0], b[1], b[2], f(&b[3]), b[4]]));
    }
    let mut g = dari_vein(&u);
    assert_eq!(json!(g.dom.iter().map(|d| json!([d.nama, d.warna])).collect::<Vec<_>>()), u.j["dom"]);
    sama_flag(&flag(&g), &u.j["flag"]);
    for (d, j) in g.dom.iter().zip(u.j["kontak"].as_array().unwrap()) {
        let k = g.kontak(&u.b, &d.id);
        assert_eq!(k.len(), j.as_array().unwrap().len(), "{}", d.nama);
        for (k, j) in k.iter().zip(j.as_array().unwrap()) {
            assert_eq!(json!([u.b.lubang[k.lubang].id, k.dalam[0], k.dalam[1]]), json!([j[0], f(&j[1]), f(&j[2])]), "{}", d.nama);
        }
    }
    let au = u.b.unsur_awal();
    for (s, j) in g.isi(&u.b, au).iter().zip(u.j["stat"].as_array().unwrap()) {
        assert_eq!((s.lubang as f64, s.n as f64), (f(&j[0]), f(&j[1])));
        for (a, k) in [(s.panjang, 2), (s.metal, 3), (s.berkadar, 4)] {
            dekat(a, f(&j[k]), 1e-9, "isi domain");
        }
    }
    // usulan dari kadar: semua lubang tanpa menimpa, lalu hanya slab dan menimpa
    let awal = g.clone();
    let id = g.tambah("Uji auto");
    let o = Usul { unsur: au, cut: 0.5, min: 2.0, dilusi: 1.0, jaga: true };
    g.dari_kadar(&u.b, &id, &o, None);
    sama_flag(&flag(&g), &u.j["auto"]);
    let mut g = awal;
    let id = g.tambah("Uji auto");
    g.dari_kadar(&u.b, &id, &Usul { jaga: false, ..o }, Some(&Slab::baru(&bidang(&u), f(&u.j["pl"]["pos"]), 25.0)));
    sama_flag(&flag(&g), &u.j["autoSlab"]);
    // tersimpan dan terbaca lagi, termasuk lewat CSV
    let l = Gm::baca(&g.tulis());
    assert_eq!((flag(&l), &l.dom), (flag(&g), &g.dom));
    let mut c = Gm::default();
    c.impor_csv(&g.csv()).unwrap();
    sama_flag(&flag(&c), &serde_json::from_str(&flag(&g).to_string().replace("Uji auto", "Uji_auto")).unwrap());
}
#[test]
fn solid_vein() {
    let u = siapkan();
    let mut g = dari_vein(&u);
    let semua = |g: &Gm, j: &J| -> Vec<Solid> {
        std::thread::scope(|s| {
            let u = &u;
            let l: Vec<_> = g.dom.iter().map(|d| s.spawn(move || solid::bangun(&u.b, g, d, Some(&u.t)).unwrap())).collect();
            l.into_iter().zip(j.as_array().unwrap()).map(|(h, j)| { let h = h.join().unwrap(); sama_solid(&h, j, u.b.offset); h }).collect()
        })
    };
    semua(&g, &u.j["solid"]);
    let id = |n: &str| g.dom.iter().find(|d| d.nama.contains(n)).unwrap().id.clone();
    let (induk, cabang) = (id("Lensa1"), id("Splay"));
    g.atur_induk(&cabang, Some(induk.clone()));
    let par = u.j["solid2"].as_array().unwrap();
    for (d, j) in g.dom.iter_mut().zip(par) {
        d.im = j["im"].as_object().unwrap().clone();
    }
    let s = semua(&g, &u.j["solid2"]);
    let l: Vec<(&Mesh, f64)> = g.grup(&cabang).iter().map(|i| &s[g.urut(i).unwrap()]).map(|s| (&s.m, s.r.volume)).collect();
    for (a, b) in solid::gabungan(&l, u.b.offset).iter().zip(u.j["gabung"].as_array().unwrap()) {
        dekat(*a, f(b), 1e-5, "gabungan");
    }
    // string otomatis di semua penampang ikut membentuk solid
    let bid = bidang(&u);
    let n = g.tarik(&u.b, &induk, &bid, &domain::sejajar(&bid, &u.b.batas, 0.0, 25.0), 25.0);
    let j = u.j["str"].as_array().unwrap();
    assert_eq!(n, [j.len(), 0, 0]);
    for (s, j) in g.untai.iter().zip(j) {
        assert_eq!(json!([s.nama, if s.hw { "HW" } else { "FW" }, s.no()]), json!([j[0], j[1], j[2]]));
        dekat(f(&s.bidang()["pos"]), f(&j[3]), 1e-9, "posisi string");
        assert_eq!(s.titik.len(), j[4].as_array().unwrap().len());
        for (p, q) in s.titik.iter().zip(j[4].as_array().unwrap()) {
            (0..3).for_each(|i| assert!((p[i] - f(&q[i])).abs() < 1.5e-3, "{}: {p:?} {q}", s.nama));
        }
    }
    let pl = g.untai[0].bidang();
    for k in ["c", "u", "w", "n"] {
        (0..3).for_each(|i| dekat(f(&pl[k][i]), f(&u.j["pl"][k][i]), 1e-9, k));
    }
    dekat(f(&pl["az"]), f(&u.j["pl"]["az"]), 1e-9, "az");
    sama_solid(&solid::bangun(&u.b, &g, g.cari(&induk).unwrap(), Some(&u.t)).unwrap(), &u.j["solid3"], u.b.offset);
    // menarik lagi memperbarui, bukan menggandakan
    assert_eq!(g.tarik(&u.b, &induk, &bid, &domain::sejajar(&bid, &u.b.batas, 0.0, 25.0), 25.0), [0, j.len(), 0]);
}
#[test]
fn domain_dari_wireframe() {
    let u = siapkan();
    let mut g = dari_vein(&u);
    let m = &mesh::baca(&[("QV_Lensa2_Leapfrog.obj".into(), berkas("QV_Lensa2_Leapfrog.obj"))], false).unwrap().0[0];
    let (w, j) = (Dalam::baru(m, u.b.offset), &u.j["wf"]);
    assert_eq!((w.terbuka as f64, w.sisi as f64), (f(&j["buka"]), f(&j["sisi"])));
    // HTML menghitungnya dari koordinat f32 terhadap titik nol lokal, jadi pembulatannya ikut ditiru
    let mut k = m.clone();
    k.v.iter_mut().for_each(|p| *p = [(p[0] - u.b.offset[0]) as f32 as f64, (p[1] - u.b.offset[1]) as f32 as f64, p[2] as f32 as f64]);
    k.v.insert(0, [0.0; 3]);
    k.t.iter_mut().flatten().for_each(|i| *i += 1);
    dekat(solid::volume(&k).abs(), f(&j["vol"]), 1e-9, "volume wireframe");
    dekat(solid::volume(m).abs(), f(&j["vol"]), 2e-4, "volume wireframe");
    g.dari_wireframe(&u.b, "QV_Lensa2_Leapfrog.obj", &w);
    assert_eq!(json!(g.dom.last().unwrap().nama), j["nama"]);
    sama_flag(&flag(&g), &j["flag"]);
}
fn sama_ore(u: &Uji, a: &Aturan, ls: impl Fn(&Hasil) -> AturanLs, j: &J) {
    let h = oregeo::intercept(&u.b, a).unwrap();
    for (a, k) in [(h.v.dip, "dip"), (h.v.ddir, "ddir"), (h.v.strike(), "strike")] {
        dekat(a, f(&j["pl"][k]), 1e-9, k);
    }
    (0..3).for_each(|i| dekat(h.v.c[i], f(&j["pl"]["c"][i]), 1e-9, "pusat vein"));
    let nol = h.h.len() - h.kena();
    assert_eq!(json!([h.h.iter().map(|h| h.ic.len()).sum::<usize>(), h.kena(), nol, h.lewat]), j["n"]);
    for (t, j) in h.h.iter().zip(j["H"].as_array().unwrap()) {
        assert_eq!(json!([u.b.lubang[t.lubang].id, t.ic.len()]), json!([j[0], j[1]]));
        for (a, k) in [(t.gt_semu, 2), (t.gt, 3), (t.panjang, 4), (t.tebal, 5)] {
            dekat(a, f(&j[k]), 1e-9, "GT");
        }
        (0..3).for_each(|i| dekat(t.p[i], f(&j[6][i]), 1e-9, "letak GT"));
    }
    let (l, q) = (oregeo::long(&h, &ls(&h)).unwrap(), &j["ls"]);
    assert_eq!(json!(l.n), json!([q["nx"], q["ny"]]));
    for (a, k) in [(l.b.az, "az"), (l.b.dip, "dip"), (l.res, "res"), (l.asal[0], "x0"), (l.asal[1], "y0"), (l.r[0], "r1"), (l.r[1], "r2")] {
        dekat(a, f(&q[k]), 1e-9, k);
    }
    for z in q["z"].as_array().unwrap() {
        let v = l.z[z[0].as_u64().unwrap() as usize];
        assert_eq!(v.is_nan(), z[1].is_null());
        if !v.is_nan() {
            dekat(v, f(&z[1]), 1e-5, "GT di grid");
        }
    }
    let (s, rasio) = oregeo::usul_sumbu(&h).unwrap();
    for (a, k) in [(s.plunge, "pl"), (s.trend, "tr"), (s.pitch, "pitch"), (s.panjang(), "len"), (rasio, "el")] {
        dekat(a, f(&j["ax"][k]), 1e-6, k);
    }
    (0..3).for_each(|i| dekat(s.p[0][i], f(&j["ax"]["p1"][i]), 1e-6, "sumbu"));
}
#[test]
fn ore_geometry() {
    let u = siapkan();
    let au = u.b.unsur_awal();
    let a = Aturan { unsur: au, cut: 0.5, min: 1.0, dilusi: 2.0, toleransi: 10.0, bidang: None };
    sama_ore(&u, &a, |h| AturanLs { az: h.v.strike(), dip: 90.0, r: [0.0; 2], sudut: 0.0, nugget: 0.0 }, &u.j["og"]);
    let a = Aturan { cut: 1.0, min: 2.0, dilusi: 1.0, bidang: Some([70.0, 135.0]), ..a };
    sama_ore(&u, &a, |h| AturanLs { az: h.v.strike(), dip: h.v.dip, r: [120.0, 60.0], sudut: 30.0, nugget: 0.1 }, &u.j["og2"]);
    let j = &u.j["shell"];
    let a = AturanShell { unsur: au, cut: vec![0.5, 1.0], indikator: true, ambang: 0.5, komposit: 2.0, arah: [70.0, 135.0, 0.0], r: [50.0, 30.0, 8.0], nugget: 0.1, res: 5.0 };
    let (s, res) = oregeo::shell(&u.b, &a).unwrap();
    dekat(res, f(&j["res"]), 1e-9, "ukuran grid");
    for (s, j) in s.iter().zip(j["s"].as_array().unwrap()) {
        assert_eq!(json!([s.cek[0], s.cek[1], s.cek[2], s.cek[3]]), j["n"]);
        assert_eq!((s.m.t.len() as f64, s.m.v.len() as f64), (f(&j["nt"]), f(&j["nv"])));
        dekat(s.volume, f(&j["vol"]), 1e-9, "volume shell");
        for v in j["v"].as_array().unwrap() {
            let p = s.m.v[v[0].as_u64().unwrap() as usize];
            (0..3).for_each(|i| dekat(p[i] - if i < 2 { u.b.offset[i] } else { 0.0 }, f(&v[i + 1]), 1e-5, "titik shell"));
        }
    }
    let (s, _) = oregeo::shell(&u.b, &AturanShell { cut: vec![1.0], indikator: false, res: 4.0, ..a }).unwrap();
    assert_eq!(s[0].m.t.len() as f64, f(&u.j["shellN"]["nt"]));
    dekat(s[0].volume, f(&u.j["shellN"]["vol"]), 1e-9, "volume shell kadar");
}
