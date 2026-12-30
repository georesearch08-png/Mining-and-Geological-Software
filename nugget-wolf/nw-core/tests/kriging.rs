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
    let l = nw_core::lapor::blok(&b, &t, &h, Some(&s));
    assert!(l.lines().all(|l| l.split(',').count() == 14) && l.lines().count() == b.len() + 1);
}

/// Sesudah Setel otomatis, pass yang masih terlalu beragam tidak lagi disuruh menambah maksimum komposit: itu sudah dicoba semua.
#[test]
fn saran_sesudah_setel() {
    let s = Putusan::TerlaluBeragam.saran_sesudah(true);
    assert!(s.contains("per lubang") && s.contains("radius") && !s.starts_with("Tambah jumlah maksimum"));
    assert_eq!(Putusan::TerlaluBeragam.saran_sesudah(false), Putusan::TerlaluBeragam.saran());
    assert_eq!(Putusan::TerlaluHalus.saran_sesudah(true), Putusan::TerlaluHalus.saran());
}
