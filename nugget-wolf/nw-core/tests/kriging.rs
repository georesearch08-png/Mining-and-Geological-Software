//! Kriging dibandingkan dengan block model contoh, yang dibuat `examples/buat_contoh.rs` dengan pemecah persamaan OK terpisah.
use nw_core::data::{self, Blok, Komposit, Peta, Tabel};
use nw_core::hitung::{Par, Putusan, hitung, tandai};
use nw_core::kriging::{Kriging, Pas, blok_dari_wireframe};
use nw_core::mesh;
use nw_core::padat::Padat;

fn contoh() -> (Vec<Komposit>, Vec<Blok>, Vec<Padat>, Par) {
    let f = |n: &str| std::fs::read(format!("{}/../contoh/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let t = Tabel::baca(&f("komposit.csv")).unwrap();
    let k = data::komposit(&t, &Peta::komposit(&t)).unwrap().0;
    let t = Tabel::baca(&f("block_model.csv")).unwrap();
    let b = data::blok(&t, &Peta::blok(&t), None).unwrap().0;
    let berkas: Vec<_> = ["VN_01.obj", "VN_02.obj"].map(|n| (n.to_string(), f(n))).into();
    let w = mesh::baca(&berkas, true).unwrap().0.iter().map(Padat::baru).collect();
    (k, b, w, serde_json::from_slice(&f("parameter.nwolf.json")).unwrap())
}
fn jalan(mut k: Kriging, n: usize) -> Kriging {
    while !k.jalan(n) {}
    assert_eq!(k.kemajuan(), 1.0);
    k
}

#[test]
fn sama_dengan_kriging_terpisah() {
    let (k, asli, w, mut par) = contoh();
    let pas = |radius, min, maks| Pas { radius, min, maks, per_lubang: 0 };
    par.domain.values_mut().for_each(|p| p.pas = vec![pas(0.3, 4, 6), pas(0.7, 4, 24), pas(3.0, 2, 24)]);
    let mut b = blok_dari_wireframe(&w, par.smu).unwrap();
    // blok dari wireframe = blok di berkas contoh
    let kunci = |b: &Blok| (b.domain.clone(), b.p.map(|x| (x * 100.0).round() as i64));
    let acuan: std::collections::HashMap<_, _> = asli.iter().map(|b| (kunci(b), (b.kadar, b.pas.clone()))).collect();
    assert_eq!(b.len(), asli.len());
    let t = tandai(&k, &b, &w, true);
    let m = std::time::Instant::now();
    let x = jalan(Kriging::siapkan(&k, &b, &t, &par, false).unwrap(), 700);
    println!("{} blok: {:.2} detik", b.len(), m.elapsed().as_secs_f64());
    x.tulis(&mut b);
    let mut beda = vec![];
    for b in &b {
        let (kadar, pas) = &acuan[&kunci(b)];
        assert_eq!(&b.pas, pas);
        beda.push((b.kadar.unwrap() - kadar.unwrap()).abs());
    }
    // kisi titik di dalam blok berbeda (4x4x4 lawan 4x4x3). Koordinat di CSV dibulatkan ke mm, jadi satu blok yang dua
    // kompositnya hampir sama jauh memakai tetangga ke-6 yang lain
    beda.sort_by(f64::total_cmp);
    beda.reverse();
    println!("beda median {:.5}, terbesar {:.4} dan {:.4} g/t", beda[beda.len() / 2], beda[0], beda[1]);
    assert!(beda[beda.len() / 2] < 0.0002 && beda[1] < 0.005 && beda[0] < 0.05);
}

/// Sesudah disetel, setiap pass yang layak dinilai lebih dekat ke target daripada sebelumnya, dan `hitung` memberi putusan yang sama.
#[test]
fn setel_mendekati_target() {
    let (k, _, w, mut par) = contoh();
    let mut b = blok_dari_wireframe(&w, par.smu).unwrap();
    let t = tandai(&k, &b, &w, true);
    let mut jarak = vec![];
    for setel in [false, true] {
        par.domain.values_mut().for_each(|p| p.pas.iter_mut().for_each(|p| p.maks = 32));
        let x = jalan(Kriging::siapkan(&k, &b, &t, &par, setel).unwrap(), 5000);
        x.tulis(&mut b);
        let h = hitung(&k, &b, &t, x.par()).unwrap();
        for d in &h.domain {
            println!("{} maks {:?}", d.nama, x.par().domain[&d.nama].pas.iter().map(|p| p.maks).collect::<Vec<_>>());
            for k in &d.kal {
                println!("  {:?} {} blok nisbah {:.3} f {:.3} {}", k.pas, k.blok, k.nisbah, d.f, k.putusan.teks());
            }
        }
        jarak.push(h.domain.iter().flat_map(|d| d.kal.iter().filter(|k| k.pas.is_some() && k.putusan != Putusan::DataKurang).map(|k| (k.nisbah - d.f).abs())).collect::<Vec<_>>());
    }
    assert_eq!(jarak[0].len(), jarak[1].len());
    assert!(jarak[0].iter().zip(&jarak[1]).all(|(a, b)| b <= a), "{jarak:?}");
}

#[test]
fn kadar_tetap_dan_batas() {
    let k: Vec<Komposit> = (0..12).map(|i| Komposit { p: [(i % 3) as f64 * 10.0, 0.0, (i / 3) as f64 * 2.0], kadar: 3.0, domain: String::new(), lubang: format!("L{}", i % 3) }).collect();
    let blok = |x: f64| Blok { p: [x, 0.0, 3.0], uk: [5.0; 3], kadar: None, domain: String::new(), pas: String::new(), density: None };
    let mut b = vec![blok(5.0), blok(500.0)];
    let t = tandai(&k, &b, &[], false);
    let mut par = Par::default();
    assert!(Kriging::siapkan(&k, &b, &t, &par, false).err().unwrap().contains("variogram belum diisi"));
    let p = par.domain.entry("Semua".into()).or_default();
    p.vario.nugget = 0.3;
    p.vario.struktur[0].sill = 0.7;
    p.vario.struktur[0].range = [30.0; 3];
    // tiga lubang, paling banyak 2 per lubang: minimum 7 tidak pernah tercapai
    p.pas = vec![Pas { radius: 1.0, min: 7, maks: 20, per_lubang: 2 }, Pas { radius: 2.0, min: 2, maks: 20, per_lubang: 0 }];
    let x = jalan(Kriging::siapkan(&k, &b, &t, &par, false).unwrap(), 1);
    assert!((x.hasil[0].unwrap().0 - 3.0).abs() < 1e-9 && x.hasil[0].unwrap().1 == 1);
    x.tulis(&mut b);
    assert_eq!((b[0].pas.as_str(), b[1].kadar, b[1].pas.as_str()), ("2", None, ""));
    par.domain.get_mut("Semua").unwrap().pas[0].min = 21;
    assert!(Kriging::siapkan(&k, &b, &t, &par, false).is_err());
}

/// Alur lengkap seperti di aplikasi: block model contoh dikriging ulang dengan setel otomatis, dinilai, lalu disimulasikan.
/// `web/uji.js` membandingkan laporan dari HTML dengan berkas yang sama.
#[test]
fn acuan_simulasi() {
    let (k, mut b, w, par) = contoh();
    let t = tandai(&k, &b, &w, par.dari_wireframe);
    let x = jalan(Kriging::siapkan(&k, &b, &t, &par, true).unwrap(), 900);
    x.tulis(&mut b);
    let h = hitung(&k, &b, &t, x.par()).unwrap();
    let mut s = nw_core::simulasi::Simulasi::siapkan(&k, &b, &t, x.par(), &h).unwrap();
    while !s.jalan(900) {}
    let s = s.hasil();
    let isi = nw_core::lapor::simulasi(&s, &h, x.par());
    let jalur = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/acuan_simulasi.csv");
    if std::env::var("NW_TULIS_ACUAN").is_ok() {
        std::fs::write(jalur, &isi).unwrap();
    }
    assert_eq!(isi, std::fs::read_to_string(jalur).unwrap().replace("\r\n", "\n"));
    let kelas: Vec<_> = x.mutu.iter().map(|m| m.as_ref().map(|m| x.par().ambang.nilai(m))).collect();
    let density = vec![2.5; b.len()];
    let u = [nw_core::lapor::Lembar { unsur: "Au", persen: false, kadar: b.iter().map(|b| b.kadar).collect(), pas: b.iter().map(|b| b.pas.as_str()).collect(), nn: &h.nn, mutu: &x.mutu, sim: Some(&s), luc: None }];
    let a = nw_core::lapor::atribut(&b, &t, &u, &density, &kelas);
    let l = nw_core::lapor::blok(&b, &a);
    assert!(l.lines().all(|l| l.split(',').count() == 6 + 12 + 5) && l.lines().count() == b.len() + 1);
    // CSV-nya bisa dibuka lagi: kadar, pass, dan domain sama
    let c = Tabel::baca(l.as_bytes()).unwrap();
    let p = Peta::blok(&c);
    assert!(p.lain.is_empty(), "{:?}", p.lain.iter().map(|i| &c.kolom[*i]).collect::<Vec<_>>());
    let lagi = data::blok(&c, &p, None).unwrap().0;
    assert!(lagi.iter().zip(&b).all(|(a, b)| a.kadar == b.kadar && a.pas == b.pas && a.domain == b.domain && a.uk == b.uk && a.density == Some(2.5)));
    nw_core::mdl::tulis("a.mdl", &b, &a).unwrap();
    // tonase per kelas pada cut-off 0 dan 1 berjumlah sama dengan grade-tonase
    let r = nw_core::lapor::tonase(&b, &t, &u, &density, &kelas, 0, 0.0);
    assert!(r.len() >= 4 && r.iter().all(|r| r.kelas.is_some()));
    for (c, no) in [(0.0, 0), (1.0, 4)] {
        let r = nw_core::lapor::tonase(&b, &t, &u, &density, &kelas, 0, c);
        let (ton, metal) = (r.iter().map(|r| r.ton).sum::<f64>(), r.iter().map(|r| r.unsur[0].metal).sum::<f64>());
        assert_eq!(h.cutoff[no], c);
        assert!((ton / h.total.kriging[no].ton - 1.0).abs() < 1e-9 && (metal / h.total.kriging[no].metal - 1.0).abs() < 1e-9);
    }
    assert!(nw_core::lapor::sumber_daya(&b, &t, &u, &density, &kelas, 0, &[0.0, 1.0], &x.par().ambang).contains("Indicated,1,7,0.6,2,50"));
}

/// Sesudah Setel otomatis, pass yang masih terlalu beragam tidak lagi disuruh menambah maksimum komposit: itu sudah dicoba semua.
#[test]
fn saran_sesudah_setel() {
    let s = Putusan::TerlaluBeragam.saran_sesudah(true);
    assert!(s.contains("per lubang") && s.contains("radius") && !s.starts_with("Tambah jumlah maksimum"));
    assert_eq!(Putusan::TerlaluBeragam.saran_sesudah(false), Putusan::TerlaluBeragam.saran());
    assert_eq!(Putusan::TerlaluHalus.saran_sesudah(true), Putusan::TerlaluHalus.saran());
}

/// Mutu kriging dibandingkan dengan sistem ordinary kriging yang diselesaikan utuh (eliminasi Gauss, dengan pengali Lagrange).
#[test]
fn mutu_sama_dengan_sistem_penuh() {
    let k: Vec<Komposit> = (0..9).map(|i| Komposit { p: [(i % 3) as f64 * 17.0, (i % 2) as f64 * 11.0, (i / 3) as f64 * 3.0], kadar: 1.0 + (i * i % 7) as f64, domain: String::new(), lubang: format!("L{}", i % 3) }).collect();
    let (p, uk) = ([14.0, 6.0, 4.0], [10.0, 8.0, 5.0]);
    let b = vec![Blok { p, uk, kadar: None, domain: String::new(), pas: String::new(), density: None }];
    let t = tandai(&k, &b, &[], false);
    let mut par = Par::default();
    let d = par.domain.entry("Semua".into()).or_default();
    (d.vario.nugget, d.vario.dip, d.vario.dip_dir) = (0.4, 30.0, 70.0);
    d.vario.struktur[0].sill = 1.6;
    d.vario.struktur[0].range = [60.0, 40.0, 25.0];
    d.pas = vec![Pas { radius: 5.0, min: 1, maks: 40, per_lubang: 0 }];
    let v = d.vario.clone();
    let m = jalan(Kriging::siapkan(&k, &b, &t, &par, false).unwrap(), 1);
    let (e, q) = (m.hasil[0].unwrap().0, m.mutu[0].unwrap());

    let s = v.sumbu();
    let c = |a: [f64; 3], b: [f64; 3]| v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], &s);
    let titik: Vec<[f64; 3]> = (0..64).map(|i| [i % 4, i / 4 % 4, i / 16]).map(|g| [0, 1, 2].map(|j| p[j] + ((g[j] as f64 + 0.5) / 4.0 - 0.5) * uk[j])).collect();
    let n = k.len();
    let mut a = vec![vec![0.0; n + 2]; n + 1];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = c(k[i].p, k[j].p) + if i == j { v.nugget } else { 0.0 };
        }
        (a[i][n], a[n][i]) = (1.0, 1.0);
        a[i][n + 1] = titik.iter().map(|t| c(*t, k[i].p)).sum::<f64>() / 64.0;
    }
    a[n][n + 1] = 1.0;
    let cb: Vec<f64> = (0..n).map(|i| a[i][n + 1]).collect();
    for i in 0..=n {
        let r = (i..=n).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs())).unwrap();
        a.swap(i, r);
        for r in 0..=n {
            if r != i {
                let f = a[r][i] / a[i][i];
                for j in i..n + 2 {
                    a[r][j] -= f * a[i][j];
                }
            }
        }
    }
    let w: Vec<f64> = (0..=n).map(|i| a[i][n + 1] / a[i][i]).collect();
    let cbb = titik.iter().flat_map(|a| titik.iter().map(move |b| (*a, *b))).map(|(a, b)| c(a, b)).sum::<f64>() / 4096.0;
    // definisi: slope = Cov(Z, Z*) / Var(Z*)
    let kov = (0..n).map(|i| w[i] * cb[i]).sum::<f64>();
    let var = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| w[i] * w[j] * (c(k[i].p, k[j].p) + if i == j { v.nugget } else { 0.0 })).sum::<f64>();
    let kv = cbb - 2.0 * kov + var;
    assert!((e - (0..n).map(|i| w[i] * k[i].kadar).sum::<f64>()).abs() < 1e-6);
    assert!((q.sor as f64 - kov / var).abs() < 1e-6 && (q.kv as f64 - kv).abs() < 1e-6 && (q.ke as f64 - (cbb - kv) / cbb).abs() < 1e-6, "{q:?} {} {kv}", kov / var);
    assert_eq!((q.komposit, q.lubang), (9, 3));
}

