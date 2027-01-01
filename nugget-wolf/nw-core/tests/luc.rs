//! Uniform conditioning dan LUC pada endapan fiktif di `contoh/` dan pada data kecil.
use nw_core::data::{self, Blok, Komposit, Peta, Tabel};
use nw_core::hitung::{Hasil, Par, Tanda, hitung, tandai};
use nw_core::luc::{HasilLuc, Luc};

fn jalan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, h: &Hasil, n: usize) -> HasilLuc {
    let mut s = Luc::siapkan(k, b, t, par, h, None, Some(40.0)).unwrap();
    while !s.jalan(n) {}
    assert_eq!(s.kemajuan(), 1.0);
    s.selesai()
}
fn contoh() -> (Vec<Komposit>, Vec<Blok>, Par) {
    let f = |n: &str| std::fs::read(format!("{}/../contoh/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let t = Tabel::baca(&f("komposit.csv")).unwrap();
    let k = data::komposit(&t, &Peta::komposit(&t)).unwrap().0;
    let t = Tabel::baca(&f("block_model.csv")).unwrap();
    let b = data::blok(&t, &Peta::blok(&t), None).unwrap().0;
    let mut par: Par = serde_json::from_slice(&f("parameter.nwolf.json")).unwrap();
    par.dari_wireframe = false;
    (k, b, par)
}

#[test]
fn contoh_luc() {
    let (k, b, par) = contoh();
    let t = tandai(&k, &b, &[], false);
    let h = hitung(&k, &b, &t, &par).unwrap();
    let w = std::time::Instant::now();
    let s = jalan(&k, &b, &t, &par, &h, 50);
    println!("{} panel {:?} dalam {:.2} detik, kasar {:.2}", s.panel.len(), s.kali, w.elapsed().as_secs_f64(), s.kasar);
    for (d, hd) in s.domain.iter().zip(&h.domain) {
        println!("{} panel {} isi {} r {:.3} s {:.3} rata panel {:.3} kriging {:.3}", d.nama, d.panel, d.isi, d.r, d.s, d.rata_panel, d.rata_kriging);
        for (i, c) in s.cutoff.iter().enumerate().step_by(2) {
            println!("  zc {c}: ton uc {:.0} luc {:.0} smu {:.0} krig {:.0} | kadar {:.2} {:.2} {:.2} {:.2}", d.uc[i].ton / 1e3, d.luc[i].ton / 1e3, hd.kurva.smu[i].ton / 1e3, hd.kurva.kriging[i].ton / 1e3, d.uc[i].kadar(), d.luc[i].kadar(), hd.kurva.smu[i].kadar(), hd.kurva.kriging[i].kadar());
            assert!((d.uc[i].ton - d.luc[i].ton).abs() < 0.02 * d.uc[0].ton && (d.uc[i].metal - d.luc[i].metal).abs() < 0.03 * d.uc[0].metal);
        }
        assert!(d.uc.windows(2).all(|w| w[1].ton <= w[0].ton && w[1].metal <= w[0].metal));
        assert!((d.uc[0].kadar() / d.rata_panel - 1.0).abs() < 1e-6 && (d.rata_panel / d.rata_kriging - 1.0).abs() < 0.05);
        // tonase dan kadar UC dekat dengan teori SMU seluruh domain
        assert!(d.uc.iter().zip(&hd.kurva.smu).all(|(a, b)| (a.ton - b.ton).abs() < 0.08 * d.uc[0].ton));
    }
    // tonase sama dengan kriging; setiap blok berkadar punya LUC
    assert!((s.uc[0].ton / h.total.kriging[0].ton - 1.0).abs() < 1e-9);
    assert!((0..b.len()).all(|i| s.blok[i].is_finite() == h.nn[i].is_finite()));
    // rata-rata LUC = kadar panel, juga secara keseluruhan
    let vol = |i: usize| b[i].uk[0] * b[i].uk[1] * b[i].uk[2] * b[i].density.unwrap_or(par.domain[&t.nama[t.blok[i].unwrap() as usize]].density);
    let (q, m) = (0..b.len()).filter(|&i| s.blok[i].is_finite()).fold((0.0, 0.0), |a, i| (a.0 + vol(i) * s.blok[i] as f64, a.1 + vol(i)));
    let panel: f64 = s.panel.iter().map(|p| p.ton * p.kadar).sum::<f64>() / m;
    assert!((q / m / panel - 1.0).abs() < 1e-6, "{} lawan {panel}", q / m);
    // hasil tidak tergantung jumlah panel per langkah
    assert_eq!(s.uc, jalan(&k, &b, &t, &par, &h, 1).uc);
    // panel satu SMU: LUC = taksiran panel itu sendiri
    let mut satu = par.clone();
    satu.luc.panel = Some([1; 3]);
    let x = jalan(&k, &b, &t, &satu, &h, 5000);
    assert!(x.panel.iter().all(|p| p.smu == 1));
    // information effect: teori dan UC turun bersama; rata-rata panel tetap
    let mut info = par.clone();
    info.info = Some([10.0, 10.0, 5.0]);
    let hi = hitung(&k, &b, &t, &info).unwrap();
    let y = jalan(&k, &b, &t, &info, &hi, 5000);
    for ((d, hd), lama) in y.domain.iter().zip(&hi.domain).zip(&s.domain) {
        println!("{} f {:.3} info {:?} r {:.3} s {:.3}: beda ton terbesar {:.3}, tanpa info {:.3}", d.nama, hd.f, hd.info, d.r, d.s, d.uc.iter().zip(&hd.kurva.info).map(|(a, b)| (a.ton - b.ton).abs() / d.uc[0].ton).fold(0.0, f64::max), lama.uc.iter().zip(&hd.kurva.smu).map(|(a, b)| (a.ton - b.ton).abs() / d.uc[0].ton).fold(0.0, f64::max));
        assert!(d.r < lama.r && hd.info.unwrap().0 < hd.f && hd.kurva.smu == h.domain.iter().find(|x| x.nama == hd.nama).unwrap().kurva.smu);
        assert!((d.uc[0].kadar() / d.rata_panel - 1.0).abs() < 1e-6 && d.uc.iter().zip(&hd.kurva.info).all(|(a, b)| (a.ton - b.ton).abs() < 0.08 * d.uc[0].ton));
        // metal di atas cut-off tinggi berkurang
        assert!(d.uc[12].metal < lama.uc[12].metal && hd.kurva.info[12].metal < hd.kurva.smu[12].metal, "{}", d.nama);
    }
    assert!(nw_core::lapor::ringkasan(&hi, &info).contains("INFORMATION EFFECT") && !nw_core::lapor::ringkasan(&h, &par).contains("INFORMATION EFFECT"));
    satu.luc.panel = Some([0, 1, 1]);
    assert!(Luc::siapkan(&k, &b, &t, &satu, &h, None, None).is_err());
}

/// SMU yang dibagi menjadi sub-blok, dan panel yang hanya terisi sebagian, memberi angka yang sama dengan SMU utuhnya.
#[test]
fn sub_blok_dan_panel_sebagian() {
    let k: Vec<Komposit> = (0..64).map(|i| Komposit { p: [(i % 8) as f64 * 10.0, (i / 8) as f64 * 10.0, 0.0], kadar: 0.3 + ((i * 29) % 64) as f64 / 12.0, domain: String::new(), lubang: String::new() }).collect();
    let mut utuh = vec![];
    for y in 0..7 {
        for x in 0..7 - (y % 2) {
            let p = [x as f64 * 10.0 + 5.0, y as f64 * 10.0 + 5.0, 0.0];
            utuh.push(Blok { p, uk: [10.0; 3], kadar: Some(1.0 + ((x * 5 + y * 3) % 11) as f64 / 7.0), domain: String::new(), pas: String::new(), density: None });
        }
    }
    // SMU ke-3 dan ke-10 dipecah delapan
    let mut pecah = vec![];
    for (i, b) in utuh.iter().enumerate() {
        if i != 3 && i != 10 {
            pecah.push(b.clone());
            continue;
        }
        for q in 0..8 {
            let d = [q & 1, q >> 1 & 1, q >> 2].map(|v| v as f64 * 5.0 - 2.5);
            pecah.push(Blok { p: [0, 1, 2].map(|j| b.p[j] + d[j]), uk: [5.0; 3], ..b.clone() });
        }
    }
    let mut par = Par { smu: [10.0; 3], ..Default::default() };
    par.luc.panel = Some([3, 3, 1]);
    let v = &mut par.domain.entry("Semua".into()).or_default().vario;
    v.nugget = 0.2;
    v.struktur[0].sill = 1.0;
    v.struktur[0].range = [40.0; 3];
    let hasil = |b: &[Blok]| {
        let t = tandai(&k, b, &[], false);
        jalan(&k, b, &t, &par, &hitung(&k, b, &t, &par).unwrap(), 100)
    };
    let (a, b) = (hasil(&utuh), hasil(&pecah));
    assert_eq!(a.panel.len(), 9);
    assert!(a.panel.iter().any(|p| p.smu < 9 && p.smu > 0) && a.panel.iter().zip(&b.panel).all(|(a, b)| a.smu == b.smu && (a.ton - b.ton).abs() < 1e-6));
    assert!(a.panel.iter().zip(&b.panel).all(|(a, b)| (a.kadar - b.kadar).abs() < 0.01), "titik diskretisasi sedikit berbeda");
    // delapan sub-blok satu SMU mendapat satu kadar
    let i = pecah.iter().position(|b| b.uk[0] == 5.0).unwrap();
    assert!((i..i + 8).all(|j| b.blok[j] == b.blok[i]) && (b.blok[i] - a.blok[3]).abs() < 0.02);
    assert_eq!((a.kasar, b.kasar), (0.0, 0.0));
}

/// Endapan buatan yang kadar SMU sebenarnya diketahui: lognormal dari kosinus acak, di lokasi bor contoh. Kriging yang terlalu halus salah
/// menaksir tonase di atas cut-off tinggi; UC dan LUC dari data yang sama harus lebih dekat ke kenyataan.
#[test]
fn lebih_dekat_ke_kenyataan_daripada_kriging_halus() {
    let (k0, b0, mut par) = contoh();
    let t = tandai(&k0, &b0, &[], false);
    let mut b: Vec<Blok> = b0.iter().zip(&t.blok).filter(|(_, d)| **d == Some(0)).map(|(b, _)| b.clone()).collect();
    let mut s = 777u64;
    let mut u = move || { s = s.wrapping_add(0x9E3779B97F4A7C15); let mut z = s; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 };
    let (s2, n) = (0.6f64, 0.35f64);
    let p = par.domain.get_mut("VN_01").unwrap();
    let c = |r: f64| ((s2 * r).exp() - 1.0) / (s2.exp() - 1.0);
    p.vario.nugget = 1.0 - c(1.0 - n);
    p.vario.struktur[0].sill = c(1.0 - n);
    let rg = [140.0, 81.0, 15.0];
    p.vario.struktur[0].range = rg.map(|r| r * 0.9);
    p.top_cut = None;
    p.pas = vec![nw_core::kriging::Pas { radius: 4.0, min: 3, maks: 40, per_lubang: 0 }];
    let sb = p.vario.sumbu();
    const M: usize = 6;
    let (mut galat, mut r, mut varian) = ([[0.0; 3]; 2], [0.0; 2], [0.0; 2]);
    for _ in 0..M {
        let mut g = || (-2.0 * (1.0 - u()).ln()).sqrt() * (std::f64::consts::TAU * u()).cos();
        let om: Vec<([f64; 3], f64)> = (0..400).map(|_| { let q = g().abs().max(1e-9); let w = [0, 1, 2].map(|i| g() / q * 3.0 / rg[i]); ([0, 1, 2].map(|d| (0..3).map(|i| sb[i][d] * w[i]).sum()), g() * 50.0) }).collect();
        let f = |p: [f64; 3]| om.iter().map(|(w, a)| (w[0] * p[0] + w[1] * p[1] + w[2] * p[2] + a).cos()).sum::<f64>() * (2.0f64 / 400.0).sqrt();
        let k: Vec<Komposit> = k0.iter().filter(|k| k.domain == "VN_01").map(|k| { let mut k = k.clone(); k.kadar = 2.0 * (s2.sqrt() * ((1.0 - n).sqrt() * f(k.p) + n.sqrt() * g()) - s2 / 2.0).exp(); k }).collect();
        let benar: Vec<f64> = b.iter().map(|b| (0..8).map(|q| [q & 1, q >> 1 & 1, q >> 2]).map(|q| 2.0 * (s2.sqrt() * (1.0 - n).sqrt() * f([0, 1, 2].map(|i| b.p[i] + (q[i] as f64 - 0.5) / 2.0 * b.uk[i])) - s2 / 2.0 * (1.0 - n)).exp()).sum::<f64>() / 8.0).collect();
        let t = tandai(&k, &b, &[], false);
        let mut kr = nw_core::kriging::Kriging::siapkan(&k, &b, &t, &par, false).unwrap();
        while !kr.jalan(5000) {}
        kr.tulis(&mut b);
        let h = hitung(&k, &b, &t, &par).unwrap();
        let x = jalan(&k, &b, &t, &par, &h, 5000);
        let est: Vec<f64> = b.iter().map(|b| b.kadar.unwrap()).collect();
        let luc: Vec<f64> = x.blok.iter().map(|v| *v as f64).collect();
        let ton = |z: &[f64], c: f64| z.iter().filter(|z| **z >= c).count() as f64 / z.len() as f64;
        for (j, zc) in [2.0, 3.0].into_iter().enumerate() {
            let i = x.cutoff.iter().position(|c| *c == zc).unwrap();
            let sebenar = ton(&benar, zc);
            for (g, v) in galat[j].iter_mut().zip([ton(&est, zc), x.uc[i].ton / x.uc[0].ton, ton(&luc, zc)]) {
                *g += (v / sebenar - 1.0).abs() / M as f64;
            }
        }
        let rv = |z: &[f64]| { let m = z.iter().sum::<f64>() / z.len() as f64; (m, z.iter().map(|z| (z - m).powi(2)).sum::<f64>()) };
        let (mb, vb) = rv(&benar);
        for (j, z) in [&est, &luc].into_iter().enumerate() {
            let (m, v) = rv(z);
            varian[j] += v / vb / M as f64;
            r[j] += z.iter().zip(&benar).map(|(a, b)| (a - m) * (b - mb)).sum::<f64>() / (v * vb).sqrt() / M as f64;
        }
    }
    println!("galat tonase kriging, UC, LUC: 2 g/t {:.3?}, 3 g/t {:.3?}; varians / benar kriging {:.2}, LUC {:.2}; korelasi kriging {:.3}, LUC {:.3}", galat[0], galat[1], varian[0], varian[1], r[0], r[1]);
    assert!(galat[1][1] < 0.6 * galat[1][0] && galat[1][2] < 0.6 * galat[1][0]);
    assert!((0.8..1.25).contains(&varian[1]) && varian[0] < 0.8);
    assert!(r[1] > r[0] - 0.1);
}
