//! Demo terpandu: langkah demi langkah menjalankan fungsi yang sama dengan tombolnya, di atas data latihan, mengikuti jalan masuk
//! proyek (`demo_dh.js`). Kursor hanya menunjuk; tindakannya dijalankan langsung supaya tidak bergantung pada letak tombol.
//! Kerangkanya diringkas dari `block-model/blockmodel-rs/bm-app/src/demo.rs`.
use crate::bahasa::tr;
use crate::lapor::Bagian;
use crate::simpanan::Lalu;
use crate::{App, Jalur, Kerja, Tab, taksir, tema};
use dh_core::spasial::Peran;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

/// Berkas yang diimpor selama demo Lanjutkan; data bornya sudah ada di `awal.rs`.
const DATA: [(&str, &[u8]); 4] = [
    ("SIM_topo_akhir_juni.dxf", include_bytes!(concat!(env!("OUT_DIR"), "/SIM_topo_akhir_juni.dxf.gz"))),
    ("SIM_topo_akhir_juli.dxf", include_bytes!(concat!(env!("OUT_DIR"), "/SIM_topo_akhir_juli.dxf.gz"))),
    ("QV_Lensa2_Leapfrog.obj", include_bytes!(concat!(env!("OUT_DIR"), "/QV_Lensa2_Leapfrog.obj.gz"))),
    ("SIM_BM_GC_kadar.csv", include_bytes!(concat!(env!("OUT_DIR"), "/SIM_BM_GC_kadar.csv.gz"))),
];
fn berkas(n: &str) -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join("gcex-dh-latihan");
    let mut b = vec![];
    flate2::read::GzDecoder::new(DATA.iter().find(|x| x.0 == n).expect("data demo").1).read_to_end(&mut b).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join(n), b)).map_err(|e| format!("Data latihan tidak bisa disiapkan. {e}"))?;
    Ok(d.join(n))
}