/// Sub-blok mendapat kadar blok induknya, dan volumenya mendekati wireframe.
#[test]
fn sub_blok_ikut_induk() {
    use nw_core::kerangka::{Kerangka, bangun};
    let (k, _, w, par) = contoh();
    let o = |sub| Kerangka { asal: [0.0; 3], blok: [10.0; 3], sub, aoi: None, batas: &[], lapangan: None };
    let volume: f64 = w.iter().map(|w| w.volume).sum();
    let galat = |sub| (bangun(&w, None, &o(sub)).unwrap().0.iter().map(|b| b.uk[0] * b.uk[1] * b.uk[2]).sum::<f64>() / volume - 1.0).abs();
    println!("galat volume tanpa sub-blok {:.4}, dibagi 4 {:.4}", galat(0), galat(2));
    assert!(galat(2) < 0.005 && galat(2) <= galat(0));
    let b = bangun(&w, None, &o(2)).unwrap().0;
    let t = tandai(&k, &b, &w, true);
    let x = jalan(Kriging::siapkan_induk(&k, &b, &t, &par, false, Some(([0.0; 3], [10.0; 3]))).unwrap(), 333);
    let mut per = std::collections::HashMap::new();
    for (i, b) in b.iter().enumerate() {
        let e = per.entry((b.domain.clone(), b.p.map(|v| (v / 10.0).floor() as i64))).or_insert(x.hasil[i]);
        assert_eq!(*e, x.hasil[i]);
    }
    assert!(per.len() < b.len());
    // blok utuh ditaksir sama seperti tanpa induk
    let y = jalan(Kriging::siapkan(&k, &b, &t, &par, false).unwrap(), 5000);
    assert!(b.iter().enumerate().filter(|(_, b)| b.uk == [10.0; 3]).all(|(i, _)| (x.hasil[i].unwrap().0 - y.hasil[i].unwrap().0).abs() < 1e-9));
}

