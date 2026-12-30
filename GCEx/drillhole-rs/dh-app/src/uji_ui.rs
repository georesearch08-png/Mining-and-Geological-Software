//! Uji jendela tanpa layar: dilukis lewat `egui::Context::run_ui`, diklik lewat teks yang tampil.
use crate::{App, Jalur, Tab, awal, tema};
use eframe::egui::{self, Event, PointerButton, Pos2, Shape};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

struct Meja {
    a: App,
    ctx: egui::Context,
    ukuran: egui::Vec2,
    waktu: f64,
}
/// Kata yang ada di teks Indonesia `kamus.tsv` tetapi tidak pernah ada di teks Inggrisnya.
fn kata_indonesia() -> &'static HashSet<String> {
    static K: OnceLock<HashSet<String>> = OnceLock::new();
    K.get_or_init(|| {
        let kata = |i: usize| include_str!("kamus.tsv").lines().filter_map(move |l| l.split('\t').nth(i)).flat_map(|t| t.split(|c: char| !c.is_alphanumeric() && c != '_')).map(str::to_lowercase).filter(|k| k.len() > 1).collect::<HashSet<_>>();
        &kata(0) - &kata(1)
    })
}
/// Teks yang tampil saat bahasanya Inggris tidak boleh lagi berisi kata Indonesia; kalau ada, terjemahannya belum ada di `kamus.tsv`.
/// `DH_INGGRIS=1 cargo test -p dh-app` menjalankan semua uji jendela dalam bahasa Inggris.
fn periksa_inggris(t: &str) {
    let asing = t.split(|c: char| !c.is_alphanumeric() && c != '_').find(|k| **k != k.to_uppercase() && kata_indonesia().contains(&k.to_lowercase()));
    // nama dari data, dan syarat penggunaan yang naskahnya sudah dua bahasa
    let apa_adanya = ["GC-Ex - SYARAT", "Skenario A", "Peta latihan", "› Geologi", "bukan.kunci", "GC-Ex Lisensi HA"].iter().any(|x| t.contains(x));
    assert!(asing.is_none() || apa_adanya, "belum diterjemahkan ({}): {t}", asing.unwrap());
}
fn utara() -> &'static str {
    ["U", "N"][crate::bahasa::kini()]
}
impl Meja {
    fn baru() -> Meja {
        if std::env::var_os("DH_INGGRIS").is_some() {
            crate::bahasa::setel(1);
        }
        let ctx = egui::Context::default();
        tema::pasang(&ctx);
        Meja { a: App::default(), ctx, ukuran: egui::vec2(1480.0, 900.0), waktu: 0.0 }
    }
    fn latihan() -> Meja {
        let mut m = Meja::baru();
        m.a.buka(awal::baca_latihan(Jalur::Nol).unwrap());
        m.lukis(vec![]);
        m
    }
    /// Satu frame; hasilnya teks yang tampil beserta letaknya.
    fn lukis(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        self.waktu += 0.1;
        let inggris = crate::bahasa::kini() == 1;
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.ukuran)), time: Some(self.waktu), events, ..Default::default() };
        let a = &mut self.a;
        let mut o = self.ctx.run_ui(raw, |ui| a.lukis(ui));
        o.textures_delta.clear();
        fn kumpul(s: &Shape, h: &mut Vec<(String, Pos2)>) {
            match s {
                Shape::Text(t) => h.push((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
                Shape::Vec(v) => v.iter().for_each(|s| kumpul(s, h)),
                _ => {}
            }
        }
        let mut h = vec![];
        o.shapes.iter().for_each(|s| kumpul(&s.shape, &mut h));
        if inggris {
            h.iter().for_each(|x| periksa_inggris(&x.0));
        }
        h
    }
    fn ada(&mut self, t: &str) -> bool {
        self.lukis(vec![]);
        let t = crate::bahasa::tr(t);
        self.lukis(vec![]).iter().any(|x| x.0 == t)
    }
    fn klik_di(&mut self, p: Pos2) {
        let b = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.lukis(vec![Event::PointerMoved(p)]);
        self.lukis(vec![b(true)]);
        self.lukis(vec![b(false)]);
        self.waktu += 1.0; // bukan klik ganda
        self.lukis(vec![Event::PointerGone]);
    }
    fn klik(&mut self, t: &str) {
        let t = &crate::bahasa::tr(t);
        self.lukis(vec![]);
        let h = self.lukis(vec![]);
        let p = h.iter().rev().find(|x| x.0 == *t).unwrap_or_else(|| panic!("\"{t}\" tidak tampil; yang ada: {:?}", h.iter().map(|x| &x.0).collect::<Vec<_>>())).1;
        self.klik_di(p);
    }
    fn tunggu_baca(&mut self) {
        let t = Instant::now();
        while self.a.awal_sibuk() || self.a.sibuk() {
            assert!(t.elapsed() < Duration::from_secs(60), "pembacaan tidak selesai");
            std::thread::sleep(Duration::from_millis(20));
            self.lukis(vec![]);
        }
    }
}

#[test]
fn semua_tab_terlukis_di_layar_kecil_dan_besar() {
    let mut m = Meja::latihan();
    // jendela terkecil yang diizinkan 1000 × 600: semua tab dan panel masih bisa diklik
    for u in [[1000.0, 600.0], [1480.0, 900.0], [2560.0, 1400.0]] {
        m.ukuran = u.into();
        for t in ["Split", "Level plan", "Penampang", "3D", "Log"] {
            m.klik(t);
            for d in ["Data", "Properti"] {
                m.klik(d);
            }
        }
    }
}

#[test]
fn dua_jalan_masuk_dan_data_latihan() {
    for (judul, j) in [("Mulai dari nol", Jalur::Nol), ("Lanjutkan dari Surpac / Leapfrog", Jalur::Lanjut)] {
        let mut m = Meja::baru();
        assert!(m.ada("Dari mana proyek ini dimulai?"));
        m.klik(judul);
        m.klik("Buka data latihan");
        m.tunggu_baca();
        let k = m.a.kerja.as_ref().expect("proyek terbuka");
        assert_eq!((k.jalur, k.bor.lubang.len(), k.tab), (j, 610, Tab::TigaD));
        assert!(m.ada(j.nama()));
        assert_eq!(m.ada("Import Wireframe Geologi"), j == Jalur::Lanjut);
    }
}

