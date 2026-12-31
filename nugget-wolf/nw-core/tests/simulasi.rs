//! Simulasi pada endapan fiktif di `contoh/` dan pada data kecil yang jawabannya diketahui.
use nw_core::data::{self, Blok, Komposit, Peta, Tabel};
use nw_core::hitung::{Hasil, Par, Tanda, hitung, tandai};
use nw_core::simulasi::{CaraSim, HasilSim, Simulasi};

fn jalan(k: &[Komposit], b: &[Blok], t: &Tanda, par: &Par, h: &Hasil, n: usize) -> HasilSim {
    let mut s = Simulasi::siapkan(k, b, t, par, h).unwrap();
    while !s.jalan(n) {}
    assert_eq!(s.kemajuan(), 1.0);
    s.hasil()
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
fn contoh_simulasi() {
    contoh_dengan(CaraSim::TurningBands);
}
#[test]
fn contoh_simulasi_sgs() {
    contoh_dengan(CaraSim::Sgs);
}
fn contoh_dengan(cara: CaraSim) {
    let (k, b, mut par) = contoh();
    assert_eq!(par.simulasi, Default::default(), "berkas parameter 0.1 tetap terbaca");
    par.simulasi.cara = cara;
    let t = tandai(&k, &b, &[], false);
    let h = hitung(&k, &b, &t, &par).unwrap();
    let w = std::time::Instant::now();
    let s = jalan(&k, &b, &t, &par, &h, 500);
    println!("{} blok: {:.1} detik", b.len(), w.elapsed().as_secs_f64());
    for (d, hd) in s.domain.iter().zip(&h.domain) {
        println!("{} nisbah {:.3} f {:.3}", d.nama, d.nisbah, d.f);
        for (i, c) in s.cutoff.iter().enumerate().step_by(4) {
            println!("  zc {c}: ton {:.0?} SMU {:.0}  kadar {:.2?} SMU {:.2}", d.rentang[i].ton.map(|x| x / 1e3), hd.kurva.smu[i].ton / 1e3, d.rentang[i].kadar, hd.kurva.smu[i].kadar());
        }
        assert!(d.rentang.iter().all(|r| r.ton[0] <= r.ton[1] && r.ton[1] <= r.ton[2]));
    }
    // blok: P10 <= P50 <= P90, dan rata-ratanya searah dengan kriging
    let ada: Vec<usize> = (0..b.len()).filter(|&i| s.blok[i][0].is_finite()).collect();
    assert_eq!(ada.len(), h.nn.iter().filter(|n| n.is_finite()).count());
    assert!(ada.iter().all(|&i| s.blok[i][1] <= s.blok[i][2] && s.blok[i][2] <= s.blok[i][3]));
    let n = ada.len() as f64;
    let (x, y): (Vec<f64>, Vec<f64>) = ada.iter().map(|&i| (s.blok[i][0] as f64, b[i].kadar.unwrap())).unzip();
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let kov = |a: &[f64], ma: f64, b: &[f64], mb: f64| a.iter().zip(b).map(|(a, b)| (a - ma) * (b - mb)).sum::<f64>();
    let r = kov(&x, mx, &y, my) / (kov(&x, mx, &x, mx) * kov(&y, my, &y, my)).sqrt();
    println!("korelasi rata-rata simulasi dan kriging {r:.3}, rata-rata {mx:.3} lawan {my:.3}");
    assert!(r > 0.8);
}

/// Benih sama = angka sama, berapa pun blok per langkah; benih lain = angka lain.
#[test]
fn bisa_diulang() {
    CaraSim::SEMUA.map(diulang);
}
fn diulang(cara: CaraSim) {
    let (k, b, mut par) = contoh();
    par.simulasi.cara = cara;
    let b: Vec<Blok> = b.into_iter().step_by(25).collect();
    par.simulasi.realisasi = 20;
    let t = tandai(&k, &b, &[], false);
    let h = hitung(&k, &b, &t, &par).unwrap();
    let x = jalan(&k, &b, &t, &par, &h, 7);
    let y = jalan(&k, &b, &t, &par, &h, 1000);
    assert_eq!(x.total, y.total);
    par.simulasi.benih = 2;
    assert_ne!(jalan(&k, &b, &t, &par, &h, 1000).total, x.total);
    par.simulasi.realisasi = 5;
    assert!(Simulasi::siapkan(&k, &b, &t, &par, &h).is_err());
}

/// Tanpa nugget, blok kecil tepat di komposit harus mengembalikan kadar komposit itu di semua realisasi.
#[test]
fn data_bor_terjaga() {
    let k: Vec<Komposit> = (0..60).map(|i| Komposit { p: [(i % 6) as f64 * 20.0, (i / 6) as f64 * 20.0, 0.0], kadar: 0.5 + ((i * 37) % 60) as f64 / 10.0, domain: String::new(), lubang: String::new() }).collect();
    let b: Vec<Blok> = k.iter().map(|k| Blok { p: k.p, uk: [0.01; 3], kadar: Some(k.kadar + 0.01 * k.p[0]), domain: String::new(), pas: String::new(), density: None }).collect();
    let mut par = Par { smu: [0.01; 3], ..Default::default() };
    let v = &mut par.domain.entry("Semua".into()).or_default().vario;
    v.struktur[0].sill = 1.0;
    v.struktur[0].range = [60.0; 3];
    let t = tandai(&k, &b, &[], false);
    let h = hitung(&k, &b, &t, &par).unwrap();
    for cara in CaraSim::SEMUA {
        par.simulasi.cara = cara;
        let s = jalan(&k, &b, &t, &par, &h, 100);
        for (k, s) in k.iter().zip(&s.blok) {
            assert!((s[1] as f64 - k.kadar).abs() < 0.12 && (s[3] as f64 - k.kadar).abs() < 0.12, "{cara:?}: {} lawan {s:?}", k.kadar);
        }
    }
}

/// Banyak endapan buatan pada lokasi bor contoh; medannya dibuat dengan cara lain (kosinus acak), jadi kadar blok sebenarnya diketahui.
/// Satu endapan bisa menyimpang jauh (nisbah varians 0,7 sampai 1,3 kali target), maka yang dinilai rata-ratanya.
#[test]
fn jujur_pada_banyak_endapan() {
    jujur(CaraSim::TurningBands);
}
#[test]
fn sgs_jujur_pada_banyak_endapan() {
    jujur(CaraSim::Sgs);
}
fn jujur(cara: CaraSim) {
    let (k0, b0, par0) = contoh();
    let t = tandai(&k0, &b0, &[], false);
    let b: Vec<Blok> = b0.iter().zip(&t.blok).filter(|(_, d)| **d == Some(0)).map(|(b, _)| b.clone()).step_by(8).collect();
    let mut s = 12345u64;
    let mut u = move || { s = s.wrapping_add(0x9E3779B97F4A7C15); let mut z = s; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 };
    let mut par = par0.clone();
    par.simulasi.realisasi = 40;
    par.simulasi.cara = cara;
    let p = par.domain.get_mut("VN_01").unwrap();
    let (s2, n) = (0.6f64, 0.35f64);
    // kovarians kadar lognormal eksponensial: bentuk dan nugget dicocokkan kasar
    let c = |r: f64| ((s2 * r).exp() - 1.0) / (s2.exp() - 1.0);
    p.vario.nugget = 1.0 - c(1.0 - n);
    p.vario.struktur[0].sill = c(1.0 - n);
    let rg = [140.0, 81.0, 15.0];
    let lam = (60..=100).map(|l| l as f64 / 100.0).min_by(|a, b| { let g = |l: f64| (0..30).map(|i| i as f64 / 30.0).map(|h| (c((1.0 - n) * (-3.0 * h).exp()) - c(1.0 - n) * (-3.0 * h / l).exp()).powi(2)).sum::<f64>(); g(*a).total_cmp(&g(*b)) }).unwrap();
    p.vario.struktur[0].range = rg.map(|r| r * lam);
    let sb = p.vario.sumbu();
    let (mut rn, mut bias, mut dalam, mut semua, mut ton) = (0.0, 0.0, 0.0, 0.0, 0.0);
    const M: usize = 20;
    for _ in 0..M {
        let mut g = || (-2.0 * (1.0 - u()).ln()).sqrt() * (std::f64::consts::TAU * u()).cos();
        let om: Vec<([f64; 3], f64)> = (0..600).map(|_| { let q = g().abs().max(1e-9); let w = [0, 1, 2].map(|i| g() / q * 3.0 / rg[i]); ([0, 1, 2].map(|d| (0..3).map(|i| sb[i][d] * w[i]).sum()), g() * 50.0) }).collect();
        let f = |p: [f64; 3]| om.iter().map(|(w, a)| (w[0] * p[0] + w[1] * p[1] + w[2] * p[2] + a).cos()).sum::<f64>() * (2.0f64 / 600.0).sqrt();
        let k: Vec<Komposit> = k0.iter().filter(|k| k.domain == "VN_01").map(|k| { let mut k = k.clone(); k.kadar = 2.0 * (s2.sqrt() * ((1.0 - n).sqrt() * f(k.p) + n.sqrt() * g()) - s2 / 2.0).exp(); k }).collect();
        let t = tandai(&k, &b, &[], false);
        let h = hitung(&k, &b, &t, &par).unwrap();
        let benar: Vec<f64> = b.iter().map(|b| (0..27).map(|q| [q % 3, q / 3 % 3, q / 9]).map(|q| 2.0 * (s2.sqrt() * (1.0 - n).sqrt() * f([0, 1, 2].map(|i| b.p[i] + (q[i] as f64 - 1.0) / 3.0 * b.uk[i])) - s2 / 2.0 * (1.0 - n)).exp()).sum::<f64>() / 27.0).collect();
        let r = jalan(&k, &b, &t, &par, &h, 5000);
        let m = benar.iter().sum::<f64>() / benar.len() as f64;
        rn += r.domain[0].nisbah / r.domain[0].f / M as f64;
        bias += r.domain[0].rentang[0].kadar[1] / m / M as f64;
        for (z, s) in benar.iter().zip(&r.blok) { dalam += (*z >= s[1] as f64 && *z <= s[3] as f64) as u8 as f64; semua += 1.0; }
        // tonase di atas 2 g/t
        let i = r.cutoff.iter().position(|c| *c == 2.0).unwrap();
        let tb = benar.iter().zip(&b).filter(|(z, _)| **z >= 2.0).map(|(_, b)| b.uk[0] * b.uk[1] * b.uk[2] * 2.5).sum::<f64>();
        let q = r.domain[0].rentang[i].ton;
        ton += (tb >= q[0] && tb <= q[2]) as u8 as f64 / M as f64;
    }
    println!("nisbah/f {rn:.3}, rata-rata simulasi/benar {bias:.3}, di dalam P10-P90: blok {:.3}, tonase 2 g/t {ton:.2}", dalam / semua);
    assert!((rn - 1.0).abs() < 0.1 && (bias - 1.0).abs() < 0.04);
    // semestinya 0,80; sedikit kurang karena histogram dan variogram dianggap pasti
    assert!((0.70..0.86).contains(&(dalam / semua)) && ton >= 0.5);
}

/// Target f tidak boleh bergantung pada blok mana yang kebetulan pertama: sub-blok memakai f ukurannya sendiri, dibobot volume.
#[test]
fn target_f_dengan_sub_blok() {
    let (k, b, mut par) = contoh();
    par.simulasi.realisasi = 20;
    let (mut b, mut pecah): (Vec<Blok>, Vec<Blok>) = (b.into_iter().step_by(25).collect(), vec![]);
    let v = &par.domain[&b[0].domain].vario;
    let (induk, anak) = (v.faktor_f(b[0].uk), v.faktor_f(b[0].uk.map(|u| u / 4.0)));
    assert!(anak > induk + 0.02);
    let a = b.remove(0);
    pecah.extend((0..64).map(|q| Blok { p: [0, 1, 2].map(|d| a.p[d] + a.uk[d] * ([q % 4, q / 4 % 4, q / 16][d] as f64 - 1.5) / 4.0), uk: a.uk.map(|u| u / 4.0), ..a.clone() }));
    let n = b.iter().filter(|x| x.domain == a.domain).count() as f64;
    for depan in [true, false] {
        let b: Vec<Blok> = if depan { pecah.iter().chain(&b).cloned().collect() } else { b.iter().chain(&pecah).cloned().collect() };
        let t = tandai(&k, &b, &[], false);
        let h = hitung(&k, &b, &t, &par).unwrap();
        let s = jalan(&k, &b, &t, &par, &h, 1000);
        let f = s.domain.iter().find(|d| d.nama == a.domain).unwrap().f;
        assert!((f - (induk * n + anak) / (n + 1.0)).abs() < 1e-9, "sub-blok di depan {depan}: {f}, induk {induk}, sub-blok {anak}");
    }
}