/// Validasi silang = kriging titik dengan komposit itu (atau lubangnya) dibuang dari data.
#[test]
fn silang_sama_dengan_membuang_data() {
    use nw_core::kriging::{Sembunyi, Silang};
    let (k, _, w, par) = contoh();
    let t = tandai(&k, &[], &w, true);
    for cara in [Sembunyi::Komposit, Sembunyi::Lubang] {
        let mut s = Silang::siapkan(&k, &t, &par, cara).unwrap();
        while !s.jalan(77) {}
        assert_eq!((s.kemajuan(), s.hasil.len()), (1.0, t.komposit.iter().flatten().count()));
        for d in s.hasil.iter().step_by(97) {
            let sisa: Vec<Komposit> = k.iter().enumerate().filter(|(i, x)| *i != d.i && (cara == Sembunyi::Komposit || x.lubang != k[d.i].lubang)).map(|x| x.1.clone()).collect();
            // blok yang sangat kecil = titik
            let b = vec![Blok { p: k[d.i].p, uk: [1e-9; 3], kadar: None, domain: String::new(), pas: String::new(), density: None }];
            let ts = tandai(&sisa, &b, &w, true);
            let x = jalan(Kriging::siapkan(&sisa, &b, &ts, &par, false).unwrap(), 1);
            match (d.taksir, x.hasil[0]) {
                (Some(a), Some(b)) => assert!((a - b.0).abs() < 1e-5, "{a} {b:?}"),
                (a, b) => assert_eq!(a.is_none(), b.is_none()),
            }
        }
        let r = nw_core::validasi::ringkas(s.hasil.iter()).unwrap();
        println!("{cara:?}: {r:?}");
        assert!(r.r > 0.0 && r.bias().abs() < 0.15);
    }
}

