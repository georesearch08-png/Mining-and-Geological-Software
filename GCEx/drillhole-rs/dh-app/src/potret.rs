//! Tangkapan layar pengembang: `GCEx-DrillHole --potret <folder>`. Hanya data latihan. Tidak ada di exe rilis.
use crate::{App, Jalur, Tab};
use dh_core::spasial::Peran;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

type Adegan = (&'static str, fn(&mut App));
const ADEGAN: [Adegan; 56] = [
    ("1-mulai", |_| {}),
    ("2-3d", |a| a.buka(crate::awal::baca_latihan(Jalur::Nol).unwrap())),
    ("3-penampang", |a| {
        a.ke_tab(Tab::Penampang);
        a.kerja.as_mut().unwrap().setel_arah(90.0, 180.0);
    }),
    ("4-level-plan", |a| a.ke_tab(Tab::Denah)),
    ("5-split", |a| {
        a.ke_tab(Tab::Split);
        a.panel_data = true;
    }),
    ("6-log", |a| {
        a.kerja.as_mut().unwrap().lubang = Some(40);
        a.panel_data = false;
        a.ke_tab(Tab::Log);
    }),
    ("7-slicer", |a| {
        a.ke_tab(Tab::TigaD);
        let k = a.kerja.as_mut().unwrap();
        (k.potong, k.tebal) = (true, 60.0);
        a.log_buka = true;
        a.semua();
    }),
    ("8-dikecilkan", |a| {
        a.kerja.as_mut().unwrap().potong = false;
        a.kotak = crate::Kotak { legenda: false, kompas: false, skala: false, bilah: false };
        a.log_tampil = false;
        a.arah([0.0, 0.0, 1.0]);
    }),
    ("9-validasi", |a| a.kerja.as_mut().unwrap().pilih = "val"),
    ("10-topografi", |a| {
        a.kotak = crate::Kotak { legenda: true, kompas: true, skala: true, bilah: true };
        a.buka(crate::awal::baca_latihan(Jalur::Lanjut).unwrap());
        (a.log_tampil, a.log_buka) = (true, false);
        a.impor_lapangan(Peran::Topo, contoh("SIM_topo_akhir_juni.dxf"), &Default::default());
    }),
    ("11-wireframe", |a| {
        a.impor_wireframe(contoh("QV_Lensa2_Leapfrog.obj"), &Default::default());
        a.arah([-1.0, -1.0, 0.35]);
    }),
    ("12-penampang-permukaan", |a| a.ke_tab(Tab::Split)),
    ("13-denah-permukaan", |a| {
        a.ke_tab(Tab::Denah);
        a.kerja.as_mut().unwrap().pilih = "spasial";
    }),
    ("14-block-model", |a| {
        a.ke_tab(Tab::TigaD);
        a.impor_blok(contoh("SIM_BM_GC_kadar.csv").remove(0), &Default::default());
        a.arah([-1.0, -1.0, 0.9]);
    }),
    ("15-block-model-penampang", |a| {
        a.ke_tab(Tab::Split);
        a.kerja.as_mut().unwrap().setel_arah(90.0, 135.0);
    }),
    ("16-block-model-denah", |a| a.ke_tab(Tab::Denah)),
    ("17-simpan-dulu", |a| {
        a.ke_tab(Tab::TigaD);
        a.minta(crate::simpanan::Lalu::Baru, &Default::default());
    }),
    ("18-domain-3d", |a| {
        a.meja.tanya = None;
        a.buka(crate::awal::baca_latihan(Jalur::Nol).unwrap());
        let k = a.kerja.as_mut().unwrap();
        k.pilih = "dom";
        let l = k.kolom_kode();
        let (d, b, p) = (k.proyek.data.clone(), k.bor.clone(), k.model.isian.peta.clone());
        let i = k.model.isian.kolom.unwrap();
        k.ubah_gm(false, |g| g.dari_kolom(&d, &b, &l[i], &p, 0.0));
        a.arah([-1.0, 1.0, 0.35]);
    }),
    ("19-domain-penampang", |a| {
        a.ke_tab(Tab::Penampang);
        a.kerja.as_mut().unwrap().setel_arah(90.0, 225.0);
    }),
    ("20-domain-denah", |a| a.ke_tab(Tab::Denah)),
    ("21-ore-long-section", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.pilih = "og";
        k.hitung_ore();
        a.ke_tab(Tab::Long);
    }),
    ("22-ore-shoot", |a| {
        let k = a.kerja.as_mut().unwrap();
        let (s, r) = dh_core::oregeo::usul_sumbu(&k.model.ore.as_ref().unwrap().0).unwrap();
        k.tambah_sumbu(s, true, Some(r));
    }),
    ("23-ore-3d", |a| {
        a.ke_tab(Tab::TigaD);
        a.kerja.as_mut().unwrap().model.tampil_solid = false;
        a.arah([-1.0, 1.0, 0.35]);
        a.kerja.as_mut().unwrap().tampil_bor = false;
        a.semua();
    }),
    ("24-grade-shell", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.model.og["show3d"] = false.into();
        k.hitung_shell(&Default::default());
    }),
    ("25-semua-split", |a| {
        let k = a.kerja.as_mut().unwrap();
        (k.model.tampil_solid, k.tampil_bor) = (true, true);
        k.versi_muka += 1;
        a.ke_tab(Tab::Split);
    }),
    ("26-kerangka-blok", |a| {
        a.ke_tab(Tab::TigaD);
        let k = a.kerja.as_mut().unwrap();
        k.model.gm.aktif = Some(k.model.gm.dom[0].id.clone());
        k.buka_aoi();
        k.taksir.aoi.as_mut().unwrap().blok = [5.0; 3];
    }),
    ("27-geostatistik", |a| {
        a.kerja.as_mut().unwrap().bangun_aoi(&Default::default());
        a.ke_tab(Tab::Geostat);
        let k = a.kerja.as_mut().unwrap();
        k.taksir.dalam_domain = true;
        k.sejajar_vein();
    }),
    ("28-model-estimation", |a| {
        let k = a.kerja.as_mut().unwrap();
        let id = k.domain_utama().unwrap().id.clone();
        k.simpan_parameter(&id).unwrap();
        a.ke_tab(Tab::TigaD);
        a.kerja.as_mut().unwrap().pilih = "me";
    }),
    ("29-hasil-3d", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.jalankan(k.ikut(), &Default::default());
        k.model.tampil_solid = false;
    }),
    ("30-studio-data", |a| a.ke_tab(Tab::Studio)),
    ("31-studio-komposit", |a| a.kerja.as_mut().unwrap().buka_tahap(crate::taksir::KOMPOSIT)),
    ("32-studio-variogram", |a| a.kerja.as_mut().unwrap().buka_tahap(crate::taksir::VARIOGRAM)),
    ("33-studio-jalankan", |a| a.kerja.as_mut().unwrap().buka_tahap(crate::taksir::JALANKAN)),
    ("34-studio-validasi", |a| a.kerja.as_mut().unwrap().buka_tahap(crate::taksir::VALIDASI)),
    ("35-studio-laporan", |a| a.kerja.as_mut().unwrap().buka_tahap(crate::taksir::LAPORAN)),
    ("36-skenario", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.buka_tahap(crate::taksir::PARAMETER);
        let id = k.domain_utama().unwrap().id.clone();
        dh_core::estimasi::simpan_skenario(k.model.gm.dom.iter_mut().find(|d| d.id == id).unwrap(), "Dasar", 1_767_000_000_000);
        k.buka_skenario();
        k.uji_skenario(None, &Default::default());
    }),
    ("37-reporting", |a| {
        a.meja.tanya = None;
        a.buka(crate::awal::baca_latihan(Jalur::Lanjut).unwrap());
        a.impor_blok(contoh("SIM_BM_GC_kadar.csv").remove(0), &Default::default());
        a.ke_tab(Tab::Lapor);
    }),
    ("38-reporting-constraint", |a| {
        a.kerja.as_mut().unwrap().pilih = "rep";
        a.impor_lapangan(Peran::Topo, contoh("SIM_topo_akhir_juni.dxf"), &Default::default());
        let k = a.kerja.as_mut().unwrap();
        k.lapor.bagian = crate::lapor::Bagian::Batas;
        k.hitung_lapor(&Default::default());
    }),
    ("39-reporting-hasil", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.hitung_lapor(&Default::default());
        a.impor_lapangan(Peran::Topo, contoh("SIM_topo_akhir_juli.dxf"), &Default::default());
    }),
    ("40-reporting-progres", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.lapor.bagian = crate::lapor::Bagian::Progres;
        k.lapor.prog.topo_ke_topo = true;
        k.hitung_lapor(&Default::default());
    }),
    ("41-blok-terlapor", |a| {
        let k = a.kerja.as_mut().unwrap();
        (k.lapor.bagian, k.lapor.hanya) = (crate::lapor::Bagian::Batas, true);
        k.bm.as_mut().unwrap().mulai = 0;
        a.ke_tab(Tab::TigaD);
        a.arah([-1.0, -1.0, 0.9]);
    }),
    ("42-layout-3d", |a| {
        let k = a.kerja.as_mut().unwrap();
        k.lapor.hanya = false;
        a.ke_tab(Tab::Lembar);
        simpan_lembar(a, "layout-3d");
    }),
    ("43-layout-denah", |a| {
        a.ke_tab(Tab::Denah);
        let k = a.kerja.as_mut().unwrap();
        k.elevasi = 190.0;
        let w = std::sync::Arc::make_mut(&mut k.proyek.work);
        w["map"] = serde_json::json!({"title": "Block model GC, RL 190", "sub": "Data latihan", "auth": "Geologis latihan", "paper": "A3L"});
    }),
    ("44-layout-denah-lembar", |a| {
        a.ke_tab(Tab::Lembar);
        simpan_lembar(a, "layout-denah");
    }),
    ("45-penampang", |a| {
        a.ke_tab(Tab::Penampang);
        std::sync::Arc::make_mut(&mut a.kerja.as_mut().unwrap().proyek.work)["map"]["paper"] = "A4P".into();
    }),
    ("46-layout-penampang", |a| {
        a.ke_tab(Tab::Lembar);
        a.kerja.as_mut().unwrap().lembar.skala = Some(1000.0);
        simpan_lembar(a, "layout-penampang");
    }),
    ("47-terang-3d", |a| {
        a.uji_tema = Some((0, false));
        a.ke_tab(Tab::TigaD);
    }),
    ("48-terang-studio", |a| a.ke_tab(Tab::Studio)),
    ("49-oksida-split", |a| {
        a.uji_tema = Some((3, false));
        a.ke_tab(Tab::Split);
    }),
    ("50-malakit-gelap-reporting", |a| {
        a.uji_tema = Some((2, true));
        a.ke_tab(Tab::Lapor);
    }),
    ("51-demo-pembuka", |a| {
        a.uji_tema = Some((0, true));
        a.demo_mulai(Jalur::Nol, 0);
    }),
    ("52-demo-kriging", |a| a.demo_mulai(Jalur::Nol, 11)),
    ("53-klasifikasi", |a| {
        a.demo_henti();
        a.kerja.as_mut().unwrap().pilih = "rep";
        a.ke_tab(Tab::Lapor);
    }),
    ("54-klasifikasi-inggris", |a| {
        crate::bahasa::setel(1);
        let k = a.kerja.as_mut().unwrap();
        let mut o = dh_core::kelas::Ambang::default();
        (o.s[0].ukuran, o.s[1].ukuran) = (0.6, 0.2);
        k.pasang_kelas(o);
        let r = k.lapor.atur.as_mut().unwrap();
        (r.grup, r.kat_attr) = (dh_core::reporting::Kelompok::Kategori, dh_core::kelas::ATRIBUT.into());
        r.cutoff = "0; 0,5; 1; 2; 3".into();
        k.hitung_lapor(&Default::default());
    }),
    ("55-inggris-3d", |a| a.ke_tab(Tab::Split)),
    ("56-demo-reporting", |a| {
        crate::bahasa::setel(0);
        a.demo_mulai(Jalur::Lanjut, 10)
    }),
];
/// Berkas PDF dan PNG yang akan diterima pengguna, untuk dilihat di samping potretnya.
fn simpan_lembar(a: &mut App, n: &str) {
    let d = std::env::temp_dir();
    a.simpan_lembar(&d.join(format!("{n}.pdf")), true);
    a.simpan_lembar(&d.join(format!("{n}.png")), false);
    assert!(a.meja.galat.is_none(), "{:?}", a.meja.galat);
}
fn contoh(n: &str) -> Vec<PathBuf> {
    vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/tutorial-gcex/data")).join(n)]
}