const LAJU: [(&str, f32); 3] = [("Pelan", 0.6), ("Sedang", 1.0), ("Cepat", 1.8)];
type Aksi = fn(&mut App, &egui::Context);
#[derive(Clone)]
struct Langkah {
    bagian: &'static str,
    judul: &'static str,
    ket: &'static str,
    dur: f32,
    /// (detik, teks tombol yang ditunjuk)
    tunjuk: Vec<(f32, &'static str)>,
    aksi: Vec<(f32, Aksi)>,
    /// kamera berputar sekian derajat selama langkah ini
    putar: f64,
    /// angka hasil yang sebenarnya, muncul sesudah hitungannya selesai
    hasil: Option<fn(&App) -> String>,
}
fn l(bagian: &'static str, judul: &'static str, ket: &'static str, dur: f32) -> Langkah {
    Langkah { bagian, judul, ket, dur, tunjuk: vec![], aksi: vec![], putar: 0.0, hasil: None }
}
impl Langkah {
    fn tunjuk(mut self, t: f32, s: &'static str) -> Self {
        self.tunjuk.push((t, s));
        self
    }
    fn di(mut self, t: f32, f: Aksi) -> Self {
        self.aksi.push((t, f));
        self
    }
    fn putar(self, derajat: f64) -> Self {
        Langkah { putar: derajat, ..self }
    }
    fn hasil(self, f: fn(&App) -> String) -> Self {
        Langkah { hasil: Some(f), ..self }
    }
}

pub struct Demo {
    langkah: Vec<Langkah>,
    ke: usize,
    /// detik di dalam langkah
    t: f32,
    jeda: bool,
    kecil: bool,
    /// langkah tujuan: sebelum sampai di sana, tiap langkah hanya dijalankan tindakannya
    kejar: usize,
    kursor: Option<Pos2>,
    teks_hasil: String,
    #[cfg(test)]
    terlihat: bool,
}

fn k(a: &mut App) -> &mut Kerja {
    a.kerja.as_mut().expect("demo hanya berjalan di proyek latihan")
}
fn impor(a: &mut App, n: &str, f: impl FnOnce(&mut App, PathBuf)) {
    match berkas(n) {
        Ok(p) => f(a, p),
        Err(e) => a.gagal(e),
    }
}
fn blok_dan_ton(a: &App) -> String {
    let Some(h) = a.kerja.as_ref().and_then(|k| k.lapor.hasil()) else { return String::new() };
    let t = h.baris.first().map(dh_core::reporting::total).unwrap_or_default();
    format!("{} blok, {} t", tema::angka(t.n as f64, 0), tema::angka(t.ton, 0))
}

fn susun(j: Jalur) -> Vec<Langkah> {
    let nol = j == Jalur::Nol;
    let mut o = vec![
        l("Pembuka", if nol { "Mulai dari nol" } else { "Lanjutkan dari Surpac atau Leapfrog" }, if nol { "Proyek dimulai dari data bor. Domain, solid, dan kerangka blok dibuat di GC-Ex. Datanya data latihan." } else { "Proyek melanjutkan model yang sudah ada. Wireframe dan block model diimpor. Datanya data latihan." }, 7.0).di(0.0, |a, _| {
            a.kotak = crate::Kotak { legenda: true, kompas: true, skala: true, bilah: true };
            a.ke_tab(Tab::TigaD);
            a.semua();
        }).putar(60.0),
        l("Tampilan", "Split, Level plan, Penampang, 3D", "Split menampilkan 3D dan penampang berdampingan. Tab lain menampilkan satu gambar penuh.", 11.0)
            .tunjuk(0.0, "Split").di(1.0, |a, _| a.ke_tab(Tab::Split))
            .tunjuk(3.0, "Level plan").di(4.0, |a, _| a.ke_tab(Tab::Denah))
            .tunjuk(5.5, "Penampang").di(6.5, |a, _| {
                a.ke_tab(Tab::Penampang);
                k(a).setel_arah(90.0, 180.0);
            })
            .tunjuk(8.5, "3D").di(9.5, |a, _| a.ke_tab(Tab::TigaD)),
        l("Tampilan", "Lapisan", "Topografi, wireframe, data bor, dan block model dinyalakan atau dimatikan dengan satu klik.", 6.0)
            .tunjuk(0.0, "     Data bor").di(1.5, |a, _| k(a).tampil_bor = false).di(4.0, |a, _| k(a).tampil_bor = true),
        l("Tampilan", "Kecilkan yang menghalangi", "Legenda, kompas, skala, dan log sesi punya tombol kecil untuk dikecilkan dan dibuka lagi. Skala dan kompas bisa digeser.", 7.0)
            .tunjuk(0.0, "Legenda").di(1.5, |a, _| a.kotak.legenda = false).di(5.0, |a, _| a.kotak.legenda = true),
        l("Database Bor", "Properti dan Data", "Properti berisi pengaturan baris yang dipilih di Project Tree. Data berisi statistik kadar.", 7.0)
            .tunjuk(0.0, "Database Bor").di(0.5, |a, _| k(a).pilih = "db")
            .tunjuk(2.0, "Data").di(3.0, |a, _| a.panel_data = true).di(6.5, |a, _| a.panel_data = false),
        l("Database Bor", "Log satu lubang", "Kedalaman, kode geologi, dan kadar satu lubang dari collar sampai dasar. Klik lubang di gambar juga memilihnya.", 7.0)
            .tunjuk(0.0, "Log").di(1.0, |a, _| {
                k(a).lubang = Some(40);
                a.ke_tab(Tab::Log);
            }).di(6.5, |a, _| {
                k(a).lubang = None;
                a.ke_tab(Tab::TigaD);
            }),
        l("Sayatan", "Slicer", "Slicer hanya menampilkan isi irisan setebal yang diatur di bilah Sayatan, lalu irisannya bisa digeser.", 9.0)
            .tunjuk(0.0, "Slicer").di(1.0, |a, _| (k(a).potong, k(a).tebal) = (true, 40.0))
            .di(3.0, |a, _| k(a).geser_sayatan(1.0)).di(4.5, |a, _| k(a).geser_sayatan(1.0)).di(6.0, |a, _| k(a).geser_sayatan(1.0))
            .di(8.0, |a, _| {
                (k(a).potong, k(a).tebal) = (false, 10.0);
                k(a).setel_pos(0.0);
            }),
    ];
    if nol {
        o.extend([
            l("Domain Estimasi", "Domain dari kode geologi", "Interval lubang diberi domain dari kolom kode, lalu solid vein dibentuk dengan RBF.", 9.0)
                .tunjuk(0.0, "Domain Estimasi").di(1.0, |a, _| k(a).pilih = "dom")
                .di(2.0, |a, _| {
                    let k = k(a);
                    let l = k.kolom_kode();
                    let (d, b, p, i) = (k.proyek.data.clone(), k.bor.clone(), k.model.isian.peta.clone(), k.model.isian.kolom);
                    if let Some(i) = i {
                        k.ubah_gm(false, |g| g.dari_kolom(&d, &b, &l[i], &p, 0.0));
                    }
                })
                .putar(70.0).hasil(|a| a.kerja.as_ref().map_or(String::new(), |k| format!("{} domain, {} solid", k.model.gm.dom.len(), k.model.jadi().count()))),
            l("Ore Geometry", "Long section", "GT tiap lubang digambar di bidang vein, untuk melihat arah ore shoot.", 8.0)
                .tunjuk(0.0, "Ore Geometry").di(1.0, |a, _| {
                    let k = k(a);
                    k.pilih = "og";
                    k.hitung_ore();
                    a.ke_tab(Tab::Long);
                }).di(7.5, |a, _| a.ke_tab(Tab::TigaD)),
            l("Estimasi", "Kerangka blok", "Block model kosong dibuat dari domain, dengan ukuran blok dan sub-blok yang bisa diatur.", 7.0)
                .tunjuk(0.0, "Block Model").di(1.0, |a, _| {
                    let k = k(a);
                    k.pilih = "bm";
                    k.model.gm.aktif = k.model.gm.dom.first().map(|d| d.id.clone());
                    k.buka_aoi();
                    if let Some(x) = &mut k.taksir.aoi {
                        x.blok = [5.0; 3];
                    }
                }).di(3.5, |a, c| k(a).bangun_aoi(c)),
            l("Estimasi", "Variogram", "Variogram eksperimen dan modelnya, dengan arah pencarian sejajar vein.", 9.0)
                .tunjuk(0.0, "Geostatistik").di(1.0, |a, _| {
                    a.ke_tab(Tab::Geostat);
                    let k = k(a);
                    k.taksir.dalam_domain = true;
                    k.sejajar_vein();
                }).di(8.0, |a, _| {
                    let k = k(a);
                    if let Some(id) = k.domain_utama().map(|d| d.id.clone())
                        && let Err(e) = k.simpan_parameter(&id)
                    {
                        a.gagal(e);
                    }
                }),
            l("Estimasi", "Ordinary Kriging", "Parameter disimpan per domain, lalu semua domain yang siap dihitung sekali jalan.", 10.0)
                .tunjuk(0.0, "Model Estimation").di(1.0, |a, _| {
                    a.ke_tab(Tab::TigaD);
                    k(a).pilih = "me";
                }).di(2.5, |a, c| {
                    let k = k(a);
                    k.jalankan(k.ikut(), c);
                }).di(4.0, |a, _| {
                    let k = k(a);
                    k.model.tampil_solid = false;
                    k.versi_muka += 1;
                }).putar(60.0).hasil(|a| a.kerja.as_ref().and_then(|k| k.taksir.toko.as_ref()).map_or(String::new(), |t| format!("{} blok terisi", tema::angka(t.b.len() as f64, 0)))),
            l("Estimasi", "Studio Estimasi", "Delapan tahap estimasi berurutan, dengan status tiap domain. Validasi membandingkan kadar blok dengan komposit.", 10.0)
                .tunjuk(0.0, "Studio Estimasi").di(1.0, |a, _| a.ke_tab(Tab::Studio))
                .di(3.0, |a, _| k(a).buka_tahap(taksir::KOMPOSIT)).di(5.0, |a, _| k(a).buka_tahap(taksir::VARIOGRAM)).di(7.0, |a, _| k(a).buka_tahap(taksir::VALIDASI)),
        ]);
    } else {
        o.extend([
            l("Data Spasial", "Import topografi", "Berkas STR, DTM, DXF, CSV, atau XYZ. Versi sebelumnya tetap tersimpan di proyek.", 7.0)
                .tunjuk(0.0, "Data Spasial").di(1.0, |a, c| impor(a, "SIM_topo_akhir_juni.dxf", |a, p| a.impor_lapangan(Peran::Topo, vec![p], c))).putar(40.0),
            l("Domain Estimasi", "Wireframe menjadi domain", "Solid dari Leapfrog, Surpac, atau Ore Works dipakai langsung sebagai batas domain.", 9.0)
                .tunjuk(0.0, "Import Wireframe Geologi").di(1.0, |a, c| impor(a, "QV_Lensa2_Leapfrog.obj", |a, p| a.impor_wireframe(vec![p], c)))
                .di(5.0, |a, _| {
                    let k = k(a);
                    if let Some(i) = k.muka.iter().position(|t| matches!(t.asal, crate::simpanan::Asal::Model(_))) {
                        k.domain_dari_wireframe(i);
                    }
                }).putar(60.0).hasil(|a| a.kerja.as_ref().map_or(String::new(), |k| format!("{} domain", k.model.gm.dom.len()))),
            l("Block Model", "Import block model", "Berkas .mdl Surpac atau CSV. Warna blok memakai batas kelas yang sama dengan data bor.", 8.0)
                .tunjuk(0.0, "Block Model").di(1.0, |a, c| impor(a, "SIM_BM_GC_kadar.csv", |a, p| a.impor_blok(p, c))).putar(60.0)
                .hasil(|a| a.kerja.as_ref().and_then(|k| k.bm.as_ref()).map_or(String::new(), |b| format!("{} blok", tema::angka(b.m.n as f64, 0)))),
        ]);
    }
    o.push(l("Laporan", "Reporting block model", "Tonase dan kadar per cut-off di dalam domain, permukaan, elevasi, atau poligon yang dipilih.", 9.0)
        .tunjuk(0.0, "Reporting BM").di(1.0, |a, _| {
            a.ke_tab(Tab::Lapor);
            k(a).lapor.bagian = Bagian::Atribut;
        }).di(2.0, |a, c| k(a).hitung_lapor(c)).hasil(blok_dan_ton));
    if !nol {
        o.push(l("Laporan", "Progres antara dua survei", "Tonase di antara topografi akhir Juni dan akhir Juli.", 10.0)
            .di(0.0, |a, c| impor(a, "SIM_topo_akhir_juli.dxf", |a, p| a.impor_lapangan(Peran::Topo, vec![p], c)))
            .di(1.5, |a, c| {
                let k = k(a);
                k.lapor.bagian = Bagian::Progres;
                k.lapor.prog.topo_ke_topo = true;
                k.hitung_lapor(c);
            }).tunjuk(0.0, "Pit"));
    }
    o.extend([
        l("Laporan", "Layout peta", "Lembar A4 atau A3 dengan judul, legenda, skala, dan arah utara, disimpan sebagai PDF atau PNG.", 9.0)
            .tunjuk(0.0, "Layout & Ekspor").di(0.5, |a, _| a.ke_tab(Tab::Denah)).di(1.0, |a, _| a.ke_tab(Tab::Lembar)).tunjuk(4.0, "Simpan PDF…"),
        l("Penutup", "Selesai", "Proyek latihan ini tetap terbuka untuk dicoba. Data Anda sendiri dimulai dari menu Berkas.", 6.0)
            .tunjuk(0.0, "Berkas ▾").di(0.0, |a, _| {
                a.ke_tab(Tab::TigaD);
                a.semua();
            }).putar(60.0),
    ]);
    o
}

impl App {
    pub fn menu_demo(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        for (t, j) in [("Mulai dari nol", Jalur::Nol), ("Lanjutkan", Jalur::Lanjut)] {
            ui.label(tema::redup(format!("Demo {t}")));
            if ui.button(tr("Dari awal")).on_hover_text(tr("Membuka data latihan, lalu menunjukkan setiap bagian")).clicked() {
                self.minta(Lalu::Demo(j, 0), &ctx);
            }
            ui.menu_button(tr("Mulai dari bagian"), |ui| {
                let s = susun(j);
                for (i, x) in s.iter().enumerate() {
                    if (i == 0 || s[i - 1].bagian != x.bagian) && ui.button(tr(x.bagian)).clicked() {
                        self.minta(Lalu::Demo(j, i), &ctx);
                    }
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr("Laju"));
            for (i, x) in LAJU.iter().enumerate() {
                if ui.selectable_label(self.laju_demo == i, tr(x.0)).clicked() {
                    self.laju_demo = i;
                }
            }
        });
    }
    /// Membuka data latihan menurut jalan masuknya; `ke` = langkah pertama yang ditampilkan.
    pub fn demo_mulai(&mut self, j: Jalur, ke: usize) {
        match crate::awal::baca_latihan(j) {
            Ok(h) => self.buka(h),
            Err(e) => return self.gagal(e),
        }
        self.demo = Some(Demo { langkah: susun(j), ke: 0, t: 0.0, jeda: false, kecil: false, kejar: ke, kursor: None, teks_hasil: String::new(), #[cfg(test)] terlihat: false });
    }
    pub fn demo_henti(&mut self) {
        if self.demo.take().is_some()
            && let Some(k) = &mut self.kerja
        {
            // isinya data latihan: tidak perlu ditawarkan untuk disimpan
            k.tersimpan = k.ubah;
        }
    }
    /// Hitungan atau pembacaan berkas yang ditunggu sebelum tindakan berikutnya.
    fn demo_menunggu(&self) -> bool {
        self.sibuk() || self.kerja.as_ref().is_some_and(Kerja::model_sibuk)
    }
    /// Majukan demo `dt` detik. Satu tindakan tiap panggilan, supaya hitungan latarnya sempat dimulai.
    pub fn demo_maju(&mut self, dt: f32, ctx: &egui::Context) {
        if self.meja.galat.is_some() {
            return self.demo_henti();
        }
        let (tunggu, laju) = (self.demo_menunggu(), LAJU[self.laju_demo].1);
        let Some(d) = &mut self.demo else { return };
        if d.jeda {
            return;
        }
        let x = &mut d.langkah[d.ke];
        let mengejar = d.ke < d.kejar;
        let t = if mengejar { x.dur } else { d.t + dt * laju };
        if tunggu {
            // waktu berhenti tepat sebelum tindakan berikutnya, atau cukup awal supaya hasilnya sempat dibaca
            d.t = t.min(x.aksi.first().map_or(x.dur - if x.hasil.is_some() { 3.0 } else { 0.0 }, |a| a.0) - 1e-3).max(d.t);
            return;
        }
        if !mengejar && x.putar != 0.0
            && let Some(k) = &mut self.kerja
        {
            k.g.kam.az = (k.g.kam.az + x.putar * ((t - d.t) / x.dur) as f64).rem_euclid(360.0);
        }
        d.t = t;
        if x.aksi.first().is_some_and(|a| a.0 <= t) {
            let f = x.aksi.remove(0).1;
            return f(self, ctx);
        }
        let (ke, dur, hasil) = (d.ke, x.dur, x.hasil.filter(|_| x.aksi.is_empty()));
        if let Some(h) = hasil {
            let h = h(self);
            self.demo.as_mut().unwrap().teks_hasil = h;
        }
        if t >= dur {
            let d = self.demo.as_mut().unwrap();
            if ke + 1 == d.langkah.len() {
                return self.demo_henti();
            }
            (d.ke, d.t) = (ke + 1, 0.0);
            d.teks_hasil.clear();
        }
    }
    /// Dipanggil sebelum jendela dilukis: papan ketik milik demo, waktunya maju.
    pub fn demo_detak(&mut self, ctx: &egui::Context) {
        use egui::{Event, Key, Modifiers};
        if self.demo.is_none() {
            return;
        }
        let tekan = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (esc, spasi, kanan) = (tekan(Key::Escape), tekan(Key::Space), tekan(Key::ArrowRight));
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_))));
        if esc {
            return self.demo_henti();
        }
        if let Some(d) = &mut self.demo {
            d.jeda ^= spasi;
            if kanan {
                (d.kejar, d.jeda) = (d.ke + 1, false);
            }
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.25);
        self.demo_maju(dt, ctx);
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    /// Letak tombol yang sedang ditunjuk, dicari dari tulisan yang baru saja dilukis.
    fn demo_sasaran(&self, ctx: &egui::Context) -> Option<Rect> {
        let d = self.demo.as_ref()?;
        let s = d.langkah[d.ke].tunjuk.iter().rev().find(|s| s.0 <= d.t)?.1;
        let s = tr(s);
        let lapis: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
        ctx.graphics(|g| {
            lapis.iter().filter(|l| l.order != egui::Order::Tooltip).find_map(|l| {
                g.get(*l)?.all_entries().find_map(|c| {
                    let egui::Shape::Text(x) = &c.shape else { return None };
                    let r = x.galley.rect.translate(x.pos.to_vec2());
                    (x.galley.text() == s && c.clip_rect.contains(r.center())).then(|| r.expand2(vec2(7.0, 5.0)))
                })
            })
        })
    }
    /// Di atas seluruh jendela: tirai yang menahan klik, kursor, dan bilah keterangan.
    pub fn ui_demo(&mut self, ctx: &egui::Context) {
        let Some(sasaran) = self.demo.is_some().then(|| self.demo_sasaran(ctx)) else { return };
        #[cfg(test)]
        self.demo.as_mut().map(|d| d.terlihat = sasaran.is_some());
        let layar = ctx.content_rect();
        egui::Area::new(egui::Id::unique("demo_tirai")).order(egui::Order::Foreground).fixed_pos(layar.min).show(ctx, |ui| {
            ui.allocate_rect(layar, egui::Sense::click_and_drag());
            let d = self.demo.as_mut().unwrap();
            let p = ui.painter();
            if let Some(r) = sasaran {
                let q = d.kursor.unwrap_or(layar.center());
                let f = 1.0 - (-9.0 * ui.input(|i| i.stable_dt).min(0.1)).exp();
                let q = q + (r.center() + vec2(0.0, 4.0) - q) * f;
                d.kursor = Some(q);
                p.rect_stroke(r, 5.0, Stroke::new(2.0, tema::kuning()), egui::StrokeKind::Outside);
                panah(p, q);
            }
        });
        let (mut henti, mut lewat, mut jeda, mut kecil) = (false, false, false, false);
        let d = self.demo.as_ref().unwrap();
        let x = &d.langkah[d.ke];
        let tunggu = self.demo_menunggu();
        egui::Area::new(egui::Id::unique("demo_bilah")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, [0.0, -40.0]).show(ctx, |ui| {
            egui::Frame::new().fill(tema::panel()).stroke(Stroke::new(1.0, tema::aksen_tx())).inner_margin(12).corner_radius(8).show(ui, |ui| {
                ui.set_width(if d.kecil { 420.0 } else { (layar.width() - 40.0).min(760.0) });
                ui.horizontal(|ui| {
                    ui.label(tema::tebal(x.judul).size(15.0));
                    ui.label(tema::redup(x.bagian));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        kecil = ui.button(tr(if d.kecil { "+" } else { "−" })).on_hover_text(tr(if d.kecil { "Buka keterangan" } else { "Kecilkan" })).clicked();
                        henti = ui.button(tr("Berhenti")).on_hover_text(tr("Esc")).clicked();
                        lewat = ui.button(tr("Lewati")).on_hover_text(tr("Tombol panah kanan")).clicked();
                        jeda = ui.button(tr(if d.jeda { "Lanjut" } else { "Jeda" })).on_hover_text(tr("Tombol spasi")).clicked();
                        if tunggu {
                            ui.spinner();
                        }
                    });
                });
                if !d.kecil {
                    ui.label(tr(x.ket));
                    // tempatnya tetap ada supaya tinggi bilah tidak berubah saat hasilnya muncul
                    ui.label(tema::tebal(if d.teks_hasil.is_empty() { " ".into() } else { format!("Hasil: {}", d.teks_hasil) }).color(tema::aksen_tx()));
                }
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), egui::Sense::hover());
                let maju = (d.ke as f32 + (d.t / x.dur).clamp(0.0, 1.0)) / d.langkah.len() as f32;
                ui.painter().rect_filled(r, 2.0, tema::garis());
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * maju, 3.0)), 2.0, tema::aksen_tx());
            });
        });
        let d = self.demo.as_mut().unwrap();
        d.kecil ^= kecil;
        d.jeda ^= jeda;
        if lewat {
            (d.kejar, d.jeda) = (d.ke + 1, false);
        }
        if henti {
            self.demo_henti();
        }
    }
}
fn panah(p: &egui::Painter, q: Pos2) {
    let t = [[0.0, 0.0], [0.0, 17.0], [4.0, 13.0], [6.8, 19.0], [9.6, 17.8], [6.9, 12.0], [12.0, 12.0]].map(|[x, y]| pos2(q.x + x, q.y + y));
    let mut m = egui::Mesh::default();
    t.iter().for_each(|q| m.colored_vertex(*q, Color32::WHITE));
    [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]].iter().for_each(|&[a, b, c]| m.add_triangle(a, b, c));
    p.add(m);
    p.add(egui::Shape::closed_line(t.to_vec(), Stroke::new(1.3, Color32::BLACK)));
}

#[cfg(feature = "potret")]
impl App {
    /// Demo belum sampai di akhir langkah tujuannya; di sana ia dijeda untuk dipotret.
    pub fn demo_jalan(&mut self) -> bool {
        let Some(d) = &mut self.demo else { return false };
        d.jeda = d.ke >= d.kejar && d.t > d.langkah[d.ke].dur - 1.5;
        !d.jeda
    }
}
#[cfg(test)]
impl App {
    pub fn demo_langkah(&self) -> Option<(usize, usize, &'static str, String)> {
        self.demo.as_ref().map(|d| (d.ke, d.langkah.len(), d.langkah[d.ke].judul, d.teks_hasil.clone()))
    }
    /// Sasaran yang ditunjuk langkah ini terlihat di layar; `None` bila langkahnya tidak menunjuk apa pun.
    pub fn demo_terlihat(&self) -> Option<bool> {
        let d = self.demo.as_ref()?;
        d.langkah[d.ke].tunjuk.iter().any(|s| s.0 <= d.t).then(|| d.terlihat)
    }
}