/// Swath: rata-rata berbobot volume seluruh irisan = rata-rata domain di tabel kalibrasi.
#[test]
fn swath_sepakat_dengan_kalibrasi() {
    let (k, b, w, par) = contoh();
    let t = tandai(&k, &b, &w, true);
    let h = hitung(&k, &b, &t, &par).unwrap();
    for (i, d) in h.domain.iter().enumerate() {
        for sumbu in 0..3 {
            let s = nw_core::validasi::swath(&k, &b, &t, &h.nn, &par, Some(i), sumbu, 20.0);
            let v: f64 = s.iter().map(|s| s.volume).sum();
            let m = s.iter().map(|s| s.volume * s.kriging.unwrap_or(0.0)).sum::<f64>() / v;
            assert!((v / d.volume_blok - 1.0).abs() < 1e-12 && (m / d.kal[0].rata_est - 1.0).abs() < 1e-9);
            assert_eq!(s.iter().map(|s| s.n_komposit).sum::<usize>(), t.komposit.iter().filter(|x| **x == Some(i as u16)).count());
        }
    }
}
/// Variogram bersill 1 dan variogram yang sama bersill varians komposit memberi kadar, varians kriging, dan galat baku yang sama.
#[test]
fn varians_kriging_tidak_bergantung_satuan_sill() {
    use nw_core::kriging::{Duga, Sembunyi, Silang};
    let (k, b, w, satu) = contoh();
    let t = tandai(&k, &b, &w, true);
    let mut mutlak = satu.clone();
    for (d, nama) in t.nama.iter().enumerate() {
        let z = (0..k.len()).filter(|&i| t.komposit[i] == Some(d as u16)).map(|i| (k[i].kadar, 1.0));
        let (var, v) = (nw_core::dukungan::rata_var(z).1, &mut mutlak.domain.get_mut(nama).unwrap().vario);
        v.nugget *= var;
        v.struktur.iter_mut().for_each(|s| s.sill *= var);
        assert!((var - 1.0).abs() > 0.1, "contoh harus punya varians selain 1: {var}");
    }
    let silang = |p: &Par| { let mut s = Silang::siapkan(&k, &t, p, Sembunyi::Lubang).unwrap(); while !s.jalan(999) {} s.hasil };
    let (x, y) = (silang(&satu), silang(&mutlak));
    for d in 0..t.nama.len() {
        let r = |l: &[Duga]| nw_core::validasi::ringkas(l.iter().filter(|e| e.domain as usize == d)).unwrap();
        let (a, c) = (r(&x), r(&y));
        println!("{}: galat baku2 {:.3}, {:.3}", t.nama[d], a.baku, c.baku);
        assert!((a.baku / c.baku - 1.0).abs() < 1e-5 && (a.rmse - c.rmse).abs() < 1e-9);
    }
    let blok = |p: &Par| jalan(Kriging::siapkan(&k, &b, &t, p, false).unwrap(), 999);
    let (x, y) = (blok(&satu), blok(&mutlak));
    for (a, c) in x.mutu.iter().zip(&y.mutu).filter_map(|m| Some((m.0.as_ref()?, m.1.as_ref()?))) {
        assert!((a.kv / c.kv - 1.0).abs() < 1e-4 && (a.ke - c.ke).abs() < 1e-5 && (a.sor - c.sor).abs() < 1e-5);
    }
}