/// Berkas dijatuhkan sekaligus: tiap berkas masuk ke tempatnya, lalu Tampilkan membuka proyek.
#[test]
fn berkas_dikenali_dan_ditampilkan() {
    let d = std::env::temp_dir().join(format!("dhui_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let tulis = |n: &str, s: &str| {
        std::fs::write(d.join(n), s).unwrap();
        d.join(n)
    };
    let f = vec![
        tulis("a.csv", "Hole_ID,From,To,Au\nX1,0,1,0.2\nX1,1,2,3.5\n"),
        tulis("b.csv", "Hole_ID,East,North,RL,Depth\nX1,1000,2000,50,10\nX2,1010,2000,50,10\n"),
        tulis("c.xlsx", "PK"),
    ];
    let mut m = Meja::baru();
    m.a.awal.baca(f, None, &m.ctx.clone());
    m.tunggu_baca();
    assert_eq!(m.a.awal.masukan.tabel.each_ref().map(Option::is_some), [true, false, true, false]);
    assert!(m.a.awal.galat.len() == 1 && m.a.awal.galat[0].contains("workbook"), "{:?}", m.a.awal.galat);
    m.klik("Tampilkan");
    m.tunggu_baca();
    let k = m.a.kerja.as_ref().expect("proyek terbuka");
    assert_eq!((k.bor.lubang.len(), k.bor.n_assay()), (2, 2));
    std::fs::remove_dir_all(d).unwrap();
}

/// Permintaan pemilik: yang menutupi gambar bisa dikecilkan, lalu dikembalikan.
#[test]
fn kotak_di_atas_gambar_bisa_dikecilkan() {
    let mut m = Meja::latihan();
    m.klik("Level plan");
    for (n, isi, dekat) in [("Legenda", "Data bor, Au", "Legenda"), ("Kompas", utara(), utara())] {
        assert!(m.ada(isi), "{n} tampil");
        m.lukis(vec![]);
        let h = m.lukis(vec![]);
        let y = h.iter().rfind(|x| x.0 == crate::bahasa::tr(dekat)).unwrap().1;
        let p = h.iter().filter(|x| x.0 == "−" && (x.1.y - y.y).abs() < 40.0).min_by(|a, b| (a.1 - y).length().total_cmp(&(b.1 - y).length())).unwrap_or_else(|| panic!("tombol − {n} tidak ada di dekat {y:?}: {h:?}")).1;
        m.klik_di(p);
        assert!(!m.ada(isi), "{n} mengecil");
        m.klik(&format!("{} +", crate::bahasa::tr(n)));
        assert!(m.ada(isi), "{n} kembali");
    }
    assert!(m.a.log_tampil);
    let h = m.lukis(vec![]);
    let y = h.iter().find(|x| x.0 == crate::bahasa::tr("Log sesi ▸")).unwrap().1.y;
    let p = h.iter().find(|x| x.0 == "−" && (x.1.y - y).abs() < 10.0).unwrap().1;
    m.klik_di(p);
    assert!(!m.a.log_tampil);
    m.klik("Log sesi +");
    assert!(m.a.log_tampil);
}

#[test]
fn klik_lubang_di_denah_memilihnya() {
    let mut m = Meja::latihan();
    m.klik("Level plan");
    let k = m.a.kerja.as_ref().unwrap();
    // lubang yang memotong elevasi sayatan dan berada di dalam layar
    let (s, l) = (k.slab(), m.a.layar);
    let (i, p) = k.bor.lubang.iter().enumerate().find_map(|(i, h)| h.garis().windows(2).find_map(|g| s.potong(g[0], g[1])).map(|q| (i, k.g.p2[0].ke_layar([(q[0][0] + q[1][0]) / 2.0, (q[0][1] + q[1][1]) / 2.0], l, 1.0)))).unwrap();
    m.klik_di(p);
    let k = m.a.kerja.as_ref().unwrap();
    let di = k.lubang.expect("ada yang terpilih");
    let jarak = |a: usize| (0..2).map(|j| (k.bor.lubang[a].collar[j] - k.bor.lubang[i].collar[j]).powi(2)).sum::<f64>().sqrt();
    assert!(di == i || jarak(di) < 60.0, "terpilih {di}, dituju {i}");
    let id = k.bor.lubang[di].id.clone();
    assert!(m.ada("Buka di tab Log"));
    m.klik("Buka di tab Log");
    assert!(m.ada(&id));
}

/// Jumlah interval berwarna di gambar sama dengan jumlah di legenda.
#[test]
fn gambar_cocok_dengan_statistik() {
    let mut m = Meja::latihan();
    let k = m.a.kerja.as_mut().unwrap();
    for (tab, slab) in [(Tab::TigaD, false), (Tab::Denah, true), (Tab::Penampang, true)] {
        k.tab = tab;
        k.lubang = None;
        let s = k.slab();
        let st = k.statistik(slab);
        let ruas = crate::pandang::susun_ruas(&k.bor, k.unsur, &k.kelas, slab.then_some(&s), None);
        for (i, j) in st.as_ref().as_ref().unwrap().kelas.iter().enumerate() {
            let c = dh_core::statistik::WARNA[i];
            assert_eq!(ruas.iter().filter(|r| r.warna[..3] == c).count(), j.n, "{tab:?} kelas {i}");
        }
    }
}

fn data(n: &str) -> std::path::PathBuf {
    std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../data")).join(n)
}
impl Meja {
    /// Proyek dari satu berkas Excel berisi empat tabel dan satu lembar catatan.
    fn excel(jalur: &str) -> Meja {
        let mut m = Meja::baru();
        m.klik(jalur);
        m.a.awal.baca(vec![data("mini.xlsx")], None, &m.ctx.clone());
        m.tunggu_baca();
        assert!(m.a.awal.galat.is_empty(), "{:?}", m.a.awal.galat);
        assert_eq!((m.a.awal.masukan.tabel.iter().flatten().count(), m.a.awal.nama.as_str()), (4, "mini"));
        m.klik("Tampilkan");
        m.tunggu_baca();
        m
    }
}

/// Excel dan CSV yang isinya sama menghasilkan data proyek yang sama.
#[test]
fn excel_sama_dengan_csv() {
    let m = Meja::excel("Mulai dari nol");
    let mut c = Meja::baru();
    c.a.awal.baca(["collar", "survey", "assay", "geologi"].map(|k| data(&format!("mini_{k}.csv"))).to_vec(), None, &c.ctx.clone());
    c.tunggu_baca();
    c.klik("Tampilkan");
    c.tunggu_baca();
    let [x, y] = [&m, &c].map(|m| &m.a.kerja.as_ref().unwrap().proyek.data);
    for k in ["collars", "surveys", "elements", "assays", "geoCat", "geoRows", "asCat", "benchmap"] {
        assert_eq!(x[k], y[k], "{k}");
    }
}

/// Import topografi dan wireframe, simpan, buka lagi: isinya kembali dan tergambar di 3D maupun sayatan.
#[test]
fn topografi_wireframe_simpan_buka() {
    let mut m = Meja::excel("Lanjutkan dari Surpac / Leapfrog");
    let ctx = m.ctx.clone();
    m.a.impor_lapangan(dh_core::spasial::Peran::Topo, vec![data("mini_topo.dxf")], &ctx);
    m.tunggu_baca();
    m.a.impor_wireframe(vec![data("mini_wf.obj")], &ctx);
    m.tunggu_baca();
    assert!(m.a.meja.galat.is_none(), "{:?}", m.a.meja.galat);
    m.klik("Data Spasial");
    assert!(m.ada("DTM 288 segitiga, 169 titik"));
    m.klik("Import Wireframe Geologi");
    assert!(m.ada("mini_wf"));

    let segitiga = |m: &mut Meja| m.a.kerja.as_mut().unwrap().isi_muka().1.len() / 3;
    let garis = |m: &mut Meja| {
        let k = m.a.kerja.as_ref().unwrap();
        k.garis_muka(&k.slab()).len()
    };
    assert_eq!(segitiga(&mut m), 288 + 12);
    m.klik("Penampang");
    // lewat pusat data: topografi terpotong sepanjang penampang, kotak wireframe terpotong keliling
    assert!(garis(&mut m) > 24 + 4, "{}", garis(&mut m));
    m.klik("     Topografi");
    assert_eq!(segitiga(&mut m), 12);
    m.klik("     Topografi");
    m.klik("     Wireframe");
    assert_eq!(segitiga(&mut m), 288);

    let f = std::env::temp_dir().join(format!("dhui_{}.prj", std::process::id()));
    assert!(m.a.kerja.as_ref().unwrap().berubah());
    m.a.simpan_ke(f.clone(), &ctx);
    m.tunggu_baca();
    assert!(!m.a.kerja.as_ref().unwrap().berubah());
    let lama = m.a.kerja.as_ref().unwrap().proyek.clone();

    let mut n = Meja::baru();
    n.a.minta(crate::simpanan::Lalu::Buka(f.clone()), &n.ctx.clone());
    n.tunggu_baca();
    let k = n.a.kerja.as_ref().expect("proyek terbuka");
    assert_eq!((&k.proyek.data, &k.proyek.work), (&lama.data, &lama.work));
    assert_eq!((k.jalur, k.berubah(), k.muka.len(), k.muka[1].muka.tampak), (Jalur::Lanjut, false, 2, false));
    std::fs::remove_file(f).unwrap();
}

#[test]
fn permukaan_di_lokasi_lain_ditolak() {
    let mut m = Meja::latihan();
    let f = std::env::temp_dir().join(format!("dhui_{}_jauh.csv", std::process::id()));
    std::fs::write(&f, "x,y,z\n1000,1000,5\n1100,1000,5\n1100,1100,6\n1000,1100,6\n").unwrap();
    m.a.impor_lapangan(dh_core::spasial::Peran::Topo, vec![f.clone()], &m.ctx.clone());
    m.tunggu_baca();
    assert!(m.a.meja.galat.as_ref().unwrap().contains("2 km"));
    assert!(m.a.kerja.as_ref().unwrap().muka.is_empty() && !m.a.kerja.as_ref().unwrap().berubah());
    m.klik("Tutup pesan");
    assert!(m.a.meja.galat.is_none());
    std::fs::remove_file(f).unwrap();
}

/// Proyek yang belum tersimpan tidak hilang tanpa ditanya.
#[test]
fn ditanya_sebelum_proyek_ditutup() {
    let mut m = Meja::excel("Mulai dari nol");
    let ctx = m.ctx.clone();
    m.a.minta(crate::simpanan::Lalu::Baru, &ctx);
    m.klik("Batal");
    assert!(m.a.kerja.is_some() && m.a.meja.tanya.is_none());
    m.a.minta(crate::simpanan::Lalu::Baru, &ctx);
    m.klik("Jangan simpan");
    assert!(m.a.kerja.is_none());
    // data latihan tidak ditanyakan
    let mut m = Meja::latihan();
    m.a.minta(crate::simpanan::Lalu::Baru, &m.ctx.clone());
    assert!(m.a.kerja.is_none());
}

/// Block model CSV dan MDL: tergambar menurut saringan, ikut tersimpan, dan kembali saat dibuka.
#[test]
fn block_model_acuan() {
    let mut m = Meja::excel("Lanjutkan dari Surpac / Leapfrog");
    let ctx = m.ctx.clone();
    m.a.impor_blok(data("mini_bm.csv"), &ctx);
    m.tunggu_baca();
    assert!(m.a.meja.galat.is_none(), "{:?}", m.a.meja.galat);
    assert!(m.ada("Block model acuan"));
    let k = m.a.kerja.as_mut().unwrap();
    let b = k.bm.as_ref().unwrap();
    // bawaan: atribut emas, hanya blok di atas batas kelas pertama
    assert_eq!((b.atribut.as_str(), b.mulai), ("AU_GC", 1));
    let au = &b.m.num["AU_GC"];
    let (atas, model) = (au.iter().filter(|v| **v >= 0.5).count(), b.m.clone());
    assert!(atas > 0 && atas < 600);
    assert_eq!(k.blok_tampil().len(), atas);
    k.bm.as_mut().unwrap().mulai = 0;
    assert_eq!(k.blok_tampil().len(), 600);
    let sisi = k.sisi_blok().len() / 6;
    assert!(sisi > 0 && sisi < 600 * 6, "{sisi}");
    // denah pada RL pusat satu blok: penampang tiap blok di level itu berupa segi empat
    k.tab = Tab::Denah;
    k.elevasi = model.z[0];
    let level = model.z.iter().filter(|z| (**z - model.z[0]).abs() < 2.5).count();
    let (isi, tepi) = k.iris_blok();
    assert_eq!((isi.len(), tepi.len()), (level * 6, level * 4));
    let o = k.bor.offset;
    assert_eq!(k.blok_di([model.x[0] - o[0] + 1.0, model.y[0] - o[1] - 1.0, model.z[0]]), Some(0));
    m.klik("Split");
    m.klik("     Block model");
    assert!(m.a.kerja.as_mut().unwrap().sisi_blok().is_empty());

    let f = std::env::temp_dir().join(format!("dhui_{}_bm.prj", std::process::id()));
    m.a.simpan_ke(f.clone(), &ctx);
    m.tunggu_baca();
    let mut n = Meja::baru();
    n.a.minta(crate::simpanan::Lalu::Buka(f.clone()), &n.ctx.clone());
    n.tunggu_baca();
    let b = n.a.kerja.as_ref().unwrap().bm.as_ref().expect("block model kembali");
    assert_eq!((b.m.n, &b.m.num), (600, &model.num));
    std::fs::remove_file(f).unwrap();

    n.a.impor_blok(data("mini.mdl"), &n.ctx.clone());
    n.tunggu_baca();
    assert!(n.a.meja.galat.is_none(), "{:?}", n.a.meja.galat);
    let m = &n.a.kerja.as_ref().unwrap().bm.as_ref().unwrap().m;
    assert!(m.n > 0 && m.src["kind"] == "mdl");
}

/// Permintaan pemilik: skala dan kompas bisa digeser, tidak keluar dari area gambar, dan 3D di bawahnya tidak ikut berputar.
#[test]
fn skala_dan_kompas_bisa_digeser() {
    let mut m = Meja::latihan();
    m.lukis(vec![]);
    let letak = |m: &mut Meja, awal: &str| m.lukis(vec![]).iter().rfind(|x| x.0.starts_with(&crate::bahasa::tr(awal))).unwrap().1;
    let seret = |m: &mut Meja, dari: Pos2, ke: Pos2| {
        let b = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        m.lukis(vec![Event::PointerMoved(dari)]);
        m.lukis(vec![b(dari, true)]);
        for i in 1..=5 {
            m.lukis(vec![Event::PointerMoved(dari + (ke - dari) * (i as f32 / 5.0))]);
        }
        m.lukis(vec![b(ke, false)]);
        m.lukis(vec![Event::PointerGone]);
    };
    let kamera = m.a.kerja.as_ref().unwrap().g.kam.clone();
    for n in ["Skala ≈", utara()] {
        let a = letak(&mut m, n);
        let tuju = m.a.layar.center();
        seret(&mut m, a, tuju);
        let b = letak(&mut m, n);
        assert!((b - tuju).length() < 12.0, "{n}: {a:?} ke {b:?}, dituju {tuju:?}");
        // diseret jauh ke luar: berhenti di tepi
        let luar = m.a.layar.left_top() - egui::vec2(300.0, 300.0);
        seret(&mut m, b, luar);
        let c = letak(&mut m, n);
        assert!(m.a.layar.contains(c), "{n}: {c:?}");
    }
    assert_eq!(m.a.kerja.as_ref().unwrap().g.kam, kamera);
}

impl Meja {
    fn tunggu_model(&mut self) {
        let t = Instant::now();
        while self.a.kerja.as_ref().unwrap().model_sibuk() {
            assert!(t.elapsed() < Duration::from_secs(120), "hitungan tidak selesai");
            std::thread::sleep(Duration::from_millis(20));
            self.lukis(vec![]);
        }
    }
    fn simpan_buka(&mut self, n: &str) -> Meja {
        let f = std::env::temp_dir().join(format!("dhui_{}_{n}.prj", std::process::id()));
        self.a.simpan_ke(f.clone(), &self.ctx.clone());
        self.tunggu_baca();
        let mut m = Meja::baru();
        m.a.minta(crate::simpanan::Lalu::Buka(f.clone()), &m.ctx.clone());
        m.tunggu_baca();
        m.tunggu_model();
        std::fs::remove_file(f).unwrap();
        m
    }
}

/// Domain dari kode geologi, solidnya, garis di penampang, ekspor, urung, simpan, dan buka lagi.
#[test]
fn domain_sampai_solid() {
    let mut m = Meja::latihan();
    m.ukuran.y = 1500.0;
    m.klik("Domain Estimasi");
    m.klik("Buat domain dari kode");
    m.tunggu_model();
    m.lukis(vec![]);
    let k = m.a.kerja.as_mut().unwrap();
    let (n, volume): (usize, f64) = k.model.jadi().fold((0, 0.0), |a, s| (a.0 + 1, a.1 + s.1.r.volume));
    assert!(n > 0 && volume > 1000.0, "{n} solid: {:?}", k.model.solid.values().map(|s| s.1.as_ref().err()).collect::<Vec<_>>());
    let segitiga: usize = k.model.jadi().map(|s| s.1.m.t.len()).sum();
    assert_eq!(k.isi_muka().1.len(), segitiga * 3);
    k.tab = Tab::Denah;
    assert!(k.garis_muka(&k.slab()).len() > 4 * n);
    // berkas ekspor memuat solid yang sama
    let obj = k.berkas_solid("obj");
    let baca = dh_core::mesh::baca(&obj.iter().map(|f| (f.0.clone(), f.1.clone().into_bytes())).collect::<Vec<_>>(), true).unwrap().0;
    let v: f64 = baca.iter().map(|m| dh_core::solid::volume(m).abs()).sum();
    assert_eq!(baca.len(), n);
    assert!((v - volume).abs() < 0.01 * volume, "{v} {volume}");
    assert_eq!((k.berkas_solid("dxf").len(), k.berkas_solid("str").len()), (n, 2 * n));

    let id = k.model.gm.aktif.clone().unwrap();
    m.klik("String kontrol HW dan FW");
    m.klik("Semua penampang");
    assert!(m.a.kerja.as_ref().unwrap().model.gm.untai.iter().any(|s| s.dom == id));
    m.tunggu_model();
    let n = m.simpan_buka("domain");
    let [x, y] = [&m, &n].map(|m| m.a.kerja.as_ref().unwrap());
    assert_eq!(x.proyek.work["gm"], y.proyek.work["gm"]);
    let v = |k: &crate::Kerja| k.model.jadi().map(|s| s.1.r.volume).sum::<f64>();
    assert!((v(x) - v(y)).abs() < 1e-6, "{} {}", v(x), v(y));

    m.klik("Urungkan");
    assert!(m.a.kerja.as_ref().unwrap().model.gm.untai.is_empty());
    m.klik("Urungkan");
    m.tunggu_model();
    let k = m.a.kerja.as_ref().unwrap();
    assert!(k.model.gm.dom.is_empty() && k.model.solid.is_empty());
}

/// Wireframe menjadi domain berbatas persis; hilangnya wireframe dilaporkan.
#[test]
fn domain_dari_wireframe() {
    let mut m = Meja::excel("Lanjutkan dari Surpac / Leapfrog");
    m.a.impor_wireframe(vec![data("mini_wf.obj")], &m.ctx.clone());
    m.tunggu_baca();
    m.klik("Jadikan domain");
    m.tunggu_model();
    let k = m.a.kerja.as_ref().unwrap();
    let w = dh_core::solid::volume(&k.muka[0].muka.m).abs();
    assert_eq!(k.model.jadi().map(|s| s.1.r.volume).collect::<Vec<_>>(), [w]);
    assert_eq!(k.pilih, "dom");
    m.a.kerja.as_mut().unwrap().hapus_model(0);
    m.tunggu_model();
    assert!(m.a.kerja.as_ref().unwrap().model.jadi().next().is_none());
    assert!(m.ada("Wireframe mini_wf tidak ada lagi di proyek."));
}

/// Intercept, long section, sumbu shoot yang digambar dan diusulkan, grade shell, simpan dan buka lagi.
#[test]
fn ore_geometry_di_jendela() {
    let mut m = Meja::latihan();
    m.ukuran.y = 1500.0;
    m.klik("Ore Geometry");
    m.klik("Hitung intercept");
    m.tunggu_model();
    m.lukis(vec![]);
    let k = m.a.kerja.as_ref().unwrap();
    assert_eq!(k.tab, Tab::Long);
    let (h, l) = k.model.ore.clone().unwrap();
    assert_eq!((h.a.cut, crate::pemodelan::num(&k.model.og["cut"], 0.0)), (1.0, 1.0));
    assert!(h.kena() > 5 && l.is_some() && k.model.gt.is_some());
    assert!(!k.model.isi_gt().is_empty());
    m.klik("Usulkan otomatis");
    m.klik("Gambar sumbu");
    let c = m.a.layar.center();
    m.klik_di(c + egui::vec2(-60.0, -40.0));
    m.klik_di(c + egui::vec2(60.0, 40.0));
    let s = m.a.kerja.as_ref().unwrap().model.shoot();
    assert_eq!(s.iter().map(|s| s.nama.as_str()).collect::<Vec<_>>(), ["Usulan otomatis", "Shoot 1"]);
    assert!(s[1].s.plunge > 1.0);
    // kelas dan warna: gambar sebesar grid yang diperhalus, dan tidak semuanya kosong
    let g = crate::longsec::gambar_gt(l.as_ref().unwrap(), &[0.5, 1.0]);
    assert!(g.pixels().iter().any(|c| c.a() == 255) && g.pixels().iter().any(|c| c.a() == 0));

    m.klik("Grade shell");
    let ctx = m.ctx.clone();
    let k = m.a.kerja.as_mut().unwrap();
    k.model.og["gs"]["cuts"] = "1".into();
    k.model.og["gs"]["res"] = 8.into();
    k.hitung_shell(&ctx);
    m.tunggu_model();
    let k = m.a.kerja.as_mut().unwrap();
    assert!(k.model.galat_shell.is_none() && k.model.shell.len() == 1 && k.model.shell[0].0.volume > 0.0, "{:?}", k.model.galat_shell);
    assert_eq!(k.berkas_shell("dxf").len(), 1);
    k.og_berganti(false);
    let n = m.simpan_buka("ore");
    let [x, y] = [&m, &n].map(|m| m.a.kerja.as_ref().unwrap());
    assert_eq!((&x.proyek.work["og"], x.model.shoot().len()), (&y.proyek.work["og"], y.model.shoot().len()));
}

#[test]
fn flag_csv_salah_tidak_mengubah_domain() {
    let mut m = Meja::latihan();
    let f = std::env::temp_dir().join(format!("dhui_{}_flag.csv", std::process::id()));
    std::fs::write(&f, "a,b\n1,2\n").unwrap();
    m.a.impor_flag(&f);
    assert!(m.a.meja.galat.as_ref().unwrap().contains("HoleID"));
    m.klik("Tutup pesan");
    let id = m.a.kerja.as_ref().unwrap().bor.lubang[0].id.clone();
    std::fs::write(&f, format!("Hole,From,To,Domain\n{id},1,3,QV_1\n")).unwrap();
    m.a.impor_flag(&f);
    let g = &m.a.kerja.as_ref().unwrap().model.gm;
    assert_eq!((g.dom.len(), g.dom[0].nama.as_str(), g.flag[&id].len()), (1, "QV_1", 1));
    std::fs::remove_file(f).unwrap();
}

impl Meja {
    fn k(&mut self) -> &mut crate::Kerja {
        self.a.kerja.as_mut().unwrap()
    }
    fn tampil(&mut self, awal: &str) -> bool {
        let awal = &crate::bahasa::tr(awal);
        self.lukis(vec![]);
        self.lukis(vec![]).iter().any(|x| x.0.starts_with(awal.as_str()))
    }
    /// Data latihan dengan domain dan solid, kerangka blok, dan parameter variogram domain pertama. Hasilnya nama domain itu.
    fn siap_estimasi(&mut self, blok: [f64; 3]) -> String {
        self.ukuran.y = 2400.0;
        self.klik("Domain Estimasi");
        self.klik("Buat domain dari kode");
        self.tunggu_model();
        let k = self.k();
        let d = k.model.gm.dom.iter().find(|d| k.model.solid.get(&d.id).is_some_and(|s| s.1.is_ok())).unwrap();
        let (id, nama) = (d.id.clone(), d.nama.clone());
        k.model.gm.aktif = Some(id);
        self.klik("Block Model");
        self.klik("Buat kerangka blok…");
        self.tunggu_model();
        self.k().taksir.aoi.as_mut().unwrap().blok = blok;
        self.lukis(vec![]);
        self.tunggu_model();
        self.klik("Buat kerangka");
        self.tunggu_model();
        assert!(self.k().taksir.dasar.is_some(), "{:?}", self.k().taksir.pesan);
        self.klik("Geostatistik");
        self.k().taksir.dalam_domain = true;
        self.tunggu_model();
        self.klik("Sejajar vein");
        self.tunggu_model();
        self.klik(&format!("Simpan parameter ke {nama}"));
        self.tunggu_model();
        let d = self.k().domain_utama().unwrap().clone();
        assert!(dh_core::estimasi::Par::domain(&d).is_some(), "{:?}", self.k().taksir.pesan);
        nama
    }
}

/// Jalur "Mulai dari nol" sampai hasil: kerangka blok, variogram, parameter, run, validasi, urung, simpan, dan buka lagi.
#[test]
fn estimasi_dari_nol_sampai_validasi() {
    let mut m = Meja::latihan();
    let nama = m.siap_estimasi([5.0; 3]);
    assert_eq!(m.k().tab, Tab::Geostat);
    for t in ["Variogram di bidang sayatan", "Variogram searah lubang", "Range per arah", "Peluang kumulatif"] {
        assert!(m.ada(t), "{t}");
    }
    m.klik("Model Estimation");
    // hanya domain ini yang dijalankan
    m.tunggu_model();
    m.klik(&format!("Jalankan estimasi {nama}"));
    m.tunggu_model();
    let id = m.k().domain_utama().unwrap().id.clone();
    let k = m.k();
    let v = k.taksir.validasi.get(&id).unwrap_or_else(|| panic!("tidak ada hasil: {:?}", k.taksir.pesan)).clone();
    assert!(v.terestimasi > 20 && v.mean > 0.0 && !v.swath.is_empty(), "{} {}", v.terestimasi, v.mean);
    // blok yang digambar adalah hasil estimasinya
    assert!(k.bm.as_ref().unwrap().m.num.contains_key("au_est"), "{:?}", k.bm.as_ref().unwrap().m.num.keys());
    m.klik("Buka validasi di Studio Estimasi");
    assert!(m.ada(&format!("{nama}: kadar sepanjang strike")));
    m.klik("8. Laporan");
    assert!(m.ada("Riwayat run") && m.ada("run pertama"));

    let mut n = m.simpan_buka("estimasi");
    n.klik("Model Estimation");
    n.tunggu_model();
    // 1,6 juta blok tidak ikut di berkas proyek; kerangkanya disusun lagi saat dibuka
    assert!(dh_core::blok::besar(n.k().taksir.dasar.as_ref().expect("kerangka kembali")));
    assert_eq!(n.k().taksir.dasar.as_ref().unwrap().n, m.k().taksir.dasar.as_ref().unwrap().n);
    let w = n.k().taksir.validasi[&id].clone();
    assert_eq!((w.terestimasi, w.mean, w.pass), (v.terestimasi, v.mean, v.pass));
    let md = &n.k().proyek.work["md"];
    assert_eq!(md["me"], m.k().proyek.work["md"]["me"]);
    assert!(["models", "pts", "str"].iter().all(|k| md[k].is_array()), "HTML butuh ketiganya");

    m.klik("Batalkan run terakhir");
    m.tunggu_model();
    assert!(m.k().taksir.validasi.get(&id).is_none_or(|v| v.terestimasi == 0));
    assert!(m.k().proyek.work["md"]["me"].is_null());
}

/// Studio ada di kedua jalan masuk; semua tahap terlukis juga di jendela terkecil, walau proyeknya masih kosong.
#[test]
fn studio_di_kedua_jalur() {
    for j in [Jalur::Nol, Jalur::Lanjut] {
        let mut m = Meja::baru();
        m.a.buka(awal::baca_latihan(j).unwrap());
        m.klik("Studio Estimasi");
        assert_eq!(m.k().tab, Tab::Studio);
        for u in [[1000.0, 600.0], [1480.0, 900.0]] {
            m.ukuran = u.into();
            for t in ["2. Domain", "3. Komposit & top-cut", "4. Variogram", "5. Parameter", "6. Jalankan", "7. Validasi", "8. Laporan", "1. Data"] {
                m.klik(t);
                m.tunggu_model();
                assert!(m.ada(t));
            }
            m.a.ke_tab(Tab::Geostat);
            assert!(m.ada("Range per arah"));
            m.a.ke_tab(Tab::Studio);
        }
        assert!(m.tampil("Belum ada domain."));
    }
}

/// Uji estimasi, KNA, skenario, dan salin parameter tidak mengubah block model proyek.
#[test]
fn uji_estimasi_dan_skenario_tidak_mengubah_model() {
    let mut m = Meja::latihan();
    let nama = m.siap_estimasi([10.0, 10.0, 5.0]);
    let dasar = m.k().taksir.dasar.clone().unwrap();
    m.klik("Uji estimasi dan KNA");
    m.klik("Uji estimasi");
    m.tunggu_model();
    assert!(!m.k().taksir.uji.as_ref().expect("hasil uji").p.is_empty());
    m.klik("Hitung KNA");
    m.tunggu_model();
    assert!(m.k().taksir.kna.is_some(), "{:?}", m.k().taksir.pesan);
    m.a.ke_tab(Tab::TigaD);
    assert!(!std::sync::Arc::ptr_eq(&m.k().bm_lihat().unwrap().m, &dasar));
    assert!(m.tampil("Block model, "));

    m.a.ke_tab(Tab::Studio);
    m.klik("Skenario…");
    assert!(m.k().taksir.dialog.is_some());
    m.klik("Simpan parameter sekarang");
    m.klik("Uji semua");
    m.tunggu_model();
    let d = m.k().domain_utama().unwrap().clone();
    let s = dh_core::estimasi::skenario(&d);
    assert_eq!(s.len(), 1, "{nama}");
    assert!(m.k().taksir.toko.as_ref().is_none_or(|t| t.run.is_empty()));
    assert!(std::sync::Arc::ptr_eq(m.k().taksir.dasar.as_ref().unwrap(), &dasar));
}

fn contoh(n: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/tutorial-gcex/data")).join(n)
}
/// Reporting lewat panelnya, dengan angka yang sudah tertulis di `docs/tutorial-gcex/data/BACA_SAYA.txt`.
#[test]
fn reporting_dari_panel() {
    use dh_core::spasial::Peran;
    let mut m = Meja::baru();
    m.a.buka(awal::baca_latihan(Jalur::Lanjut).unwrap());
    m.ukuran = egui::vec2(1600.0, 2000.0);
    m.klik("Reporting BM");
    assert!(m.tampil("Belum ada block model. Import di node Block Model, atau buat dari Model Estimation."));
    let ctx = m.ctx.clone();
    m.a.impor_blok(contoh("SIM_BM_GC_kadar.csv"), &ctx);
    m.tunggu_baca();
    m.klik("Reporting BM");
    // topografi yang diimpor dari sini langsung menjadi batas
    for n in ["SIM_topo_akhir_juni.dxf", "SIM_topo_akhir_juli.dxf"] {
        m.a.impor_lapangan(Peran::Topo, vec![contoh(n)], &ctx);
        m.tunggu_baca();
        assert_eq!(m.k().pilih, "rep");
    }
    assert!(m.ada("0; 0,3; 0,5; 1; 2"));
    m.klik("Constraint");
    assert!(m.ada("Di bawah topografi (sisa)"));
    m.klik("Hitung reporting");
    m.tunggu_model();
    assert!(m.tampil("Tonase dan kadar per cut-off") && m.tampil("Per bench"));
    let h = m.k().lapor.hasil().unwrap().n;
    assert!(h[0] > 0 && h[0] < h[1], "{h:?}");
    m.klik("Tampilkan hanya blok terlapor");
    assert_eq!(m.k().blok_tampil().len(), h[0]);
    m.klik("Block Model");
    m.klik("Tampilkan semua blok");
    assert_eq!(m.k().blok_tampil().len(), h[1]);
    // setelan berubah = hasil lama ditandai
    m.klik("Reporting BM");
    assert!(!m.tampil("Setelan atau datanya sudah berubah sejak hasil ini. Hitung lagi untuk memperbaruinya."));
    m.k().lapor.atur.as_mut().unwrap().cutoff = "0; 1".into();
    assert!(m.tampil("Setelan atau datanya sudah berubah sejak hasil ini. Hitung lagi untuk memperbaruinya."));

    m.k().lapor.atur.as_mut().unwrap().cutoff = "0".into();
    m.klik("Pit");
    m.klik("Progres topografi ke topografi");
    let p = &mut m.k().lapor.prog;
    // Juli diimpor belakangan
    let (a, b) = (p.atas.clone(), p.bawah.clone());
    let daftar = m.a.kerja.as_ref().unwrap().proyek.data["spv"]["topo"].as_array().unwrap().iter().map(|v| (v["name"].as_str().unwrap().to_string(), v["id"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let versi = |n: &str| dh_core::reporting::Asal::Versi(Peran::Topo, daftar.iter().find(|d| d.0.contains(n)).unwrap().1.clone());
    assert!(a.is_some() && b.is_some());
    let p = &mut m.k().lapor.prog;
    (p.atas, p.bawah) = (Some(versi("juni")), Some(versi("juli")));
    m.klik("Hitung progres");
    m.tunggu_model();
    let t = m.k().berkas_lapor(2).remove(0).1;
    let baris = t.lines().find(|l| l.contains("→") && l.starts_with('"')).unwrap().to_string();
    assert!(baris.contains(",2439,") && baris.contains(",396337.5"), "{baris}");

    for n in ["SIM_pit_fase1.dxf", "SIM_pit_fase2.dxf"] {
        m.a.impor_lapangan(Peran::Pit, vec![contoh(n)], &ctx);
        m.tunggu_baca();
    }
    m.a.impor_lapangan(Peran::Topo, vec![contoh("SIM_topo_akhir_juni.dxf")], &ctx);
    m.tunggu_baca();
    m.klik("Per desain pit");
    let pit = m.k().proyek.data["spv"]["pit"].as_array().unwrap().iter().map(|v| (v["name"].as_str().unwrap().to_string(), v["id"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let topo = m.k().proyek.data["spAct"]["topo"].as_str().unwrap().to_string();
    let p = &mut m.k().lapor.prog;
    p.topo = Some(dh_core::reporting::Asal::Versi(Peran::Topo, topo));
    p.pit = ["fase1", "fase2"].map(|n| dh_core::reporting::Asal::Versi(Peran::Pit, pit.iter().find(|d| d.0.contains(n)).unwrap().1.clone())).to_vec();
    m.klik("Hitung per pit");
    m.tunggu_model();
    let t = m.k().berkas_lapor(2).remove(0).1;
    assert!(t.contains(",3384,") && t.contains(",549900.") && t.contains(",16103,"), "{t}");
    m.klik("Metode");
    m.klik("Hitung kedua metode");
    m.tunggu_model();
    assert!(m.tampil("Tonase cara Surpac dan cara GC-Ex"));
}
/// String untuk poligon: ikut tersimpan di proyek, bisa dipakai dan dihapus.
#[test]
fn string_jadi_poligon_laporan() {
    let mut m = Meja::baru();
    m.a.buka(awal::baca_latihan(Jalur::Lanjut).unwrap());
    let ctx = m.ctx.clone();
    m.a.impor_blok(contoh("SIM_BM_GC_kadar.csv"), &ctx);
    m.tunggu_baca();
    m.ukuran = egui::vec2(1600.0, 2000.0);
    m.klik("Reporting BM");
    m.klik("Constraint");
    let e = m.k().bm.as_ref().unwrap().m.ext;
    let cx = (e[0] + e[1]) / 2.0 + 0.1;
    let f = std::env::temp_dir().join(format!("dhui_{}_area.str", std::process::id()));
    let mut s = String::from("area,1-Jan-26,,\r\n0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000\r\n");
    for (x, y) in [(e[0] - 1.0, e[2] - 1.0), (cx, e[2] - 1.0), (cx, e[3] + 1.0), (e[0] - 1.0, e[3] + 1.0), (e[0] - 1.0, e[2] - 1.0)] {
        s += &format!("1, {y:.3}, {x:.3}, 100.000, \r\n");
    }
    std::fs::write(&f, s + "0, 0.000, 0.000, 0.000, \r\n0, 0.000, 0.000, 0.000, END\r\n").unwrap();
    m.a.impor_tali(f.clone(), &ctx);
    m.tunggu_baca();
    std::fs::remove_file(f).unwrap();
    assert_eq!(m.k().lapor.atur.as_ref().unwrap().poligon, "st:0:*");
    m.klik("Hitung reporting");
    m.tunggu_model();
    let n = m.k().lapor.hasil().unwrap().n;
    let di = m.k().bm.as_ref().unwrap().m.x.iter().filter(|x| **x < cx).count();
    assert_eq!(n[0], di);
    let mut b = m.simpan_buka("tali");
    assert_eq!(b.k().proyek.work["md"]["str"][0]["np"], 5);
    m.klik("Hapus string");
    assert_eq!(m.k().proyek.work["md"]["str"].as_array().unwrap().len(), 0);
    assert!(m.k().lapor.atur.as_ref().unwrap().poligon.is_empty());
}

/// Layout: isinya mengikuti tab terakhir, setelannya tersimpan di `work.map` milik HTML, dan skalanya tampil di lembar.
#[test]
fn layout_dari_tampilan_terakhir() {
    let mut m = Meja::latihan();
    std::sync::Arc::make_mut(&mut m.a.kerja.as_mut().unwrap().proyek.work)["map"] = serde_json::json!({"F": [1], "title": "Peta latihan"});
    m.klik("Level plan");
    m.klik("Layout");
    for t in ["Layout & Ekspor", "Peta latihan", "Legenda", "DRILL HOLE ULTIMATE", "Simpan PDF…", "Simpan PNG…"] {
        assert!(m.ada(t), "{t}");
    }
    assert_eq!(m.a.kerja.as_ref().unwrap().lembar.isi, Tab::Denah);
    let ubah = m.a.kerja.as_ref().unwrap().ubah;
    m.klik("Otomatis");
    m.klik("1 : 500");
    assert!(m.ada("Skala 1 : 500"));
    m.klik("A4 lanskap");
    m.klik("A3 potret");
    let k = m.a.kerja.as_ref().unwrap();
    assert_eq!((k.proyek.work["map"]["paper"].as_str(), k.proyek.work["map"]["F"][0].as_i64(), k.ubah), (Some("A3P"), Some(1), ubah + 1));
    // dari tab 3D lembarnya pandangan perspektif, tanpa skala
    m.klik("3D");
    assert_eq!(m.a.kerja.as_ref().unwrap().tab, Tab::TigaD);
    m.klik("Layout");
    assert!(m.ada("Tidak berskala"));
}

/// Gerbang: syarat dulu, lalu kunci lisensi; proyek tidak bisa dibuka sebelum keduanya.
#[test]
fn syarat_dan_lisensi_menjaga_pintu() {
    use dh_core::lisensi::{Penyimpan, kunci_publik, syarat_disetujui};
    let d = std::env::temp_dir().join(format!("dhgerbang_{}", std::process::id()));
    let mut m = Meja::baru();
    let p = Penyimpan::dengan(&d, "AAAA-BBBB-CCCC-DDDD".into(), kunci_publik(), Box::new(|| "2027-01-05".into()));
    m.a.lisensi = Some(crate::gerbang::Lisensi { p, appdata: d.clone(), teks: String::new(), pesan: None });
    m.a.hitung_gerbang();
    assert!(!m.ada("Dari mana proyek ini dimulai?"));
    m.klik("Setuju");
    assert!(syarat_disetujui(&d));
    assert!(m.ada("AAAA-BBBB-CCCC-DDDD") && !m.ada("Dari mana proyek ini dimulai?") && !m.ada("Batal"));
    m.a.lisensi.as_mut().unwrap().teks = "GCEX1.bukan.kunci".into();
    m.klik("Aktifkan");
    assert!(m.ada("Isi kunci rusak (salah salin?)."));
    assert_eq!(m.a.gerbang, crate::gerbang::Gerbang::Aktivasi);
    std::fs::remove_dir_all(d).unwrap();
}

/// Tema dipilih dari menu, tersimpan per komputer, dan dipakai lagi saat dibuka berikutnya.
#[test]
fn tema_tersimpan_per_komputer() {
    let f = std::env::temp_dir().join(format!("dhpref_{}", std::process::id())).join("native.json");
    let mut m = Meja::baru();
    m.a.pasang_pref(Some(f.clone()), &m.ctx.clone());
    assert_eq!(tema::kini(), (0, true));
    m.klik("Tampilan ▾");
    m.klik("Tema");
    m.klik("Azurit");
    assert_eq!(tema::kini(), (5, false));
    tema::setel(&m.ctx, 0, true);
    m.a.pasang_pref(Some(f.clone()), &m.ctx.clone());
    assert_eq!(tema::kini(), (5, false));
    // bahasa juga
    let asal = crate::bahasa::kini();
    m.klik("Tampilan ▾");
    m.klik("Bahasa");
    m.klik("English");
    assert!(m.ada("View ▾"));
    crate::bahasa::setel(0);
    m.a.pasang_pref(Some(f.clone()), &m.ctx.clone());
    assert_eq!(crate::bahasa::kini(), 1);
    crate::bahasa::setel(asal);
    std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
}

#[test]
fn demo_kedua_jalan_masuk_sampai_akhir() {
    for (j, judul) in [(Jalur::Nol, "Demo Mulai dari nol"), (Jalur::Lanjut, "Demo Lanjutkan")] {
        // yang kedua sekaligus menguji bahasa Inggris
        let mut m = Meja::baru();
        if j == Jalur::Lanjut {
            crate::bahasa::setel(1);
        }
        m.klik("Demo ▾");
        assert!(m.ada(judul));
        m.klik_di(Pos2::new(700.0, 700.0));
        let ctx = m.ctx.clone();
        m.a.minta(crate::simpanan::Lalu::Demo(j, 0), &ctx);
        m.a.laju_demo = 2;
        let (t, mut lihat, mut hasil) = (Instant::now(), vec![], vec![]);
        while let Some((ke, n, judul, h)) = m.a.demo_langkah() {
            assert!(t.elapsed() < Duration::from_secs(150), "demo {j:?} berhenti di \"{judul}\"");
            m.lukis(vec![]);
            if !h.is_empty() && !hasil.contains(&(judul, h.clone())) {
                hasil.push((judul, h));
            }
            match m.a.demo_terlihat() {
                Some(v) if lihat.len() <= ke => lihat.push((judul, v)),
                Some(true) => lihat[ke].1 = true,
                None if lihat.len() <= ke => lihat.push((judul, true)),
                _ => {}
            }
            assert!(ke < n);
            m.a.demo_maju(0.25, &ctx);
            if m.a.kerja.as_ref().is_some_and(|k| k.model_sibuk()) || m.a.sibuk() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        println!("{j:?} {:.0?} {lihat:?}\n{hasil:?}", t.elapsed());
        assert!(m.a.meja.galat.is_none(), "{:?}", m.a.meja.galat);
        assert!(lihat.iter().all(|x| x.1), "tombol yang ditunjuk tidak tampil: {lihat:?}");
        assert_eq!(lihat.last().unwrap().0, "Selesai");
        assert_eq!(hasil.len(), 3, "{hasil:?}");
        assert!(hasil.iter().all(|h| !h.1.starts_with('0')), "{hasil:?}");
        // sesudah demo, proyek latihannya tetap terbuka dan tidak dianggap perlu disimpan
        let k = m.a.kerja.as_ref().unwrap();
        assert_eq!(k.tersimpan, k.ubah);
        for (t, ..) in crate::TAB {
            m.k().tab = t;
            m.lukis(vec![]);
        }
        for p in ["spasial", "wf", "bm", "dom", "og", "gs", "me", "rep", "out"] {
            m.k().pilih = p;
            m.lukis(vec![]);
        }
    }
}

#[test]
fn demo_menjaga_kerja_dan_bisa_dilewati() {
    let mut m = Meja::latihan();
    let ctx = m.ctx.clone();
    m.k().ubah += 1;
    m.a.minta(crate::simpanan::Lalu::Demo(Jalur::Lanjut, 0), &ctx);
    assert!(m.a.demo_langkah().is_none() && m.a.meja.tanya.is_some(), "kerja yang belum disimpan harus ditanyakan dulu");
    m.a.meja.tanya = None;
    m.a.demo_mulai(Jalur::Lanjut, 8);
    let tombol = |k| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for _ in 0..3000 {
        m.lukis(vec![]);
        if m.a.demo_langkah().unwrap().0 == 8 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // mengejar tetap menjalankan langkah sebelumnya: topografinya sudah masuk
    assert_eq!(m.a.demo_langkah().unwrap().2, "Wireframe menjadi domain");
    assert_eq!(m.k().muka.len(), 1);
    m.lukis(vec![tombol(egui::Key::Space)]);
    assert!(m.ada("Lanjut"));
    m.klik("−");
    assert!(m.ada("+") && !m.ada("Hasil: "));
    m.lukis(vec![tombol(egui::Key::Escape)]);
    assert!(m.a.demo_langkah().is_none());
}

/// Dari estimasi ke kelas keyakinan, laporan per kelas, simpan dan buka lagi, lalu berkas `.mdl`.
#[test]
fn klasifikasi_dan_mdl() {
    let mut m = Meja::latihan();
    m.ukuran = egui::vec2(1600.0, 2200.0);
    m.siap_estimasi([5.0; 3]);
    m.klik("Reporting BM");
    m.klik("Klasifikasi keyakinan");
    assert!(m.tampil("Block model ini belum punya hasil estimasi. Jalankan Model Estimation dulu."));
    let ctx = m.ctx.clone();
    let ikut = m.k().ikut();
    m.k().jalankan(ikut, &ctx);
    m.tunggu_model();
    m.klik("Hitung klasifikasi");
    m.tunggu_model();
    assert!(m.tampil("Tonase dan kadar per kelas keyakinan") && m.tampil("Ini usulan geostatistik, bukan keputusan klasifikasi. Penetapan kelas tetap wewenang Competent Person (KCMI, JORC), yang juga menimbang kemenerusan geologi, QA/QC, densitas, dan kelayakan tambang."));
    let jumlah = |m: &mut Meja| m.k().bm.as_ref().unwrap().m.kat["klasifikasi"].jumlah.clone();
    let j = jumlah(&mut m);
    let terisi = m.k().taksir.toko.as_ref().unwrap().b.iter().filter(|b| b.pass > 0).count();
    assert_eq!(j[..3].iter().sum::<usize>(), terisi);
    assert!(j[2] > 0, "{j:?}");
    // atribut asal block model tidak ikut berubah
    assert!(!m.k().taksir.dasar.as_ref().unwrap().kat.contains_key("klasifikasi"));
    let mut b = m.simpan_buka("kelas");
    assert_eq!(jumlah(&mut b), j);
    // berkas .mdl dibaca lagi dengan kelas yang sama
    let t = b.k().berkas_mdl().unwrap();
    let f = std::env::temp_dir().join(format!("dh_ui_{}.mdl", std::process::id()));
    std::fs::write(&f, &t.isi).unwrap();
    let k = dh_core::blok::baca(&f).unwrap();
    std::fs::remove_file(&f).unwrap();
    let c = &k.kat["klasifikasi"];
    let measured = |c: &dh_core::model::Kategori, n: &str| (0..c.kode.len()).filter(|&i| c.teks(i) == Some(n)).count();
    assert_eq!([measured(c, "Measured"), measured(c, "Indicated"), measured(c, "Inferred")], j[..3]);
}
