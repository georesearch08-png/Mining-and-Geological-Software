//! Alur penuh pada endapan fiktif di `contoh/`, yang kadar blok sebenarnya diketahui.
use nw_core::data::{self, Peta, Tabel};
use nw_core::hitung::{Par, Putusan, hitung, tandai};
use nw_core::padat::Padat;
use nw_core::{lapor, mesh};

fn baca(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../contoh/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn contoh_lengkap() {
    let t = Tabel::baca(&baca("komposit.csv")).unwrap();
    let (k, ck) = data::komposit(&t, &Peta::komposit(&t)).unwrap();
    let t = Tabel::baca(&baca("block_model.csv")).unwrap();
    let (b, _) = data::blok(&t, &Peta::blok(&t), None).unwrap();
    let par: Par = serde_json::from_slice(&baca("parameter.nwolf.json")).unwrap();
    let berkas: Vec<_> = ["VN_01.obj", "VN_02.obj"].map(|n| (n.to_string(), baca(n))).into();
    let w: Vec<Padat> = mesh::baca(&berkas, true).unwrap().0.iter().map(Padat::baru).collect();
    assert!(w.iter().all(|w| w.tepi_terbuka == 0));
    assert!(ck.di_bawah_deteksi > 0 && ck.tanpa_kadar == 0);

    // domain dari wireframe harus sama dengan kolom domain
    let (a, c) = (tandai(&k, &b, &w, true), tandai(&k, &b, &w, false));
    assert_eq!((a.beda, a.rangkap), (0, 0));
    assert_eq!((&a.nama, &a.komposit, &a.blok), (&c.nama, &c.komposit, &c.blok));
    assert!(a.komposit.iter().any(|d| d.is_none()), "waste tidak ikut domain");

    let h = hitung(&k, &b, &a, &par).unwrap();
    assert!(h.lewat.is_empty());
    let benar = Tabel::baca(&[b"A,B,C,".to_vec(), baca("kadar_blok_sebenarnya.csv").iter().flat_map(|c| if *c == b'\n' { b"\n,,,".to_vec() } else { vec![*c] }).collect()].concat()).unwrap();
    for (i, d) in h.domain.iter().enumerate() {
        let z: Vec<f64> = benar.baris.iter().filter(|r| r[3] == d.nama).map(|r| r[4].parse().unwrap()).collect();
        println!("{} f {:.3} r {:.3} vol blok {:.0} wireframe {:.0}", d.nama, d.f, d.r, d.volume_blok, w[i].volume);
        for x in &d.kal {
            println!("  pass {:?}: {} blok, bias {:+.1}%, nisbah {:.3}, {}", x.pas, x.blok, 100.0 * x.bias(), x.nisbah, x.putusan.teks());
        }
        let n = z.len() as f64;
        // cut-off dinormalkan ke rata-rata masing-masing: yang diuji bentuk kurvanya (change of support), bukan mutu sampling bor
        let skala = z.iter().sum::<f64>() / n / d.kal[0].rata_nn;
        println!("  rata-rata benar / NN {skala:.3}");
        let (mut g_smu, mut g_ok, mut g_nn) = (0.0f64, 0.0f64, 0.0f64);
        for (j, c) in h.cutoff.iter().enumerate() {
            let t = z.iter().filter(|z| **z >= c * skala).count() as f64 / n;
            let (s, o, p) = (d.kurva.smu[j].ton / d.kurva.smu[0].ton, d.kurva.kriging[j].ton / d.kurva.kriging[0].ton, d.kurva.nn[j].ton / d.kurva.nn[0].ton);
            println!("  zc {c:.2}: tonase benar {t:.3} SMU {s:.3} kriging {o:.3} NN {p:.3}");
            g_smu += (s - t).abs();
            g_ok += (o - t).abs();
            g_nn += (p - t).abs();
        }
        let m = h.cutoff.len() as f64;
        println!("  galat rata-rata tonase: SMU {:.3}, kriging {:.3}, NN {:.3}", g_smu / m, g_ok / m, g_nn / m);
        assert!((d.volume_blok / w[i].volume - 1.0).abs() < 0.03);
        assert!(g_smu / m < 0.04 && g_smu < 0.6 * g_nn, "teori SMU harus dekat dengan kadar blok sebenarnya");
        // metal pada cut-off nol sama untuk teori dan nearest neighbour
        assert!((d.kurva.smu[0].metal / d.kurva.nn[0].metal - 1.0).abs() < 1e-6);
        // pass terakhir contoh ini memakai 24 komposit: harus tertangkap terlalu halus
        assert_eq!(d.kal.last().unwrap().putusan, Putusan::TerlaluHalus);
    }
    // angka laporan dikunci: exe Windows dan HTML harus menghasilkan berkas yang sama persis
    let l = lapor::ringkasan(&h, &par);
    let acuan = format!("{}/tests/acuan_ringkasan.csv", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("NW_TULIS_ACUAN").is_some() {
        std::fs::write(&acuan, &l).unwrap();
    }
    assert_eq!(l, std::fs::read_to_string(&acuan).unwrap().replace("\r\n", "\n"));
    // kadar persen: laporan menyebut unsurnya dan metal ditulis dalam ton (ton x kadar / 100)
    let ni = Par { unsur: "Ni".into(), persen: true, ..par.clone() };
    let p = lapor::ringkasan(&h, &ni);
    assert!(p.contains("\nUnsur,Ni,%\n") && p.contains("Metal kriging (t),") && !p.contains("(g)"));
    let total = |l: &str| l.lines().find(|b| b.starts_with("TOTAL,0,")).unwrap().split(',').map(|v| v.parse::<f64>().unwrap_or(0.0)).collect::<Vec<_>>();
    let (g, t) = (total(&l), total(&p));
    assert!(g[4] > 0.0 && (t[4] / (g[2] * g[3] / 100.0) - 1.0).abs() < 1e-12 && t[2] == g[2] && t[3] == g[3]);
}

#[test]
fn data_kurang_dan_variogram_kosong() {
    let t = Tabel::baca(b"X,Y,Z,AU\n1,1,1,2\n5,5,5,3\n9,9,9,4").unwrap();
    let (k, _) = data::komposit(&t, &Peta::komposit(&t)).unwrap();
    let (b, _) = data::blok(&t, &Peta::blok(&t), None).unwrap();
    let a = tandai(&k, &b, &[], false);
    assert_eq!(a.nama, ["Semua"]);
    let mut par = Par::default();
    assert!(hitung(&k, &b, &a, &par).unwrap_err().contains("variogram belum diisi"));
    let v = &mut par.domain.entry("Semua".into()).or_default().vario;
    v.struktur[0].sill = 1.0;
    v.struktur[0].range = [20.0; 3];
    let h = hitung(&k, &b, &a, &par).unwrap();
    assert_eq!((h.domain[0].kal.len(), h.domain[0].kal[0].putusan), (1, Putusan::DataKurang));
    assert_eq!(h.nn, [2.0, 3.0, 4.0]);
}
