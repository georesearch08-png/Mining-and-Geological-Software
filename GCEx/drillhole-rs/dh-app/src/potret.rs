//! Tangkapan layar pengembang: `GCEx-DrillHole --potret <folder>`. Hanya data latihan. Tidak ada di exe rilis.
use crate::{App, Jalur, Tab};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

type Adegan = (&'static str, fn(&mut App));
const ADEGAN: [Adegan; 9] = [
    ("1-mulai", |_| {}),
    ("2-3d", |a| a.buka(crate::awal::baca_latihan().unwrap(), Jalur::Nol)),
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
];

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
        Some(Potret { folder, ke: 0, bingkai: 0, rx: None })
    }
    pub fn detak(&mut self, a: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        let Some((nama, f)) = ADEGAN.get(self.ke) else { return ctx.send_viewport_cmd(egui::ViewportCommand::Close) };
        if let Some(rx) = &self.rx {
            if let Ok(g) = rx.try_recv() {
                tulis(&self.folder.join(format!("{nama}.png")), &g);
                (self.ke, self.bingkai, self.rx) = (self.ke + 1, 0, None);
            }
            return;
        }
        self.bingkai += 1;
        if self.bingkai == 1 {
            f(a);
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