pub struct Potret {
    folder: PathBuf,
    ke: usize,
    bingkai: u32,
    rx: Option<Receiver<std::sync::Arc<egui::ColorImage>>>,
}
impl Potret {
    pub fn dari_argumen() -> Option<Potret> {
        let a: Vec<String> = std::env::args().collect();
        let i = a.iter().position(|x| x == "--potret")?;
        let folder = PathBuf::from(a.get(i + 1)?);
        std::fs::create_dir_all(&folder).unwrap();
        Some(Potret { folder, ke: std::env::var("POTRET_MULAI").ok().and_then(|n| n.parse().ok()).unwrap_or(0), bingkai: 0, rx: None })
    }
    pub fn detak(&mut self, a: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        let Some((nama, f)) = ADEGAN.get(self.ke) else { std::process::exit(0) };
        if let Some(rx) = &self.rx {
            if let Ok(g) = rx.try_recv() {
                tulis(&self.folder.join(format!("{nama}.png")), &g);
                (self.ke, self.bingkai, self.rx) = (self.ke + 1, 0, None);
            }
            return;
        }
        if self.bingkai > 0 && (a.ket_sibuk().is_some() || a.kerja.as_ref().is_some_and(crate::Kerja::model_sibuk) || a.demo_jalan()) {
            return;
        }
        self.bingkai += 1;
        if self.bingkai == 1 {
            f(a);
            if let Some((i, g)) = a.uji_tema.take() {
                crate::tema::setel(ctx, i, g);
            }
        } else if self.bingkai == 8 {
            let (tx, rx) = channel();
            self.rx = Some(rx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |g| {
                let _ = tx.send(g);
            })));
        }
    }
}
fn tulis(f: &std::path::Path, g: &egui::ColorImage) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(f).unwrap()), g.resolution()[0] as u32, g.resolution()[1] as u32);
    e.set_color(png::ColorType::Rgba);
    let b: Vec<u8> = g.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
    e.write_header().unwrap().write_image_data(&b).unwrap();
}
